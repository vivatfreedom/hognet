use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use hognet_identity::LocalIdentity;
use hognet_protocol::{
    MailboxAcknowledge, MailboxMessages, MessageAck, MessageSend, RelayAuth, Versioned,
};
use hognet_relay::config::RelayConfig;
use hognet_types::{MessageId, RelayId, Timestamp};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tower::ServiceExt;

#[tokio::test]
async fn relay_accepts_message_and_serves_recipient_mailbox() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let message = sample_message(&alice, &bob);

    let send_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/messages",
            &Versioned::current(message.clone()),
            "send-1",
        ))
        .await
        .expect("send response");

    assert_eq!(send_response.status(), StatusCode::OK);

    let ack: Versioned<MessageAck> = response_json(send_response).await;
    assert_eq!(ack.payload.message_id, message.message_id);

    let mailbox_path = format!("/v1/mailbox/{}", bob.user_id.0);
    let mailbox_response = app
        .clone()
        .oneshot(signed_empty_request(&bob, "GET", &mailbox_path, "fetch-1"))
        .await
        .expect("mailbox response");

    assert_eq!(mailbox_response.status(), StatusCode::OK);

    let mailbox: Versioned<MailboxMessages> = response_json(mailbox_response).await;

    assert_eq!(mailbox.payload.recipient, bob.user_id);
    assert_eq!(mailbox.payload.messages.len(), 1);
    assert_eq!(
        mailbox.payload.messages[0].payload.message_id,
        message.message_id
    );
    assert_eq!(
        mailbox.payload.messages[0].payload.ciphertext,
        vec![1, 2, 3]
    );
}

#[tokio::test]
async fn relay_accepts_mailbox_auth_when_client_clock_is_slightly_ahead() {
    let app = hognet_relay::app();
    let (_alice, bob) = sample_identities();
    let mailbox_path = format!("/v1/mailbox/{}", bob.user_id.0);
    let client_now = current_time_millis() + 5_000;

    let mailbox_response = app
        .clone()
        .oneshot(signed_empty_request_at(
            &bob,
            "GET",
            &mailbox_path,
            "future-clock-fetch-1",
            client_now,
        ))
        .await
        .expect("mailbox response");

    assert_eq!(mailbox_response.status(), StatusCode::OK);
}

#[tokio::test]
async fn relay_rejects_mailbox_auth_when_client_clock_is_too_far_ahead() {
    let app = hognet_relay::app();
    let (_alice, bob) = sample_identities();
    let mailbox_path = format!("/v1/mailbox/{}", bob.user_id.0);
    let client_now = current_time_millis() + 30_000;

    let mailbox_response = app
        .clone()
        .oneshot(signed_empty_request_at(
            &bob,
            "GET",
            &mailbox_path,
            "too-far-future-clock-fetch-1",
            client_now,
        ))
        .await
        .expect("mailbox response");

    assert_eq!(mailbox_response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn relay_removes_acknowledged_messages_from_mailbox() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let message = sample_message(&alice, &bob);

    app.clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/messages",
            &Versioned::current(message.clone()),
            "send-2",
        ))
        .await
        .expect("send response");

    let ack_path = format!("/v1/mailbox/{}/ack", bob.user_id.0);
    let ack_response = app
        .clone()
        .oneshot(signed_json_request(
            &bob,
            "POST",
            &ack_path,
            &Versioned::current(MailboxAcknowledge {
                message_ids: vec![message.message_id],
            }),
            "ack-1",
        ))
        .await
        .expect("ack response");

    assert_eq!(ack_response.status(), StatusCode::OK);

    let mailbox: Versioned<MailboxMessages> = response_json(ack_response).await;

    assert_eq!(mailbox.payload.messages.len(), 0);
}

