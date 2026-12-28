use std::collections::BTreeSet;

use hognet_identity::LocalIdentity;
use hognet_protocol::{
    NodeCapability, NodeDescriptor, NodeEndpoint, NodeTransport, RouteCandidateTarget, RoutePurpose,
};
use hognet_relay_discovery::{
    ActiveDirectSession, EndpointEffectiveCost, EndpointScore, NodeReachability, NodeScore,
    ResolvedEndpoint, ResolvedRoute, ResolvedRouteSource, ResolvedRouteTarget, RouteResolveRequest,
    RouteResolver,
};
use hognet_storage::{
    SqliteStorage, StoredNodeDescriptorSource, StoredNodeEndpointScore, StoredNodeScore,
};
use hognet_types::{NodeId, Timestamp, UserId};
use sha2::{Digest, Sha256};

use crate::{
    HognetSdkError, NodeEndpointSummary, NodeScoreSummary, NodeSummary, RelaySummary,
    ResolvedEndpointSummary, ResolvedRouteSummary, RouteCandidateSummary, node_descriptor,
    route_policy,
};

pub(crate) async fn list_nodes(
    storage: &SqliteStorage,
    now_millis: i64,
) -> Result<Vec<NodeSummary>, HognetSdkError> {
    let descriptors = storage.list_node_descriptors().await?;
    let mut summaries = Vec::new();

    for descriptor in descriptors
        .into_iter()
        .filter(|descriptor| descriptor.expires_at.0 > now_millis)
    {
        summaries.push(node_summary(storage, descriptor, now_millis).await?);
    }

    Ok(summaries)
}

pub(crate) async fn list_relays_compat(
    storage: &SqliteStorage,
    now_millis: i64,
) -> Result<Vec<RelaySummary>, HognetSdkError> {
    Ok(storage
        .list_node_descriptors()
        .await?
        .into_iter()
        .filter(|descriptor| descriptor.expires_at.0 > now_millis)
        .filter(relay_compatible_node)
        .map(relay_summary_from_node)
        .collect())
}

pub(crate) async fn resolve_routes(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    target_user_id: String,
    purpose: String,
    now_millis: i64,
) -> Result<Vec<ResolvedRouteSummary>, HognetSdkError> {
    let target_user_id = UserId(target_user_id);
    let purpose = route_purpose_from_string(&purpose);
    let now = Timestamp(now_millis);
    let node_descriptors = storage.list_node_descriptors().await?;
    let (node_scores, endpoint_scores) =
        load_scores_for_descriptors(storage, &node_descriptors, now).await?;
    let cached_advertisement = storage
        .get_user_route_advertisement(&target_user_id)
        .await?
        .map(|stored| stored.advertisement);
    let local_policy =
        route_policy::load_preferred_route_policy(storage, &identity.user_id).await?;
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id,
        purpose,
        now,
        cached_advertisement,
        node_descriptors,
        active_direct_sessions: Vec::<ActiveDirectSession>::new(),
        node_scores,
        endpoint_scores,
        local_policy,
    });

    Ok(resolution
        .routes
        .into_iter()
        .map(resolved_route_summary)
        .collect())
}

#[allow(dead_code)]
pub(crate) async fn save_node_descriptor_with_source(
    storage: &SqliteStorage,
    descriptor: NodeDescriptor,
    source: String,
    received_from: Option<String>,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    node_descriptor::validate_node_descriptor(&descriptor, now_millis)?;
    storage
        .save_node_descriptor(descriptor.clone(), now_millis)
        .await?;
    storage
        .record_node_descriptor_source(StoredNodeDescriptorSource {
            node_id: descriptor.node_id.clone(),
            descriptor_hash: descriptor.descriptor_hash().to_vec(),
            received_from_user_id: received_from.map(UserId),
            received_at: Timestamp(now_millis),
            source,
        })
        .await?;

    Ok(())
}

