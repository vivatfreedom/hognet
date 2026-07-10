use axum::{
    body::Body,
    http::{Request, StatusCode, header},
    response::Response,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use bytes::BytesMut;
use hognet_identity::LocalIdentity;
use hognet_protocol::{
    CallMediaKind, CallRelayCredentialRequest, CallRelayCredentials, CallRelayLimits,
    IceServerDescriptor, IceServerKind, NodeCapability, NodeDescriptor, RelayAuth, Versioned,
};
use hognet_relay::{
    RelayInitError,
    call_relay::{
        backend::{
            CallRelayBackend, CallRelayBackendError, CallRelayCredentialIssueRequest,
            backend_from_config,
        },
        config::{
            CallRelayMode, EmbeddedCallRelayConfig, IceServerConfig, RelayCallRelayConfig,
            SidecarCallRelayConfig, SidecarTurnAuth,
        },
        embedded::EmbeddedRustTurnBackend,
        sidecar::ExternalTurnBackend,
    },
    config::{RelayCli, RelayConfig},
};
use hognet_types::{CallId, NodeId, Timestamp, UserId};
use sha2::{Digest, Sha256};
use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpStream, UdpSocket},
    time::{Duration as TokioDuration, timeout},
};
use tower::ServiceExt;
use turn_server::{codec::crypto::hmac_sha1, prelude::*};

#[test]
fn generated_config_writes_call_relay_disabled() {
    let config_path = temp_config_path("generated-config");
    let config = RelayConfig::load_or_create(RelayCli::parse_from([
        "hognet-relay",
        "-c",
        config_path.to_str().expect("config path"),
        "--local",
    ]))
    .expect("load generated config");

    assert!(!config.call_relay.enabled);

    let config_json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&config_path).expect("read generated config"))
            .expect("config json");

    assert_eq!(
        config_json["call_relay"],
        serde_json::json!({ "enabled": false })
    );

    cleanup_file(config_path);
}

#[test]
fn pre_call_config_loads_with_disabled_call_relay() {
    let config_path = temp_config_path("pre-call-config");
    write_config_json(&config_path, pre_call_config_json("127.0.0.1:9123"));

    let config = RelayConfig::load_or_create(RelayCli::parse_from([
        "hognet-relay",
        "-c",
        config_path.to_str().expect("config path"),
    ]))
    .expect("load pre-call config");

    assert!(!config.call_relay.enabled);

    cleanup_file(config_path);
}

#[tokio::test]
async fn disabled_call_relay_advertises_no_call_relay_capability() {
    let database_path = temp_database_path("disabled-descriptor");
    let config = RelayConfig::local_default().with_database_path(&database_path);

    let descriptor = get_node_descriptor(
        hognet_relay::app_with_config(config)
            .await
            .expect("configured app"),
    )
    .await;

    assert!(!descriptor.payload.supports(NodeCapability::CallRelay));
    assert!(descriptor.payload.services.call_relay.is_none());

    cleanup_file(database_path);
}

#[tokio::test]
async fn enabled_embedded_call_relay_advertises_call_relay_service() {
    let database_path = temp_database_path("embedded-descriptor");
    let mut config = RelayConfig::local_default().with_database_path(&database_path);
    config.call_relay = embedded_call_relay_config();

    let descriptor = get_node_descriptor(
        hognet_relay::app_with_config(config)
            .await
            .expect("configured app"),
    )
    .await;

    assert!(descriptor.payload.supports(NodeCapability::CallRelay));
    let service = descriptor
        .payload
        .services
        .call_relay
        .expect("call relay service");
    assert!(
        descriptor
            .payload
            .endpoints
            .iter()
            .any(|endpoint| endpoint.endpoint_id == service.credential_endpoint_id)
    );
    assert_eq!(service.ice_servers, expected_ice_servers());
    assert_eq!(
        service.limits,
        Some(CallRelayLimits {
            max_bandwidth_bps_per_allocation: Some(256_000),
            max_relayed_call_seconds: Some(7_200),
        })
    );

    cleanup_file(database_path);
}

#[tokio::test]
async fn enabled_sidecar_call_relay_advertises_call_relay_service() {
    let database_path = temp_database_path("sidecar-descriptor");
    let mut config = RelayConfig::local_default().with_database_path(&database_path);
    config.call_relay = sidecar_call_relay_config();

    let descriptor = get_node_descriptor(
        hognet_relay::app_with_config(config)
            .await
            .expect("configured app"),
    )
    .await;

    assert!(descriptor.payload.supports(NodeCapability::CallRelay));
    let service = descriptor
        .payload
        .services
        .call_relay
        .expect("call relay service");
    assert_eq!(service.ice_servers, expected_ice_servers());
    assert_eq!(service.limits, None);

    cleanup_file(database_path);
}

#[tokio::test]
async fn programmatic_invalid_call_relay_config_is_rejected_before_advertising() {
    let database_path = temp_database_path("programmatic-invalid-config");
    let mut config = RelayConfig::local_default().with_database_path(&database_path);
    config.call_relay = RelayCallRelayConfig {
        enabled: true,
        mode: CallRelayMode::Embedded,
        realm: "relay.example".to_owned(),
        credential_ttl_seconds: 600,
        embedded: EmbeddedCallRelayConfig {
            ice_servers: vec![IceServerConfig {
                kind: IceServerKind::Stun,
                urls: vec!["stun:relay.example:3478".to_owned()],
            }],
            ..EmbeddedCallRelayConfig::default()
        },
        sidecar: SidecarCallRelayConfig::default(),
    };

    let error = hognet_relay::app_with_config(config)
        .await
        .expect_err("invalid programmatic call relay config should be rejected");

    assert!(matches!(error, RelayInitError::Config(_)));

    cleanup_file(database_path);
}

#[tokio::test]
async fn disabled_call_relay_credentials_endpoint_returns_not_found_or_service_unavailable() {
    let database_path = temp_database_path("disabled-credential-endpoint");
    let config = RelayConfig::local_default().with_database_path(&database_path);
    let app = hognet_relay::app_with_config(config)
        .await
        .expect("configured app");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));

    let response = app
        .oneshot(signed_json_request(
            &alice,
            "/v1/call-relay/credentials",
            &Versioned::current(sample_credential_request(600)),
            "disabled-credentials-1",
        ))
        .await
        .expect("credential response");

    assert!(
        response.status() == StatusCode::NOT_FOUND
            || response.status() == StatusCode::SERVICE_UNAVAILABLE
    );

    cleanup_file(database_path);
}

