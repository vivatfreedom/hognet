use std::collections::HashSet;

use hognet_crypto::{Ed25519PublicKey, SignatureBytes, verify};
use hognet_identity::derive_node_id;
use hognet_protocol::{
    EndpointMetadata, NodeCapability, NodeDescriptor, NodeEndpoint, NodeServices, NodeTransport,
    RelayDescriptor,
};
use hognet_types::{EndpointId, Timestamp};
use sha2::{Digest, Sha256};

use crate::HognetSdkError;

const MAX_FUTURE_ISSUED_AT_MILLIS: i64 = 5 * 60 * 1_000;

pub(crate) fn validate_node_descriptor(
    descriptor: &NodeDescriptor,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    descriptor
        .validate_bounds()
        .map_err(|_| HognetSdkError::InvalidNodeDescriptor)?;

    if descriptor.expires_at.0 <= now_millis {
        return Err(HognetSdkError::InvalidNodeDescriptor);
    }

    if descriptor.issued_at.0 > now_millis.saturating_add(MAX_FUTURE_ISSUED_AT_MILLIS) {
        return Err(HognetSdkError::InvalidNodeDescriptor);
    }

    if descriptor.node_id != derive_node_id(&descriptor.public_key) {
        return Err(HognetSdkError::InvalidNodeDescriptor);
    }

    let mut endpoint_ids = HashSet::new();
    for endpoint in &descriptor.endpoints {
        if !endpoint_ids.insert(&endpoint.endpoint_id) {
            return Err(HognetSdkError::InvalidNodeDescriptor);
        }
    }

    let public_key: [u8; 32] = descriptor
        .public_key
        .as_slice()
        .try_into()
        .map_err(|_| HognetSdkError::InvalidNodeDescriptor)?;
    let signature: [u8; 64] = descriptor
        .signature
        .as_slice()
        .try_into()
        .map_err(|_| HognetSdkError::InvalidNodeDescriptor)?;

    if verify(
        &Ed25519PublicKey(public_key),
        &descriptor.signing_bytes(),
        &SignatureBytes(signature),
    )
    .is_ok()
    {
        return Ok(());
    }

    if descriptor.services == NodeServices::default()
        && verify(
            &Ed25519PublicKey(public_key),
            &descriptor.legacy_signing_bytes_without_services(),
            &SignatureBytes(signature),
        )
        .is_ok()
    {
        return Ok(());
    }

    Err(HognetSdkError::InvalidNodeDescriptor)
}

pub(crate) fn descriptor_hash_matches(
    descriptor: &NodeDescriptor,
    descriptor_hash: [u8; 32],
) -> bool {
    descriptor.descriptor_hash() == descriptor_hash
        || (descriptor.services == NodeServices::default()
            && descriptor.legacy_descriptor_hash_without_services() == descriptor_hash)
}

pub(crate) fn relay_descriptor_to_node_descriptor(
    relay: &RelayDescriptor,
    imported_at: Timestamp,
) -> NodeDescriptor {
    NodeDescriptor {
        node_id: derive_node_id(&relay.public_key),
        public_key: relay.public_key.clone(),
        endpoints: relay
            .endpoints
            .iter()
            .map(|endpoint| NodeEndpoint {
                endpoint_id: stable_endpoint_id(endpoint),
                transport: NodeTransport::Https,
                address: endpoint.clone(),
                priority: 0,
                declared_cost: 0,
                metadata: EndpointMetadata::default(),
            })
            .collect(),
        capabilities: relay
            .capabilities
            .iter()
            .map(|capability| legacy_node_capability(capability))
            .collect(),
        services: NodeServices::default(),
        issued_at: imported_at,
        expires_at: relay.expires_at,
        signature: Vec::new(),
    }
}

fn stable_endpoint_id(endpoint: &str) -> EndpointId {
    let digest = Sha256::digest(endpoint.as_bytes());
    EndpointId(format!("endpoint:relay:{}", &hex::encode(digest)[..16]))
}

fn legacy_node_capability(capability: &str) -> NodeCapability {
    match capability {
        "mailbox" => NodeCapability::Mailbox,
        "rendezvous" => NodeCapability::Rendezvous,
        "relay-forward" => NodeCapability::RelayForward,
        "blob-store" => NodeCapability::BlobStore,
        _ => NodeCapability::Unknown(capability.to_owned()),
    }
}
