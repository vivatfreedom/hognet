use hognet_crypto::{generate_signing_keypair, sign};
use hognet_identity::{LocalIdentity, derive_node_id};
use hognet_protocol::{
    EndpointMetadata, NodeCapability, NodeDescriptor, NodeEndpoint, NodeServices, NodeTransport,
};
use hognet_relay::RelayNode;
use hognet_sdk::{
    HognetSdk, MailboxStreamCancelToken, MailboxStreamUpdate, mailbox_stream::SseParser,
};
use hognet_storage::{Contact, SqliteStorage};
use hognet_types::{EndpointId, Timestamp};
use std::{
    collections::BTreeSet,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{net::TcpListener, sync::mpsc};

#[test]
fn sse_parser_handles_split_chunks_crlf_comments_and_multiline_data() {
    let mut parser = SseParser::new();

    assert!(parser.push_bytes(b": keep-alive\r\n").is_empty());
    assert!(parser.push_bytes(b"event: rea").is_empty());
    assert!(parser.push_bytes(b"dy\r\ndata: {\"a\":1}\r\n").is_empty());

    let ready = parser.push_bytes(b"\r\n");
    assert_eq!(ready.len(), 1);
    assert_eq!(ready[0].event.as_deref(), Some("ready"));
    assert_eq!(ready[0].data, "{\"a\":1}");

    let multi = parser.push_bytes(b"event: message\ndata: line1\ndata:line2\n\n");
    assert_eq!(multi.len(), 1);
    assert_eq!(multi[0].event.as_deref(), Some("message"));
    assert_eq!(multi[0].data, "line1\nline2");
}

#[tokio::test]
async fn watcher_receives_live_message_notification_and_cancels_cleanly() {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind relay listener");
    let addr = listener.local_addr().expect("local addr");
    let endpoint = format!("http://{addr}");

    let node = RelayNode::development(vec![endpoint.clone()], Timestamp(now_millis() + 3_600_000));
    let app = hognet_relay::app_with_node(node);
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let alice_db = temp_db_path("sse-alice");
    let bob_db = temp_db_path("sse-bob");
    let now = now_millis();
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(now));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(now + 1));

    let alice_storage = SqliteStorage::connect(&alice_db)
        .await
        .expect("alice storage");
    let bob_storage = SqliteStorage::connect(&bob_db).await.expect("bob storage");

    let node_descriptor = signed_node_descriptor(
        &endpoint,
        [NodeCapability::Mailbox, NodeCapability::MailboxStream],
        now,
    );
    alice_storage
        .save_node_descriptor(node_descriptor.clone(), now)
        .await
        .expect("save alice node");
    bob_storage
        .save_node_descriptor(node_descriptor, now)
        .await
        .expect("save bob node");

    save_contact(&alice_storage, &bob, now).await;
    save_contact(&bob_storage, &alice, now).await;

    let (tx, mut rx) = mpsc::unbounded_channel::<MailboxStreamUpdate>();
    let cancel = MailboxStreamCancelToken::new();
    let watch_cancel = cancel.clone();
    let watch_bob_db = bob_db.clone();
    let watch_bob = bob.clone();
    let watcher = tokio::spawn(async move {
        HognetSdk::new()
            .watch_mailbox_stream_for_identity(&watch_bob_db, &watch_bob, watch_cancel, move |u| {
                let _ = tx.send(u);
            })
            .await
            .expect("watch succeeds");
    });

    wait_for_update(&mut rx, |u| {
        u.kind == "status"
            && u.all_endpoints_streaming
            && u.active_stream_count == 1
            && u.total_endpoint_count == 1
    })
    .await;

    let sent = HognetSdk::new()
        .send_chat_message_for_identity(
            &alice_db,
            &alice,
            bob.user_id.0.clone(),
            "hello over sse".to_owned(),
            now + 5,
            None,
        )
        .await
        .expect("send message");

    let push_event = wait_for_update(&mut rx, |u| u.kind == "message").await;
    assert_eq!(
        push_event.message_id.as_deref(),
        Some(sent.message_id.as_str())
    );
    assert_eq!(push_event.endpoint.as_deref(), Some(endpoint.as_str()));

    let summary = HognetSdk::new()
        .sync_mailbox_for_identity(&bob_db, &bob, now + 10)
        .await
        .expect("sync mailbox");
    assert_eq!(summary.received_messages, 1);

    cancel.cancel();
    tokio::time::timeout(Duration::from_secs(3), watcher)
        .await
        .expect("watcher should stop promptly on cancel")
        .expect("watcher join");

    server.abort();
    cleanup_db(&alice_db);
    cleanup_db(&bob_db);
}

