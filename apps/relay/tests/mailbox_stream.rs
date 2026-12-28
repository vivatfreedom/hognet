use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::StreamExt;
use hognet_identity::LocalIdentity;
use hognet_protocol::{
    MailboxStreamEvent, MessageSend, NodeCapability, NodeDescriptor, RelayAuth, RelayDescriptor,
    Versioned,
};
use hognet_relay::{RelayNode, mailbox_stream::MAX_STREAMS_PER_USER};
use hognet_types::{MessageId, RelayId, Timestamp};
use sha2::{Digest, Sha256};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tower::ServiceExt;

#[tokio::test]
async fn stream_requires_matching_user_auth() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let path = format!("/v1/mailbox/{}/stream", bob.user_id.0);

    let unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(&path)
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    let wrong_user = app
        .oneshot(signed_empty_request(&alice, "GET", &path, "wrong-user-1"))
        .await
        .expect("response");
    assert_eq!(wrong_user.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn stream_sets_sse_headers_and_emits_ready_event() {
    let app = hognet_relay::app();
    let (_alice, bob) = sample_identities();
    let path = format!("/v1/mailbox/{}/stream", bob.user_id.0);

    let response = app
        .oneshot(signed_empty_request(&bob, "GET", &path, "ready-1"))
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::OK);
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    assert!(content_type.starts_with("text/event-stream"));
    assert_eq!(
        response
            .headers()
            .get(header::CACHE_CONTROL)
            .and_then(|value| value.to_str().ok()),
        Some("no-cache")
    );
    assert_eq!(
        response
            .headers()
            .get("x-accel-buffering")
            .and_then(|value| value.to_str().ok()),
        Some("no")
    );

    let mut body = response.into_body().into_data_stream();
    let (name, event) = next_sse_event(&mut body).await;
    assert_eq!(name, "ready");
    assert_eq!(event.payload.recipient, bob.user_id);
    assert_eq!(event.payload.message_id, None);
}

#[tokio::test]
async fn stream_pushes_new_message_only_to_recipient() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let carol = LocalIdentity::generate("carol".to_owned(), Timestamp(3));

    let bob_stream = app
        .clone()
        .oneshot(signed_empty_request(
            &bob,
            "GET",
            &format!("/v1/mailbox/{}/stream", bob.user_id.0),
            "bob-stream-1",
        ))
        .await
        .expect("bob stream");
    let carol_stream = app
        .clone()
        .oneshot(signed_empty_request(
            &carol,
            "GET",
            &format!("/v1/mailbox/{}/stream", carol.user_id.0),
            "carol-stream-1",
        ))
        .await
        .expect("carol stream");

    let mut bob_body = bob_stream.into_body().into_data_stream();
    let mut carol_body = carol_stream.into_body().into_data_stream();

    assert_eq!(next_sse_event(&mut bob_body).await.0, "ready");
    assert_eq!(next_sse_event(&mut carol_body).await.0, "ready");

    let message = sample_message(&alice, &bob, "message:live-1");
    let send_response = app
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/messages",
            &Versioned::current(message.clone()),
            "send-live-1",
        ))
        .await
        .expect("send response");
    assert_eq!(send_response.status(), StatusCode::OK);

    let (event_name, payload) = next_sse_event(&mut bob_body).await;
    assert_eq!(event_name, "message");
    assert_eq!(payload.payload.recipient, bob.user_id);
    assert_eq!(payload.payload.message_id, Some(message.message_id));

    let carol_next = tokio::time::timeout(Duration::from_millis(120), carol_body.next()).await;
    assert!(
        carol_next.is_err(),
        "other user must not receive message event"
    );
}

#[tokio::test]
async fn stream_emits_pending_hint_on_connect_when_mailbox_non_empty() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let message = sample_message(&alice, &bob, "message:pending-1");

    let send_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/messages",
            &Versioned::current(message),
            "send-pending-1",
        ))
        .await
        .expect("send response");
    assert_eq!(send_response.status(), StatusCode::OK);

    let response = app
        .oneshot(signed_empty_request(
            &bob,
            "GET",
            &format!("/v1/mailbox/{}/stream", bob.user_id.0),
            "pending-stream-1",
        ))
        .await
        .expect("stream response");
    let mut body = response.into_body().into_data_stream();

    let (first_name, first_event) = next_sse_event(&mut body).await;
    assert_eq!(first_name, "ready");
    assert_eq!(first_event.payload.message_id, None);

    let (second_name, second_event) = next_sse_event(&mut body).await;
    assert_eq!(second_name, "message");
    assert_eq!(second_event.payload.recipient, bob.user_id);
    assert_eq!(second_event.payload.message_id, None);
}

#[tokio::test]
async fn dropping_stream_decrements_active_count_and_limit_returns_429() {
    let node = RelayNode::development(
        vec!["http://127.0.0.1:8080".to_owned()],
        Timestamp(1_800_000_000_000),
    );
    let app = hognet_relay::app_with_node(node.clone());
    let (_alice, bob) = sample_identities();
    let path = format!("/v1/mailbox/{}/stream", bob.user_id.0);

    let mut responses = Vec::new();
    for idx in 0..MAX_STREAMS_PER_USER {
        let response = app
            .clone()
            .oneshot(signed_empty_request(
                &bob,
                "GET",
                &path,
                &format!("limit-stream-{idx}"),
            ))
            .await
            .expect("stream response");
        assert_eq!(response.status(), StatusCode::OK);
        responses.push(response);
    }

    assert_eq!(
        node.active_mailbox_stream_count(&bob.user_id),
        MAX_STREAMS_PER_USER
    );

    let over_limit = app
        .oneshot(signed_empty_request(&bob, "GET", &path, "limit-over"))
        .await
        .expect("over limit response");
    assert_eq!(over_limit.status(), StatusCode::TOO_MANY_REQUESTS);

    drop(responses);
    assert_eq!(node.active_mailbox_stream_count(&bob.user_id), 0);
}