pub(crate) async fn load_scores_for_descriptors(
    storage: &SqliteStorage,
    descriptors: &[NodeDescriptor],
    now: Timestamp,
) -> Result<(Vec<NodeScore>, Vec<EndpointScore>), HognetSdkError> {
    let mut node_scores = Vec::with_capacity(descriptors.len());
    let mut endpoint_scores = Vec::new();

    for descriptor in descriptors {
        let stored_endpoint_scores = storage
            .list_node_endpoint_scores(&descriptor.node_id)
            .await?
            .into_iter()
            .map(endpoint_score_from_stored)
            .collect::<Vec<_>>();
        let node_score = match storage.get_node_score(&descriptor.node_id).await? {
            Some(score) => node_score_from_stored(score),
            None if stored_endpoint_scores.is_empty() => {
                NodeScore::default_for_node(descriptor.node_id.clone())
            }
            None => NodeScore::from_endpoint_scores(
                descriptor.expires_at > now && !descriptor.endpoints.is_empty(),
                &stored_endpoint_scores,
                now,
            ),
        };

        node_scores.push(node_score);
        endpoint_scores.extend(stored_endpoint_scores);
    }

    Ok((node_scores, endpoint_scores))
}

pub(crate) fn route_advertisement_candidate_summary(
    candidate: hognet_protocol::RouteCandidate,
) -> RouteCandidateSummary {
    route_candidate_summary(candidate)
}

fn route_candidate_direct_summary(
    purpose: RoutePurpose,
    priority: u16,
    expires_at: Timestamp,
    encrypted_hint: Vec<u8>,
) -> RouteCandidateSummary {
    let digest = Sha256::digest(&encrypted_hint).to_vec();

    RouteCandidateSummary {
        purpose: route_purpose_string(&purpose),
        target_kind: "direct".to_owned(),
        node_id: None,
        direct_hint_len: Some(encrypted_hint.len()),
        direct_hint_sha256: Some(digest),
        priority,
        expires_at_millis: expires_at.0,
    }
}

fn route_candidate_node_summary(
    purpose: RoutePurpose,
    priority: u16,
    expires_at: Timestamp,
    node_id: NodeId,
) -> RouteCandidateSummary {
    RouteCandidateSummary {
        purpose: route_purpose_string(&purpose),
        target_kind: "node".to_owned(),
        node_id: Some(node_id.0),
        direct_hint_len: None,
        direct_hint_sha256: None,
        priority,
        expires_at_millis: expires_at.0,
    }
}

fn route_candidate_summary(candidate: hognet_protocol::RouteCandidate) -> RouteCandidateSummary {
    let hognet_protocol::RouteCandidate {
        purpose,
        target,
        priority,
        expires_at,
    } = candidate;

    match target {
        RouteCandidateTarget::Node { node_id } => {
            route_candidate_node_summary(purpose, priority, expires_at, node_id)
        }
        RouteCandidateTarget::Direct { encrypted_hint } => {
            route_candidate_direct_summary(purpose, priority, expires_at, encrypted_hint)
        }
    }
}

async fn node_summary(
    storage: &SqliteStorage,
    descriptor: NodeDescriptor,
    now_millis: i64,
) -> Result<NodeSummary, HognetSdkError> {
    let sources = storage
        .list_node_descriptor_sources(&descriptor.node_id)
        .await?
        .into_iter()
        .map(|source| source.source)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let endpoint_scores = storage
        .list_node_endpoint_scores(&descriptor.node_id)
        .await?;
    let node_score = match storage.get_node_score(&descriptor.node_id).await? {
        Some(score) => node_score_summary_from_stored(score),
        None => NodeScoreSummary::default_for(&descriptor.node_id.0),
    };
    let endpoints = descriptor
        .endpoints
        .iter()
        .map(|endpoint| {
            let score = endpoint_scores
                .iter()
                .find(|score| score.endpoint_id == endpoint.endpoint_id)
                .cloned();
            endpoint_summary(endpoint, score, Timestamp(now_millis))
        })
        .collect::<Vec<_>>();

    Ok(NodeSummary {
        node_id: descriptor.node_id.0,
        endpoint_count: endpoints.len(),
        endpoints,
        capabilities: descriptor
            .capabilities
            .iter()
            .map(node_capability_string)
            .collect(),
        issued_at_millis: descriptor.issued_at.0,
        expires_at_millis: descriptor.expires_at.0,
        sources,
        score: node_score,
    })
}

