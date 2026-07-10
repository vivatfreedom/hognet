use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use hognet_relay::{
    RelayInitError,
    config::{RelayCli, RelayConfig},
    rate_limit::RateLimiter,
    resolve_startup_listener,
    store::sqlite::SqliteRelayStore,
};
use std::{
    net::{IpAddr, Ipv4Addr},
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tower::ServiceExt;

#[test]
fn relay_defaults_to_public_quick_start_mode() {
    let cli = RelayCli::parse_from(["hognet-relay"]);

    assert_eq!(cli.config, PathBuf::from("config.json"));
    assert!(!cli.local);
}

#[test]
fn missing_config_file_is_created_with_concrete_listen_and_public_endpoint() {
    let config_path = temp_config_path("generated-public");
    let cli = RelayCli::parse_from([
        "hognet-relay",
        "-c",
        config_path.to_str().expect("config path"),
    ]);

    let config = RelayConfig::load_or_create(cli).expect("load or create config");

    assert_eq!(config.listen.ip(), IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    assert!(config.listen.port() >= 1024);
    assert_eq!(config.public_endpoints.len(), 1);
    assert_eq!(config.max_blob_bytes, 104_857_600);
    assert_eq!(config.blob_chunk_bytes, 1_048_576);
    assert_eq!(config.blob_upload_ttl, Duration::from_secs(86_400));
    assert_eq!(config.blob_ttl, Duration::from_secs(2_592_000));
    assert!(
        config.public_endpoints[0].ends_with(&format!(":{}", config.listen.port())),
        "generated endpoint should include generated listen port"
    );

    let config_json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&config_path).expect("read generated config"))
            .expect("config json");

    assert_eq!(
        config_json["listen"],
        format!("0.0.0.0:{}", config.listen.port())
    );
    assert_eq!(
        config_json["public_endpoints"]
            .as_array()
            .expect("public endpoints array")
            .len(),
        1
    );
    assert_eq!(config_json["limits"]["max_blob_bytes"], 104_857_600);
    assert_eq!(config_json["limits"]["blob_chunk_bytes"], 1_048_576);
    assert_eq!(config_json["limits"]["blob_upload_ttl_seconds"], 86_400);
    assert_eq!(config_json["limits"]["blob_ttl_seconds"], 2_592_000);

    cleanup_database(config_path);
}

#[test]
fn local_config_file_is_created_with_loopback_listen_and_endpoint() {
    let config_path = temp_config_path("generated-local");
    let cli = RelayCli::parse_from([
        "hognet-relay",
        "-c",
        config_path.to_str().expect("config path"),
        "--local",
    ]);

    let config = RelayConfig::load_or_create(cli).expect("load or create local config");

    assert_eq!(config.listen.to_string(), "127.0.0.1:8984");
    assert_eq!(
        config.public_endpoints,
        vec!["http://127.0.0.1:8984".to_owned()]
    );
    assert_eq!(config.max_blob_bytes, 104_857_600);
    assert_eq!(config.blob_chunk_bytes, 1_048_576);
    assert_eq!(config.blob_upload_ttl, Duration::from_secs(86_400));
    assert_eq!(config.blob_ttl, Duration::from_secs(2_592_000));

    let config_json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&config_path).expect("read generated config"))
            .expect("config json");

    assert_eq!(config_json["listen"], "127.0.0.1:8984");
    assert_eq!(config_json["public_endpoints"][0], "http://127.0.0.1:8984");
    assert_eq!(config_json["limits"]["max_blob_bytes"], 104_857_600);
    assert_eq!(config_json["limits"]["blob_chunk_bytes"], 1_048_576);
    assert_eq!(config_json["limits"]["blob_upload_ttl_seconds"], 86_400);
    assert_eq!(config_json["limits"]["blob_ttl_seconds"], 2_592_000);

    cleanup_database(config_path);
}

#[test]
fn existing_config_file_is_loaded_without_env() {
    let config_path = temp_config_path("existing-config");
    let database_path = temp_database_path("existing-config-db");
    let config_json = serde_json::json!({
        "listen": "127.0.0.1:9123",
        "public_endpoints": ["https://relay.example.com"],
        "storage": {
            "database_path": database_path,
        },
        "limits": {
            "descriptor_ttl_days": 31,
            "message_ttl_hours": 24,
            "auth_max_ttl_seconds": 30,
            "max_body_bytes": 1024,
            "max_blob_bytes": 2048,
            "blob_chunk_bytes": 512,
            "blob_upload_ttl_seconds": 45,
            "blob_ttl_seconds": 90,
            "max_fetch_messages": 10,
            "max_mailbox_messages": 20,
            "cleanup_interval_seconds": 60,
            "rate_limit_per_minute": 0,
        },
        "logs": {
            "level": "debug",
            "format": "json",
        },
    });
    std::fs::create_dir_all(config_path.parent().expect("config parent"))
        .expect("create config parent");
    std::fs::write(
        &config_path,
        serde_json::to_vec_pretty(&config_json).expect("config json"),
    )
    .expect("write config");

    let config = RelayConfig::load_or_create(RelayCli::parse_from([
        "hognet-relay",
        "-c",
        config_path.to_str().expect("config path"),
    ]))
    .expect("load config");

    assert_eq!(config.listen.to_string(), "127.0.0.1:9123");
    assert_eq!(
        config.public_endpoints,
        vec!["https://relay.example.com".to_owned()]
    );
    assert_eq!(config.database_path, database_path);
    assert_eq!(config.rate_limit_per_minute, 0);
    assert_eq!(config.logs.level, "debug");
    assert_eq!(config.max_blob_bytes, 2048);
    assert_eq!(config.blob_chunk_bytes, 512);
    assert_eq!(config.blob_upload_ttl, Duration::from_secs(45));
    assert_eq!(config.blob_ttl, Duration::from_secs(90));
    assert_eq!(
        config.blob_limits(),
        hognet_relay::blob_store::BlobStoreLimits {
            max_blob_bytes: 2048,
            chunk_bytes: 512,
            upload_ttl: Duration::from_secs(45),
            blob_ttl: Duration::from_secs(90),
        }
    );

    cleanup_database(config_path);
}

