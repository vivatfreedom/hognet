use std::time::Instant;

use hognet_identity::{LocalIdentity, derive_node_id};
use hognet_protocol::{
    MessageSend, NodeCapability, NodeDescriptor, NodeTransport, RelayDescriptor, RoutePurpose,
    Versioned,
};
use hognet_relay_discovery::{
    ActiveDirectSession, EndpointEffectiveCost, EndpointScore, NodeReachability, ResolvedEndpoint,
    ResolvedRoute, ResolvedRouteTarget, RouteResolveRequest, RouteResolver,
};
use hognet_storage::{SqliteStorage, StoredNodeEndpointScore};
use hognet_types::{NodeId, RelayId, Timestamp};

use crate::{HognetSdkError, mailbox_client, node_descriptor, relay_client, route_policy, routing};

pub(crate) async fn send_direct_message_via_routes(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    message: &Versioned<MessageSend>,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    send_direct_message_via_routes_with_extra_relays(storage, identity, message, now_millis, &[])
        .await
}

pub(crate) async fn send_direct_message_via_routes_with_extra_relays(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    message: &Versioned<MessageSend>,
    now_millis: i64,
    extra_relays: &[RelayDescriptor],
) -> Result<(), HognetSdkError> {
    let target_user_id = message.payload.recipient.clone();
    let relays = delivery_relays(storage, extra_relays).await?;
    let node_descriptors = delivery_node_descriptors(storage, &relays, now_millis).await?;
    if node_descriptors.is_empty() {
        return Err(HognetSdkError::InvalidRelayDescriptor);
    }

    let now = Timestamp(now_millis);
    let (node_scores, endpoint_scores) =
        routing::load_scores_for_descriptors(storage, &node_descriptors, now).await?;
    let cached_advertisement = storage
        .get_user_route_advertisement(&target_user_id)
        .await?
        .map(|stored| stored.advertisement);
    let local_policy =
        route_policy::load_preferred_route_policy(storage, &identity.user_id).await?;
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id,
        purpose: hognet_protocol::RoutePurpose::MessageDelivery,
        now,
        cached_advertisement,
        node_descriptors,
        active_direct_sessions: Vec::<ActiveDirectSession>::new(),
        node_scores,
        endpoint_scores,
        local_policy,
    });
    let mut attempted_endpoint = false;

    for route in resolution.routes {
        match attempt_direct_message_via_resolved_route(
            storage, identity, message, &route, now_millis, &relays,
        )
        .await
        {
            Ok(()) => return Ok(()),
            Err(RouteDeliveryAttempt::Failed) => attempted_endpoint = true,
            Err(RouteDeliveryAttempt::Unsupported) => {}
        }
    }

    if attempted_endpoint {
        Err(HognetSdkError::RelayDeliveryFailed)
    } else {
        Err(HognetSdkError::InvalidRelayDescriptor)
    }
}

#[allow(dead_code)]
pub(crate) async fn send_direct_message_via_resolved_route(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    message: &Versioned<MessageSend>,
    route: &ResolvedRoute,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let relays = storage.list_relay_descriptors().await?;
    match attempt_direct_message_via_resolved_route(
        storage, identity, message, route, now_millis, &relays,
    )
    .await
    {
        Ok(()) => Ok(()),
        Err(RouteDeliveryAttempt::Failed) => Err(HognetSdkError::RelayDeliveryFailed),
        Err(RouteDeliveryAttempt::Unsupported) => Err(HognetSdkError::InvalidRelayDescriptor),
    }
}