fn relay_compatible_node(descriptor: &NodeDescriptor) -> bool {
    !descriptor.endpoints.is_empty()
        && (descriptor.supports(NodeCapability::Mailbox)
            || descriptor.supports(NodeCapability::Rendezvous)
            || descriptor.supports(NodeCapability::RelayForward))
}

fn relay_summary_from_node(descriptor: NodeDescriptor) -> RelaySummary {
    RelaySummary {
        relay_id: descriptor.node_id.0,
        endpoint_count: descriptor.endpoints.len(),
        endpoints: descriptor
            .endpoints
            .into_iter()
            .map(|endpoint| endpoint.address)
            .collect(),
        capabilities: descriptor
            .capabilities
            .iter()
            .filter(|capability| {
                matches!(
                    capability,
                    NodeCapability::Mailbox
                        | NodeCapability::Rendezvous
                        | NodeCapability::RelayForward
                        | NodeCapability::BlobStore
                )
            })
            .map(legacy_relay_capability_string)
            .collect(),
        expires_at_millis: descriptor.expires_at.0,
    }
}

fn resolved_route_summary(route: ResolvedRoute) -> ResolvedRouteSummary {
    let ResolvedRoute {
        purpose,
        source,
        target,
        priority,
        expires_at,
    } = route;

    match target {
        ResolvedRouteTarget::Direct { encrypted_hint } => ResolvedRouteSummary {
            purpose: route_purpose_string(&purpose),
            source: resolved_route_source_string(&source),
            target_kind: "direct".to_owned(),
            node_id: None,
            direct_hint_len: Some(encrypted_hint.len()),
            direct_hint_sha256: Some(Sha256::digest(&encrypted_hint).to_vec()),
            endpoints: Vec::new(),
            priority,
            expires_at_millis: expires_at.map(|timestamp| timestamp.0),
        },
        ResolvedRouteTarget::Node { node_id, endpoints } => ResolvedRouteSummary {
            purpose: route_purpose_string(&purpose),
            source: resolved_route_source_string(&source),
            target_kind: "node".to_owned(),
            node_id: Some(node_id.0),
            direct_hint_len: None,
            direct_hint_sha256: None,
            endpoints: endpoints
                .into_iter()
                .map(resolved_endpoint_summary)
                .collect(),
            priority,
            expires_at_millis: expires_at.map(|timestamp| timestamp.0),
        },
        ResolvedRouteTarget::CallRelay { node_id, service } => ResolvedRouteSummary {
            purpose: route_purpose_string(&purpose),
            source: resolved_route_source_string(&source),
            target_kind: "call_relay".to_owned(),
            node_id: Some(node_id.0),
            direct_hint_len: None,
            direct_hint_sha256: None,
            endpoints: vec![resolved_endpoint_summary(service.credential_endpoint)],
            priority,
            expires_at_millis: expires_at.map(|timestamp| timestamp.0),
        },
    }
}

fn resolved_endpoint_summary(endpoint: ResolvedEndpoint) -> ResolvedEndpointSummary {
    ResolvedEndpointSummary {
        endpoint_id: endpoint.endpoint_id.0,
        transport: node_transport_string(&endpoint.transport),
        address: endpoint.address,
        effective_cost: endpoint.effective_cost.map(|cost| cost.0),
        score: endpoint.score,
        reachability: None,
    }
}

