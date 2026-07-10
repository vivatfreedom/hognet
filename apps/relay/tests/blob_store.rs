use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use hognet_identity::LocalIdentity;
use hognet_protocol::{
    BlobChunkDeclaration, BlobSessionAck, BlobSessionComplete, BlobSessionCreate,
    BlobSessionCreated, RelayAuth, Versioned,
};
use hognet_relay::config::RelayConfig;
use hognet_types::{BlobId, FileTransferId, Timestamp};
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use tower::ServiceExt;

#[tokio::test]
async fn relay_blob_session_upload_complete_download_and_ack() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let create = sample_blob_session_create(&alice, &bob);

    let create_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/blob-sessions",
            &Versioned::current(create.clone()),
            "blob-create-1",
        ))
        .await
        .expect("create response");

    assert_eq!(create_response.status(), StatusCode::OK);

    let created: Versioned<BlobSessionCreated> = response_json(create_response).await;
    assert_eq!(created.payload.transfer_id, create.transfer_id);

    let chunk_path = format!(
        "/v1/blob-sessions/{}/chunks/{}",
        create.transfer_id.0, create.chunks[0].blob_id.0
    );
    let put_response = app
        .clone()
        .oneshot(signed_chunk_request(
            &alice,
            "PUT",
            &chunk_path,
            vec![1, 2, 3],
            "blob-put-1",
        ))
        .await
        .expect("put response");
    assert_eq!(put_response.status(), StatusCode::OK);

    let complete_path = format!("/v1/blob-sessions/{}/complete", create.transfer_id.0);
    let complete_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            &complete_path,
            &Versioned::current(BlobSessionComplete {
                transfer_id: create.transfer_id.clone(),
            }),
            "blob-complete-1",
        ))
        .await
        .expect("complete response");
    assert_eq!(complete_response.status(), StatusCode::OK);

    let get_response = app
        .clone()
        .oneshot(signed_empty_request(&bob, "GET", &chunk_path, "blob-get-1"))
        .await
        .expect("get response");
    assert_eq!(get_response.status(), StatusCode::OK);
    assert_eq!(
        get_response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok()),
        Some(hognet_relay::blob_store::CHUNK_CONTENT_TYPE)
    );
    let bytes = axum::body::to_bytes(get_response.into_body(), usize::MAX)
        .await
        .expect("chunk bytes");
    assert_eq!(&bytes[..], &[1, 2, 3]);

    let ack_path = format!("/v1/blob-sessions/{}/ack", create.transfer_id.0);
    let ack_response = app
        .clone()
        .oneshot(signed_json_request(
            &bob,
            "POST",
            &ack_path,
            &Versioned::current(BlobSessionAck {
                transfer_id: create.transfer_id,
            }),
            "blob-ack-1",
        ))
        .await
        .expect("ack response");
    assert_eq!(ack_response.status(), StatusCode::OK);
}

#[tokio::test]
async fn relay_blob_session_rejects_wrong_identity_for_download() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let charlie = LocalIdentity::generate("charlie".to_owned(), Timestamp(1));
    let create = sample_blob_session_create(&alice, &bob);
    let chunk_path = format!(
        "/v1/blob-sessions/{}/chunks/{}",
        create.transfer_id.0, create.chunks[0].blob_id.0
    );

    create_upload_and_complete_blob_session(app.clone(), &alice, create).await;

    let get_response = app
        .oneshot(signed_empty_request(
            &charlie,
            "GET",
            &chunk_path,
            "blob-wrong-get-1",
        ))
        .await
        .expect("get response");

    assert_eq!(get_response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn relay_blob_session_wrong_identity_download_does_not_reveal_existence() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let charlie = LocalIdentity::generate("charlie".to_owned(), Timestamp(1));
    let create = sample_blob_session_create(&alice, &bob);
    let existing_chunk_path = format!(
        "/v1/blob-sessions/{}/chunks/{}",
        create.transfer_id.0, create.chunks[0].blob_id.0
    );
    let missing_chunk_path = format!(
        "/v1/blob-sessions/{}/chunks/{}",
        "transfer:missing", create.chunks[0].blob_id.0
    );

    create_upload_and_complete_blob_session(app.clone(), &alice, create).await;

    let existing_response = app
        .clone()
        .oneshot(signed_empty_request(
            &charlie,
            "GET",
            &existing_chunk_path,
            "blob-existing-probe-1",
        ))
        .await
        .expect("existing get response");
    let missing_response = app
        .oneshot(signed_empty_request(
            &charlie,
            "GET",
            &missing_chunk_path,
            "blob-missing-probe-1",
        ))
        .await
        .expect("missing get response");

    assert_eq!(existing_response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(missing_response.status(), existing_response.status());
}

#[tokio::test]
async fn relay_blob_session_wrong_identity_upload_does_not_reveal_existence() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let charlie = LocalIdentity::generate("charlie".to_owned(), Timestamp(1));
    let create = sample_blob_session_create(&alice, &bob);
    let existing_chunk_path = format!(
        "/v1/blob-sessions/{}/chunks/{}",
        create.transfer_id.0, create.chunks[0].blob_id.0
    );
    let missing_chunk_path = format!(
        "/v1/blob-sessions/{}/chunks/{}",
        "transfer:missing", create.chunks[0].blob_id.0
    );

    let create_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/blob-sessions",
            &Versioned::current(create),
            "blob-upload-probe-create-1",
        ))
        .await
        .expect("create response");
    assert_eq!(create_response.status(), StatusCode::OK);

    let existing_response = app
        .clone()
        .oneshot(signed_chunk_request(
            &charlie,
            "PUT",
            &existing_chunk_path,
            vec![1, 2, 3],
            "blob-existing-upload-probe-1",
        ))
        .await
        .expect("existing put response");
    let missing_response = app
        .oneshot(signed_chunk_request(
            &charlie,
            "PUT",
            &missing_chunk_path,
            vec![1, 2, 3],
            "blob-missing-upload-probe-1",
        ))
        .await
        .expect("missing put response");

    assert_eq!(existing_response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(missing_response.status(), existing_response.status());
}