async fn attempt_direct_message_via_resolved_route(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    message: &Versioned<MessageSend>,
    route: &ResolvedRoute,
    now_millis: i64,
    relays: &[RelayDescriptor],
) -> Result<(), RouteDeliveryAttempt> {
    if route.purpose != RoutePurpose::MessageDelivery {
        return Err(RouteDeliveryAttempt::Unsupported);
    }

    let ResolvedRouteTarget::Node { node_id, endpoints } = &route.target else {
        return Err(RouteDeliveryAttempt::Unsupported);
    };
    if !mailbox_route_target_supported(storage, relays, node_id, endpoints, now_millis).await {
        return Err(RouteDeliveryAttempt::Unsupported);
    }

    let mut attempted_endpoint = false;

    for endpoint in endpoints {
        if endpoint.transport != NodeTransport::Https {
            continue;
        }

        attempted_endpoint = true;
        let mut outbound = message.clone();
        outbound.payload.relay_hint = legacy_relay_hint(relays, node_id, endpoint, now_millis)
            .await
            .map_err(|_| RouteDeliveryAttempt::Failed)?;
        let started_at = Instant::now();
        let delivery =
            mailbox_client::send_message(&endpoint.address, identity, &outbound, now_millis).await;
        let attempted_route = route_for_endpoint(route, node_id.clone(), endpoint.clone());

        match delivery {
            Ok(_) => {
                let latency_millis =
                    u64::try_from(started_at.elapsed().as_millis()).unwrap_or(u64::MAX);
                // Mailbox acceptance is the source of truth; route scoring is telemetry.
                let _ = record_route_delivery_success(
                    storage,
                    &attempted_route,
                    latency_millis,
                    now_millis,
                )
                .await;
                return Ok(());
            }
            Err(_) => {
                // Score persistence must not prevent trying the next endpoint or route.
                let _ = record_route_delivery_failure(storage, &attempted_route, now_millis).await;
            }
        }
    }

    if attempted_endpoint {
        Err(RouteDeliveryAttempt::Failed)
    } else {
        Err(RouteDeliveryAttempt::Unsupported)
    }
}

pub(crate) async fn record_route_delivery_success(
    storage: &SqliteStorage,
    route: &ResolvedRoute,
    latency_millis: u64,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let Some((node_id, endpoint)) = route_endpoint(route) else {
        return Ok(());
    };
    let mut score = load_endpoint_score(storage, node_id, endpoint).await?;
    let effective_cost = endpoint.effective_cost.unwrap_or(EndpointEffectiveCost(0));

    score.record_success(latency_millis, effective_cost, Timestamp(now_millis));
    storage
        .save_node_endpoint_score(stored_endpoint_score(score))
        .await?;

    Ok(())
}

pub(crate) async fn record_route_delivery_failure(
    storage: &SqliteStorage,
    route: &ResolvedRoute,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let Some((node_id, endpoint)) = route_endpoint(route) else {
        return Ok(());
    };
    let mut score = load_endpoint_score(storage, node_id, endpoint).await?;

    score.record_failure(Timestamp(now_millis));
    storage
        .save_node_endpoint_score(stored_endpoint_score(score))
        .await?;

    Ok(())
}

#[derive(Debug)]
pub(crate) enum RouteDeliveryAttempt {
    Failed,
    Unsupported,
}

async fn delivery_node_descriptors(
    storage: &SqliteStorage,
    relays: &[RelayDescriptor],
    now_millis: i64,
) -> Result<Vec<NodeDescriptor>, HognetSdkError> {
    let mut descriptors = storage
        .list_node_descriptors()
        .await?
        .into_iter()
        .filter(mailbox_descriptor_supported)
        .collect::<Vec<_>>();

    for relay in relays {
        if relay_client::validate_relay_descriptor_payload(relay, now_millis).is_err() {
            continue;
        }

        let node_id = derive_node_id(&relay.public_key);
        if descriptors
            .iter()
            .any(|descriptor| descriptor.node_id == node_id)
        {
            continue;
        }

        descriptors.push(node_descriptor::relay_descriptor_to_node_descriptor(
            relay,
            Timestamp(now_millis),
        ));
    }

    Ok(descriptors)
}

