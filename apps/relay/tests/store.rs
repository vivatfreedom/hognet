use hognet_protocol::{MessageSend, Versioned};
use hognet_relay::store::sqlite::SqliteRelayStore;
use hognet_relay::store::{
    BlobSessionStatus, RelayStore, StoredBlobChunk, StoredBlobChunkDeclaration, StoredBlobSession,
    StoredMailboxMessage, StoredRelayIdentity,
};
use hognet_types::{BlobId, BlobSessionId, FileTransferId, MessageId, Timestamp, UserId};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[tokio::test]
async fn sqlite_store_persists_relay_identity_and_settings() {
    let database_path = temp_database_path("identity-settings");
    let store = SqliteRelayStore::connect(&database_path)
        .await
        .expect("connect store");

    assert_eq!(
        store.load_relay_identity().await.expect("load identity"),
        None
    );

    let identity = StoredRelayIdentity {
        secret_key: vec![7; 32],
        public_key: vec![8; 32],
        created_at: Timestamp(10),
    };

    store
        .save_relay_identity(identity.clone())
        .await
        .expect("save identity");
    store
        .save_setting("sample_setting", "45678")
        .await
        .expect("save setting");
    drop(store);

    let reopened = SqliteRelayStore::connect(&database_path)
        .await
        .expect("reopen store");

    assert_eq!(
        reopened
            .load_relay_identity()
            .await
            .expect("load saved identity"),
        Some(identity)
    );
    assert_eq!(
        reopened
            .load_setting("sample_setting")
            .await
            .expect("load saved setting"),
        Some("45678".to_owned())
    );

    cleanup_database(database_path);
}

#[tokio::test]
async fn sqlite_store_persists_mailbox_messages_and_ack_deletes_only_recipient_rows() {
    let database_path = temp_database_path("mailbox-ack");
    let store = SqliteRelayStore::connect(&database_path)
        .await
        .expect("connect store");
    let bob = UserId("bob".to_owned());
    let charlie = UserId("charlie".to_owned());
    let bob_message = sample_stored_message("message-bob", "alice", "bob", 100, 200);
    let charlie_message = sample_stored_message("message-charlie", "alice", "charlie", 101, 200);

    store
        .enqueue_message(bob_message.clone())
        .await
        .expect("enqueue bob message");
    store
        .enqueue_message(charlie_message.clone())
        .await
        .expect("enqueue charlie message");
    drop(store);

    let store = SqliteRelayStore::connect(&database_path)
        .await
        .expect("reopen store");

    assert_eq!(
        store
            .count_recipient_messages(&bob, Timestamp(150))
            .await
            .expect("count bob messages"),
        1
    );
    assert_eq!(
        store
            .list_messages(&bob, Timestamp(150), 10)
            .await
            .expect("list bob messages"),
        vec![bob_message.clone()]
    );

    let deleted = store
        .acknowledge_messages(
            &bob,
            std::slice::from_ref(&bob_message.message.payload.message_id),
        )
        .await
        .expect("ack bob message");

    assert_eq!(deleted, 1);
    assert_eq!(
        store
            .list_messages(&bob, Timestamp(150), 10)
            .await
            .expect("list bob after ack"),
        Vec::<StoredMailboxMessage>::new()
    );
    assert_eq!(
        store
            .list_messages(&charlie, Timestamp(150), 10)
            .await
            .expect("list charlie after bob ack"),
        vec![charlie_message]
    );

    cleanup_database(database_path);
}

#[tokio::test]
async fn sqlite_store_try_enqueue_message_below_limit_enforces_recipient_capacity() {
    let database_path = temp_database_path("mailbox-capacity");
    let store = SqliteRelayStore::connect(&database_path)
        .await
        .expect("connect store");
    let first = sample_stored_message("message-1", "alice", "bob", 100, 200);
    let second = sample_stored_message("message-2", "alice", "bob", 101, 200);

    assert!(
        store
            .try_enqueue_message_below_limit(first.clone(), Timestamp(150), 1)
            .await
            .expect("enqueue below limit")
    );
    assert!(
        !store
            .try_enqueue_message_below_limit(second, Timestamp(150), 1)
            .await
            .expect("reject at limit")
    );

    assert_eq!(
        store
            .list_messages(&UserId("bob".to_owned()), Timestamp(150), 10)
            .await
            .expect("list bob messages"),
        vec![first]
    );

    cleanup_database(database_path);
}

#[tokio::test]
async fn sqlite_store_increments_counters_by_count() {
    let database_path = temp_database_path("counter-count");
    let store = SqliteRelayStore::connect(&database_path)
        .await
        .expect("connect store");

    store
        .increment_acknowledged_messages(3)
        .await
        .expect("increment acknowledged messages");

    assert_eq!(
        store
            .counters()
            .await
            .expect("load counters")
            .acknowledged_messages,
        3
    );

    cleanup_database(database_path);
}

