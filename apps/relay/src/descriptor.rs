use std::{
    collections::BTreeSet,
    fmt,
    sync::{Arc, Mutex},
    time::Duration,
};

use hognet_crypto::{SigningKeypair, sign};
use hognet_identity::derive_node_id;
use hognet_protocol::{
    CallRelayLimits, CallRelayService, EndpointMetadata, IceServerDescriptor, NodeCapability,
    NodeDescriptor, NodeEndpoint, NodeServices, NodeTransport, RelayDescriptor, Versioned,
};
use hognet_types::{EndpointId, Timestamp};
use sha2::{Digest, Sha256};

use crate::{call_relay::config::RelayCallRelayConfig, identity};

#[derive(Clone)]
pub struct RelayDescriptorManager {
    inner: Arc<Mutex<RelayDescriptorState>>,
}

#[derive(Clone)]
struct RelayDescriptorState {
    keypair: SigningKeypair,
    public_endpoints: Vec<String>,
    capabilities: Vec<String>,
    call_relay: RelayCallRelayConfig,
    descriptor_ttl: Duration,
    generated_at: Timestamp,
    descriptor: Versioned<RelayDescriptor>,
    node_descriptor: Versioned<NodeDescriptor>,
    mode: RelayDescriptorMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RelayDescriptorMode {
    Rotating,
    Fixed,
}

impl RelayDescriptorManager {
    pub fn new(
        keypair: SigningKeypair,
        public_endpoints: Vec<String>,
        capabilities: Vec<String>,
        call_relay: RelayCallRelayConfig,
        descriptor_ttl: Duration,
        generated_at: Timestamp,
    ) -> Self {
        let descriptor_ttl = normalize_descriptor_ttl(descriptor_ttl);
        let (descriptor, node_descriptor) = signed_descriptors(
            &keypair,
            &public_endpoints,
            &capabilities,
            &call_relay,
            descriptor_ttl,
            generated_at,
        );

        Self {
            inner: Arc::new(Mutex::new(RelayDescriptorState {
                keypair,
                public_endpoints,
                capabilities,
                call_relay,
                descriptor_ttl,
                generated_at,
                descriptor,
                node_descriptor,
                mode: RelayDescriptorMode::Rotating,
            })),
        }
    }

    pub fn fixed(
        keypair: SigningKeypair,
        public_endpoints: Vec<String>,
        capabilities: Vec<String>,
        call_relay: RelayCallRelayConfig,
        expires_at: Timestamp,
    ) -> Self {
        let descriptor = identity::descriptor_from_keypair(
            &keypair,
            public_endpoints.clone(),
            expires_at,
            capabilities.clone(),
        );
        let node_descriptor = signed_node_descriptor(
            &keypair,
            &public_endpoints,
            &capabilities,
            &call_relay,
            Timestamp(0),
            expires_at,
        );

        Self {
            inner: Arc::new(Mutex::new(RelayDescriptorState {
                keypair,
                public_endpoints,
                capabilities,
                call_relay,
                descriptor_ttl: Duration::ZERO,
                generated_at: Timestamp(0),
                descriptor,
                node_descriptor,
                mode: RelayDescriptorMode::Fixed,
            })),
        }
    }

    pub fn current(&self, now: Timestamp) -> Versioned<RelayDescriptor> {
        let mut state = self
            .inner
            .lock()
            .expect("relay descriptor manager lock is not poisoned");

        if state.mode == RelayDescriptorMode::Rotating
            && should_refresh(
                state.generated_at,
                state.descriptor.payload.expires_at,
                state.descriptor_ttl,
                now,
            )
        {
            let (descriptor, node_descriptor) = signed_descriptors(
                &state.keypair,
                &state.public_endpoints,
                &state.capabilities,
                &state.call_relay,
                state.descriptor_ttl,
                now,
            );
            state.generated_at = now;
            state.descriptor = descriptor;
            state.node_descriptor = node_descriptor;
        }

        state.descriptor.clone()
    }

    pub fn current_node(&self, now: Timestamp) -> Versioned<NodeDescriptor> {
        let mut state = self
            .inner
            .lock()
            .expect("relay descriptor manager lock is not poisoned");

        if state.mode == RelayDescriptorMode::Rotating
            && should_refresh(
                state.generated_at,
                state.node_descriptor.payload.expires_at,
                state.descriptor_ttl,
                now,
            )
        {
            let (descriptor, node_descriptor) = signed_descriptors(
                &state.keypair,
                &state.public_endpoints,
                &state.capabilities,
                &state.call_relay,
                state.descriptor_ttl,
                now,
            );
            state.generated_at = now;
            state.descriptor = descriptor;
            state.node_descriptor = node_descriptor;
        }

        state.node_descriptor.clone()
    }
}

impl fmt::Debug for RelayDescriptorManager {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self
            .inner
            .lock()
            .expect("relay descriptor manager lock is not poisoned");