#[tokio::test]
async fn descriptors_advertise_mailbox_stream_capability() {
    let app = hognet_relay::app();

    let node_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/node-descriptor")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("node descriptor response");
    assert_eq!(node_resp.status(), StatusCode::OK);
    let node_bytes = to_bytes(node_resp.into_body(), usize::MAX)
        .await
        .expect("bytes");
    let node_descriptor: Versioned<NodeDescriptor> =
        serde_json::from_slice(&node_bytes).expect("node descriptor json");
    assert!(
        node_descriptor
            .payload
            .capabilities
            .contains(&NodeCapability::MailboxStream)
    );

    let relay_resp = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/descriptor")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("relay descriptor response");
    assert_eq!(relay_resp.status(), StatusCode::OK);
    let relay_bytes = to_bytes(relay_resp.into_body(), usize::MAX)
        .await
        .expect("bytes");
    let relay_descriptor: Versioned<RelayDescriptor> =
        serde_json::from_slice(&relay_bytes).expect("relay descriptor json");
    assert!(
        relay_descriptor
            .payload
            .capabilities
            .contains(&"mailbox-stream".to_owned())
    );
}

async fn next_sse_event<S>(stream: &mut S) -> (String, Versioned<MailboxStreamEvent>)
where
    S: futures_util::Stream<Item = Result<axum::body::Bytes, axum::Error>> + Unpin,
{
    let mut buffer = String::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);

    loop {
        if let Some(frame_end) = buffer.find("\n\n") {
            let frame = buffer[..frame_end].to_owned();
            buffer.drain(..frame_end + 2);
            let mut event_name = None;
            let mut data_lines = Vec::new();
            for line in frame.lines() {
                if line.starts_with(':') {
                    continue;
                }
                if let Some(value) = line.strip_prefix("event:") {
                    event_name = Some(value.trim_start().to_owned());
                } else if let Some(value) = line.strip_prefix("data:") {
                    data_lines.push(value.strip_prefix(' ').unwrap_or(value).to_owned());
                }
            }
            if !data_lines.is_empty() {
                let data = data_lines.join("\n");
                let parsed = serde_json::from_str(&data).expect("valid mailbox stream event json");
                return (event_name.unwrap_or_default(), parsed);
            }
            continue;
        }

        let chunk = tokio::time::timeout_at(deadline, stream.next())
            .await
            .expect("timed out waiting for SSE event")
            .expect("stream ended unexpectedly")
            .expect("stream chunk error");
        let text = std::str::from_utf8(&chunk).expect("utf8 SSE chunk");
        buffer.push_str(&text.replace("\r\n", "\n"));
    }
}

fn sample_identities() -> (LocalIdentity, LocalIdentity) {
    (
        LocalIdentity::generate("alice".to_owned(), Timestamp(1)),
        LocalIdentity::generate("bob".to_owned(), Timestamp(2)),
    )
}

fn sample_message(sender: &LocalIdentity, recipient: &LocalIdentity, id: &str) -> MessageSend {
    MessageSend {
        message_id: MessageId(id.to_owned()),
        sender: sender.user_id.clone(),
        recipient: recipient.user_id.clone(),
        relay_hint: Some(RelayId("relay:1".to_owned())),
        ciphertext: vec![1, 2, 3],
        created_at: Timestamp(current_time_millis()),
    }
}

fn signed_empty_request(
    identity: &LocalIdentity,
    method: &str,
    path: &str,
    nonce: &str,
) -> Request<Body> {
    signed_request(identity, method, path, &[], nonce, false)
}

fn signed_json_request<T: serde::Serialize>(
    identity: &LocalIdentity,
    method: &str,
    path: &str,
    body: &T,
    nonce: &str,
) -> Request<Body> {
    let bytes = serde_json::to_vec(body).expect("serialize request body");
    signed_request(identity, method, path, &bytes, nonce, true)
}

fn signed_request(
    identity: &LocalIdentity,
    method: &str,
    path: &str,
    body: &[u8],
    nonce: &str,
    is_json: bool,
) -> Request<Body> {
    let now = current_time_millis();
    let digest = hex::encode(Sha256::digest(body));
    let mut auth = RelayAuth {
        user_id: identity.user_id.clone(),
        public_key: identity.public_key.clone(),
        created_at: Timestamp(now),
        expires_at: Timestamp(now + 60_000),
        nonce: nonce.to_owned(),
        signature: Vec::new(),
    };
    auth.signature = identity.sign(&auth.signing_bytes(method, path, &digest));

    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header("x-hognet-user-id", auth.user_id.0)
        .header("x-hognet-public-key", STANDARD.encode(auth.public_key))
        .header("x-hognet-created-at", auth.created_at.0.to_string())
        .header("x-hognet-expires-at", auth.expires_at.0.to_string())
        .header("x-hognet-nonce", auth.nonce)
        .header("x-hognet-signature", STANDARD.encode(auth.signature));

    if is_json {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }

    builder.body(Body::from(body.to_vec())).expect("request")
}

fn current_time_millis() -> i64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(millis).unwrap_or(i64::MAX)
}