#[test]
fn pre_blob_config_file_loads_with_default_blob_limits() {
    let config_path = temp_config_path("pre-blob-config");
    let database_path = temp_database_path("pre-blob-config-db");
    let config_json = serde_json::json!({
        "listen": "127.0.0.1:9127",
        "public_endpoints": ["https://relay.example.com"],
        "storage": {
            "database_path": database_path,
        },
        "limits": {
            "descriptor_ttl_days": 31,
            "message_ttl_hours": 24,
            "auth_max_ttl_seconds": 30,
            "max_body_bytes": 1024,
            "max_fetch_messages": 10,
            "max_mailbox_messages": 20,
            "cleanup_interval_seconds": 60,
            "rate_limit_per_minute": 0,
        },
        "logs": {
            "level": "debug",
            "format": "json",
        },
    });
    std::fs::create_dir_all(config_path.parent().expect("config parent"))
        .expect("create config parent");
    std::fs::write(
        &config_path,
        serde_json::to_vec_pretty(&config_json).expect("config json"),
    )
    .expect("write config");

    let config = RelayConfig::load_or_create(RelayCli::parse_from([
        "hognet-relay",
        "-c",
        config_path.to_str().expect("config path"),
    ]))
    .expect("load pre-blob config");

    assert_eq!(config.max_blob_bytes, 104_857_600);
    assert_eq!(config.blob_chunk_bytes, 1_048_576);
    assert_eq!(config.blob_upload_ttl, Duration::from_secs(86_400));
    assert_eq!(config.blob_ttl, Duration::from_secs(2_592_000));

    cleanup_database(config_path);
}

#[test]
fn config_file_rejects_empty_public_endpoints() {
    let config_path = temp_config_path("empty-public-endpoints");
    let config_json = serde_json::json!({
        "listen": "127.0.0.1:9124",
        "public_endpoints": [],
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
    });
    std::fs::create_dir_all(config_path.parent().expect("config parent"))
        .expect("create config parent");
    std::fs::write(
        &config_path,
        serde_json::to_vec_pretty(&config_json).expect("config json"),
    )
    .expect("write config");

    let error = RelayConfig::load_or_create(RelayCli::parse_from([
        "hognet-relay",
        "-c",
        config_path.to_str().expect("config path"),
    ]))
    .expect_err("empty public endpoints should be rejected");

    assert!(error.contains("public_endpoints"));

    cleanup_database(config_path);
}

#[test]
fn huge_duration_values_return_config_errors() {
    let descriptor_config_path = temp_config_path("huge-descriptor-ttl");
    write_config_json(
        &descriptor_config_path,
        serde_json::json!({
            "listen": "127.0.0.1:9125",
            "public_endpoints": ["http://127.0.0.1:9125"],
            "storage": {
                "database_path": "./data/hognet-relay.sqlite3",
            },
            "limits": {
                "descriptor_ttl_days": u64::MAX,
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
        }),
    );

    assert!(
        RelayConfig::load_or_create(RelayCli::parse_from([
            "hognet-relay",
            "-c",
            descriptor_config_path.to_str().expect("config path"),
        ]))
        .is_err()
    );

    let message_config_path = temp_config_path("huge-message-ttl");
    write_config_json(
        &message_config_path,
        serde_json::json!({
            "listen": "127.0.0.1:9126",
            "public_endpoints": ["http://127.0.0.1:9126"],
            "storage": {
                "database_path": "./data/hognet-relay.sqlite3",
            },
            "limits": {
                "descriptor_ttl_days": 30,
                "message_ttl_hours": u64::MAX,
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
        }),
    );

    assert!(
        RelayConfig::load_or_create(RelayCli::parse_from([
            "hognet-relay",
            "-c",
            message_config_path.to_str().expect("config path"),
        ]))
        .is_err()
    );

    cleanup_database(descriptor_config_path);
    cleanup_database(message_config_path);
}

#[tokio::test]
async fn startup_binds_generated_config_listen_port() {
    let config_path = temp_config_path("startup-generated-listen");
    let database_path = temp_database_path("public-port");
    let mut config = RelayConfig::load_or_create(RelayCli::parse_from([
        "hognet-relay",
        "-c",
        config_path.to_str().expect("config path"),
    ]))
    .expect("config");
    config.database_path = database_path.clone();
    let store = SqliteRelayStore::connect(&database_path)
        .await
        .expect("connect store");

    let resolved = resolve_startup_listener(&config, &store)
        .await
        .expect("startup listener");

    assert_eq!(resolved.bind_addr.port(), config.listen.port());
    assert_eq!(resolved.public_endpoints, config.public_endpoints);

    drop(resolved);
    drop(store);
    cleanup_database(config_path);
    cleanup_database(database_path);
}

#[test]
fn rate_limit_rejects_after_configured_capacity() {
    let limiter = RateLimiter::new(2, Duration::from_secs(60));
    let ip = "203.0.113.7".parse().expect("ip");
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10);

    assert!(limiter.check(ip, now));
    assert!(limiter.check(ip, now));
    assert!(!limiter.check(ip, now));
}

#[test]
fn rate_limit_capacity_zero_is_unlimited() {
    let limiter = RateLimiter::new(0, Duration::from_secs(60));
    let ip = "203.0.113.8".parse().expect("ip");
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10);

    for _ in 0..100 {
        assert!(limiter.check(ip, now));
    }

    assert_eq!(limiter.bucket_count(), 0);
}