#[tokio::test]
async fn relay_rejects_unsigned_message_send() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let message = sample_message(&alice, &bob);

    let send_response = app
        .clone()
        .oneshot(json_request(
            "POST",
            "/v1/messages",
            &Versioned::current(message),
        ))
        .await
        .expect("send response");

    assert_eq!(send_response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn relay_rejects_unsigned_mailbox_fetch() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let message = sample_message(&alice, &bob);

    app.clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/messages",
            &Versioned::current(message),
            "send-3",
        ))
        .await
        .expect("send response");

    let mailbox_response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/v1/mailbox/{}", bob.user_id.0))
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("mailbox response");

    assert_eq!(mailbox_response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn relay_rejects_ack_signed_by_a_different_identity() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let message = sample_message(&alice, &bob);

    app.clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/messages",
            &Versioned::current(message.clone()),
            "send-4",
        ))
        .await
        .expect("send response");

    let ack_path = format!("/v1/mailbox/{}/ack", bob.user_id.0);
    let ack_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            &ack_path,
            &Versioned::current(MailboxAcknowledge {
                message_ids: vec![message.message_id],
            }),
            "wrong-ack-1",
        ))
        .await
        .expect("ack response");

    assert_eq!(ack_response.status(), StatusCode::UNAUTHORIZED);

    let mailbox_path = format!("/v1/mailbox/{}", bob.user_id.0);
    let mailbox_response = app
        .clone()
        .oneshot(signed_empty_request(
            &bob,
            "GET",
            &mailbox_path,
            "fetch-after-wrong-ack-1",
        ))
        .await
        .expect("mailbox response");
    let mailbox: Versioned<MailboxMessages> = response_json(mailbox_response).await;

    assert_eq!(mailbox.payload.messages.len(), 1);
}

#[tokio::test]
async fn relay_rejects_replayed_auth_nonce() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let message = sample_message(&alice, &bob);

    app.clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/messages",
            &Versioned::current(message),
            "send-5",
        ))
        .await
        .expect("send response");

    let mailbox_path = format!("/v1/mailbox/{}", bob.user_id.0);
    let first_response = app
        .clone()
        .oneshot(signed_empty_request(
            &bob,
            "GET",
            &mailbox_path,
            "replayed-fetch",
        ))
        .await
        .expect("first mailbox response");
    assert_eq!(first_response.status(), StatusCode::OK);

    let second_response = app
        .clone()
        .oneshot(signed_empty_request(
            &bob,
            "GET",
            &mailbox_path,
            "replayed-fetch",
        ))
        .await
        .expect("second mailbox response");

    assert_eq!(second_response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn relay_persists_mailbox_messages_across_app_instances() {
    let (app, database_path) = test_app("persist-mailbox").await;
    let (alice, bob) = sample_identities();
    let message = sample_message(&alice, &bob);

    let send_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/messages",
            &Versioned::current(message.clone()),
            "persistent-send-1",
        ))
        .await
        .expect("send response");
    assert_eq!(send_response.status(), StatusCode::OK);

    let restarted_app = app_for_database(&database_path).await;
    let mailbox_path = format!("/v1/mailbox/{}", bob.user_id.0);
    let mailbox_response = restarted_app
        .clone()
        .oneshot(signed_empty_request(
            &bob,
            "GET",
            &mailbox_path,
            "persistent-fetch-1",
        ))
        .await
        .expect("mailbox response");
    assert_eq!(mailbox_response.status(), StatusCode::OK);

    let mailbox: Versioned<MailboxMessages> = response_json(mailbox_response).await;

    assert_eq!(mailbox.payload.messages.len(), 1);
    assert_eq!(
        mailbox.payload.messages[0].payload.message_id,
        message.message_id
    );

    cleanup_database(database_path);
}

#[tokio::test]
async fn relay_rejects_replayed_auth_nonce_across_app_instances() {
    let (app, database_path) = test_app("persist-auth-nonce").await;
    let (_alice, bob) = sample_identities();
    let mailbox_path = format!("/v1/mailbox/{}", bob.user_id.0);

    let first_response = app
        .clone()
        .oneshot(signed_empty_request(
            &bob,
            "GET",
            &mailbox_path,
            "restart-replay",
        ))
        .await
        .expect("first mailbox response");
    assert_eq!(first_response.status(), StatusCode::OK);

    let restarted_app = app_for_database(&database_path).await;
    let second_response = restarted_app
        .clone()
        .oneshot(signed_empty_request(
            &bob,
            "GET",
            &mailbox_path,
            "restart-replay",
        ))
        .await
        .expect("second mailbox response");

    assert_eq!(second_response.status(), StatusCode::UNAUTHORIZED);

    cleanup_database(database_path);
}

