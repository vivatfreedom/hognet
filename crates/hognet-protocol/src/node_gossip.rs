use hognet_types::{MessageId, NodeId, Timestamp};
use serde::{Deserialize, Serialize};

use crate::NodeDescriptor;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDescriptorDigestEntry {
    pub node_id: NodeId,
    pub descriptor_hash: [u8; 32],
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDescriptorDigest {
    pub digest_id: MessageId,
    pub entries: Vec<NodeDescriptorDigestEntry>,
    pub generated_at: Timestamp,
    pub remaining_hops: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDescriptorRequest {
    pub request_id: MessageId,
    pub descriptor_hashes: Vec<[u8; 32]>,
    pub requested_at: Timestamp,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDescriptorBundle {
    pub bundle_id: MessageId,
    pub descriptors: Vec<NodeDescriptor>,
    pub generated_at: Timestamp,
    pub remaining_hops: u8,
}