        formatter
            .debug_struct("RelayDescriptorManager")
            .field("public_endpoints", &state.public_endpoints)
            .field("capabilities", &state.capabilities)
            .field("mode", &state.mode)
            .field("descriptor_ttl", &state.descriptor_ttl)
            .field("generated_at", &state.generated_at)
            .field("relay_id", &state.descriptor.payload.relay_id)
            .field("expires_at", &state.descriptor.payload.expires_at)
            .finish()
    }
}

fn signed_descriptors(
    keypair: &SigningKeypair,
    public_endpoints: &[String],
    capabilities: &[String],
    call_relay: &RelayCallRelayConfig,
    descriptor_ttl: Duration,
    generated_at: Timestamp,
) -> (Versioned<RelayDescriptor>, Versioned<NodeDescriptor>) {
    let expires_at = timestamp_after(generated_at, descriptor_ttl);
    let relay_descriptor = identity::descriptor_from_keypair(
        keypair,
        public_endpoints.to_vec(),
        expires_at,
        capabilities.to_vec(),
    );
    let node_descriptor = signed_node_descriptor(
        keypair,
        public_endpoints,
        capabilities,
        call_relay,
        generated_at,
        expires_at,
    );

    (relay_descriptor, node_descriptor)
}

fn signed_node_descriptor(
    keypair: &SigningKeypair,
    public_endpoints: &[String],
    capabilities: &[String],
    call_relay: &RelayCallRelayConfig,
    issued_at: Timestamp,
    expires_at: Timestamp,
) -> Versioned<NodeDescriptor> {
    let public_key = keypair.public_key().0.to_vec();
    let endpoints: Vec<NodeEndpoint> = public_endpoints
        .iter()
        .map(|endpoint| NodeEndpoint {
            endpoint_id: endpoint_id(endpoint),
            transport: NodeTransport::Https,
            address: endpoint.clone(),
            priority: 0,
            declared_cost: 0,
            metadata: EndpointMetadata::default(),
        })
        .collect();
    let mut capabilities = node_capabilities(capabilities);
    let services = node_services(call_relay, &endpoints);
    if services.call_relay.is_some() {
        capabilities.insert(NodeCapability::CallRelay);
    }
    let mut descriptor = NodeDescriptor {
        node_id: derive_node_id(&public_key),
        public_key,
        endpoints,
        capabilities,
        services,
        issued_at,
        expires_at,
        signature: Vec::new(),
    };
    descriptor.signature = sign(keypair, &descriptor.signing_bytes()).0.to_vec();

    Versioned::current(descriptor)
}

fn node_services(call_relay: &RelayCallRelayConfig, endpoints: &[NodeEndpoint]) -> NodeServices {
    if !call_relay.enabled {
        return NodeServices::default();
    }
    if call_relay.validate().is_err() {
        return NodeServices::default();
    }

    let Some(credential_endpoint) = endpoints
        .iter()
        .find(|endpoint| endpoint.transport == NodeTransport::Https)
    else {
        return NodeServices::default();
    };

    NodeServices {
        call_relay: Some(CallRelayService {
            credential_endpoint_id: credential_endpoint.endpoint_id.clone(),
            ice_servers: call_relay
                .active_ice_servers()
                .iter()
                .map(|server| IceServerDescriptor {
                    kind: server.kind.clone(),
                    urls: server.urls.clone(),
                })
                .collect(),
            limits: call_relay_limits(call_relay),
        }),
    }
}

fn call_relay_limits(call_relay: &RelayCallRelayConfig) -> Option<CallRelayLimits> {
    if call_relay.mode != crate::call_relay::config::CallRelayMode::Embedded {
        return None;
    }

    Some(CallRelayLimits {
        max_bandwidth_bps_per_allocation: Some(
            call_relay.embedded.max_bandwidth_bps_per_allocation,
        ),
        max_relayed_call_seconds: Some(call_relay.embedded.max_relayed_call_seconds),
    })
}

fn node_capabilities(capabilities: &[String]) -> BTreeSet<NodeCapability> {
    capabilities
        .iter()
        .map(|capability| match capability.as_str() {
            "mailbox" => NodeCapability::Mailbox,
            "mailbox-stream" | "mailbox_stream" => NodeCapability::MailboxStream,
            "rendezvous" => NodeCapability::Rendezvous,
            "relay-forward" => NodeCapability::RelayForward,
            "blob-store" => NodeCapability::BlobStore,
            _ => NodeCapability::Unknown(capability.clone()),
        })
        .collect()
}

fn endpoint_id(endpoint: &str) -> EndpointId {
    let digest = Sha256::digest(endpoint.as_bytes());

    EndpointId(format!("endpoint:relay:{}", &hex::encode(digest)[..16]))
}

fn should_refresh(
    generated_at: Timestamp,
    expires_at: Timestamp,
    descriptor_ttl: Duration,
    now: Timestamp,
) -> bool {
    let refresh_at = timestamp_after(generated_at, refresh_delay(descriptor_ttl));

    now.0 >= refresh_at.0 || now.0 >= expires_at.0
}