#[tokio::test]
async fn relay_blob_session_rejects_recipient_download_before_ready() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let create = sample_blob_session_create(&alice, &bob);
    let chunk_path = format!(
        "/v1/blob-sessions/{}/chunks/{}",
        create.transfer_id.0, create.chunks[0].blob_id.0
    );

    let create_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/blob-sessions",
            &Versioned::current(create.clone()),
            "blob-create-not-ready-1",
        ))
        .await
        .expect("create response");
    assert_eq!(create_response.status(), StatusCode::OK);

    let put_response = app
        .clone()
        .oneshot(signed_chunk_request(
            &alice,
            "PUT",
            &chunk_path,
            vec![1, 2, 3],
            "blob-put-not-ready-1",
        ))
        .await
        .expect("put response");
    assert_eq!(put_response.status(), StatusCode::OK);

    let get_response = app
        .oneshot(signed_empty_request(
            &bob,
            "GET",
            &chunk_path,
            "blob-get-not-ready-1",
        ))
        .await
        .expect("get response");

    assert_eq!(get_response.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn relay_blob_session_rejects_wrong_chunk_content_type() {
    let app = hognet_relay::app();
    let (alice, bob) = sample_identities();
    let create = sample_blob_session_create(&alice, &bob);
    let chunk_path = format!(
        "/v1/blob-sessions/{}/chunks/{}",
        create.transfer_id.0, create.chunks[0].blob_id.0
    );

    let create_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/blob-sessions",
            &Versioned::current(create),
            "blob-create-wrong-content-type-1",
        ))
        .await
        .expect("create response");
    assert_eq!(create_response.status(), StatusCode::OK);

    let put_response = app
        .oneshot(signed_chunk_request_with_content_type(
            &alice,
            "PUT",
            &chunk_path,
            vec![1, 2, 3],
            "blob-put-wrong-content-type-1",
            "application/octet-stream",
        ))
        .await
        .expect("put response");

    assert_eq!(put_response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn relay_accepts_blob_chunk_larger_than_mailbox_body_limit() {
    let database_path = temp_database_path("blob-body-limit");
    let config = RelayConfig::local_default().with_database_path(&database_path);
    let mut config = config;
    config.max_body_bytes = 512;
    config.max_blob_bytes = 4096;
    config.blob_chunk_bytes = 4096;
    let app = hognet_relay::app_with_config(config).await.expect("app");
    let (alice, bob) = sample_identities();
    let chunk = vec![7; 768];
    let create = BlobSessionCreate {
        transfer_id: FileTransferId(format!("transfer:body-limit-{}", current_time_millis())),
        sender: alice.user_id.clone(),
        recipient: bob.user_id.clone(),
        total_encrypted_bytes: u64::try_from(chunk.len()).expect("chunk length fits"),
        chunks: vec![BlobChunkDeclaration {
            blob_id: BlobId("blob:body-limit".to_owned()),
            size: u32::try_from(chunk.len()).expect("chunk length fits"),
        }],
        requested_at: Timestamp(current_time_millis()),
    };
    let chunk_path = format!(
        "/v1/blob-sessions/{}/chunks/{}",
        create.transfer_id.0, create.chunks[0].blob_id.0
    );

    let create_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/blob-sessions",
            &Versioned::current(create),
            "blob-body-limit-create-1",
        ))
        .await
        .expect("create response");
    assert_eq!(create_response.status(), StatusCode::OK);

    let put_response = app
        .oneshot(signed_chunk_request(
            &alice,
            "PUT",
            &chunk_path,
            chunk,
            "blob-body-limit-put-1",
        ))
        .await
        .expect("put response");

    assert_eq!(put_response.status(), StatusCode::OK);

    cleanup_database(database_path);
}

