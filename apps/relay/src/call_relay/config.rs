use hognet_protocol::IceServerKind;
use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, SocketAddr};

const DEFAULT_CREDENTIAL_TTL_SECONDS: u32 = 600;
const DEFAULT_MAX_ALLOCATIONS: u32 = 1_000;
const DEFAULT_MAX_ALLOCATIONS_PER_USER: u32 = 4;
const DEFAULT_MAX_ALLOCATIONS_PER_SOURCE_IP: u32 = 64;
const DEFAULT_MAX_BANDWIDTH_BPS_PER_ALLOCATION: u64 = 256_000;
const DEFAULT_ALLOCATION_IDLE_TIMEOUT_SECONDS: u64 = 60;
const DEFAULT_MAX_RELAYED_CALL_SECONDS: u64 = 7_200;
const DEFAULT_SHARED_SECRET_ENV: &str = "HOGNET_TURN_SECRET";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallRelayMode {
    #[default]
    Embedded,
    Sidecar,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayCallRelayConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub mode: CallRelayMode,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub realm: String,
    #[serde(
        default = "default_credential_ttl_seconds",
        skip_serializing_if = "is_default_credential_ttl_seconds"
    )]
    pub credential_ttl_seconds: u32,
    #[serde(default, skip_serializing_if = "is_default")]
    pub embedded: EmbeddedCallRelayConfig,
    #[serde(default, skip_serializing_if = "is_default")]
    pub sidecar: SidecarCallRelayConfig,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbeddedCallRelayConfig {
    #[serde(default = "default_turn_listen")]
    pub listen_udp: SocketAddr,
    #[serde(default = "default_turn_listen")]
    pub listen_tcp: SocketAddr,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_udp: Option<SocketAddr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_tcp: Option<SocketAddr>,
    #[serde(default)]
    pub ice_servers: Vec<IceServerConfig>,
    #[serde(default = "default_max_allocations")]
    pub max_allocations: u32,
    #[serde(default = "default_max_allocations_per_user")]
    pub max_allocations_per_user: u32,
    #[serde(default = "default_max_allocations_per_source_ip")]
    pub max_allocations_per_source_ip: u32,
    #[serde(default = "default_max_bandwidth_bps_per_allocation")]
    pub max_bandwidth_bps_per_allocation: u64,
    #[serde(default = "default_allocation_idle_timeout_seconds")]
    pub allocation_idle_timeout_seconds: u64,
    #[serde(default = "default_max_relayed_call_seconds")]
    pub max_relayed_call_seconds: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SidecarCallRelayConfig {
    #[serde(default)]
    pub ice_servers: Vec<IceServerConfig>,
    #[serde(default)]
    pub auth: SidecarTurnAuth,
    #[serde(default = "default_shared_secret_env")]
    pub shared_secret_env: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IceServerConfig {
    pub kind: IceServerKind,
    pub urls: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidecarTurnAuth {
    #[default]
    SharedSecret,
}

impl RelayCallRelayConfig {
    pub fn validate(&self) -> Result<(), String> {
        if !self.enabled {
            return Ok(());
        }

        if self.realm.trim().is_empty() {
            return Err("call_relay.realm must not be empty when call relay is enabled".to_owned());
        }

        let ice_servers = match self.mode {
            CallRelayMode::Embedded => &self.embedded.ice_servers,
            CallRelayMode::Sidecar => &self.sidecar.ice_servers,
        };
        validate_ice_servers(ice_servers)?;

        if self.mode == CallRelayMode::Embedded {
            self.embedded.validate()?;
        }

        Ok(())
    }

    pub fn active_ice_servers(&self) -> &[IceServerConfig] {
        match self.mode {
            CallRelayMode::Embedded => &self.embedded.ice_servers,
            CallRelayMode::Sidecar => &self.sidecar.ice_servers,
        }
    }
}

impl Default for RelayCallRelayConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: CallRelayMode::Embedded,
            realm: String::new(),
            credential_ttl_seconds: DEFAULT_CREDENTIAL_TTL_SECONDS,
            embedded: EmbeddedCallRelayConfig::default(),
            sidecar: SidecarCallRelayConfig::default(),
        }
    }
}

impl Default for EmbeddedCallRelayConfig {
    fn default() -> Self {
        Self {
            listen_udp: default_turn_listen(),
            listen_tcp: default_turn_listen(),
            external_udp: None,
            external_tcp: None,
            ice_servers: Vec::new(),
            max_allocations: DEFAULT_MAX_ALLOCATIONS,
            max_allocations_per_user: DEFAULT_MAX_ALLOCATIONS_PER_USER,
            max_allocations_per_source_ip: DEFAULT_MAX_ALLOCATIONS_PER_SOURCE_IP,
            max_bandwidth_bps_per_allocation: DEFAULT_MAX_BANDWIDTH_BPS_PER_ALLOCATION,
            allocation_idle_timeout_seconds: DEFAULT_ALLOCATION_IDLE_TIMEOUT_SECONDS,
            max_relayed_call_seconds: DEFAULT_MAX_RELAYED_CALL_SECONDS,
        }
    }
}