#[tokio::test]
async fn relay_rejects_message_body_larger_than_configured_limit() {
    let database_path = test_database_path("body-limit");
    let app = app_for_database_with_config(&database_path, |config| {
        config.max_body_bytes = 16;
    })
    .await;
    let (alice, bob) = sample_identities();
    let message = sample_message(&alice, &bob);

    let send_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/messages",
            &Versioned::current(message),
            "body-limit-send-1",
        ))
        .await
        .expect("send response");

    assert_eq!(send_response.status(), StatusCode::PAYLOAD_TOO_LARGE);

    cleanup_database(database_path);
}

#[tokio::test]
async fn relay_rejects_mailbox_ack_body_larger_than_configured_limit() {
    let database_path = test_database_path("ack-body-limit");
    let app = app_for_database_with_config(&database_path, |config| {
        config.max_body_bytes = 16;
        config.blob_chunk_bytes = 4096;
    })
    .await;
    let (_alice, bob) = sample_identities();
    let ack_path = format!("/v1/mailbox/{}/ack", bob.user_id.0);
    let ack = Versioned::current(MailboxAcknowledge {
        message_ids: vec![MessageId("message:body-limit-ack".to_owned())],
    });

    let ack_response = app
        .oneshot(signed_json_request(
            &bob,
            "POST",
            &ack_path,
            &ack,
            "ack-body-limit-1",
        ))
        .await
        .expect("ack response");

    assert_eq!(ack_response.status(), StatusCode::PAYLOAD_TOO_LARGE);

    cleanup_database(database_path);
}

#[tokio::test]
async fn relay_rejects_send_when_recipient_mailbox_is_full() {
    let database_path = test_database_path("mailbox-full");
    let app = app_for_database_with_config(&database_path, |config| {
        config.max_mailbox_messages = 1;
    })
    .await;
    let (alice, bob) = sample_identities();

    let first_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/messages",
            &Versioned::current(sample_message_with_id(&alice, &bob, "message:1")),
            "mailbox-full-send-1",
        ))
        .await
        .expect("first send response");
    assert_eq!(first_response.status(), StatusCode::OK);

    let second_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/messages",
            &Versioned::current(sample_message_with_id(&alice, &bob, "message:2")),
            "mailbox-full-send-2",
        ))
        .await
        .expect("second send response");

    assert_eq!(second_response.status(), StatusCode::TOO_MANY_REQUESTS);

    cleanup_database(database_path);
}

#[tokio::test]
async fn relay_fetch_is_capped_by_max_fetch_messages() {
    let database_path = test_database_path("fetch-limit");
    let app = app_for_database_with_config(&database_path, |config| {
        config.max_fetch_messages = 1;
    })
    .await;
    let (alice, bob) = sample_identities();

    let first_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/messages",
            &Versioned::current(sample_message_with_id(&alice, &bob, "message:1")),
            "fetch-limit-send-1",
        ))
        .await
        .expect("first send response");
    assert_eq!(first_response.status(), StatusCode::OK);

    let second_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/messages",
            &Versioned::current(sample_message_with_id(&alice, &bob, "message:2")),
            "fetch-limit-send-2",
        ))
        .await
        .expect("second send response");
    assert_eq!(second_response.status(), StatusCode::OK);

    let mailbox_path = format!("/v1/mailbox/{}", bob.user_id.0);
    let mailbox_response = app
        .clone()
        .oneshot(signed_empty_request(
            &bob,
            "GET",
            &mailbox_path,
            "fetch-limit-fetch-1",
        ))
        .await
        .expect("mailbox response");
    assert_eq!(mailbox_response.status(), StatusCode::OK);

    let mailbox: Versioned<MailboxMessages> = response_json(mailbox_response).await;

    assert_eq!(mailbox.payload.messages.len(), 1);

    cleanup_database(database_path);
}

async fn test_app(label: &str) -> (axum::Router, PathBuf) {
    let path = test_database_path(label);
    let app = app_for_database(&path).await;

    (app, path)
}

async fn app_for_database(path: &Path) -> axum::Router {
    app_for_database_with_config(path, |_| {}).await
}