#[tokio::test]
async fn relay_rejects_blob_chunk_larger_than_configured_chunk_limit() {
    let database_path = temp_database_path("blob-chunk-limit");
    let config = RelayConfig::local_default().with_database_path(&database_path);
    let mut config = config;
    config.max_body_bytes = 4096;
    config.max_blob_bytes = 4096;
    config.blob_chunk_bytes = 512;
    let app = hognet_relay::app_with_config(config).await.expect("app");
    let (alice, bob) = sample_identities();
    let create = BlobSessionCreate {
        transfer_id: FileTransferId(format!("transfer:chunk-limit-{}", current_time_millis())),
        sender: alice.user_id.clone(),
        recipient: bob.user_id.clone(),
        total_encrypted_bytes: 512,
        chunks: vec![BlobChunkDeclaration {
            blob_id: BlobId("blob:chunk-limit".to_owned()),
            size: 512,
        }],
        requested_at: Timestamp(current_time_millis()),
    };
    let chunk_path = format!(
        "/v1/blob-sessions/{}/chunks/{}",
        create.transfer_id.0, create.chunks[0].blob_id.0
    );

    let create_response = app
        .clone()
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/blob-sessions",
            &Versioned::current(create),
            "blob-chunk-limit-create-1",
        ))
        .await
        .expect("create response");
    assert_eq!(create_response.status(), StatusCode::OK);

    let put_response = app
        .oneshot(signed_chunk_request(
            &alice,
            "PUT",
            &chunk_path,
            vec![7; 768],
            "blob-chunk-limit-put-1",
        ))
        .await
        .expect("put response");

    assert_eq!(put_response.status(), StatusCode::PAYLOAD_TOO_LARGE);

    cleanup_database(database_path);
}

#[tokio::test]
async fn relay_rejects_blob_control_body_larger_than_configured_limit() {
    let database_path = temp_database_path("blob-control-body-limit");
    let config = RelayConfig::local_default().with_database_path(&database_path);
    let mut config = config;
    config.max_body_bytes = 16;
    config.max_blob_bytes = 4096;
    config.blob_chunk_bytes = 4096;
    let app = hognet_relay::app_with_config(config).await.expect("app");
    let (alice, bob) = sample_identities();
    let create = sample_blob_session_create(&alice, &bob);

    let create_response = app
        .oneshot(signed_json_request(
            &alice,
            "POST",
            "/v1/blob-sessions",
            &Versioned::current(create),
            "blob-control-body-limit-1",
        ))
        .await
        .expect("create response");

    assert_eq!(create_response.status(), StatusCode::PAYLOAD_TOO_LARGE);

    cleanup_database(database_path);
}

async fn create_upload_and_complete_blob_session(
    app: axum::Router,
    sender: &LocalIdentity,
    create: BlobSessionCreate,
) {
    let chunk_path = format!(
        "/v1/blob-sessions/{}/chunks/{}",
        create.transfer_id.0, create.chunks[0].blob_id.0
    );
    let complete_path = format!("/v1/blob-sessions/{}/complete", create.transfer_id.0);

    let create_response = app
        .clone()
        .oneshot(signed_json_request(
            sender,
            "POST",
            "/v1/blob-sessions",
            &Versioned::current(create.clone()),
            "blob-helper-create-1",
        ))
        .await
        .expect("create response");
    assert_eq!(create_response.status(), StatusCode::OK);

    let put_response = app
        .clone()
        .oneshot(signed_chunk_request(
            sender,
            "PUT",
            &chunk_path,
            vec![1, 2, 3],
            "blob-helper-put-1",
        ))
        .await
        .expect("put response");
    assert_eq!(put_response.status(), StatusCode::OK);

    let complete_response = app
        .oneshot(signed_json_request(
            sender,
            "POST",
            &complete_path,
            &Versioned::current(BlobSessionComplete {
                transfer_id: create.transfer_id,
            }),
            "blob-helper-complete-1",
        ))
        .await
        .expect("complete response");
    assert_eq!(complete_response.status(), StatusCode::OK);
}