fn endpoint_summary(
    endpoint: &NodeEndpoint,
    score: Option<StoredNodeEndpointScore>,
    now: Timestamp,
) -> NodeEndpointSummary {
    let last_effective_cost = score.as_ref().and_then(|score| score.last_effective_cost);
    let score = score
        .map(endpoint_score_from_stored)
        .map(|score| endpoint_score_summary(&score, now))
        .unwrap_or_else(|| NodeScoreSummary::default_for(&endpoint.endpoint_id.0));

    NodeEndpointSummary {
        endpoint_id: endpoint.endpoint_id.0.clone(),
        transport: node_transport_string(&endpoint.transport),
        address: endpoint.address.clone(),
        priority: endpoint.priority,
        declared_cost: endpoint.declared_cost,
        score,
        last_effective_cost,
    }
}

fn node_score_summary_from_stored(score: StoredNodeScore) -> NodeScoreSummary {
    let reachability = reachability_from_history(
        score.success_count,
        score.failure_count,
        score.last_success_at,
        score.last_failure_at,
    );

    NodeScoreSummary {
        reachability: node_reachability_string(reachability),
        score: node_quality_from_history(score.success_count, score.failure_count, reachability),
        success_count: score.success_count,
        failure_count: score.failure_count,
        last_success_at_millis: score.last_success_at.map(|timestamp| timestamp.0),
        last_failure_at_millis: score.last_failure_at.map(|timestamp| timestamp.0),
        last_latency_millis: score.last_latency_millis,
        last_checked_at_millis: score.last_checked_at.map(|timestamp| timestamp.0),
    }
}

fn endpoint_score_summary(score: &EndpointScore, now: Timestamp) -> NodeScoreSummary {
    NodeScoreSummary {
        reachability: node_reachability_string(score.reachability),
        score: score.quality_score(now),
        success_count: score.success_count,
        failure_count: score.failure_count,
        last_success_at_millis: score.last_success_at.map(|timestamp| timestamp.0),
        last_failure_at_millis: score.last_failure_at.map(|timestamp| timestamp.0),
        last_latency_millis: score.last_latency_millis,
        last_checked_at_millis: score.last_checked_at.map(|timestamp| timestamp.0),
    }
}

fn node_score_from_stored(score: StoredNodeScore) -> NodeScore {
    let reachability = reachability_from_history(
        score.success_count,
        score.failure_count,
        score.last_success_at,
        score.last_failure_at,
    );
    let quality = node_quality_from_history(score.success_count, score.failure_count, reachability);

    NodeScore {
        node_id: score.node_id,
        reachability,
        score: quality,
        success_count: score.success_count,
        failure_count: score.failure_count,
        last_success_at: score.last_success_at,
        last_failure_at: score.last_failure_at,
        last_latency_millis: score.last_latency_millis,
        last_checked_at: score.last_checked_at,
    }
}

fn endpoint_score_from_stored(score: StoredNodeEndpointScore) -> EndpointScore {
    EndpointScore {
        node_id: score.node_id,
        endpoint_id: score.endpoint_id,
        reachability: reachability_from_history(
            score.success_count,
            score.failure_count,
            score.last_success_at,
            score.last_failure_at,
        ),
        success_count: score.success_count,
        failure_count: score.failure_count,
        last_success_at: score.last_success_at,
        last_failure_at: score.last_failure_at,
        last_latency_millis: score.last_latency_millis,
        last_effective_cost: score.last_effective_cost.map(EndpointEffectiveCost),
        last_checked_at: score.last_checked_at,
    }
}

fn reachability_from_history(
    success_count: u64,
    failure_count: u64,
    last_success_at: Option<Timestamp>,
    last_failure_at: Option<Timestamp>,
) -> NodeReachability {
    match (last_success_at, last_failure_at) {
        (Some(success_at), Some(failure_at)) if failure_at > success_at => {
            NodeReachability::Unreachable
        }
        (Some(_), _) => NodeReachability::Reachable,
        (None, Some(_)) if failure_count > success_count => NodeReachability::Unreachable,
        _ => NodeReachability::Unknown,
    }
}

fn node_quality_from_history(
    success_count: u64,
    failure_count: u64,
    reachability: NodeReachability,
) -> u32 {
    let base: u32 = match reachability {
        NodeReachability::Reachable => 80,
        NodeReachability::Unknown => 50,
        NodeReachability::Unreachable => 0,
    };
    let success_bonus = success_count.saturating_mul(3).min(15) as u32;
    let failure_penalty = failure_count.saturating_mul(8).min(40) as u32;

    base.saturating_add(success_bonus)
        .saturating_sub(failure_penalty)
}

