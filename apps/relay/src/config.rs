use clap::Parser;
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    fs,
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener},
    path::{Path, PathBuf},
    time::Duration,
};

use crate::call_relay::config::RelayCallRelayConfig;

const DEFAULT_MAX_BLOB_BYTES: u64 = 104_857_600;
const DEFAULT_BLOB_CHUNK_BYTES: u32 = 1_048_576;
const DEFAULT_BLOB_UPLOAD_TTL_SECONDS: u64 = 86_400;
const DEFAULT_BLOB_TTL_SECONDS: u64 = 2_592_000;

#[derive(Clone, Debug, Parser, PartialEq, Eq)]
pub struct RelayCli {
    #[arg(short, long, default_value = "config.json")]
    pub config: PathBuf,
    #[arg(long)]
    pub local: bool,
}

impl RelayCli {
    pub fn parse_from<I, T>(items: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString> + Clone,
    {
        <Self as Parser>::parse_from(items)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelayConfig {
    pub listen: SocketAddr,
    pub public_endpoints: Vec<String>,
    pub database_path: PathBuf,
    pub descriptor_ttl: Duration,
    pub message_ttl: Duration,
    pub auth_max_ttl: Duration,
    pub max_body_bytes: usize,
    pub max_blob_bytes: u64,
    pub blob_chunk_bytes: u32,
    pub blob_upload_ttl: Duration,
    pub blob_ttl: Duration,
    pub max_fetch_messages: usize,
    pub max_mailbox_messages: usize,
    pub cleanup_interval: Duration,
    pub rate_limit_per_minute: u32,
    pub logs: RelayLogConfig,
    pub call_relay: RelayCallRelayConfig,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayLogConfig {
    pub level: String,
    pub format: RelayLogFormat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RelayLogFormat {
    Text,
    Json,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct RelayConfigDocument {
    listen: SocketAddr,
    public_endpoints: Vec<String>,
    storage: RelayStorageDocument,
    limits: RelayLimitsDocument,
    logs: RelayLogConfig,
    #[serde(default)]
    call_relay: RelayCallRelayConfig,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct RelayStorageDocument {
    database_path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct RelayLimitsDocument {
    descriptor_ttl_days: u64,
    message_ttl_hours: u64,
    auth_max_ttl_seconds: u64,
    max_body_bytes: usize,
    #[serde(default = "default_max_blob_bytes")]
    max_blob_bytes: u64,
    #[serde(default = "default_blob_chunk_bytes")]
    blob_chunk_bytes: u32,
    #[serde(default = "default_blob_upload_ttl_seconds")]
    blob_upload_ttl_seconds: u64,
    #[serde(default = "default_blob_ttl_seconds")]
    blob_ttl_seconds: u64,
    max_fetch_messages: usize,
    max_mailbox_messages: usize,
    cleanup_interval_seconds: u64,
    rate_limit_per_minute: u32,
}

impl RelayConfig {
    pub fn load_or_create(cli: RelayCli) -> Result<Self, String> {
        if cli.config.exists() {
            return Self::from_config_file(&cli.config);
        }

        let config = if cli.local {
            Self::local_default()
        } else {
            Self::public_default_with_generated_port()?
        };
        config.write_config_file(&cli.config)?;

        Ok(config)
    }

    pub fn from_config_file(path: impl AsRef<Path>) -> Result<Self, String> {
        let bytes = fs::read(path.as_ref())
            .map_err(|error| format!("failed to read relay config file: {error}"))?;
        let document = serde_json::from_slice::<RelayConfigDocument>(&bytes)
            .map_err(|error| format!("invalid relay config json: {error}"))?;

        Self::from_document(document)
    }

    pub fn local_default() -> Self {
        let listen = local_listen_addr();

        Self {
            listen,
            public_endpoints: vec![format!("http://{listen}")],
            database_path: PathBuf::from("./data/hognet-relay.sqlite3"),
            descriptor_ttl: Duration::from_secs(30 * 86_400),
            message_ttl: Duration::from_secs(168 * 3_600),
            auth_max_ttl: Duration::from_secs(120),
            max_body_bytes: 262_144,
            max_blob_bytes: DEFAULT_MAX_BLOB_BYTES,
            blob_chunk_bytes: DEFAULT_BLOB_CHUNK_BYTES,
            blob_upload_ttl: Duration::from_secs(DEFAULT_BLOB_UPLOAD_TTL_SECONDS),
            blob_ttl: Duration::from_secs(DEFAULT_BLOB_TTL_SECONDS),
            max_fetch_messages: 500,
            max_mailbox_messages: 10_000,
            cleanup_interval: Duration::from_secs(300),
            rate_limit_per_minute: 120,
            logs: RelayLogConfig::default(),
            call_relay: RelayCallRelayConfig::default(),
        }
    }

    pub fn with_database_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.database_path = path.into();
        self
    }

    pub fn validate(&self) -> Result<(), String> {
        self.call_relay.validate()
    }

    pub fn effective_public_endpoints(&self, bind_addr: SocketAddr) -> Vec<String> {
        if self.public_endpoints.is_empty() {
            vec![auto_public_endpoint(bind_addr)]
        } else {
            self.public_endpoints.clone()
        }
    }

    fn public_default_with_generated_port() -> Result<Self, String> {
        let listen = choose_available_public_listen()?;

        Ok(Self {
            listen,
            public_endpoints: vec![auto_public_endpoint(listen)],
            database_path: PathBuf::from("./data/hognet-relay.sqlite3"),
            descriptor_ttl: Duration::from_secs(30 * 86_400),
            message_ttl: Duration::from_secs(168 * 3_600),
            auth_max_ttl: Duration::from_secs(120),
            max_body_bytes: 262_144,
            max_blob_bytes: DEFAULT_MAX_BLOB_BYTES,
            blob_chunk_bytes: DEFAULT_BLOB_CHUNK_BYTES,
            blob_upload_ttl: Duration::from_secs(DEFAULT_BLOB_UPLOAD_TTL_SECONDS),
            blob_ttl: Duration::from_secs(DEFAULT_BLOB_TTL_SECONDS),
            max_fetch_messages: 500,
            max_mailbox_messages: 10_000,
            cleanup_interval: Duration::from_secs(300),
            rate_limit_per_minute: 120,
            logs: RelayLogConfig::default(),
            call_relay: RelayCallRelayConfig::default(),
        })
    }

    fn from_document(document: RelayConfigDocument) -> Result<Self, String> {
        if document.public_endpoints.is_empty() {
            return Err("relay config public_endpoints must not be empty".to_owned());
        }

        let config = Self {
            listen: document.listen,
            public_endpoints: document.public_endpoints,
            database_path: document.storage.database_path,
            descriptor_ttl: duration_from_units(
                document.limits.descriptor_ttl_days,
                86_400,
                "descriptor_ttl_days",
            )?,
            message_ttl: duration_from_units(
                document.limits.message_ttl_hours,
                3_600,
                "message_ttl_hours",
            )?,
            auth_max_ttl: Duration::from_secs(document.limits.auth_max_ttl_seconds),
            max_body_bytes: document.limits.max_body_bytes,
            max_blob_bytes: document.limits.max_blob_bytes,
            blob_chunk_bytes: document.limits.blob_chunk_bytes,
            blob_upload_ttl: Duration::from_secs(document.limits.blob_upload_ttl_seconds),
            blob_ttl: Duration::from_secs(document.limits.blob_ttl_seconds),
            max_fetch_messages: document.limits.max_fetch_messages,
            max_mailbox_messages: document.limits.max_mailbox_messages,
            cleanup_interval: Duration::from_secs(document.limits.cleanup_interval_seconds),
            rate_limit_per_minute: document.limits.rate_limit_per_minute,
            logs: document.logs,
            call_relay: document.call_relay,
        };
        config.validate()?;

        Ok(config)
    }

    fn write_config_file(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            fs::create_dir_all(parent)
                .map_err(|error| format!("failed to create relay config directory: {error}"))?;
        }

        let json = serde_json::to_string_pretty(&self.to_document())
            .map_err(|error| format!("failed to serialize relay config: {error}"))?;
        fs::write(path, format!("{json}\n"))
            .map_err(|error| format!("failed to write relay config file: {error}"))
    }

    fn to_document(&self) -> RelayConfigDocument {
        RelayConfigDocument {
            listen: self.listen,
            public_endpoints: self.public_endpoints.clone(),
            storage: RelayStorageDocument {
                database_path: self.database_path.clone(),
            },
            limits: RelayLimitsDocument {
                descriptor_ttl_days: self.descriptor_ttl.as_secs() / 86_400,
                message_ttl_hours: self.message_ttl.as_secs() / 3_600,
                auth_max_ttl_seconds: self.auth_max_ttl.as_secs(),
                max_body_bytes: self.max_body_bytes,
                max_blob_bytes: self.max_blob_bytes,
                blob_chunk_bytes: self.blob_chunk_bytes,
                blob_upload_ttl_seconds: self.blob_upload_ttl.as_secs(),
                blob_ttl_seconds: self.blob_ttl.as_secs(),
                max_fetch_messages: self.max_fetch_messages,
                max_mailbox_messages: self.max_mailbox_messages,
                cleanup_interval_seconds: self.cleanup_interval.as_secs(),
                rate_limit_per_minute: self.rate_limit_per_minute,
            },
            logs: self.logs.clone(),
            call_relay: self.call_relay.clone(),
        }
    }

    pub fn blob_limits(&self) -> crate::blob_store::BlobStoreLimits {
        crate::blob_store::BlobStoreLimits {
            max_blob_bytes: self.max_blob_bytes,
            chunk_bytes: self.blob_chunk_bytes,
            upload_ttl: self.blob_upload_ttl,
            blob_ttl: self.blob_ttl,
        }
    }
}

fn default_max_blob_bytes() -> u64 {
    DEFAULT_MAX_BLOB_BYTES
}

fn default_blob_chunk_bytes() -> u32 {
    DEFAULT_BLOB_CHUNK_BYTES
}

fn default_blob_upload_ttl_seconds() -> u64 {
    DEFAULT_BLOB_UPLOAD_TTL_SECONDS
}

fn default_blob_ttl_seconds() -> u64 {
    DEFAULT_BLOB_TTL_SECONDS
}

impl RelayLogConfig {
    pub fn filter_directive(&self) -> String {
        if self.level.contains('=') || self.level.contains(',') {
            self.level.clone()
        } else {
            format!("hognet_relay={0},tower_http={0}", self.level)
        }
    }
}

impl Default for RelayLogConfig {
    fn default() -> Self {
        Self {
            level: "info".to_owned(),
            format: RelayLogFormat::Text,
        }
    }
}

pub fn auto_public_endpoint(bind_addr: SocketAddr) -> String {
    let port = bind_addr.port();
    let host = if bind_addr.ip().is_unspecified() {
        detect_local_ip()
    } else {
        bind_addr.ip()
    };

    format!("http://{}:{port}", endpoint_host(host))
}

fn choose_available_public_listen() -> Result<SocketAddr, String> {
    TcpListener::bind(public_auto_port_addr())
        .and_then(|listener| listener.local_addr())
        .map_err(|error| format!("failed to choose relay listen port: {error}"))
}

fn local_listen_addr() -> SocketAddr {
    "127.0.0.1:8984"
        .parse()
        .expect("static local relay address")
}

fn public_auto_port_addr() -> SocketAddr {
    SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))
}

fn duration_from_units(units: u64, seconds_per_unit: u64, key: &str) -> Result<Duration, String> {
    let seconds = units
        .checked_mul(seconds_per_unit)
        .ok_or_else(|| format!("invalid {key}: duration is too large"))?;

    Ok(Duration::from_secs(seconds))
}

fn detect_local_ip() -> IpAddr {
    std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|socket| {
            socket.connect((Ipv4Addr::new(8, 8, 8, 8), 80))?;
            socket.local_addr()
        })
        .map(|addr| addr.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
}

fn endpoint_host(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(ip) => ip.to_string(),
        IpAddr::V6(ip) => format!("[{ip}]"),
    }
}
