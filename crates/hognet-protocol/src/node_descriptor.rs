use std::collections::{BTreeMap, BTreeSet};

use hognet_types::{EndpointId, NodeId, Timestamp};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};

use crate::string_enum::{self, StringEnum};

pub const MAX_NODE_ENDPOINTS_PER_DESCRIPTOR: usize = 16;
pub const MAX_NODE_DESCRIPTOR_BYTES: usize = 32 * 1024;
pub const MAX_NODE_CAPABILITIES_PER_DESCRIPTOR: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeTransport {
    Https,
    Quic,
    WebSocket,
    Tor,
    Unknown(String),
}

impl StringEnum for NodeTransport {
    fn as_str(&self) -> &str {
        match self {
            Self::Https => "https",
            Self::Quic => "quic",
            Self::WebSocket => "web_socket",
            Self::Tor => "tor",
            Self::Unknown(value) => value,
        }
    }

    fn from_string(value: String) -> Self {
        match value.as_str() {
            "https" => Self::Https,
            "quic" => Self::Quic,
            "web_socket" => Self::WebSocket,
            "tor" => Self::Tor,
            _ => Self::Unknown(value),
        }
    }
}

impl Serialize for NodeTransport {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        string_enum::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for NodeTransport {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        string_enum::deserialize(deserializer)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndpointMetadata {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeEndpoint {
    pub endpoint_id: EndpointId,
    pub transport: NodeTransport,
    pub address: String,
    pub priority: u16,
    pub declared_cost: u16,
    #[serde(default)]
    pub metadata: EndpointMetadata,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeServices {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_relay: Option<CallRelayService>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallRelayService {
    pub credential_endpoint_id: EndpointId,
    pub ice_servers: Vec<IceServerDescriptor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<CallRelayLimits>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IceServerDescriptor {
    pub kind: IceServerKind,
    pub urls: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IceServerKind {
    Stun,
    Turn,
    Turns,
    Unknown(String),
}

impl StringEnum for IceServerKind {
    fn as_str(&self) -> &str {
        match self {
            Self::Stun => "stun",
            Self::Turn => "turn",
            Self::Turns => "turns",
            Self::Unknown(value) => value,
        }
    }

    fn from_string(value: String) -> Self {
        match value.as_str() {
            "stun" => Self::Stun,
            "turn" => Self::Turn,
            "turns" => Self::Turns,
            _ => Self::Unknown(value),
        }
    }
}

impl Serialize for IceServerKind {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        string_enum::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for IceServerKind {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        string_enum::deserialize(deserializer)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallRelayLimits {
    pub max_bandwidth_bps_per_allocation: Option<u64>,
    pub max_relayed_call_seconds: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallRelayServiceValidationError {
    EmptyUrlList {
        kind: IceServerKind,
    },
    UrlSchemeMismatch {
        kind: IceServerKind,
        url: String,
        expected_prefix: &'static str,
    },
    EmptyUrlTarget {
        kind: IceServerKind,
        url: String,
        expected_prefix: &'static str,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeCapability {
    Mailbox,
    Rendezvous,
    BlobStore,
    RelayForward,
    P2pRendezvous,
    TrustedRepeater,
    CallRelay,
    CallSfu,
    VideoSfu,
    PushGateway,
    MailboxStream,
    Unknown(String),
}

impl StringEnum for NodeCapability {
    fn as_str(&self) -> &str {
        match self {
            Self::Mailbox => "mailbox",
            Self::Rendezvous => "rendezvous",
            Self::BlobStore => "blob_store",
            Self::RelayForward => "relay_forward",
            Self::P2pRendezvous => "p2p_rendezvous",
            Self::TrustedRepeater => "trusted_repeater",
            Self::CallRelay => "call_relay",
            Self::CallSfu => "call_sfu",
            Self::VideoSfu => "video_sfu",
            Self::PushGateway => "push_gateway",
            Self::MailboxStream => "mailbox_stream",
            Self::Unknown(value) => value,
        }
    }

    fn from_string(value: String) -> Self {
        match value.as_str() {
            "mailbox" => Self::Mailbox,
            "rendezvous" => Self::Rendezvous,
            "blob_store" => Self::BlobStore,
            "relay_forward" => Self::RelayForward,
            "p2p_rendezvous" => Self::P2pRendezvous,
            "trusted_repeater" => Self::TrustedRepeater,
            "call_relay" => Self::CallRelay,
            "call_sfu" => Self::CallSfu,
            "video_sfu" => Self::VideoSfu,
            "push_gateway" => Self::PushGateway,
            "mailbox_stream" => Self::MailboxStream,
            _ => Self::Unknown(value),
        }
    }
}

impl Serialize for NodeCapability {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        string_enum::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for NodeCapability {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        string_enum::deserialize(deserializer)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDescriptor {
    pub node_id: NodeId,
    pub public_key: Vec<u8>,
    pub endpoints: Vec<NodeEndpoint>,
    pub capabilities: BTreeSet<NodeCapability>,
    #[serde(default)]
    pub services: NodeServices,
    pub issued_at: Timestamp,
    pub expires_at: Timestamp,
    pub signature: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeDescriptorValidationError {
    TooManyEndpoints { actual: usize, max: usize },
    TooManyCapabilities { actual: usize, max: usize },
    EncodedPayloadTooLarge { actual: usize, max: usize },
}

#[derive(Clone, Debug, Serialize)]
struct NodeDescriptorSigningPayload<'a> {
    domain: &'static str,
    node_id: &'a NodeId,
    public_key: &'a [u8],
    endpoints: &'a [NodeEndpoint],
    capabilities: &'a [&'a str],
    services: &'a NodeServices,
    issued_at: Timestamp,
    expires_at: Timestamp,
}

#[derive(Clone, Debug, Serialize)]
struct LegacyNodeDescriptorSigningPayload<'a> {
    domain: &'static str,
    node_id: &'a NodeId,
    public_key: &'a [u8],
    endpoints: &'a [NodeEndpoint],
    capabilities: &'a [&'a str],
    issued_at: Timestamp,
    expires_at: Timestamp,
}

#[derive(Clone, Debug, Serialize)]
struct NodeDescriptorHashPayload<'a> {
    node_id: &'a NodeId,
    public_key: &'a [u8],
    endpoints: &'a [NodeEndpoint],
    capabilities: &'a [&'a str],
    services: &'a NodeServices,
    issued_at: Timestamp,
    expires_at: Timestamp,
    signature: &'a [u8],
}

#[derive(Clone, Debug, Serialize)]
struct LegacyNodeDescriptorHashPayload<'a> {
    node_id: &'a NodeId,
    public_key: &'a [u8],
    endpoints: &'a [NodeEndpoint],
    capabilities: &'a [&'a str],
    issued_at: Timestamp,
    expires_at: Timestamp,
    signature: &'a [u8],
}

impl NodeDescriptor {
    pub fn validate_bounds(&self) -> Result<(), NodeDescriptorValidationError> {
        if self.endpoints.len() > MAX_NODE_ENDPOINTS_PER_DESCRIPTOR {
            return Err(NodeDescriptorValidationError::TooManyEndpoints {
                actual: self.endpoints.len(),
                max: MAX_NODE_ENDPOINTS_PER_DESCRIPTOR,
            });
        }

        if self.capabilities.len() > MAX_NODE_CAPABILITIES_PER_DESCRIPTOR {
            return Err(NodeDescriptorValidationError::TooManyCapabilities {
                actual: self.capabilities.len(),
                max: MAX_NODE_CAPABILITIES_PER_DESCRIPTOR,
            });
        }

        let encoded_len = serde_json::to_vec(self)
            .expect("node descriptor is serializable")
            .len();
        if encoded_len > MAX_NODE_DESCRIPTOR_BYTES {
            return Err(NodeDescriptorValidationError::EncodedPayloadTooLarge {
                actual: encoded_len,
                max: MAX_NODE_DESCRIPTOR_BYTES,
            });
        }

        Ok(())
    }

    pub fn signing_bytes(&self) -> Vec<u8> {
        let endpoints = sorted_endpoints(&self.endpoints);
        let capabilities = sorted_capability_strings(&self.capabilities);

        let payload = NodeDescriptorSigningPayload {
            domain: "hognet-node-descriptor-v1",
            node_id: &self.node_id,
            public_key: &self.public_key,
            endpoints: &endpoints,
            capabilities: &capabilities,
            services: &self.services,
            issued_at: self.issued_at,
            expires_at: self.expires_at,
        };

        serde_json::to_vec(&payload).expect("node descriptor signing payload is serializable")
    }

    pub fn legacy_signing_bytes_without_services(&self) -> Vec<u8> {
        let endpoints = sorted_endpoints(&self.endpoints);
        let capabilities = sorted_capability_strings(&self.capabilities);

        let payload = LegacyNodeDescriptorSigningPayload {
            domain: "hognet-node-descriptor-v1",
            node_id: &self.node_id,
            public_key: &self.public_key,
            endpoints: &endpoints,
            capabilities: &capabilities,
            issued_at: self.issued_at,
            expires_at: self.expires_at,
        };

        serde_json::to_vec(&payload)
            .expect("legacy node descriptor signing payload is serializable")
    }

    pub fn descriptor_hash(&self) -> [u8; 32] {
        let endpoints = sorted_endpoints(&self.endpoints);
        let capabilities = sorted_capability_strings(&self.capabilities);
        let payload = NodeDescriptorHashPayload {
            node_id: &self.node_id,
            public_key: &self.public_key,
            endpoints: &endpoints,
            capabilities: &capabilities,
            services: &self.services,
            issued_at: self.issued_at,
            expires_at: self.expires_at,
            signature: &self.signature,
        };
        let bytes =
            serde_json::to_vec(&payload).expect("node descriptor hash payload is serializable");

        Sha256::digest(bytes).into()
    }

    pub fn legacy_descriptor_hash_without_services(&self) -> [u8; 32] {
        let endpoints = sorted_endpoints(&self.endpoints);
        let capabilities = sorted_capability_strings(&self.capabilities);
        let payload = LegacyNodeDescriptorHashPayload {
            node_id: &self.node_id,
            public_key: &self.public_key,
            endpoints: &endpoints,
            capabilities: &capabilities,
            issued_at: self.issued_at,
            expires_at: self.expires_at,
            signature: &self.signature,
        };
        let bytes = serde_json::to_vec(&payload)
            .expect("legacy node descriptor hash payload is serializable");

        Sha256::digest(bytes).into()
    }

    pub fn supports(&self, capability: NodeCapability) -> bool {
        if matches!(capability, NodeCapability::Unknown(_)) {
            return false;
        }

        self.capabilities.contains(&capability)
    }

    pub fn call_relay_service_is_usable(&self) -> bool {
        if !self.supports(NodeCapability::CallRelay) {
            return false;
        }

        let Some(service) = &self.services.call_relay else {
            return false;
        };

        let Some(endpoint) = self.endpoint_by_id(&service.credential_endpoint_id) else {
            return false;
        };

        matches!(endpoint.transport, NodeTransport::Https)
            && service.validate_ice_servers().is_ok()
            && service.has_usable_turn_url()
    }

    pub fn endpoint_by_id(&self, endpoint_id: &EndpointId) -> Option<&NodeEndpoint> {
        self.endpoints
            .iter()
            .find(|endpoint| endpoint.endpoint_id == *endpoint_id)
    }
}

impl CallRelayService {
    pub fn has_usable_turn_url(&self) -> bool {
        self.ice_servers.iter().any(|server| match server.kind {
            IceServerKind::Turn => server
                .urls
                .iter()
                .any(|url| ice_url_has_target(url, "turn:")),
            IceServerKind::Turns => server
                .urls
                .iter()
                .any(|url| ice_url_has_target(url, "turns:")),
            IceServerKind::Stun | IceServerKind::Unknown(_) => false,
        })
    }

    pub fn validate_ice_servers(&self) -> Result<(), CallRelayServiceValidationError> {
        for server in &self.ice_servers {
            match &server.kind {
                IceServerKind::Stun => {
                    validate_known_ice_server_urls(&server.kind, "stun:", &server.urls)?
                }
                IceServerKind::Turn => {
                    validate_known_ice_server_urls(&server.kind, "turn:", &server.urls)?
                }
                IceServerKind::Turns => {
                    validate_known_ice_server_urls(&server.kind, "turns:", &server.urls)?
                }
                IceServerKind::Unknown(_) => {}
            }
        }

        Ok(())
    }
}

fn sorted_endpoints(endpoints: &[NodeEndpoint]) -> Vec<NodeEndpoint> {
    let mut endpoints = endpoints.to_vec();
    endpoints.sort_by(|left, right| {
        left.endpoint_id
            .cmp(&right.endpoint_id)
            .then(left.transport.as_str().cmp(right.transport.as_str()))
            .then(left.address.cmp(&right.address))
            .then(left.priority.cmp(&right.priority))
            .then(left.declared_cost.cmp(&right.declared_cost))
            .then(left.metadata.values.cmp(&right.metadata.values))
    });

    endpoints
}

fn sorted_capability_strings(capabilities: &BTreeSet<NodeCapability>) -> Vec<&str> {
    let mut capabilities = capabilities
        .iter()
        .map(NodeCapability::as_str)
        .collect::<Vec<_>>();
    capabilities.sort_unstable();

    capabilities
}

fn validate_known_ice_server_urls(
    kind: &IceServerKind,
    expected_prefix: &'static str,
    urls: &[String],
) -> Result<(), CallRelayServiceValidationError> {
    if urls.is_empty() {
        return Err(CallRelayServiceValidationError::EmptyUrlList { kind: kind.clone() });
    }

    for url in urls {
        if !url.starts_with(expected_prefix) {
            return Err(CallRelayServiceValidationError::UrlSchemeMismatch {
                kind: kind.clone(),
                url: url.clone(),
                expected_prefix,
            });
        }
        if !ice_url_has_target(url, expected_prefix) {
            return Err(CallRelayServiceValidationError::EmptyUrlTarget {
                kind: kind.clone(),
                url: url.clone(),
                expected_prefix,
            });
        }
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