async fn app_for_database_with_config<F>(path: &Path, configure: F) -> axum::Router
where
    F: FnOnce(&mut RelayConfig),
{
    let mut config = RelayConfig::local_default().with_database_path(path);
    configure(&mut config);

    hognet_relay::app_with_config(config).await.expect("app")
}

fn test_database_path(label: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    std::env::temp_dir()
        .join("hognet-relay-mailbox-tests")
        .join(format!("{label}-{}-{nonce}.sqlite", std::process::id()))
}

fn sample_identities() -> (LocalIdentity, LocalIdentity) {
    (
        LocalIdentity::generate("alice".to_owned(), Timestamp(1)),
        LocalIdentity::generate("bob".to_owned(), Timestamp(1)),
    )
}

fn sample_message(sender: &LocalIdentity, recipient: &LocalIdentity) -> MessageSend {
    sample_message_with_id(sender, recipient, "message:1")
}

fn sample_message_with_id(
    sender: &LocalIdentity,
    recipient: &LocalIdentity,
    message_id: &str,
) -> MessageSend {
    MessageSend {
        message_id: MessageId(message_id.to_owned()),
        sender: sender.user_id.clone(),
        recipient: recipient.user_id.clone(),
        relay_hint: Some(RelayId("relay:local".to_owned())),
        ciphertext: vec![1, 2, 3],
        created_at: Timestamp(42),
    }
}

fn json_request<T: serde::Serialize>(method: &str, uri: &str, body: &T) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(body).expect("json body")))
        .expect("request")
}

fn signed_json_request<T: serde::Serialize>(
    identity: &LocalIdentity,
    method: &str,
    uri: &str,
    body: &T,
    nonce: &str,
) -> Request<Body> {
    signed_request(
        identity,
        method,
        uri,
        serde_json::to_vec(body).expect("json body"),
        nonce,
        true,
    )
}

fn signed_empty_request(
    identity: &LocalIdentity,
    method: &str,
    uri: &str,
    nonce: &str,
) -> Request<Body> {
    signed_empty_request_at(identity, method, uri, nonce, current_time_millis())
}

fn signed_empty_request_at(
    identity: &LocalIdentity,
    method: &str,
    uri: &str,
    nonce: &str,
    created_at: i64,
) -> Request<Body> {
    signed_request_at(identity, method, uri, Vec::new(), nonce, false, created_at)
}

fn signed_request(
    identity: &LocalIdentity,
    method: &str,
    uri: &str,
    body: Vec<u8>,
    nonce: &str,
    is_json: bool,
) -> Request<Body> {
    signed_request_at(
        identity,
        method,
        uri,
        body,
        nonce,
        is_json,
        current_time_millis(),
    )
}

fn signed_request_at(
    identity: &LocalIdentity,
    method: &str,
    uri: &str,
    body: Vec<u8>,
    nonce: &str,
    is_json: bool,
    created_at: i64,
) -> Request<Body> {
    let body_hash = hex::encode(Sha256::digest(&body));
    let mut auth = RelayAuth {
        user_id: identity.user_id.clone(),
        public_key: identity.public_key.clone(),
        created_at: Timestamp(created_at),
        expires_at: Timestamp(created_at + 60_000),
        nonce: nonce.to_owned(),
        signature: Vec::new(),
    };
    auth.signature = identity.sign(&auth.signing_bytes(method, uri, &body_hash));

    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("x-hognet-user-id", auth.user_id.0)
        .header("x-hognet-public-key", STANDARD.encode(auth.public_key))
        .header("x-hognet-created-at", auth.created_at.0.to_string())
        .header("x-hognet-expires-at", auth.expires_at.0.to_string())
        .header("x-hognet-nonce", auth.nonce)
        .header("x-hognet-signature", STANDARD.encode(auth.signature));

    if is_json {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }

    builder.body(Body::from(body)).expect("request")
}

fn current_time_millis() -> i64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_millis();

    i64::try_from(millis).expect("current time fits in i64")
}

async fn response_json<T: serde::de::DeserializeOwned>(response: axum::response::Response) -> T {
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");

    serde_json::from_slice(&body).expect("json response")
}

fn cleanup_database(database_path: PathBuf) {
    let _ = std::fs::remove_file(database_path);
}