impl Default for SidecarCallRelayConfig {
    fn default() -> Self {
        Self {
            ice_servers: Vec::new(),
            auth: SidecarTurnAuth::SharedSecret,
            shared_secret_env: default_shared_secret_env(),
        }
    }
}

impl EmbeddedCallRelayConfig {
    pub fn validate(&self) -> Result<(), String> {
        validate_external_address("external_udp", self.listen_udp, self.external_udp)?;
        validate_external_address("external_tcp", self.listen_tcp, self.external_tcp)
    }
}

fn validate_ice_servers(ice_servers: &[IceServerConfig]) -> Result<(), String> {
    let mut has_turn = false;

    for server in ice_servers {
        let expected_prefix = expected_url_prefix(&server.kind)?;
        if server.urls.is_empty() {
            return Err(format!(
                "call_relay.ice_servers entries for kind {} must include at least one URL",
                ice_kind_name(&server.kind)
            ));
        }

        for url in &server.urls {
            if server.kind == IceServerKind::Turns || url.starts_with("turns:") {
                return Err(
                    "call_relay does not support turns: URLs until TLS is enabled".to_owned(),
                );
            }
            if !url.starts_with(expected_prefix) {
                return Err(format!(
                    "call_relay ICE URL {url} does not match kind {}; expected {expected_prefix}",
                    ice_kind_name(&server.kind),
                ));
            }
            if !ice_url_has_target(url, expected_prefix) {
                return Err(format!(
                    "call_relay ICE URL {url} must include a non-empty target after {expected_prefix}",
                ));
            }
            if server.kind == IceServerKind::Turn {
                has_turn = true;
            }
        }
    }

    if !has_turn {
        return Err("call_relay enabled services require at least one turn: URL".to_owned());
    }

    Ok(())
}

fn validate_external_address(
    field_name: &str,
    listen: SocketAddr,
    external: Option<SocketAddr>,
) -> Result<(), String> {
    if let Some(external) = external {
        if external.ip().is_unspecified() {
            return Err(format!(
                "call_relay.embedded.{field_name} must not use an unspecified address"
            ));
        }
        if external.port() == 0 {
            return Err(format!(
                "call_relay.embedded.{field_name} must use a non-zero port"
            ));
        }
    }

    if listen.ip().is_unspecified() && external.is_none() {
        return Err(format!(
            "call_relay.embedded.{field_name} is required when the matching listener uses a wildcard address"
        ));
    }

    Ok(())
}

fn ice_url_has_target(url: &str, expected_prefix: &str) -> bool {
    let Some(rest) = url.strip_prefix(expected_prefix) else {
        return false;
    };
    let target = rest.split(['?', '#']).next().unwrap_or_default().trim();

    !target.is_empty() && !target.starts_with('/') && !target.chars().any(char::is_whitespace)
}

fn expected_url_prefix(kind: &IceServerKind) -> Result<&'static str, String> {
    match kind {
        IceServerKind::Stun => Ok("stun:"),
        IceServerKind::Turn => Ok("turn:"),
        IceServerKind::Turns => Ok("turns:"),
        IceServerKind::Unknown(value) => Err(format!(
            "call_relay ICE server kind {value} is not supported by this relay"
        )),
    }
}

fn ice_kind_name(kind: &IceServerKind) -> &str {
    match kind {
        IceServerKind::Stun => "stun",
        IceServerKind::Turn => "turn",
        IceServerKind::Turns => "turns",
        IceServerKind::Unknown(value) => value,
    }
}

fn default_turn_listen() -> SocketAddr {
    SocketAddr::from((Ipv4Addr::UNSPECIFIED, 3_478))
}

fn default_credential_ttl_seconds() -> u32 {
    DEFAULT_CREDENTIAL_TTL_SECONDS
}

fn default_max_allocations() -> u32 {
    DEFAULT_MAX_ALLOCATIONS
}

fn default_max_allocations_per_user() -> u32 {
    DEFAULT_MAX_ALLOCATIONS_PER_USER
}

fn default_max_allocations_per_source_ip() -> u32 {
    DEFAULT_MAX_ALLOCATIONS_PER_SOURCE_IP
}

fn default_max_bandwidth_bps_per_allocation() -> u64 {
    DEFAULT_MAX_BANDWIDTH_BPS_PER_ALLOCATION
}

fn default_allocation_idle_timeout_seconds() -> u64 {
    DEFAULT_ALLOCATION_IDLE_TIMEOUT_SECONDS
}

fn default_max_relayed_call_seconds() -> u64 {
    DEFAULT_MAX_RELAYED_CALL_SECONDS
}

fn default_shared_secret_env() -> String {
    DEFAULT_SHARED_SECRET_ENV.to_owned()
}

fn is_default<T>(value: &T) -> bool
where
    T: Default + PartialEq,
{
    value == &T::default()
}

fn is_default_credential_ttl_seconds(value: &u32) -> bool {
    *value == DEFAULT_CREDENTIAL_TTL_SECONDS
}