#[tokio::test]
async fn credential_endpoint_requires_signed_auth() {
    let (app, database_path) = enabled_credential_app("requires-auth").await;

    let response = app
        .oneshot(json_request(
            "/v1/call-relay/credentials",
            &Versioned::current(sample_credential_request(600)),
        ))
        .await
        .expect("credential response");

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    cleanup_file(database_path);
}

#[tokio::test]
async fn credential_endpoint_rejects_auth_user_mismatch() {
    let (app, database_path) = enabled_credential_app("auth-mismatch").await;
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1));

    let response = app
        .oneshot(signed_json_request_with_user_header(
            &alice,
            bob.user_id.clone(),
            "/v1/call-relay/credentials",
            &Versioned::current(sample_credential_request(600)),
            "mismatch-credentials-1",
        ))
        .await
        .expect("credential response");

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    cleanup_file(database_path);
}

#[tokio::test]
async fn credential_endpoint_caps_requested_ttl_to_thirty_minutes() {
    let (app, database_path) = enabled_credential_app("ttl-cap").await;
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let requested_at = current_time_millis();
    let before_request = current_time_millis();

    let response = app
        .oneshot(signed_json_request(
            &alice,
            "/v1/call-relay/credentials",
            &Versioned::current(CallRelayCredentialRequest {
                requested_at: Timestamp(requested_at),
                ..sample_credential_request(3_600)
            }),
            "ttl-cap-credentials-1",
        ))
        .await
        .expect("credential response");
    let after_response = current_time_millis();

    assert_eq!(response.status(), StatusCode::OK);
    let credentials: Versioned<CallRelayCredentials> = response_json(response).await;

    assert_expires_with_ttl(
        credentials.payload.expires_at,
        before_request,
        after_response,
        1_800_000,
    );

    cleanup_file(database_path);
}

#[tokio::test]
async fn credential_endpoint_uses_default_ttl_when_requested_ttl_is_zero() {
    let (app, database_path) = enabled_credential_app("ttl-default").await;
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let requested_at = current_time_millis();
    let before_request = current_time_millis();

    let response = app
        .oneshot(signed_json_request(
            &alice,
            "/v1/call-relay/credentials",
            &Versioned::current(CallRelayCredentialRequest {
                requested_at: Timestamp(requested_at),
                ..sample_credential_request(0)
            }),
            "ttl-default-credentials-1",
        ))
        .await
        .expect("credential response");
    let after_response = current_time_millis();

    assert_eq!(response.status(), StatusCode::OK);
    let credentials: Versioned<CallRelayCredentials> = response_json(response).await;

    assert_expires_with_ttl(
        credentials.payload.expires_at,
        before_request,
        after_response,
        600_000,
    );

    cleanup_file(database_path);
}

#[tokio::test]
async fn credential_endpoint_rejects_requested_at_outside_clock_skew() {
    let (app, database_path) = enabled_credential_app("requested-at-skew").await;
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let now = current_time_millis();

    for (label, requested_at) in [
        ("future", now + 11_000),
        ("past", now.saturating_sub(11_000)),
    ] {
        let response = app
            .clone()
            .oneshot(signed_json_request(
                &alice,
                "/v1/call-relay/credentials",
                &Versioned::current(CallRelayCredentialRequest {
                    requested_at: Timestamp(requested_at),
                    ..sample_credential_request(600)
                }),
                &format!("requested-at-skew-{label}"),
            ))
            .await
            .expect("credential response");

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    cleanup_file(database_path);
}

#[test]
fn credential_endpoint_omits_peer_user_id_from_request() {
    let request = Versioned::current(sample_credential_request(600));
    let json = serde_json::to_value(&request).expect("request json");

    assert!(json["payload"].get("peer_user_id").is_none());
}

#[tokio::test]
async fn credential_endpoint_rejects_peer_user_id_in_request_body() {
    let (app, database_path) = enabled_credential_app("peer-user-id-body").await;
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let request = serde_json::json!({
        "version": 1,
        "payload": {
            "call_id": "call:credential-test",
            "media": "audio",
            "requested_ttl_seconds": 600,
            "requested_at": current_time_millis(),
            "peer_user_id": "user:should-not-be-here"
        }
    });

    let response = app
        .oneshot(signed_json_request(
            &alice,
            "/v1/call-relay/credentials",
            &request,
            "peer-user-id-body-1",
        ))
        .await
        .expect("credential response");

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    cleanup_file(database_path);
}

#[tokio::test]
async fn credential_endpoint_returns_opaque_username() {
    let (app, database_path) = enabled_credential_app("opaque-username").await;
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));

    let response = app
        .oneshot(signed_json_request(
            &alice,
            "/v1/call-relay/credentials",
            &Versioned::current(sample_credential_request(600)),
            "opaque-credentials-1",
        ))
        .await
        .expect("credential response");

    assert_eq!(response.status(), StatusCode::OK);
    let credentials: Versioned<CallRelayCredentials> = response_json(response).await;

    let (expires, nonce) = credentials
        .payload
        .username
        .split_once(':')
        .expect("TURN REST username contains expiry and nonce");
    assert!(expires.parse::<i64>().is_ok());
    assert!(!nonce.is_empty());
    assert!(!credentials.payload.username.contains(&alice.user_id.0));
    assert!(!credentials.payload.credential.is_empty());
    assert!(!credentials.payload.credential.contains(&alice.user_id.0));

    cleanup_file(database_path);
}

#[tokio::test]
async fn credential_endpoint_redacts_credentials_in_debug_output() {
    let (app, database_path) = enabled_credential_app("debug-redaction").await;
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));

    let response = app
        .oneshot(signed_json_request(
            &alice,
            "/v1/call-relay/credentials",
            &Versioned::current(sample_credential_request(600)),
            "redacted-credentials-1",
        ))
        .await
        .expect("credential response");

    assert_eq!(response.status(), StatusCode::OK);
    let credentials: Versioned<CallRelayCredentials> = response_json(response).await;
    let debug = format!("{:?}", credentials.payload);

    assert!(!debug.contains(&credentials.payload.username));
    assert!(!debug.contains(&credentials.payload.credential));
    assert!(debug.contains("[redacted]"));

    cleanup_file(database_path);
}