#[test]
fn rate_limit_resets_after_window() {
    let limiter = RateLimiter::new(1, Duration::from_secs(60));
    let ip = "203.0.113.9".parse().expect("ip");
    let start = SystemTime::UNIX_EPOCH + Duration::from_secs(10);

    assert!(limiter.check(ip, start));
    assert!(!limiter.check(ip, start + Duration::from_secs(59)));
    assert!(limiter.check(ip, start + Duration::from_secs(60)));
}

#[test]
fn rate_limit_prunes_expired_idle_buckets() {
    let limiter = RateLimiter::new(1, Duration::from_secs(60));
    let first_ip = "203.0.113.10".parse().expect("first ip");
    let second_ip = "203.0.113.11".parse().expect("second ip");
    let start = SystemTime::UNIX_EPOCH + Duration::from_secs(10);

    assert!(limiter.check(first_ip, start));
    assert_eq!(limiter.bucket_count(), 1);

    assert!(limiter.check(second_ip, start + Duration::from_secs(60)));

    assert_eq!(limiter.bucket_count(), 1);
}

#[tokio::test]
async fn startup_errors_when_configured_port_is_occupied() {
    let database_path = temp_database_path("occupied-public-port");
    let occupied = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("occupy port");
    let occupied_addr = occupied.local_addr().expect("occupied addr");
    let mut config = RelayConfig::local_default().with_database_path(&database_path);
    config.listen = occupied_addr;
    config.public_endpoints = vec![format!("http://{occupied_addr}")];
    let store = SqliteRelayStore::connect(&database_path)
        .await
        .expect("connect store");

    let error = match resolve_startup_listener(&config, &store).await {
        Ok(_) => panic!("occupied configured port should fail"),
        Err(error) => error,
    };

    assert!(matches!(
        error,
        RelayInitError::Io(error) if error.kind() == std::io::ErrorKind::AddrInUse
    ));

    drop(occupied);
    drop(store);
    cleanup_database(database_path);
}

#[tokio::test]
async fn configured_app_rate_limit_returns_429_after_capacity() {
    let database_path = temp_database_path("app-rate-limit");
    let mut config = RelayConfig::local_default().with_database_path(&database_path);
    config.rate_limit_per_minute = 2;
    let app = hognet_relay::app_with_config(config).await.expect("app");

    let first = app
        .clone()
        .oneshot(health_request())
        .await
        .expect("first response");
    let second = app
        .clone()
        .oneshot(health_request())
        .await
        .expect("second response");
    let third = app.oneshot(health_request()).await.expect("third response");

    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(second.status(), StatusCode::OK);
    assert_eq!(third.status(), StatusCode::TOO_MANY_REQUESTS);

    cleanup_database(database_path);
}

fn health_request() -> Request<Body> {
    Request::builder()
        .uri("/health")
        .body(Body::empty())
        .expect("request")
}

fn temp_database_path(test_name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    std::env::temp_dir()
        .join("hognet-relay-startup-tests")
        .join(format!("{test_name}-{}-{nonce}.sqlite", std::process::id()))
}

fn temp_config_path(test_name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    std::env::temp_dir()
        .join("hognet-relay-startup-tests")
        .join(format!("{test_name}-{}-{nonce}.json", std::process::id()))
}

fn cleanup_database(database_path: PathBuf) {
    let _ = std::fs::remove_file(database_path);
}

fn write_config_json(path: &std::path::Path, value: serde_json::Value) {
    std::fs::create_dir_all(path.parent().expect("config parent")).expect("create config parent");
    std::fs::write(
        path,
        serde_json::to_vec_pretty(&value).expect("config json"),
    )
    .expect("write config");
}