fn refresh_delay(descriptor_ttl: Duration) -> Duration {
    let delay_millis = (descriptor_ttl.as_millis() / 2).max(1);
    let delay_millis = u64::try_from(delay_millis).unwrap_or(u64::MAX);

    Duration::from_millis(delay_millis)
}

fn normalize_descriptor_ttl(descriptor_ttl: Duration) -> Duration {
    descriptor_ttl.max(Duration::from_millis(1))
}

fn timestamp_after(timestamp: Timestamp, duration: Duration) -> Timestamp {
    let millis = i64::try_from(duration.as_millis()).unwrap_or(i64::MAX);

    Timestamp(timestamp.0.saturating_add(millis))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use hognet_crypto::{Ed25519PublicKey, SignatureBytes, generate_signing_keypair, verify};
    use hognet_types::Timestamp;

    use crate::call_relay::config::RelayCallRelayConfig;

    use super::RelayDescriptorManager;

    #[test]
    fn descriptor_manager_refreshes_after_half_ttl_with_same_identity() {
        let keypair = generate_signing_keypair();
        let manager = RelayDescriptorManager::new(
            keypair,
            vec!["https://relay.example".to_owned()],
            vec![
                "relay-forward".to_owned(),
                "rendezvous".to_owned(),
                "mailbox".to_owned(),
            ],
            RelayCallRelayConfig::default(),
            Duration::from_millis(1_000),
            Timestamp(10_000),
        );

        let first = manager.current(Timestamp(10_000));
        let before_threshold = manager.current(Timestamp(10_499));
        let refreshed = manager.current(Timestamp(10_500));

        assert_eq!(before_threshold, first);
        assert_eq!(refreshed.payload.relay_id, first.payload.relay_id);
        assert_eq!(refreshed.payload.public_key, first.payload.public_key);
        assert_eq!(refreshed.payload.endpoints, first.payload.endpoints);
        assert_eq!(refreshed.payload.capabilities, first.payload.capabilities);
        assert_eq!(first.payload.expires_at, Timestamp(11_000));
        assert_eq!(refreshed.payload.expires_at, Timestamp(11_500));
        assert_ne!(refreshed.payload.signature, first.payload.signature);
        assert_valid_signature(&refreshed.payload);
    }

    #[test]
    fn descriptor_manager_refreshes_expired_descriptor_even_before_half_ttl() {
        let keypair = generate_signing_keypair();
        let manager = RelayDescriptorManager::new(
            keypair,
            vec!["https://relay.example".to_owned()],
            vec!["relay-forward".to_owned()],
            RelayCallRelayConfig::default(),
            Duration::from_millis(1),
            Timestamp(20_000),
        );

        let first = manager.current(Timestamp(20_000));
        let refreshed = manager.current(Timestamp(20_001));

        assert_eq!(first.payload.expires_at, Timestamp(20_001));
        assert_eq!(refreshed.payload.relay_id, first.payload.relay_id);
        assert_eq!(refreshed.payload.expires_at, Timestamp(20_002));
        assert_valid_signature(&refreshed.payload);
    }

    #[test]
    fn descriptor_manager_saturates_expiry_timestamp() {
        let keypair = generate_signing_keypair();
        let manager = RelayDescriptorManager::new(
            keypair,
            vec!["https://relay.example".to_owned()],
            vec!["relay-forward".to_owned()],
            RelayCallRelayConfig::default(),
            Duration::from_millis(10),
            Timestamp(i64::MAX - 5),
        );

        let descriptor = manager.current(Timestamp(i64::MAX - 5));

        assert_eq!(descriptor.payload.expires_at, Timestamp(i64::MAX));
        assert_valid_signature(&descriptor.payload);
    }

    #[test]
    fn descriptor_manager_clamps_zero_ttl_to_one_millisecond() {
        let keypair = generate_signing_keypair();
        let manager = RelayDescriptorManager::new(
            keypair,
            vec!["https://relay.example".to_owned()],
            vec!["relay-forward".to_owned()],
            RelayCallRelayConfig::default(),
            Duration::ZERO,
            Timestamp(30_000),
        );

        let descriptor = manager.current(Timestamp(30_000));

        assert_eq!(descriptor.payload.expires_at, Timestamp(30_001));
        assert_valid_signature(&descriptor.payload);
    }

    #[test]
    fn descriptor_manager_preserves_unknown_capabilities_in_node_descriptor() {
        let keypair = generate_signing_keypair();
        let manager = RelayDescriptorManager::new(
            keypair,
            vec!["https://relay.example".to_owned()],
            vec!["relay-forward".to_owned(), "future-capability".to_owned()],
            RelayCallRelayConfig::default(),
            Duration::from_millis(1_000),
            Timestamp(40_000),
        );

        let descriptor = manager.current_node(Timestamp(40_000));

        assert!(
            descriptor
                .payload
                .capabilities
                .contains(&hognet_protocol::NodeCapability::RelayForward)
        );
        assert!(descriptor.payload.capabilities.contains(
            &hognet_protocol::NodeCapability::Unknown("future-capability".to_owned())
        ));
    }

    fn assert_valid_signature(descriptor: &hognet_protocol::RelayDescriptor) {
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
}