#[tokio::test]
async fn credential_endpoint_rate_limits_by_identity_and_source_ip() {
    let (app, database_path) = enabled_credential_app("credential-rate-limit").await;
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let mut statuses = Vec::new();

    for index in 0..12 {
        let response = app
            .clone()
            .oneshot(signed_json_request(
                &alice,
                "/v1/call-relay/credentials",
                &Versioned::current(sample_credential_request(600)),
                &format!("rate-limit-credentials-{index}"),
            ))
            .await
            .expect("credential response");
        statuses.push(response.status());
    }

    assert!(statuses.contains(&StatusCode::TOO_MANY_REQUESTS));

    cleanup_file(database_path);
}

#[test]
fn enabled_call_relay_without_turn_or_turns_url_is_rejected() {
    let config_path = temp_config_path("stun-only-config");
    let mut config_json = pre_call_config_json("127.0.0.1:9124");
    config_json["call_relay"] = serde_json::json!({
        "enabled": true,
        "realm": "relay.example",
        "embedded": {
            "ice_servers": [
                { "kind": "stun", "urls": ["stun:relay.example:3478"] }
            ]
        }
    });
    write_config_json(&config_path, config_json);

    let error = RelayConfig::load_or_create(RelayCli::parse_from([
        "hognet-relay",
        "-c",
        config_path.to_str().expect("config path"),
    ]))
    .expect_err("STUN-only call relay should be rejected");

    assert!(error.contains("turn"));

    cleanup_file(config_path);
}

#[test]
fn enabled_call_relay_with_empty_target_turn_url_is_rejected() {
    for url in [
        "turn:",
        "turn:?transport=udp",
        "turn:/relay.example:3478",
        "turn://relay.example:3478",
        "turn:relay example:3478",
    ] {
        let config_path = temp_config_path("empty-target-turn-config");
        let mut config_json = pre_call_config_json("127.0.0.1:9127");
        config_json["call_relay"] = serde_json::json!({
            "enabled": true,
            "realm": "relay.example",
            "embedded": {
                "ice_servers": [
                    { "kind": "turn", "urls": [url] }
                ]
            }
        });
        write_config_json(&config_path, config_json);

        let error = RelayConfig::load_or_create(RelayCli::parse_from([
            "hognet-relay",
            "-c",
            config_path.to_str().expect("config path"),
        ]))
        .expect_err("empty-target TURN URL should be rejected");

        assert!(error.contains(url));

        cleanup_file(config_path);
    }
}

#[test]
fn enabled_call_relay_with_mismatched_ice_kind_and_url_is_rejected() {
    let config_path = temp_config_path("mismatched-ice-config");
    let mut config_json = pre_call_config_json("127.0.0.1:9125");
    config_json["call_relay"] = serde_json::json!({
        "enabled": true,
        "realm": "relay.example",
        "embedded": {
            "ice_servers": [
                { "kind": "turn", "urls": ["stun:relay.example:3478"] }
            ]
        }
    });
    write_config_json(&config_path, config_json);

    let error = RelayConfig::load_or_create(RelayCli::parse_from([
        "hognet-relay",
        "-c",
        config_path.to_str().expect("config path"),
    ]))
    .expect_err("mismatched ICE kind and URL should be rejected");

    assert!(error.contains("turn"));
    assert!(error.contains("stun:relay.example:3478"));

    cleanup_file(config_path);
}

#[test]
fn enabled_call_relay_with_turns_url_is_rejected_when_tls_is_disabled() {
    let config_path = temp_config_path("turns-config");
    let mut config_json = pre_call_config_json("127.0.0.1:9126");
    config_json["call_relay"] = serde_json::json!({
        "enabled": true,
        "realm": "relay.example",
        "embedded": {
            "ice_servers": [
                { "kind": "turns", "urls": ["turns:relay.example:5349"] }
            ]
        }
    });
    write_config_json(&config_path, config_json);

    let error = RelayConfig::load_or_create(RelayCli::parse_from([
        "hognet-relay",
        "-c",
        config_path.to_str().expect("config path"),
    ]))
    .expect_err("TURNS should be rejected while TLS is disabled");

    assert!(error.contains("turns"));

    cleanup_file(config_path);
}

#[test]
fn enabled_embedded_call_relay_with_wildcard_listen_requires_external_addresses() {
    let config_path = temp_config_path("wildcard-embedded-call-relay-config");
    let mut config_json = pre_call_config_json("127.0.0.1:9128");
    config_json["call_relay"] = serde_json::json!({
        "enabled": true,
        "realm": "relay.example",
        "embedded": {
            "listen_udp": "0.0.0.0:3478",
            "listen_tcp": "0.0.0.0:3478",
            "ice_servers": [
                { "kind": "turn", "urls": ["turn:relay.example:3478?transport=udp"] }
            ]
        }
    });
    write_config_json(&config_path, config_json);

    let error = RelayConfig::load_or_create(RelayCli::parse_from([
        "hognet-relay",
        "-c",
        config_path.to_str().expect("config path"),
    ]))
    .expect_err("wildcard embedded TURN listeners require external relay addresses");

    assert!(error.contains("external"));

    cleanup_file(config_path);
}

#[tokio::test]
async fn embedded_backend_starts_only_when_call_relay_enabled() {
    let disabled = RelayCallRelayConfig::default();
    let disabled_backend = backend_from_config(&disabled, NodeId("node:disabled".to_owned()))
        .await
        .expect("disabled backend can be constructed");
    let error = disabled_backend
        .issue_credentials(backend_issue_request(
            "user:alice",
            600,
            Timestamp(current_time_millis()),
        ))
        .await
        .expect_err("disabled backend does not issue credentials");
    assert!(matches!(error, CallRelayBackendError::Disabled));

    let enabled = embedded_call_relay_config();
    let enabled_backend = backend_from_config(&enabled, NodeId("node:embedded".to_owned()))
        .await
        .expect("enabled embedded backend starts");
    let credentials = enabled_backend
        .issue_credentials(backend_issue_request(
            "user:alice",
            600,
            Timestamp(current_time_millis()),
        ))
        .await
        .expect("enabled embedded backend issues credentials");

    assert_eq!(credentials.node_id, NodeId("node:embedded".to_owned()));
    assert_eq!(
        credentials.urls,
        vec![
            "stun:relay.example:3478".to_owned(),
            "turn:relay.example:3478?transport=udp".to_owned(),
            "turn:relay.example:3478?transport=tcp".to_owned(),
        ]
    );
}

