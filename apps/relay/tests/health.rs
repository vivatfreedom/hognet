use axum::{
    body::Body,
    http::{Request, StatusCode},
    response::Response,
};
use hognet_crypto::{Ed25519PublicKey, SignatureBytes, verify};
use hognet_protocol::{
    CURRENT_PROTOCOL_VERSION, NodeCapability, NodeDescriptor, NodeTransport, RelayDescriptor,
    Versioned,
};
use hognet_relay::config::RelayConfig;
use hognet_relay::stats::RelayStatsResponse;
use hognet_types::Timestamp;
use serde::de::DeserializeOwned;
use std::{
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tower::ServiceExt;

#[tokio::test]
async fn health_endpoint_returns_ok_json() {
    let response = hognet_relay::app()
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn descriptor_endpoint_returns_one_node_with_all_capabilities() {
    let response = hognet_relay::app()
        .oneshot(
            Request::builder()
                .uri("/descriptor")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::OK);

    let descriptor: Versioned<RelayDescriptor> = response_json(response).await;

    assert_eq!(descriptor.version, CURRENT_PROTOCOL_VERSION);
    assert!(
        descriptor
            .payload
            .capabilities
            .contains(&"relay-forward".to_owned())
    );
    assert!(
        descriptor
            .payload
            .capabilities
            .contains(&"rendezvous".to_owned())
    );
    assert!(
        descriptor
            .payload
            .capabilities
            .contains(&"mailbox".to_owned())
    );
    assert!(
        descriptor
            .payload
            .capabilities
            .contains(&"blob-store".to_owned())
    );
}

#[tokio::test]
async fn node_descriptor_endpoint_returns_signed_node_descriptor() {
    let response = hognet_relay::app()
        .oneshot(
            Request::builder()
                .uri("/node-descriptor")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::OK);

    let descriptor: Versioned<NodeDescriptor> = response_json(response).await;

    assert_eq!(descriptor.version, CURRENT_PROTOCOL_VERSION);
    assert!(descriptor.payload.node_id.0.starts_with("node:"));
    assert_eq!(descriptor.payload.endpoints.len(), 1);
    assert_eq!(
        descriptor.payload.endpoints[0].transport,
        NodeTransport::Https
    );
    assert_eq!(
        descriptor.payload.endpoints[0].address,
        "http://127.0.0.1:8080"
    );
    assert!(descriptor.payload.supports(NodeCapability::Mailbox));
    assert!(descriptor.payload.supports(NodeCapability::Rendezvous));
    assert!(descriptor.payload.supports(NodeCapability::RelayForward));
    assert!(descriptor.payload.supports(NodeCapability::BlobStore));
    assert_valid_node_descriptor_signature(&descriptor.payload);
}

#[tokio::test]
async fn legacy_descriptor_and_node_descriptor_share_public_key_identity() {
    let app = hognet_relay::app();

    let legacy = get_descriptor(app.clone()).await;
    let native = get_node_descriptor(app).await;

    assert_eq!(native.payload.public_key, legacy.payload.public_key);
    assert_eq!(
        native.payload.endpoints.len(),
        legacy.payload.endpoints.len()
    );
    assert_eq!(
        native.payload.endpoints[0].address,
        legacy.payload.endpoints[0]
    );
}

#[tokio::test]
async fn node_descriptor_refreshes_with_same_node_id() {
    let app = hognet_relay::app_with_node(hognet_relay::RelayNode::development_with_ttl(
        vec!["http://127.0.0.1:8080".to_owned()],
        Duration::from_millis(200),
    ));

    let first = get_node_descriptor(app.clone()).await;
    tokio::time::sleep(Duration::from_millis(120)).await;
    let refreshed = get_node_descriptor(app).await;

    assert_eq!(refreshed.payload.node_id, first.payload.node_id);
    assert_eq!(refreshed.payload.public_key, first.payload.public_key);
    assert_eq!(refreshed.payload.endpoints, first.payload.endpoints);
    assert_eq!(refreshed.payload.capabilities, first.payload.capabilities);
    assert!(refreshed.payload.expires_at.0 > first.payload.expires_at.0);
    assert_valid_node_descriptor_signature(&refreshed.payload);
}

#[tokio::test]
async fn descriptor_relay_id_is_stable_for_same_sqlite_store() {
    let database_path = temp_database_path("descriptor-stability");
    let config = RelayConfig::local_default().with_database_path(&database_path);

    let first_response = hognet_relay::app_with_config(config.clone())
        .await
        .expect("first app")
        .oneshot(
            Request::builder()
                .uri("/descriptor")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let first: Versioned<RelayDescriptor> = response_json(first_response).await;

    let second_response = hognet_relay::app_with_config(config)
        .await
        .expect("second app")
        .oneshot(
            Request::builder()
                .uri("/descriptor")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let second: Versioned<RelayDescriptor> = response_json(second_response).await;

    assert_eq!(first.payload.relay_id, second.payload.relay_id);
    assert_eq!(first.payload.public_key, second.payload.public_key);

    cleanup_database(database_path);
}

#[tokio::test]
async fn descriptor_endpoint_refreshes_descriptor_and_stats_uses_refreshed_expiry() {
    let app = hognet_relay::app_with_node(hognet_relay::RelayNode::development_with_ttl(
        vec!["http://127.0.0.1:8080".to_owned()],
        Duration::from_millis(200),
    ));

    let first = get_descriptor(app.clone()).await;
    tokio::time::sleep(Duration::from_millis(120)).await;
    let refreshed = get_descriptor(app.clone()).await;
    let stats = get_stats(app).await;

    assert_eq!(refreshed.payload.relay_id, first.payload.relay_id);
    assert_eq!(refreshed.payload.public_key, first.payload.public_key);
    assert_eq!(refreshed.payload.endpoints, first.payload.endpoints);
    assert_eq!(refreshed.payload.capabilities, first.payload.capabilities);
    assert!(refreshed.payload.expires_at.0 > first.payload.expires_at.0);
    assert_eq!(stats.relay_id, refreshed.payload.relay_id.0);
    assert!(stats.descriptor_expires_at_millis >= refreshed.payload.expires_at.0);
    assert_valid_descriptor_signature(&refreshed.payload);
}

#[tokio::test]
async fn development_node_initial_descriptor_uses_provided_absolute_expiry() {
    let expires_at = Timestamp(1_800_000_000_000);
    let app = hognet_relay::app_with_node(hognet_relay::RelayNode::development(
        vec!["http://127.0.0.1:8080".to_owned()],
        expires_at,
    ));

    let descriptor = get_descriptor(app).await;

    assert_eq!(descriptor.payload.expires_at, expires_at);
}

#[tokio::test]
async fn development_node_initial_descriptor_preserves_past_absolute_expiry() {
    let expires_at = Timestamp(0);
    let app = hognet_relay::app_with_node(hognet_relay::RelayNode::development(
        vec!["http://127.0.0.1:8080".to_owned()],
        expires_at,
    ));

    let descriptor = get_descriptor(app).await;

    assert_eq!(descriptor.payload.expires_at, expires_at);
}

async fn get_descriptor(app: axum::Router) -> Versioned<RelayDescriptor> {
    let response = app
        .oneshot(
            Request::builder()
                .uri("/descriptor")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::OK);

    response_json(response).await
}

async fn get_node_descriptor(app: axum::Router) -> Versioned<NodeDescriptor> {
    let response = app
        .oneshot(
            Request::builder()
                .uri("/node-descriptor")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::OK);

    response_json(response).await
}

async fn get_stats(app: axum::Router) -> RelayStatsResponse {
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

    response_json(response).await
}

fn assert_valid_descriptor_signature(descriptor: &RelayDescriptor) {
    let public_key: [u8; 32] = descriptor
        .public_key
        .as_slice()
        .try_into()
        .expect("descriptor public key length");
    let signature: [u8; 64] = descriptor
        .signature
        .as_slice()
        .try_into()
        .expect("descriptor signature length");

    verify(
        &Ed25519PublicKey(public_key),
        &descriptor.signing_bytes(),
        &SignatureBytes(signature),
    )
    .expect("descriptor signature verifies");
}

fn assert_valid_node_descriptor_signature(descriptor: &NodeDescriptor) {
    let public_key: [u8; 32] = descriptor
        .public_key
        .as_slice()
        .try_into()
        .expect("descriptor public key length");
    let signature: [u8; 64] = descriptor
        .signature
        .as_slice()
        .try_into()
        .expect("descriptor signature length");

    verify(
        &Ed25519PublicKey(public_key),
        &descriptor.signing_bytes(),
        &SignatureBytes(signature),
    )
    .expect("descriptor signature verifies");
}

async fn response_json<T: DeserializeOwned>(response: Response) -> T {
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");

    serde_json::from_slice(&body).expect("response json")
}

fn temp_database_path(test_name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    std::env::temp_dir()
        .join("hognet-relay-health-tests")
        .join(format!("{test_name}-{}-{nonce}.sqlite", std::process::id()))
}

fn cleanup_database(database_path: PathBuf) {
    let _ = std::fs::remove_file(database_path);
}