#[tokio::test]
async fn watcher_reports_fallback_when_node_lacks_mailbox_stream_capability() {
    let bob_db = temp_db_path("sse-fallback-bob");
    let now = now_millis();
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(now));
    let bob_storage = SqliteStorage::connect(&bob_db).await.expect("bob storage");

    let node_descriptor = signed_node_descriptor(
        "https://legacy-node.example.com",
        [NodeCapability::Mailbox],
        now,
    );
    bob_storage
        .save_node_descriptor(node_descriptor, now)
        .await
        .expect("save legacy node");

    let (tx, mut rx) = mpsc::unbounded_channel::<MailboxStreamUpdate>();
    let cancel = MailboxStreamCancelToken::new();
    let watch_cancel = cancel.clone();
    let watch_bob_db = bob_db.clone();
    let watcher = tokio::spawn(async move {
        HognetSdk::new()
            .watch_mailbox_stream_for_identity(&watch_bob_db, &bob, watch_cancel, move |u| {
                let _ = tx.send(u);
            })
            .await
            .expect("watch succeeds");
    });

    let initial = wait_for_update(&mut rx, |u| u.kind == "status").await;
    assert!(!initial.all_endpoints_streaming);
    assert_eq!(initial.active_stream_count, 0);
    assert_eq!(initial.total_endpoint_count, 1);

    cancel.cancel();
    tokio::time::timeout(Duration::from_secs(3), watcher)
        .await
        .expect("watcher should stop promptly")
        .expect("watcher join");
    cleanup_db(&bob_db);
}

async fn wait_for_update(
    rx: &mut mpsc::UnboundedReceiver<MailboxStreamUpdate>,
    predicate: impl Fn(&MailboxStreamUpdate) -> bool,
) -> MailboxStreamUpdate {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let update = tokio::time::timeout_at(deadline, rx.recv())
            .await
            .expect("timed out waiting for stream update")
            .expect("update channel closed unexpectedly");
        if predicate(&update) {
            return update;
        }
    }
}

fn signed_node_descriptor(
    endpoint: &str,
    capabilities: impl IntoIterator<Item = NodeCapability>,
    now: i64,
) -> NodeDescriptor {
    let keypair = generate_signing_keypair();
    let public_key = keypair.public_key().0.to_vec();
    let mut descriptor = NodeDescriptor {
        node_id: derive_node_id(&public_key),
        public_key,
        endpoints: vec![NodeEndpoint {
            endpoint_id: EndpointId("endpoint:sse-test".to_owned()),
            transport: NodeTransport::Https,
            address: endpoint.to_owned(),
            priority: 0,
            declared_cost: 0,
            metadata: EndpointMetadata::default(),
        }],
        capabilities: capabilities.into_iter().collect::<BTreeSet<_>>(),
        services: NodeServices::default(),
        issued_at: Timestamp(now - 1_000),
        expires_at: Timestamp(now + 3_600_000),
        signature: Vec::new(),
    };
    descriptor.signature = sign(&keypair, &descriptor.signing_bytes()).0.to_vec();
    descriptor
}

async fn save_contact(storage: &SqliteStorage, identity: &LocalIdentity, now: i64) {
    storage
        .save_contact(Contact {
            user_id: identity.user_id.clone(),
            display_name: identity.display_name.clone(),
            public_key: identity.public_key.clone(),
            encryption_public_key: identity.encryption_public_key.clone(),
            trusted_at: Timestamp(now),
        })
        .await
        .expect("save contact");
}

fn temp_db_path(label: &str) -> String {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "hognet-{label}-{}-{}.sqlite3",
        std::process::id(),
        now_millis()
    ));
    path.to_string_lossy().into_owned()
}

fn cleanup_db(path: &str) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(format!("{path}-wal"));
    let _ = std::fs::remove_file(format!("{path}-shm"));
}

fn now_millis() -> i64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
}