#[tokio::test]
async fn embedded_backend_accepts_hognet_issued_short_lived_credentials() {
    let config = embedded_call_relay_config().embedded;
    let server_addr = config.listen_udp;
    let backend = EmbeddedRustTurnBackend::start(config, "relay.example".to_owned())
        .await
        .expect("embedded backend starts");
    let credentials = backend
        .issue_credentials(backend_issue_request(
            "user:alice",
            600,
            Timestamp(current_time_millis()),
        ))
        .await
        .expect("credentials issued");

    let outcome = allocate_over_udp(server_addr, &credentials).await;

    assert_eq!(outcome, TurnAllocateOutcome::Accepted);
    backend.shutdown().await;
}

#[tokio::test]
async fn embedded_backend_rejects_expired_credentials() {
    let config = embedded_call_relay_config().embedded;
    let server_addr = config.listen_udp;
    let backend = EmbeddedRustTurnBackend::start(config, "relay.example".to_owned())
        .await
        .expect("embedded backend starts");
    let credentials = backend
        .issue_credentials(backend_issue_request(
            "user:alice",
            1,
            Timestamp(current_time_millis().saturating_sub(5_000)),
        ))
        .await
        .expect("expired credentials can be represented for validation");

    let outcome = allocate_over_udp(server_addr, &credentials).await;

    assert_eq!(outcome, TurnAllocateOutcome::Unauthorized);
    backend.shutdown().await;
}

#[tokio::test]
async fn embedded_backend_enforces_max_allocations_per_user_in_config() {
    let mut config = embedded_call_relay_config().embedded;
    config.max_allocations_per_user = 1;
    let server_addr = config.listen_udp;
    let backend = EmbeddedRustTurnBackend::start(config, "relay.example".to_owned())
        .await
        .expect("embedded backend starts");

    let first = backend
        .issue_credentials(backend_issue_request(
            "user:alice",
            600,
            Timestamp(current_time_millis()),
        ))
        .await
        .expect("first credentials issued");
    let second = backend
        .issue_credentials(backend_issue_request(
            "user:alice",
            600,
            Timestamp(current_time_millis()),
        ))
        .await
        .expect("second credentials issued");

    assert_eq!(
        allocate_over_udp(server_addr, &first).await,
        TurnAllocateOutcome::Accepted
    );
    assert_eq!(
        allocate_over_udp(server_addr, &second).await,
        TurnAllocateOutcome::Unauthorized
    );

    backend.shutdown().await;
}

#[tokio::test]
async fn embedded_backend_enforces_max_allocations_per_source_ip_in_config() {
    let mut config = embedded_call_relay_config().embedded;
    config.max_allocations_per_source_ip = 1;
    let server_addr = config.listen_udp;
    let backend = EmbeddedRustTurnBackend::start(config, "relay.example".to_owned())
        .await
        .expect("embedded backend starts");

    let first = backend
        .issue_credentials(backend_issue_request(
            "user:alice",
            600,
            Timestamp(current_time_millis()),
        ))
        .await
        .expect("first credentials issued");
    let second = backend
        .issue_credentials(backend_issue_request(
            "user:bob",
            600,
            Timestamp(current_time_millis()),
        ))
        .await
        .expect("second credentials issued");

    assert_eq!(
        allocate_over_udp(server_addr, &first).await,
        TurnAllocateOutcome::Accepted
    );
    assert_eq!(
        allocate_over_udp(server_addr, &second).await,
        TurnAllocateOutcome::Unauthorized
    );

    backend.shutdown().await;
}

#[tokio::test]
async fn embedded_backend_forwards_udp_send_indications_between_allocations() {
    let config = embedded_call_relay_config().embedded;
    let server_addr = config.listen_udp;
    let backend = EmbeddedRustTurnBackend::start(config, "relay.example".to_owned())
        .await
        .expect("embedded backend starts");
    let alice_credentials = backend
        .issue_credentials(backend_issue_request(
            "user:alice",
            600,
            Timestamp(current_time_millis()),
        ))
        .await
        .expect("alice credentials issued");
    let bob_credentials = backend
        .issue_credentials(backend_issue_request(
            "user:bob",
            600,
            Timestamp(current_time_millis()),
        ))
        .await
        .expect("bob credentials issued");
    let alice = allocate_udp_client(server_addr, &alice_credentials).await;
    let bob = allocate_udp_client(server_addr, &bob_credentials).await;
    let payload = b"hognet voice packet";

    create_udp_permission(&alice, bob.relayed_addr).await;
    send_udp_indication(&alice, bob.relayed_addr, payload).await;

    let received = timeout(
        TokioDuration::from_millis(500),
        receive_udp_data_indication(&bob),
    )
    .await
    .expect("bob receives relayed TURN data");

    assert_eq!(received, payload);
    backend.shutdown().await;
}

#[tokio::test]
async fn embedded_backend_forwards_tcp_send_indications_between_allocations() {
    let config = embedded_call_relay_config().embedded;
    let server_addr = config.listen_tcp;
    let backend = EmbeddedRustTurnBackend::start(config, "relay.example".to_owned())
        .await
        .expect("embedded backend starts");
    let alice_credentials = backend
        .issue_credentials(backend_issue_request(
            "user:alice",
            600,
            Timestamp(current_time_millis()),
        ))
        .await
        .expect("alice credentials issued");
    let bob_credentials = backend
        .issue_credentials(backend_issue_request(
            "user:bob",
            600,
            Timestamp(current_time_millis()),
        ))
        .await
        .expect("bob credentials issued");
    let mut alice = allocate_tcp_client(server_addr, &alice_credentials).await;
    let mut bob = allocate_tcp_client(server_addr, &bob_credentials).await;
    let payload = b"hognet voice packet over tcp";

    create_tcp_permission(&mut alice, bob.relayed_addr).await;
    send_tcp_indication(&mut alice, bob.relayed_addr, payload).await;

    let received = timeout(
        TokioDuration::from_millis(500),
        receive_tcp_data_indication(&mut bob),
    )
    .await
    .expect("bob receives relayed TURN data over TCP");

    assert_eq!(received, payload);
    backend.shutdown().await;
}