#[tokio::test]
async fn sqlite_store_persists_blob_session_and_chunks() {
    let database_path = temp_database_path("blob-session");
    let store = SqliteRelayStore::connect(&database_path)
        .await
        .expect("connect store");
    let session = sample_blob_session("transfer:blob");
    let declarations = vec![
        StoredBlobChunkDeclaration {
            transfer_id: session.transfer_id.clone(),
            blob_id: BlobId("blob:1".to_owned()),
            size: 2,
        },
        StoredBlobChunkDeclaration {
            transfer_id: session.transfer_id.clone(),
            blob_id: BlobId("blob:2".to_owned()),
            size: 3,
        },
    ];

    assert!(
        store
            .create_blob_session(session.clone(), declarations.clone())
            .await
            .expect("create session")
    );
    assert!(
        !store
            .create_blob_session(session.clone(), declarations.clone())
            .await
            .expect("reject duplicate session")
    );

    store
        .put_blob_chunk(StoredBlobChunk {
            transfer_id: session.transfer_id.clone(),
            blob_id: BlobId("blob:1".to_owned()),
            bytes: vec![7, 8],
            received_at: Timestamp(20),
        })
        .await
        .expect("put first chunk");

    let loaded = store
        .get_blob_session(&session.transfer_id)
        .await
        .expect("load session")
        .expect("session exists");
    let declaration = store
        .get_blob_chunk_declaration(&session.transfer_id, &BlobId("blob:1".to_owned()))
        .await
        .expect("load declaration")
        .expect("declaration exists");
    let chunk = store
        .get_blob_chunk(&session.transfer_id, &BlobId("blob:1".to_owned()))
        .await
        .expect("load chunk")
        .expect("chunk exists");

    assert_eq!(loaded.transfer_id, session.transfer_id);
    assert_eq!(loaded.expected_chunks, 2);
    assert_eq!(loaded.received_chunks, 1);
    assert_eq!(loaded.received_bytes, 2);
    assert_eq!(declaration.size, 2);
    assert_eq!(chunk.bytes, vec![7, 8]);

    cleanup_database(database_path);
}

#[tokio::test]
async fn sqlite_store_rejects_blob_declarations_for_different_session() {
    let database_path = temp_database_path("blob-session-mismatch");
    let store = SqliteRelayStore::connect(&database_path)
        .await
        .expect("connect store");
    let session_a = sample_blob_session("transfer:blob-a");
    let session_b = sample_blob_session("transfer:blob-b");

    store
        .create_blob_session(
            session_b.clone(),
            sample_blob_declarations(&session_b.transfer_id),
        )
        .await
        .expect("create existing session b");

    let error = store
        .create_blob_session(
            session_a.clone(),
            vec![StoredBlobChunkDeclaration {
                transfer_id: session_b.transfer_id.clone(),
                blob_id: BlobId("blob:cross-session".to_owned()),
                size: 5,
            }],
        )
        .await
        .expect_err("reject mismatched declaration transfer id");

    assert!(error.to_string().contains("blob chunk declaration"));
    assert_eq!(
        store
            .get_blob_session(&session_a.transfer_id)
            .await
            .expect("load session a"),
        None
    );
    assert_eq!(
        store
            .get_blob_chunk_declaration(
                &session_b.transfer_id,
                &BlobId("blob:cross-session".to_owned())
            )
            .await
            .expect("load cross declaration"),
        None
    );

    cleanup_database(database_path);
}

