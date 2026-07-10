use std::collections::HashSet;

use hognet_protocol::{
    NodeDescriptor, NodeDescriptorBundle, NodeDescriptorDigest, NodeDescriptorDigestEntry,
    NodeDescriptorRequest,
};
use hognet_storage::{SqliteStorage, StoredNodeDescriptorSource};
use hognet_types::{MessageId, Timestamp, UserId};
use sha2::{Digest, Sha256};

use crate::{HognetSdkError, node_descriptor};

pub const DEFAULT_NODE_GOSSIP_HOPS: u8 = 4;
pub const MAX_NODE_GOSSIP_HOPS: u8 = 6;
pub const MAX_NODE_DESCRIPTOR_BUNDLE_DESCRIPTORS: usize = 20;
pub const MAX_NODE_DESCRIPTOR_REQUEST_HASHES: usize = MAX_NODE_DESCRIPTOR_BUNDLE_DESCRIPTORS;
#[allow(dead_code)]
pub(crate) const NODE_DESCRIPTOR_GOSSIP_PUBLISH_COOLDOWN_MILLIS: i64 = 10 * 60 * 1_000;

const GOSSIP_SEEN_LIFETIME_MILLIS: i64 = 24 * 60 * 60 * 1_000;
const NODE_DESCRIPTOR_REQUEST_LIFETIME_MILLIS: i64 = 5 * 60 * 1_000;

pub async fn build_node_descriptor_digest(
    storage: &SqliteStorage,
    now_millis: i64,
    remaining_hops: u8,
) -> Result<NodeDescriptorDigest, HognetSdkError> {
    let mut entries = Vec::new();
    for descriptor in storage.list_node_descriptors().await? {
        if descriptor.expires_at.0 <= now_millis {
            continue;
        }
        if node_descriptor::validate_node_descriptor(&descriptor, now_millis).is_err() {
            continue;
        }
        let descriptor_hash = descriptor.descriptor_hash();
        entries.push(NodeDescriptorDigestEntry {
            node_id: descriptor.node_id,
            descriptor_hash,
            expires_at: descriptor.expires_at,
        });
    }
    entries.sort_by(|left, right| {
        left.node_id
            .0
            .cmp(&right.node_id.0)
            .then(left.descriptor_hash.cmp(&right.descriptor_hash))
    });

    Ok(NodeDescriptorDigest {
        digest_id: digest_id("node-digest", now_millis, &entries),
        entries,
        generated_at: Timestamp(now_millis),
        remaining_hops: normalize_hops(remaining_hops),
    })
}

pub async fn handle_node_descriptor_digest(
    storage: &SqliteStorage,
    digest: NodeDescriptorDigest,
    received_from: &UserId,
    now_millis: i64,
) -> Result<Option<NodeDescriptorRequest>, HognetSdkError> {
    if !trusted_contact(storage, received_from).await?
        || digest.remaining_hops > MAX_NODE_GOSSIP_HOPS
    {
        return Ok(None);
    }

    let digest_seen_id = digest_seen_id(received_from, &digest);
    if storage
        .has_seen_node_gossip(&digest_seen_id, now_millis)
        .await?
    {
        return Ok(None);
    }
    record_seen(storage, digest_seen_id, now_millis).await?;

    let mut missing = Vec::new();
    let mut seen_hashes = HashSet::new();
    for entry in digest.entries {
        if entry.expires_at.0 <= now_millis || !seen_hashes.insert(entry.descriptor_hash) {
            continue;
        }
        if descriptor_hash_is_known(storage, &entry.node_id, entry.descriptor_hash).await? {
            continue;
        }
        missing.push(entry.descriptor_hash);
    }

    if missing.is_empty() {
        return Ok(None);
    }

    Ok(Some(NodeDescriptorRequest {
        request_id: request_id(&digest.digest_id, &missing, now_millis),
        descriptor_hashes: missing,
        requested_at: Timestamp(now_millis),
        expires_at: Timestamp(now_millis.saturating_add(NODE_DESCRIPTOR_REQUEST_LIFETIME_MILLIS)),
    }))
}

pub async fn handle_node_descriptor_request(
    storage: &SqliteStorage,
    request: NodeDescriptorRequest,
    received_from: &UserId,
    now_millis: i64,
) -> Result<Option<NodeDescriptorBundle>, HognetSdkError> {
    if !trusted_contact(storage, received_from).await? || request.expires_at.0 <= now_millis {
        return Ok(None);
    }

    let request_seen_id = request_seen_id(received_from, &request.request_id);
    if storage
        .has_seen_node_gossip(&request_seen_id, now_millis)
        .await?
    {
        return Ok(None);
    }
    record_seen(storage, request_seen_id, now_millis).await?;

    let requested_hashes = request
        .descriptor_hashes
        .into_iter()
        .take(MAX_NODE_DESCRIPTOR_REQUEST_HASHES)
        .collect();
    let bundle = build_node_descriptor_bundle(
        storage,
        requested_hashes,
        now_millis,
        DEFAULT_NODE_GOSSIP_HOPS,
    )
    .await?;

    Ok(Some(bundle))
}