#[tokio::test]
async fn sidecar_backend_generates_turn_rest_credentials() {
    let secret_env = format!("HOGNET_TEST_TURN_SECRET_{}", current_time_millis());
    set_test_env_var(&secret_env, "sidecar-test-secret");
    let mut config = sidecar_call_relay_config().sidecar;
    config.shared_secret_env = secret_env;
    let backend = ExternalTurnBackend::start(
        config,
        "relay.example".to_owned(),
        NodeId("node:sidecar".to_owned()),
    )
    .expect("sidecar backend starts");

    let credentials = backend
        .issue_credentials(backend_issue_request(
            "user:alice",
            600,
            Timestamp(1_700_000_000_000),
        ))
        .await
        .expect("sidecar credentials issued");

    assert_eq!(credentials.node_id, NodeId("node:sidecar".to_owned()));
    assert_eq!(
        credentials.urls,
        vec![
            "stun:relay.example:3478".to_owned(),
            "turn:relay.example:3478?transport=udp".to_owned(),
            "turn:relay.example:3478?transport=tcp".to_owned(),
        ]
    );
    assert!(credentials.username.starts_with("1700000600:"));
    assert!(!credentials.username.contains("user:alice"));
    assert_eq!(
        credentials.credential,
        STANDARD.encode(hmac_sha1(
            b"sidecar-test-secret",
            &[credentials.username.as_bytes()]
        ))
    );
}

#[test]
fn sidecar_backend_debug_redacts_shared_secret() {
    let secret_env = format!("HOGNET_TEST_TURN_DEBUG_SECRET_{}", current_time_millis());
    let secret = "sidecar-debug-secret";
    set_test_env_var(&secret_env, secret);
    let mut config = sidecar_call_relay_config().sidecar;
    config.shared_secret_env = secret_env;
    let backend = ExternalTurnBackend::start(
        config,
        "relay.example".to_owned(),
        NodeId("node:sidecar".to_owned()),
    )
    .expect("sidecar backend starts");

    let debug = format!("{backend:?}");

    assert!(!debug.contains(secret));
    assert!(debug.contains("shared_secret"));
    assert!(debug.contains("[redacted]"));
}

#[test]
fn sidecar_static_credentials_are_rejected_for_production_config() {
    let config_path = temp_config_path("sidecar-static-credentials");
    let mut config_json = pre_call_config_json("127.0.0.1:9128");
    config_json["call_relay"] = serde_json::json!({
        "enabled": true,
        "mode": "sidecar",
        "realm": "relay.example",
        "sidecar": {
            "ice_servers": [
                { "kind": "turn", "urls": ["turn:relay.example:3478?transport=udp"] }
            ],
            "shared_secret_env": "HOGNET_TURN_SECRET",
            "static_credentials": {
                "user": "password"
            }
        }
    });
    write_config_json(&config_path, config_json);

    let error = RelayConfig::load_or_create(RelayCli::parse_from([
        "hognet-relay",
        "-c",
        config_path.to_str().expect("config path"),
    ]))
    .expect_err("sidecar static credentials must be rejected");

    assert!(error.contains("static_credentials"));

    cleanup_file(config_path);
}

fn embedded_call_relay_config() -> RelayCallRelayConfig {
    RelayCallRelayConfig {
        enabled: true,
        mode: CallRelayMode::Embedded,
        realm: "relay.example".to_owned(),
        credential_ttl_seconds: 600,
        embedded: EmbeddedCallRelayConfig {
            listen_udp: free_udp_addr(),
            listen_tcp: free_tcp_addr(),
            external_udp: None,
            external_tcp: None,
            ice_servers: ice_servers(),
            max_allocations: 1_000,
            max_allocations_per_user: 4,
            max_allocations_per_source_ip: 64,
            max_bandwidth_bps_per_allocation: 256_000,
            allocation_idle_timeout_seconds: 60,
            max_relayed_call_seconds: 7_200,
        },
        sidecar: SidecarCallRelayConfig::default(),
    }
}

fn sidecar_call_relay_config() -> RelayCallRelayConfig {
    set_test_env_var("HOGNET_TURN_SECRET", "sidecar-test-secret");

    RelayCallRelayConfig {
        enabled: true,
        mode: CallRelayMode::Sidecar,
        realm: "relay.example".to_owned(),
        credential_ttl_seconds: 600,
        embedded: EmbeddedCallRelayConfig::default(),
        sidecar: SidecarCallRelayConfig {
            ice_servers: ice_servers(),
            auth: SidecarTurnAuth::SharedSecret,
            shared_secret_env: "HOGNET_TURN_SECRET".to_owned(),
        },
    }
}

fn ice_servers() -> Vec<IceServerConfig> {
    vec![
        IceServerConfig {
            kind: IceServerKind::Stun,
            urls: vec!["stun:relay.example:3478".to_owned()],
        },
        IceServerConfig {
            kind: IceServerKind::Turn,
            urls: vec![
                "turn:relay.example:3478?transport=udp".to_owned(),
                "turn:relay.example:3478?transport=tcp".to_owned(),
            ],
        },
    ]
}

fn expected_ice_servers() -> Vec<IceServerDescriptor> {
    vec![
        IceServerDescriptor {
            kind: IceServerKind::Stun,
            urls: vec!["stun:relay.example:3478".to_owned()],
        },
        IceServerDescriptor {
            kind: IceServerKind::Turn,
            urls: vec![
                "turn:relay.example:3478?transport=udp".to_owned(),
                "turn:relay.example:3478?transport=tcp".to_owned(),
            ],
        },
    ]
}

async fn enabled_credential_app(test_name: &str) -> (axum::Router, PathBuf) {
    let database_path = temp_database_path(test_name);
    let mut config = RelayConfig::local_default().with_database_path(&database_path);
    config.call_relay = embedded_call_relay_config();
    config.rate_limit_per_minute = 120;

    let app = hognet_relay::app_with_config(config)
        .await
        .expect("configured app");

    (app, database_path)
}