fn sample_blob_session_create(
    sender: &LocalIdentity,
    recipient: &LocalIdentity,
) -> BlobSessionCreate {
    BlobSessionCreate {
        transfer_id: FileTransferId(format!("transfer:{}", current_time_millis())),
        sender: sender.user_id.clone(),
        recipient: recipient.user_id.clone(),
        total_encrypted_bytes: 3,
        chunks: vec![BlobChunkDeclaration {
            blob_id: BlobId("blob:1".to_owned()),
            size: 3,
        }],
        requested_at: Timestamp(current_time_millis()),
    }
}

fn sample_identities() -> (LocalIdentity, LocalIdentity) {
    (
        LocalIdentity::generate("alice".to_owned(), Timestamp(1)),
        LocalIdentity::generate("bob".to_owned(), Timestamp(1)),
    )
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
    signed_request(identity, method, uri, Vec::new(), nonce, false)
}

fn signed_chunk_request(
    identity: &LocalIdentity,
    method: &str,
    path: &str,
    bytes: Vec<u8>,
    nonce: &str,
) -> Request<Body> {
    signed_chunk_request_with_content_type(
        identity,
        method,
        path,
        bytes,
        nonce,
        hognet_relay::blob_store::CHUNK_CONTENT_TYPE,
    )
}

fn signed_chunk_request_with_content_type(
    identity: &LocalIdentity,
    method: &str,
    path: &str,
    bytes: Vec<u8>,
    nonce: &str,
    content_type: &str,
) -> Request<Body> {
    let auth = signed_auth(identity, method, path, &bytes, nonce, current_time_millis());

    Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, content_type)
        .header(hognet_relay::auth::HEADER_USER_ID, auth.user_id.0)
        .header(
            hognet_relay::auth::HEADER_PUBLIC_KEY,
            STANDARD.encode(auth.public_key),
        )
        .header(hognet_relay::auth::HEADER_CREATED_AT, auth.created_at.0)
        .header(hognet_relay::auth::HEADER_EXPIRES_AT, auth.expires_at.0)
        .header(hognet_relay::auth::HEADER_NONCE, auth.nonce)
        .header(
            hognet_relay::auth::HEADER_SIGNATURE,
            STANDARD.encode(auth.signature),
        )
        .body(Body::from(bytes))
        .expect("request")
}

fn signed_request(
    identity: &LocalIdentity,
    method: &str,
    uri: &str,
    body: Vec<u8>,
    nonce: &str,
    is_json: bool,
) -> Request<Body> {
    let auth = signed_auth(identity, method, uri, &body, nonce, current_time_millis());

    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(hognet_relay::auth::HEADER_USER_ID, auth.user_id.0)
        .header(
            hognet_relay::auth::HEADER_PUBLIC_KEY,
            STANDARD.encode(auth.public_key),
        )
        .header(hognet_relay::auth::HEADER_CREATED_AT, auth.created_at.0)
        .header(hognet_relay::auth::HEADER_EXPIRES_AT, auth.expires_at.0)
        .header(hognet_relay::auth::HEADER_NONCE, auth.nonce)
        .header(
            hognet_relay::auth::HEADER_SIGNATURE,
            STANDARD.encode(auth.signature),
        );

    if is_json {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }

    builder.body(Body::from(body)).expect("request")
}

fn signed_auth(
    identity: &LocalIdentity,
    method: &str,
    uri: &str,
    body: &[u8],
    nonce: &str,
    created_at: i64,
) -> RelayAuth {
    let body_hash = hex::encode(Sha256::digest(body));
    let mut auth = RelayAuth {
        user_id: identity.user_id.clone(),
        public_key: identity.public_key.clone(),
        created_at: Timestamp(created_at),
        expires_at: Timestamp(created_at + 60_000),
        nonce: nonce.to_owned(),
        signature: Vec::new(),
    };
    auth.signature = identity.sign(&auth.signing_bytes(method, uri, &body_hash));

    auth
}

fn current_time_millis() -> i64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_millis();

    i64::try_from(millis).expect("current time fits in i64")
}

fn temp_database_path(test_name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    std::env::temp_dir()
        .join("hognet-relay-blob-store-tests")
        .join(format!("{test_name}-{}-{nonce}.sqlite", std::process::id()))
}

fn cleanup_database(database_path: PathBuf) {
    let _ = std::fs::remove_file(database_path);
}

async fn response_json<T: serde::de::DeserializeOwned>(response: axum::response::Response) -> T {
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");

    serde_json::from_slice(&body).expect("json response")
}