#[tokio::test]
async fn sqlite_store_blob_state_transitions_cleanup_and_active_totals() {
    let database_path = temp_database_path("blob-state");
    let store = SqliteRelayStore::connect(&database_path)
        .await
        .expect("connect store");
    let ready_session = sample_blob_session("transfer:ready");
    let cancelled_session = sample_blob_session("transfer:cancelled");
    let declarations = sample_blob_declarations(&ready_session.transfer_id);

    store
        .create_blob_session(ready_session.clone(), declarations)
        .await
        .expect("create ready session");
    store
        .create_blob_session(
            cancelled_session.clone(),
            sample_blob_declarations(&cancelled_session.transfer_id),
        )
        .await
        .expect("create cancelled session");

    assert!(
        !store
            .mark_blob_session_ready(&ready_session.transfer_id)
            .await
            .expect("ready rejected before chunks")
    );
    store
        .put_blob_chunk(StoredBlobChunk {
            transfer_id: ready_session.transfer_id.clone(),
            blob_id: BlobId("blob:1".to_owned()),
            bytes: vec![1, 2],
            received_at: Timestamp(20),
        })
        .await
        .expect("put first ready chunk");
    assert!(
        !store
            .mark_blob_session_ready(&ready_session.transfer_id)
            .await
            .expect("ready rejected before all chunks")
    );
    store
        .put_blob_chunk(StoredBlobChunk {
            transfer_id: ready_session.transfer_id.clone(),
            blob_id: BlobId("blob:2".to_owned()),
            bytes: vec![3, 4, 5],
            received_at: Timestamp(21),
        })
        .await
        .expect("put second ready chunk");
    assert!(
        store
            .mark_blob_session_ready(&ready_session.transfer_id)
            .await
            .expect("mark ready")
    );

    store
        .put_blob_chunk(StoredBlobChunk {
            transfer_id: cancelled_session.transfer_id.clone(),
            blob_id: BlobId("blob:1".to_owned()),
            bytes: vec![9, 10],
            received_at: Timestamp(22),
        })
        .await
        .expect("put cancelled session chunk before cancel");

    assert_eq!(
        store
            .active_blob_session_count(Timestamp(30))
            .await
            .expect("active blob sessions"),
        2
    );
    assert_eq!(
        store
            .active_blob_bytes(Timestamp(30))
            .await
            .expect("active blob bytes"),
        7
    );

    assert!(
        store
            .mark_blob_session_accepted(&ready_session.transfer_id, Timestamp(40))
            .await
            .expect("mark accepted")
    );
    assert!(
        store
            .cancel_blob_session(&cancelled_session.transfer_id, Timestamp(40))
            .await
            .expect("mark cancelled")
    );

    let accepted = store
        .get_blob_session(&ready_session.transfer_id)
        .await
        .expect("load accepted session")
        .expect("accepted session exists");
    let cancelled = store
        .get_blob_session(&cancelled_session.transfer_id)
        .await
        .expect("load cancelled session")
        .expect("cancelled session exists");

    assert_eq!(accepted.status, BlobSessionStatus::Accepted);
    assert_eq!(accepted.cleanup_after, Some(Timestamp(40)));
    assert_eq!(cancelled.status, BlobSessionStatus::Cancelled);
    assert_eq!(cancelled.cleanup_after, Some(Timestamp(40)));
    assert_eq!(
        store
            .active_blob_session_count(Timestamp(30))
            .await
            .expect("active after terminal states"),
        0
    );
    assert_eq!(
        store
            .active_blob_bytes(Timestamp(30))
            .await
            .expect("active bytes after terminal states"),
        0
    );

    let cleanup_before = store
        .cleanup_expired(Timestamp(39))
        .await
        .expect("cleanup before deadline");
    assert_eq!(cleanup_before.expired_blob_sessions, 0);
    assert!(
        store
            .get_blob_session(&ready_session.transfer_id)
            .await
            .expect("load accepted before cleanup")
            .is_some()
    );

    let cleanup_after = store
        .cleanup_expired(Timestamp(40))
        .await
        .expect("cleanup after deadline");
    assert_eq!(cleanup_after.expired_blob_sessions, 2);
    assert_eq!(
        store
            .get_blob_session(&ready_session.transfer_id)
            .await
            .expect("load accepted after cleanup"),
        None
    );
    assert_eq!(
        store
            .get_blob_session(&cancelled_session.transfer_id)
            .await
            .expect("load cancelled after cleanup"),
        None
    );

    cleanup_database(database_path);
}

#[tokio::test]
async fn sqlite_store_cleans_expired_blob_sessions_and_chunks() {
    let database_path = temp_database_path("expired-blob-cleanup");
    let store = SqliteRelayStore::connect(&database_path)
        .await
        .expect("connect store");
    let mut session = sample_blob_session("transfer:expired-blob");
    session.upload_expires_at = Timestamp(20);
    session.blob_expires_at = Timestamp(200);
    let blob_id = BlobId("blob:1".to_owned());

    store
        .create_blob_session(
            session.clone(),
            vec![StoredBlobChunkDeclaration {
                transfer_id: session.transfer_id.clone(),
                blob_id: blob_id.clone(),
                size: 2,
            }],
        )
        .await
        .expect("create expired session");
    store
        .put_blob_chunk(StoredBlobChunk {
            transfer_id: session.transfer_id.clone(),
            blob_id: blob_id.clone(),
            bytes: vec![1, 2],
            received_at: Timestamp(19),
        })
        .await
        .expect("put chunk before expiry");

    let cleanup = store
        .cleanup_expired(Timestamp(21))
        .await
        .expect("cleanup expired blob session");

    assert_eq!(cleanup.expired_blob_sessions, 1);
    assert_eq!(
        store
            .get_blob_session(&session.transfer_id)
            .await
            .expect("load session after cleanup"),
        None
    );
    assert_eq!(
        store
            .get_blob_chunk_declaration(&session.transfer_id, &blob_id)
            .await
            .expect("load declaration after cleanup"),
        None
    );
    assert_eq!(
        store
            .get_blob_chunk(&session.transfer_id, &blob_id)
            .await
            .expect("load chunk after cleanup"),
        None
    );

    cleanup_database(database_path);
}