fn sample_credential_request(requested_ttl_seconds: u32) -> CallRelayCredentialRequest {
    CallRelayCredentialRequest {
        call_id: CallId("call:credential-test".to_owned()),
        media: CallMediaKind::Audio,
        requested_ttl_seconds,
        requested_at: Timestamp(current_time_millis()),
    }
}

fn json_request<T: serde::Serialize>(uri: &str, body: &T) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(body).expect("json body")))
        .expect("request")
}

fn signed_json_request<T: serde::Serialize>(
    identity: &LocalIdentity,
    uri: &str,
    body: &T,
    nonce: &str,
) -> Request<Body> {
    signed_json_request_with_user_header(identity, identity.user_id.clone(), uri, body, nonce)
}

fn signed_json_request_with_user_header<T: serde::Serialize>(
    identity: &LocalIdentity,
    user_header: UserId,
    uri: &str,
    body: &T,
    nonce: &str,
) -> Request<Body> {
    let body = serde_json::to_vec(body).expect("json body");
    let body_hash = hex::encode(Sha256::digest(&body));
    let created_at = current_time_millis();
    let mut auth = RelayAuth {
        user_id: user_header,
        public_key: identity.public_key.clone(),
        created_at: Timestamp(created_at),
        expires_at: Timestamp(created_at + 60_000),
        nonce: nonce.to_owned(),
        signature: Vec::new(),
    };
    auth.signature = identity.sign(&auth.signing_bytes("POST", uri, &body_hash));

    Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-hognet-user-id", auth.user_id.0)
        .header("x-hognet-public-key", STANDARD.encode(auth.public_key))
        .header("x-hognet-created-at", auth.created_at.0.to_string())
        .header("x-hognet-expires-at", auth.expires_at.0.to_string())
        .header("x-hognet-nonce", auth.nonce)
        .header("x-hognet-signature", STANDARD.encode(auth.signature))
        .body(Body::from(body))
        .expect("request")
}

fn current_time_millis() -> i64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_millis();

    i64::try_from(millis).expect("current time fits in i64")
}

fn assert_expires_with_ttl(
    expires_at: Timestamp,
    before_request_millis: i64,
    after_response_millis: i64,
    ttl_millis: i64,
) {
    assert!(
        expires_at.0 >= before_request_millis.saturating_add(ttl_millis),
        "expires_at {expires_at:?} is before minimum server-anchored expiry"
    );
    assert!(
        expires_at.0 <= after_response_millis.saturating_add(ttl_millis),
        "expires_at {expires_at:?} is after maximum server-anchored expiry"
    );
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

async fn response_json<T: serde::de::DeserializeOwned>(response: Response) -> T {
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");

    serde_json::from_slice(&body).expect("response json")
}

fn pre_call_config_json(listen: &str) -> serde_json::Value {
    serde_json::json!({
        "listen": listen,
        "public_endpoints": [format!("http://{listen}")],
        "storage": {
            "database_path": "./data/hognet-relay.sqlite3",
        },
        "limits": {
            "descriptor_ttl_days": 30,
            "message_ttl_hours": 168,
            "auth_max_ttl_seconds": 120,
            "max_body_bytes": 262144,
            "max_blob_bytes": 104857600,
            "blob_chunk_bytes": 1048576,
            "blob_upload_ttl_seconds": 86400,
            "blob_ttl_seconds": 2592000,
            "max_fetch_messages": 500,
            "max_mailbox_messages": 10000,
            "cleanup_interval_seconds": 300,
            "rate_limit_per_minute": 120,
        },
        "logs": {
            "level": "info",
            "format": "text",
        },
    })
}

fn temp_database_path(test_name: &str) -> PathBuf {
    temp_path(test_name, "sqlite")
}

fn temp_config_path(test_name: &str) -> PathBuf {
    temp_path(test_name, "json")
}

fn temp_path(test_name: &str, extension: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    std::env::temp_dir()
        .join("hognet-relay-call-relay-tests")
        .join(format!(
            "{test_name}-{}-{nonce}.{extension}",
            std::process::id()
        ))
}

fn write_config_json(path: &Path, value: serde_json::Value) {
    std::fs::create_dir_all(path.parent().expect("config parent")).expect("create config parent");
    std::fs::write(
        path,
        serde_json::to_vec_pretty(&value).expect("config json"),
    )
    .expect("write config");
}

fn cleanup_file(path: PathBuf) {
    let _ = std::fs::remove_file(path);
}

fn backend_issue_request(
    user_id: &str,
    requested_ttl_seconds: u32,
    requested_at: Timestamp,
) -> CallRelayCredentialIssueRequest {
    CallRelayCredentialIssueRequest {
        authenticated_user_id: UserId(user_id.to_owned()),
        source_ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
        call_id: CallId("call:backend-test".to_owned()),
        media: CallMediaKind::Audio,
        requested_ttl_seconds,
        requested_at,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TurnAllocateOutcome {
    Accepted,
    Unauthorized,
}

async fn allocate_over_udp(
    server_addr: SocketAddr,
    credentials: &CallRelayCredentials,
) -> TurnAllocateOutcome {
    let socket = UdpSocket::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .await
        .expect("bind TURN client socket");
    let first_transaction_id = [1_u8; 12];
    let mut first_request = BytesMut::with_capacity(1024);
    let mut encoder =
        MessageEncoder::new(ALLOCATE_REQUEST, &first_transaction_id, &mut first_request);
    encoder.append::<RequestedTransport>(RequestedTransport::Udp);
    encoder.flush(None).expect("first allocate request");

    socket
        .send_to(&first_request, server_addr)
        .await
        .expect("send first allocate request");
    let mut response = [0_u8; 2048];
    let (len, _) = socket
        .recv_from(&mut response)
        .await
        .expect("receive first allocate response");
    let nonce = decode_nonce(&response[..len]);

    let password = generate_password(
        &credentials.username,
        &credentials.credential,
        &credentials.realm,
        PasswordAlgorithm::Md5,
    );
    let second_transaction_id = [2_u8; 12];
    let mut second_request = BytesMut::with_capacity(1024);
    let mut encoder = MessageEncoder::new(
        ALLOCATE_REQUEST,
        &second_transaction_id,
        &mut second_request,
    );
    encoder.append::<RequestedTransport>(RequestedTransport::Udp);
    encoder.append::<UserName>(&credentials.username);
    encoder.append::<Realm>(&credentials.realm);
    encoder.append::<Nonce>(&nonce);
    encoder
        .flush(Some(&password))
        .expect("authenticated allocate request");

    socket
        .send_to(&second_request, server_addr)
        .await
        .expect("send authenticated allocate request");
    let (len, _) = socket
        .recv_from(&mut response)
        .await
        .expect("receive authenticated allocate response");

    decode_allocate_outcome(&response[..len])
}

fn decode_nonce(bytes: &[u8]) -> String {
    let mut decoder = Decoder::default();
    let message = decoder
        .decode(bytes)
        .expect("decode unauthorized response")
        .into_message()
        .expect("stun message");

    assert_eq!(message.method(), ALLOCATE_ERROR);
    assert_eq!(
        message.get::<ErrorCode>(),
        Some(ErrorCode::from(ErrorType::Unauthorized))
    );

    message.get::<Nonce>().expect("nonce").to_owned()
}

fn decode_allocate_outcome(bytes: &[u8]) -> TurnAllocateOutcome {
    let mut decoder = Decoder::default();
    let message = decoder
        .decode(bytes)
        .expect("decode allocate response")
        .into_message()
        .expect("stun message");

    match message.method() {
        ALLOCATE_RESPONSE => TurnAllocateOutcome::Accepted,
        ALLOCATE_ERROR => {
            assert_eq!(
                message.get::<ErrorCode>(),
                Some(ErrorCode::from(ErrorType::Unauthorized))
            );
            TurnAllocateOutcome::Unauthorized
        }
        method => panic!("unexpected TURN allocate response method: {method:?}"),
    }
}

fn free_udp_addr() -> SocketAddr {
    let socket = std::net::UdpSocket::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .expect("bind free UDP port");
    socket.local_addr().expect("UDP local addr")
}

fn free_tcp_addr() -> SocketAddr {
    let listener =
        TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))).expect("bind free TCP port");
    listener.local_addr().expect("TCP local addr")
}