pub async fn build_node_descriptor_bundle(
    storage: &SqliteStorage,
    requested_hashes: Vec<[u8; 32]>,
    now_millis: i64,
    remaining_hops: u8,
) -> Result<NodeDescriptorBundle, HognetSdkError> {
    let descriptors = storage.list_node_descriptors().await?;
    let mut bundle_descriptors = Vec::new();
    let mut included_hashes = HashSet::new();

    for requested_hash in requested_hashes {
        if !included_hashes.insert(requested_hash) {
            continue;
        }

        let Some(descriptor) = descriptors.iter().find(|descriptor| {
            node_descriptor::descriptor_hash_matches(descriptor, requested_hash)
        }) else {
            continue;
        };

        if descriptor.expires_at.0 <= now_millis {
            continue;
        }
        if node_descriptor::validate_node_descriptor(descriptor, now_millis).is_err() {
            continue;
        }

        bundle_descriptors.push(descriptor.clone());
        if bundle_descriptors.len() == MAX_NODE_DESCRIPTOR_BUNDLE_DESCRIPTORS {
            break;
        }
    }

    Ok(NodeDescriptorBundle {
        bundle_id: bundle_id(&bundle_descriptors, now_millis),
        descriptors: bundle_descriptors,
        generated_at: Timestamp(now_millis),
        remaining_hops: normalize_hops(remaining_hops),
    })
}

pub async fn handle_node_descriptor_bundle(
    storage: &SqliteStorage,
    bundle: NodeDescriptorBundle,
    received_from: &UserId,
    now_millis: i64,
) -> Result<usize, HognetSdkError> {
    if !trusted_contact(storage, received_from).await?
        || bundle.remaining_hops > MAX_NODE_GOSSIP_HOPS
    {
        return Ok(0);
    }

    let bundle_seen_id = bundle_seen_id(received_from, &bundle);
    if storage
        .has_seen_node_gossip(&bundle_seen_id, now_millis)
        .await?
    {
        return Ok(0);
    }
    record_seen(storage, bundle_seen_id, now_millis).await?;

    let mut stored = 0;
    let mut bundle_hashes = HashSet::new();
    for descriptor in bundle
        .descriptors
        .into_iter()
        .take(MAX_NODE_DESCRIPTOR_BUNDLE_DESCRIPTORS)
    {
        let descriptor_hash = descriptor.descriptor_hash();
        if !bundle_hashes.insert(descriptor_hash) {
            continue;
        }

        if node_descriptor::validate_node_descriptor(&descriptor, now_millis).is_err() {
            continue;
        }

        let known_descriptor =
            descriptor_hash_is_known(storage, &descriptor.node_id, descriptor_hash).await?;
        if !known_descriptor {
            storage
                .save_node_descriptor(descriptor.clone(), now_millis)
                .await?;
            stored += 1;
        }

        storage
            .record_node_descriptor_source(StoredNodeDescriptorSource {
                node_id: descriptor.node_id,
                descriptor_hash: descriptor_hash.to_vec(),
                received_from_user_id: Some(received_from.clone()),
                received_at: Timestamp(now_millis),
                source: "contact_gossip".to_owned(),
            })
            .await?;
    }

    Ok(stored)
}

fn normalize_hops(remaining_hops: u8) -> u8 {
    if remaining_hops == 0 {
        DEFAULT_NODE_GOSSIP_HOPS
    } else {
        remaining_hops.min(MAX_NODE_GOSSIP_HOPS)
    }
}

async fn trusted_contact(
    storage: &SqliteStorage,
    received_from: &UserId,
) -> Result<bool, HognetSdkError> {
    Ok(storage
        .list_contacts()
        .await?
        .into_iter()
        .any(|contact| contact.user_id == *received_from))
}

async fn descriptor_hash_is_known(
    storage: &SqliteStorage,
    node_id: &hognet_types::NodeId,
    descriptor_hash: [u8; 32],
) -> Result<bool, HognetSdkError> {
    Ok(storage
        .get_node_descriptor(node_id)
        .await?
        .map(|descriptor| node_descriptor::descriptor_hash_matches(&descriptor, descriptor_hash))
        .unwrap_or(false))
}

