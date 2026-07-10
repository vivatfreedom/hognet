use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use hognet_crypto::generate_signing_keypair;
use hognet_protocol::{MessageSend, Versioned};
use hognet_relay::{
    config::RelayConfig,
    stats::RelayStatsResponse,
    store::{
        BlobSessionStatus, RelayStore, StoredBlobChunk, StoredBlobChunkDeclaration,
        StoredBlobSession, StoredMailboxMessage, StoredRelayIdentity, sqlite::SqliteRelayStore,
    },
};
use hognet_types::{BlobId, BlobSessionId, FileTransferId, MessageId, RelayId, Timestamp, UserId};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tower::ServiceExt;

#[tokio::test]
async fn stats_endpoint_returns_public_aggregate_data() {
    let database_path = temp_database_path("public-stats");
    let seeded = seed_private_store_data(&database_path).await;
    let app = app_for_database(&database_path).await;

    let response = app
        .oneshot(
            Request::builder()
                .uri("/stats")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::OK);

    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    let body_text = std::str::from_utf8(&body).expect("utf8 response");
    let value: Value = serde_json::from_slice(&body).expect("stats json value");
    let stats: RelayStatsResponse = serde_json::from_slice(&body).expect("stats json");

    assert_eq!(top_level_keys(&value), public_stats_keys());
    assert!(stats.relay_id.starts_with("relay:"));
    assert_eq!(stats.queued_message_count, 1);
    assert_eq!(stats.mailbox_count, 1);
    assert_eq!(stats.active_blob_session_count, 1);
    assert_eq!(stats.active_blob_bytes, 4);
    assert_eq!(stats.max_fetch_messages, 500);
    assert_eq!(stats.max_mailbox_messages, 10_000);
    assert_eq!(stats.max_blob_bytes, 104_857_600);
    assert_eq!(stats.blob_chunk_bytes, 1_048_576);

    for private_term in [
        "public_key",
        "ciphertext",
        seeded.sender.0.as_str(),
        seeded.recipient.0.as_str(),
        seeded.relay_hint.0.as_str(),
        seeded.message_id.0.as_str(),
        seeded.transfer_id.0.as_str(),
        seeded.session_id.0.as_str(),
        seeded.blob_id.0.as_str(),
        seeded.nonce.as_str(),
        seeded.ciphertext_json.as_str(),
        seeded.blob_chunk_json.as_str(),
        seeded.public_key_json.as_str(),
    ] {
        assert!(
            !body_text.contains(private_term),
            "stats response leaked private term: {private_term}"
        );
    }

    cleanup_database(database_path);
}

#[derive(Debug)]
struct SeededPrivateData {
    sender: UserId,
    recipient: UserId,
    relay_hint: RelayId,
    message_id: MessageId,
    transfer_id: FileTransferId,
    session_id: BlobSessionId,
    blob_id: BlobId,
    nonce: String,
    ciphertext_json: String,
    blob_chunk_json: String,
    public_key_json: String,
}

async fn seed_private_store_data(path: &Path) -> SeededPrivateData {
    let store = SqliteRelayStore::connect(path)
        .await
        .expect("connect store");
    let keypair = generate_signing_keypair();
    let public_key = keypair.public_key().0.to_vec();
    let sender = UserId("user:stats-private-sender".to_owned());
    let recipient = UserId("user:stats-private-recipient".to_owned());
    let relay_hint = RelayId("relay:private-hint".to_owned());
    let message_id = MessageId("message:stats-private".to_owned());
    let transfer_id = FileTransferId("transfer:stats-private".to_owned());
    let session_id = BlobSessionId("blob-session:stats-private".to_owned());
    let blob_id = BlobId("blob:stats-private".to_owned());
    let nonce = "nonce-stats-private".to_owned();
    let ciphertext = vec![201, 202, 203, 204];
    let blob_chunk = vec![211, 212, 213, 214];
    let now = current_time_millis();

    store
        .save_relay_identity(StoredRelayIdentity {
            secret_key: keypair.to_bytes().to_vec(),
            public_key: public_key.clone(),
            created_at: Timestamp(10),
        })
        .await
        .expect("seed relay identity");
    store
        .enqueue_message(StoredMailboxMessage {
            message: Versioned::current(MessageSend {
                message_id: message_id.clone(),
                sender: sender.clone(),
                recipient: recipient.clone(),
                relay_hint: Some(relay_hint.clone()),
                ciphertext: ciphertext.clone(),
                created_at: Timestamp(20),
            }),
            received_at: Timestamp(21),
            expires_at: Timestamp(current_time_millis() + 60_000),
        })
        .await
        .expect("seed mailbox message");
    store
        .create_blob_session(
            StoredBlobSession {
                transfer_id: transfer_id.clone(),
                session_id: session_id.clone(),
                sender: sender.clone(),
                recipient: recipient.clone(),
                status: BlobSessionStatus::Uploading,
                expected_chunks: 1,
                received_chunks: 0,
                total_encrypted_bytes: 4,
                received_bytes: 0,
                created_at: Timestamp(now),
                upload_expires_at: Timestamp(now + 60_000),
                blob_expires_at: Timestamp(now + 120_000),
                cleanup_after: None,
            },
            vec![StoredBlobChunkDeclaration {
                transfer_id: transfer_id.clone(),
                blob_id: blob_id.clone(),
                size: 4,
            }],
        )
        .await
        .expect("seed blob session");
    store
        .put_blob_chunk(StoredBlobChunk {
            transfer_id: transfer_id.clone(),
            blob_id: blob_id.clone(),
            bytes: blob_chunk.clone(),
            received_at: Timestamp(now + 1),
        })
        .await
        .expect("seed blob chunk");
    store
        .reserve_nonce(&sender, &nonce, Timestamp(current_time_millis() + 60_000))
        .await
        .expect("seed nonce");
    drop(store);

    SeededPrivateData {
        sender,
        recipient,
        relay_hint,
        message_id,
        transfer_id,
        session_id,
        blob_id,
        nonce,
        ciphertext_json: serde_json::to_string(&ciphertext).expect("ciphertext json"),
        blob_chunk_json: serde_json::to_string(&blob_chunk).expect("blob chunk json"),
        public_key_json: serde_json::to_string(&public_key).expect("public key json"),
    }
}

fn top_level_keys(value: &Value) -> BTreeSet<String> {
    value
        .as_object()
        .expect("stats response object")
        .keys()
        .cloned()
        .collect()
}

fn public_stats_keys() -> BTreeSet<String> {
    [
        "relay_id",
        "uptime_seconds",
        "descriptor_expires_at_millis",
        "queued_message_count",
        "mailbox_count",
        "active_blob_session_count",
        "active_blob_bytes",
        "accepted_messages",
        "rejected_messages",
        "acknowledged_messages",
        "expired_messages",
        "accepted_auth",
        "rejected_auth",
        "max_body_bytes",
        "max_blob_bytes",
        "blob_chunk_bytes",
        "max_fetch_messages",
        "max_mailbox_messages",
        "rate_limit_per_minute",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

async fn app_for_database(path: &Path) -> axum::Router {
    let config = RelayConfig::local_default().with_database_path(path);

    hognet_relay::app_with_config(config).await.expect("app")
}

fn temp_database_path(test_name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    std::env::temp_dir()
        .join("hognet-relay-stats-tests")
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