fn set_test_env_var(key: &str, value: &str) {
    unsafe {
        std::env::set_var(key, value);
    }
}

struct AllocatedUdpClient {
    socket: UdpSocket,
    server_addr: SocketAddr,
    credentials: CallRelayCredentials,
    password: Password,
    nonce: String,
    relayed_addr: SocketAddr,
}

struct AllocatedTcpClient {
    stream: TcpStream,
    credentials: CallRelayCredentials,
    password: Password,
    nonce: String,
    relayed_addr: SocketAddr,
}

async fn allocate_udp_client(
    server_addr: SocketAddr,
    credentials: &CallRelayCredentials,
) -> AllocatedUdpClient {
    let socket = UdpSocket::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .await
        .expect("bind TURN client socket");
    let nonce = request_udp_allocate_nonce(&socket, server_addr).await;
    let password = generate_password(
        &credentials.username,
        &credentials.credential,
        &credentials.realm,
        PasswordAlgorithm::Md5,
    );
    let relayed_addr =
        authenticated_udp_allocate(&socket, server_addr, credentials, &password, &nonce).await;

    AllocatedUdpClient {
        socket,
        server_addr,
        credentials: credentials.clone(),
        password,
        nonce,
        relayed_addr,
    }
}

async fn allocate_tcp_client(
    server_addr: SocketAddr,
    credentials: &CallRelayCredentials,
) -> AllocatedTcpClient {
    let mut stream = TcpStream::connect(server_addr)
        .await
        .expect("connect TURN TCP client");
    let nonce = request_tcp_allocate_nonce(&mut stream).await;
    let password = generate_password(
        &credentials.username,
        &credentials.credential,
        &credentials.realm,
        PasswordAlgorithm::Md5,
    );
    let relayed_addr =
        authenticated_tcp_allocate(&mut stream, credentials, &password, &nonce).await;

    AllocatedTcpClient {
        stream,
        credentials: credentials.clone(),
        password,
        nonce,
        relayed_addr,
    }
}

async fn request_udp_allocate_nonce(socket: &UdpSocket, server_addr: SocketAddr) -> String {
    let transaction_id = [1_u8; 12];
    let mut request = BytesMut::with_capacity(1024);
    let mut encoder = MessageEncoder::new(ALLOCATE_REQUEST, &transaction_id, &mut request);
    encoder.append::<RequestedTransport>(RequestedTransport::Udp);
    encoder.flush(None).expect("first allocate request");

    socket
        .send_to(&request, server_addr)
        .await
        .expect("send first allocate request");
    let mut response = [0_u8; 2048];
    let (len, _) = socket
        .recv_from(&mut response)
        .await
        .expect("receive first allocate response");

    decode_nonce(&response[..len])
}

async fn request_tcp_allocate_nonce(stream: &mut TcpStream) -> String {
    let transaction_id = [1_u8; 12];
    let mut request = BytesMut::with_capacity(1024);
    let mut encoder = MessageEncoder::new(ALLOCATE_REQUEST, &transaction_id, &mut request);
    encoder.append::<RequestedTransport>(RequestedTransport::Tcp);
    encoder.flush(None).expect("first TCP allocate request");

    stream
        .write_all(&request)
        .await
        .expect("send first TCP allocate request");
    let response = read_tcp_turn_packet(stream).await;

    decode_nonce(&response)
}

async fn authenticated_udp_allocate(
    socket: &UdpSocket,
    server_addr: SocketAddr,
    credentials: &CallRelayCredentials,
    password: &Password,
    nonce: &str,
) -> SocketAddr {
    let transaction_id = [2_u8; 12];
    let mut request = BytesMut::with_capacity(1024);
    let mut encoder = MessageEncoder::new(ALLOCATE_REQUEST, &transaction_id, &mut request);
    encoder.append::<RequestedTransport>(RequestedTransport::Udp);
    encoder.append::<UserName>(&credentials.username);
    encoder.append::<Realm>(&credentials.realm);
    encoder.append::<Nonce>(nonce);
    encoder
        .flush(Some(password))
        .expect("authenticated allocate request");

    socket
        .send_to(&request, server_addr)
        .await
        .expect("send authenticated allocate request");
    let mut response = [0_u8; 2048];
    let (len, _) = socket
        .recv_from(&mut response)
        .await
        .expect("receive authenticated allocate response");

    decode_relayed_addr(&response[..len])
}