async fn record_seen(
    storage: &SqliteStorage,
    gossip_id: String,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    storage
        .record_node_gossip_seen(
            gossip_id,
            now_millis,
            now_millis.saturating_add(GOSSIP_SEEN_LIFETIME_MILLIS),
        )
        .await?;
    Ok(())
}

#[allow(dead_code)]
fn digest_id(prefix: &str, now_millis: i64, entries: &[NodeDescriptorDigestEntry]) -> MessageId {
    let mut hasher = Sha256::new();
    hasher.update(prefix.as_bytes());
    hasher.update(now_millis.to_be_bytes());
    for entry in entries {
        hasher.update(entry.node_id.0.as_bytes());
        hasher.update(entry.descriptor_hash);
        hasher.update(entry.expires_at.0.to_be_bytes());
    }
    MessageId(format!("message:{prefix}:{}", short_hex(hasher.finalize())))
}

fn request_id(digest_id: &MessageId, hashes: &[[u8; 32]], now_millis: i64) -> MessageId {
    let mut hasher = Sha256::new();
    hasher.update(b"node-request");
    hasher.update(digest_id.0.as_bytes());
    hasher.update(now_millis.to_be_bytes());
    for hash in hashes {
        hasher.update(hash);
    }
    MessageId(format!(
        "message:node-request:{}",
        short_hex(hasher.finalize())
    ))
}

fn bundle_id(descriptors: &[NodeDescriptor], now_millis: i64) -> MessageId {
    let mut hasher = Sha256::new();
    hasher.update(b"node-bundle");
    hasher.update(now_millis.to_be_bytes());
    for descriptor in descriptors {
        hasher.update(descriptor.descriptor_hash());
    }
    MessageId(format!(
        "message:node-bundle:{}",
        short_hex(hasher.finalize())
    ))
}

fn seen_id(kind: &str, id: &str) -> String {
    format!("{kind}:{id}")
}

fn digest_seen_id(received_from: &UserId, digest: &NodeDescriptorDigest) -> String {
    let mut entries = digest.entries.clone();
    entries.sort_by(|left, right| {
        left.node_id
            .0
            .cmp(&right.node_id.0)
            .then(left.descriptor_hash.cmp(&right.descriptor_hash))
            .then(left.expires_at.cmp(&right.expires_at))
    });

    let mut hasher = Sha256::new();
    hasher.update(b"node-digest-seen");
    hasher.update([digest.remaining_hops]);
    for entry in entries {
        hasher.update(entry.node_id.0.as_bytes());
        hasher.update(entry.descriptor_hash);
        hasher.update(entry.expires_at.0.to_be_bytes());
    }

    seen_id(
        "digest",
        &format!("{}:{}", received_from.0, short_hex(hasher.finalize())),
    )
}

#[allow(dead_code)]
pub(crate) fn outbound_digest_seen_id(
    contact_user_id: &UserId,
    digest: &NodeDescriptorDigest,
) -> String {
    let mut entries = digest.entries.clone();
    entries.sort_by(|left, right| {
        left.node_id
            .0
            .cmp(&right.node_id.0)
            .then(left.descriptor_hash.cmp(&right.descriptor_hash))
            .then(left.expires_at.cmp(&right.expires_at))
    });

    let mut hasher = Sha256::new();
    hasher.update(b"node-digest-outbound");
    hasher.update([digest.remaining_hops]);
    for entry in entries {
        hasher.update(entry.node_id.0.as_bytes());
        hasher.update(entry.descriptor_hash);
        hasher.update(entry.expires_at.0.to_be_bytes());
    }

    seen_id(
        "outbound-digest",
        &format!("{}:{}", contact_user_id.0, short_hex(hasher.finalize())),
    )
}

fn request_seen_id(received_from: &UserId, request_id: &MessageId) -> String {
    seen_id("request", &format!("{}:{}", received_from.0, request_id.0))
}

fn bundle_seen_id(received_from: &UserId, bundle: &NodeDescriptorBundle) -> String {
    let mut descriptor_hashes = bundle
        .descriptors
        .iter()
        .map(NodeDescriptor::descriptor_hash)
        .collect::<Vec<_>>();
    descriptor_hashes.sort();

    let mut hasher = Sha256::new();
    hasher.update(b"node-bundle-seen");
    hasher.update([bundle.remaining_hops]);
    for descriptor_hash in descriptor_hashes {
        hasher.update(descriptor_hash);
    }

    seen_id(
        "bundle",
        &format!("{}:{}", received_from.0, short_hex(hasher.finalize())),
    )
}

fn short_hex(bytes: impl AsRef<[u8]>) -> String {
    hex::encode(&bytes.as_ref()[..8])
}