async fn delivery_relays(
    storage: &SqliteStorage,
    extra_relays: &[RelayDescriptor],
) -> Result<Vec<RelayDescriptor>, HognetSdkError> {
    let mut relays = storage.list_relay_descriptors().await?;

    for extra in extra_relays {
        if relays.iter().any(|relay| relay.relay_id == extra.relay_id) {
            continue;
        }
        relays.push(extra.clone());
    }

    Ok(relays)
}

async fn mailbox_route_target_supported(
    storage: &SqliteStorage,
    relays: &[RelayDescriptor],
    node_id: &NodeId,
    endpoints: &[ResolvedEndpoint],
    now_millis: i64,
) -> bool {
    if !endpoints
        .iter()
        .any(|endpoint| endpoint.transport == NodeTransport::Https)
    {
        return false;
    }

    if storage
        .list_node_descriptors()
        .await
        .is_ok_and(|descriptors| {
            descriptors.iter().any(|descriptor| {
                &descriptor.node_id == node_id && mailbox_descriptor_supported(descriptor)
            })
        })
    {
        return true;
    }

    relays.iter().any(|relay| {
        derive_node_id(&relay.public_key) == *node_id
            && relay_client::validate_relay_descriptor_payload(relay, now_millis).is_ok()
            && relay
                .capabilities
                .iter()
                .any(|capability| capability == "mailbox")
            && !relay.endpoints.is_empty()
    })
}

fn mailbox_descriptor_supported(descriptor: &NodeDescriptor) -> bool {
    descriptor.supports(NodeCapability::Mailbox)
        && descriptor
            .endpoints
            .iter()
            .any(|endpoint| endpoint.transport == NodeTransport::Https)
}

async fn legacy_relay_hint(
    relays: &[RelayDescriptor],
    node_id: &NodeId,
    endpoint: &ResolvedEndpoint,
    now_millis: i64,
) -> Result<Option<RelayId>, HognetSdkError> {
    Ok(relays
        .iter()
        .filter(|relay| relay_client::validate_relay_descriptor_payload(relay, now_millis).is_ok())
        .find(|relay| {
            derive_node_id(&relay.public_key) == *node_id
                && relay
                    .endpoints
                    .iter()
                    .any(|address| address == &endpoint.address)
        })
        .map(|relay| relay.relay_id.clone()))
}

async fn load_endpoint_score(
    storage: &SqliteStorage,
    node_id: &NodeId,
    endpoint: &ResolvedEndpoint,
) -> Result<EndpointScore, HognetSdkError> {
    Ok(storage
        .get_node_endpoint_score(node_id, &endpoint.endpoint_id)
        .await?
        .map(endpoint_score_from_stored)
        .unwrap_or_else(|| EndpointScore::new(node_id.clone(), endpoint.endpoint_id.clone())))
}

fn route_endpoint(route: &ResolvedRoute) -> Option<(&NodeId, &ResolvedEndpoint)> {
    match &route.target {
        ResolvedRouteTarget::Node { node_id, endpoints } => {
            endpoints.first().map(|endpoint| (node_id, endpoint))
        }
        ResolvedRouteTarget::Direct { .. } => None,
        ResolvedRouteTarget::CallRelay { .. } => None,
    }
}

fn route_for_endpoint(
    route: &ResolvedRoute,
    node_id: NodeId,
    endpoint: ResolvedEndpoint,
) -> ResolvedRoute {
    ResolvedRoute {
        purpose: route.purpose.clone(),
        source: route.source.clone(),
        target: ResolvedRouteTarget::Node {
            node_id,
            endpoints: vec![endpoint],
        },
        priority: route.priority,
        expires_at: route.expires_at,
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

fn stored_endpoint_score(score: EndpointScore) -> StoredNodeEndpointScore {
    StoredNodeEndpointScore {
        node_id: score.node_id,
        endpoint_id: score.endpoint_id,
        success_count: score.success_count,
        failure_count: score.failure_count,
        last_success_at: score.last_success_at,
        last_failure_at: score.last_failure_at,
        last_latency_millis: score.last_latency_millis,
        last_effective_cost: score.last_effective_cost.map(|cost| cost.0),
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