fn route_purpose_from_string(value: &str) -> RoutePurpose {
    match value {
        "message_delivery" => RoutePurpose::MessageDelivery,
        "mailbox_sync" => RoutePurpose::MailboxSync,
        "rendezvous" => RoutePurpose::Rendezvous,
        "blob_transfer" => RoutePurpose::BlobTransfer,
        "presence" => RoutePurpose::Presence,
        "call_media_relay" => RoutePurpose::CallMediaRelay,
        other => RoutePurpose::Unknown(other.to_owned()),
    }
}

pub(crate) fn route_purpose_string(purpose: &RoutePurpose) -> String {
    match purpose {
        RoutePurpose::MessageDelivery => "message_delivery",
        RoutePurpose::MailboxSync => "mailbox_sync",
        RoutePurpose::Rendezvous => "rendezvous",
        RoutePurpose::BlobTransfer => "blob_transfer",
        RoutePurpose::Presence => "presence",
        RoutePurpose::CallMediaRelay => "call_media_relay",
        RoutePurpose::Unknown(value) => return value.clone(),
    }
    .to_owned()
}

fn node_transport_string(transport: &NodeTransport) -> String {
    match transport {
        NodeTransport::Https => "https",
        NodeTransport::Quic => "quic",
        NodeTransport::WebSocket => "web_socket",
        NodeTransport::Tor => "tor",
        NodeTransport::Unknown(value) => return value.clone(),
    }
    .to_owned()
}

fn node_capability_string(capability: &NodeCapability) -> String {
    match capability {
        NodeCapability::Mailbox => "mailbox",
        NodeCapability::Rendezvous => "rendezvous",
        NodeCapability::BlobStore => "blob_store",
        NodeCapability::RelayForward => "relay_forward",
        NodeCapability::P2pRendezvous => "p2p_rendezvous",
        NodeCapability::TrustedRepeater => "trusted_repeater",
        NodeCapability::CallRelay => "call_relay",
        NodeCapability::CallSfu => "call_sfu",
        NodeCapability::VideoSfu => "video_sfu",
        NodeCapability::PushGateway => "push_gateway",
        NodeCapability::MailboxStream => "mailbox_stream",
        NodeCapability::Unknown(value) => return value.clone(),
    }
    .to_owned()
}

fn legacy_relay_capability_string(capability: &NodeCapability) -> String {
    match capability {
        NodeCapability::Mailbox => "mailbox",
        NodeCapability::MailboxStream => "mailbox-stream",
        NodeCapability::Rendezvous => "rendezvous",
        NodeCapability::RelayForward => "relay-forward",
        NodeCapability::BlobStore => "blob-store",
        _ => return node_capability_string(capability),
    }
    .to_owned()
}

fn node_reachability_string(reachability: NodeReachability) -> String {
    match reachability {
        NodeReachability::Unknown => "unknown",
        NodeReachability::Reachable => "reachable",
        NodeReachability::Unreachable => "unreachable",
    }
    .to_owned()
}

fn resolved_route_source_string(source: &ResolvedRouteSource) -> String {
    match source {
        ResolvedRouteSource::ActiveDirectSession => "active_direct_session",
        ResolvedRouteSource::AdvertisementPreferred => "advertisement_preferred",
        ResolvedRouteSource::AdvertisementFallback => "advertisement_fallback",
        ResolvedRouteSource::LocalNodePool => "local_node_pool",
    }
    .to_owned()
}

impl NodeScoreSummary {
    fn default_for(_id: &str) -> Self {
        Self {
            reachability: "unknown".to_owned(),
            score: 50,
            success_count: 0,
            failure_count: 0,
            last_success_at_millis: None,
            last_failure_at_millis: None,
            last_latency_millis: None,
            last_checked_at_millis: None,
        }
    }
}