async fn authenticated_tcp_allocate(
    stream: &mut TcpStream,
    credentials: &CallRelayCredentials,
    password: &Password,
    nonce: &str,
) -> SocketAddr {
    let transaction_id = [2_u8; 12];
    let mut request = BytesMut::with_capacity(1024);
    let mut encoder = MessageEncoder::new(ALLOCATE_REQUEST, &transaction_id, &mut request);
    encoder.append::<RequestedTransport>(RequestedTransport::Tcp);
    encoder.append::<UserName>(&credentials.username);
    encoder.append::<Realm>(&credentials.realm);
    encoder.append::<Nonce>(nonce);
    encoder
        .flush(Some(password))
        .expect("authenticated TCP allocate request");

    stream
        .write_all(&request)
        .await
        .expect("send authenticated TCP allocate request");
    let response = read_tcp_turn_packet(stream).await;

    decode_relayed_addr(&response)
}

async fn create_udp_permission(client: &AllocatedUdpClient, peer_relayed_addr: SocketAddr) {
    let transaction_id = [3_u8; 12];
    let mut request = BytesMut::with_capacity(1024);
    let mut encoder = MessageEncoder::new(CREATE_PERMISSION_REQUEST, &transaction_id, &mut request);
    encoder.append::<XorPeerAddress>(peer_relayed_addr);
    encoder.append::<UserName>(&client.credentials.username);
    encoder.append::<Realm>(&client.credentials.realm);
    encoder.append::<Nonce>(&client.nonce);
    encoder
        .flush(Some(&client.password))
        .expect("create permission request");

    client
        .socket
        .send_to(&request, client.server_addr)
        .await
        .expect("send create permission request");
    let mut response = [0_u8; 2048];
    let (len, _) = client
        .socket
        .recv_from(&mut response)
        .await
        .expect("receive create permission response");
    let mut decoder = Decoder::default();
    let message = decoder
        .decode(&response[..len])
        .expect("decode create permission response")
        .into_message()
        .expect("stun message");

    assert_eq!(message.method(), CREATE_PERMISSION_RESPONSE);
}

async fn create_tcp_permission(client: &mut AllocatedTcpClient, peer_relayed_addr: SocketAddr) {
    let transaction_id = [3_u8; 12];
    let mut request = BytesMut::with_capacity(1024);
    let mut encoder = MessageEncoder::new(CREATE_PERMISSION_REQUEST, &transaction_id, &mut request);
    encoder.append::<XorPeerAddress>(peer_relayed_addr);
    encoder.append::<UserName>(&client.credentials.username);
    encoder.append::<Realm>(&client.credentials.realm);
    encoder.append::<Nonce>(&client.nonce);
    encoder
        .flush(Some(&client.password))
        .expect("create TCP permission request");

    client
        .stream
        .write_all(&request)
        .await
        .expect("send TCP create permission request");
    let response = read_tcp_turn_packet(&mut client.stream).await;
    let mut decoder = Decoder::default();
    let message = decoder
        .decode(&response)
        .expect("decode TCP create permission response")
        .into_message()
        .expect("stun message");

    assert_eq!(message.method(), CREATE_PERMISSION_RESPONSE);
}

async fn send_udp_indication(
    client: &AllocatedUdpClient,
    peer_relayed_addr: SocketAddr,
    payload: &[u8],
) {
    let transaction_id = [4_u8; 12];
    let mut request = BytesMut::with_capacity(1024);
    let mut encoder = MessageEncoder::new(SEND_INDICATION, &transaction_id, &mut request);
    encoder.append::<XorPeerAddress>(peer_relayed_addr);
    encoder.append::<Data>(payload);
    encoder.flush(None).expect("send indication request");

    client
        .socket
        .send_to(&request, client.server_addr)
        .await
        .expect("send data indication");
}

async fn send_tcp_indication(
    client: &mut AllocatedTcpClient,
    peer_relayed_addr: SocketAddr,
    payload: &[u8],
) {
    let transaction_id = [4_u8; 12];
    let mut request = BytesMut::with_capacity(1024);
    let mut encoder = MessageEncoder::new(SEND_INDICATION, &transaction_id, &mut request);
    encoder.append::<XorPeerAddress>(peer_relayed_addr);
    encoder.append::<Data>(payload);
    encoder.flush(None).expect("TCP send indication request");

    client
        .stream
        .write_all(&request)
        .await
        .expect("send TCP data indication");
}

async fn receive_udp_data_indication(client: &AllocatedUdpClient) -> Vec<u8> {
    let mut packet = [0_u8; 2048];
    let (len, _) = client
        .socket
        .recv_from(&mut packet)
        .await
        .expect("receive data indication");
    let mut decoder = Decoder::default();
    let message = decoder
        .decode(&packet[..len])
        .expect("decode data indication")
        .into_message()
        .expect("stun message");

    assert_eq!(message.method(), DATA_INDICATION);

    message.get::<Data>().expect("relayed data").to_vec()
}

async fn receive_tcp_data_indication(client: &mut AllocatedTcpClient) -> Vec<u8> {
    let packet = read_tcp_turn_packet(&mut client.stream).await;
    let mut decoder = Decoder::default();
    let message = decoder
        .decode(&packet)
        .expect("decode TCP data indication")
        .into_message()
        .expect("stun message");

    assert_eq!(message.method(), DATA_INDICATION);

    message.get::<Data>().expect("relayed data").to_vec()
}

async fn read_tcp_turn_packet(stream: &mut TcpStream) -> Vec<u8> {
    let mut header = [0_u8; 4];
    stream
        .read_exact(&mut header)
        .await
        .expect("read TCP TURN header");
    let size = Decoder::message_size(&header, true).expect("TCP TURN message size");
    let mut packet = vec![0_u8; size];
    packet[..header.len()].copy_from_slice(&header);
    stream
        .read_exact(&mut packet[header.len()..])
        .await
        .expect("read TCP TURN body");

    packet
}

fn decode_relayed_addr(bytes: &[u8]) -> SocketAddr {
    let mut decoder = Decoder::default();
    let message = decoder
        .decode(bytes)
        .expect("decode allocate response")
        .into_message()
        .expect("stun message");

    assert_eq!(message.method(), ALLOCATE_RESPONSE);

    message.get::<XorRelayedAddress>().expect("relayed address")
}