#[tokio::test]
async fn sqlite_store_rejects_replayed_nonce_and_cleans_expired_rows() {
    let database_path = temp_database_path("nonce-cleanup");
    let store = SqliteRelayStore::connect(&database_path)
        .await
        .expect("connect store");
    let alice = UserId("alice".to_owned());
    let bob = UserId("bob".to_owned());
    let now = current_time_millis();

    assert!(
        store
            .reserve_nonce(&alice, "nonce-1", Timestamp(now + 60_000))
            .await
            .expect("reserve fresh nonce")
    );
    assert!(
        !store
            .reserve_nonce(&alice, "nonce-1", Timestamp(now + 60_000))
            .await
            .expect("reject replayed nonce")
    );
    assert!(
        store
            .reserve_nonce(&alice, "expired-nonce", Timestamp(20))
            .await
            .expect("reserve expired nonce")
    );

    let expired_message = sample_stored_message("expired-message", "alice", "bob", 10, 20);
    store
        .enqueue_message(expired_message)
        .await
        .expect("enqueue expired message");

    let cleanup = store
        .cleanup_expired(Timestamp(30))
        .await
        .expect("cleanup expired rows");

    assert_eq!(cleanup.expired_messages, 1);
    assert_eq!(cleanup.expired_nonces, 1);
    assert_eq!(
        store
            .list_messages(&bob, Timestamp(30), 10)
            .await
            .expect("list after cleanup"),
        Vec::<StoredMailboxMessage>::new()
    );
    assert_eq!(
        store
            .counters()
            .await
            .expect("load counters")
            .expired_messages,
        1
    );

    cleanup_database(database_path);
}

#[tokio::test]
async fn sqlite_store_allows_reusing_expired_nonce() {
    let database_path = temp_database_path("nonce-reuse");
    let store = SqliteRelayStore::connect(&database_path)
        .await
        .expect("connect store");
    let alice = UserId("alice".to_owned());
    let now = current_time_millis();

    assert!(
        store
            .reserve_nonce(&alice, "nonce-1", Timestamp(now - 1_000))
            .await
            .expect("reserve expired nonce")
    );
    assert!(
        store
            .reserve_nonce(&alice, "nonce-1", Timestamp(now + 60_000))
            .await
            .expect("reserve after expiry")
    );
    assert!(
        !store
            .reserve_nonce(&alice, "nonce-1", Timestamp(now + 60_000))
            .await
            .expect("reject replayed unexpired nonce")
    );

    cleanup_database(database_path);
}

fn sample_stored_message(
    message_id: &str,
    sender: &str,
    recipient: &str,
    received_at: i64,
    expires_at: i64,
) -> StoredMailboxMessage {
    StoredMailboxMessage {
        message: Versioned::current(MessageSend {
            message_id: MessageId(message_id.to_owned()),
            sender: UserId(sender.to_owned()),
            recipient: UserId(recipient.to_owned()),
            relay_hint: None,
            ciphertext: vec![1, 2, 3],
            created_at: Timestamp(received_at - 1),
        }),
        received_at: Timestamp(received_at),
        expires_at: Timestamp(expires_at),
    }
}

fn sample_blob_session(transfer_id: &str) -> StoredBlobSession {
    StoredBlobSession {
        transfer_id: FileTransferId(transfer_id.to_owned()),
        session_id: BlobSessionId("blob-session:test".to_owned()),
        sender: UserId("user:sender".to_owned()),
        recipient: UserId("user:recipient".to_owned()),
        status: BlobSessionStatus::Uploading,
        expected_chunks: 2,
        received_chunks: 0,
        total_encrypted_bytes: 5,
        received_bytes: 0,
        created_at: Timestamp(10),
        upload_expires_at: Timestamp(100),
        blob_expires_at: Timestamp(200),
        cleanup_after: None,
    }
}

fn sample_blob_declarations(transfer_id: &FileTransferId) -> Vec<StoredBlobChunkDeclaration> {
    vec![
        StoredBlobChunkDeclaration {
            transfer_id: transfer_id.clone(),
            blob_id: BlobId("blob:1".to_owned()),
            size: 2,
        },
        StoredBlobChunkDeclaration {
            transfer_id: transfer_id.clone(),
            blob_id: BlobId("blob:2".to_owned()),
            size: 3,
        },
    ]
}

fn temp_database_path(test_name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    std::env::temp_dir()
        .join("hognet-relay-store-tests")
        .join(format!("{test_name}-{}-{nonce}.sqlite", std::process::id()))
}

fn cleanup_database(database_path: PathBuf) {
    let _ = std::fs::remove_file(database_path);
}

fn current_time_millis() -> i64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_millis();

    i64::try_from(millis).expect("current time fits in i64")
}
