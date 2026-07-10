use std::collections::BTreeSet;

use hognet_identity::{LocalIdentity, derive_node_id};
use hognet_protocol::{
    BlobRelayTarget, NodeDescriptor, NodeTransport, RelayDescriptor, RoutePurpose,
};
use hognet_relay_discovery::{
    ActiveDirectSession, ResolvedEndpoint, ResolvedRouteTarget, RouteResolveRequest, RouteResolver,
};
use hognet_storage::SqliteStorage;
use hognet_types::{RelayId, Timestamp, UserId};

use crate::{HognetSdkError, node_descriptor, relay_client, route_policy, routing};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BlobRouteTarget {
    pub(crate) relay_id: RelayId,
    pub(crate) endpoints: Vec<String>,
}

pub(crate) async fn resolve_blob_upload_targets(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    target_user_id: &UserId,
    now_millis: i64,
) -> Result<Vec<BlobRouteTarget>, HognetSdkError> {
    let relays = storage.list_relay_descriptors().await?;
    let route_targets =
        resolve_blob_route_targets(storage, identity, target_user_id, &relays, now_millis).await?;
    if !route_targets.is_empty() {
        return Ok(route_targets);
    }

    legacy_blob_targets(&relays, now_millis)
}

pub(crate) async fn order_blob_relay_targets(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    target_user_id: &UserId,
    relay_targets: &[BlobRelayTarget],
    now_millis: i64,
) -> Vec<BlobRelayTarget> {
    let Ok(relays) = storage.list_relay_descriptors().await else {
        return relay_targets.to_vec();
    };
    let Ok(route_targets) =
        resolve_blob_route_targets(storage, identity, target_user_id, &relays, now_millis).await
    else {
        return relay_targets.to_vec();
    };
    let mut ordered = Vec::new();
    let mut seen = BTreeSet::new();

    for route_target in route_targets {
        for endpoint in route_target.endpoints {
            let Some(target) = relay_targets.iter().find(|target| {
                target
                    .endpoints
                    .iter()
                    .any(|candidate| candidate == &endpoint)
            }) else {
                continue;
            };
            let key = (target.session_id.clone(), endpoint.clone());
            if !seen.insert(key) {
                continue;
            }
            ordered.push(BlobRelayTarget {
                relay_id: target.relay_id.clone(),
                endpoints: vec![endpoint],
                session_id: target.session_id.clone(),
            });
        }
    }

    for target in relay_targets {
        let endpoints = target
            .endpoints
            .iter()
            .filter(|endpoint| seen.insert((target.session_id.clone(), (*endpoint).clone())))
            .cloned()
            .collect::<Vec<_>>();
        if endpoints.is_empty() {
            continue;
        }
        ordered.push(BlobRelayTarget {
            relay_id: target.relay_id.clone(),
            endpoints,
            session_id: target.session_id.clone(),
        });
    }

    ordered
}

async fn resolve_blob_route_targets(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    target_user_id: &UserId,
    relays: &[RelayDescriptor],
    now_millis: i64,
) -> Result<Vec<BlobRouteTarget>, HognetSdkError> {
    let node_descriptors = blob_node_descriptors(storage, relays, now_millis).await?;
    if node_descriptors.is_empty() {
        return Ok(Vec::new());
    }

    let now = Timestamp(now_millis);
    let (node_scores, endpoint_scores) =
        routing::load_scores_for_descriptors(storage, &node_descriptors, now).await?;
    let cached_advertisement = storage
        .get_user_route_advertisement(target_user_id)
        .await?
        .map(|stored| stored.advertisement);
    let local_policy =
        route_policy::load_preferred_route_policy(storage, &identity.user_id).await?;
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: target_user_id.clone(),
        purpose: RoutePurpose::BlobTransfer,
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
        .filter_map(|route| match route.target {
            ResolvedRouteTarget::Node { node_id, endpoints } => {
                blob_target_for_node(&node_id, endpoints, relays, now_millis)
            }
            ResolvedRouteTarget::Direct { .. } => None,
            ResolvedRouteTarget::CallRelay { .. } => None,
        })
        .collect())
}

async fn blob_node_descriptors(
    storage: &SqliteStorage,
    relays: &[RelayDescriptor],
    now_millis: i64,
) -> Result<Vec<NodeDescriptor>, HognetSdkError> {
    let mut descriptors = storage.list_node_descriptors().await?;

    for relay in relays {
        if !relay_supports_blob(relay) {
            continue;
        }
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

fn blob_target_for_node(
    node_id: &hognet_types::NodeId,
    endpoints: Vec<ResolvedEndpoint>,
    relays: &[RelayDescriptor],
    now_millis: i64,
) -> Option<BlobRouteTarget> {
    let endpoints = endpoints
        .into_iter()
        .filter(|endpoint| endpoint.transport == NodeTransport::Https)
        .map(|endpoint| endpoint.address)
        .collect::<Vec<_>>();
    if endpoints.is_empty() {
        return None;
    }

    Some(BlobRouteTarget {
        relay_id: relay_id_for_node_endpoint(node_id, &endpoints, relays, now_millis)
            .unwrap_or_else(|| RelayId(node_id.0.clone())),
        endpoints,
    })
}

fn relay_id_for_node_endpoint(
    node_id: &hognet_types::NodeId,
    endpoints: &[String],
    relays: &[RelayDescriptor],
    now_millis: i64,
) -> Option<RelayId> {
    relays
        .iter()
        .filter(|relay| relay_client::validate_relay_descriptor_payload(relay, now_millis).is_ok())
        .find(|relay| {
            derive_node_id(&relay.public_key) == *node_id
                && relay.endpoints.iter().any(|relay_endpoint| {
                    endpoints.iter().any(|endpoint| endpoint == relay_endpoint)
                })
        })
        .map(|relay| relay.relay_id.clone())
}

fn legacy_blob_targets(
    relays: &[RelayDescriptor],
    now_millis: i64,
) -> Result<Vec<BlobRouteTarget>, HognetSdkError> {
    let targets = relays
        .iter()
        .filter(|relay| relay_supports_blob(relay))
        .filter(|relay| relay_client::validate_relay_descriptor_payload(relay, now_millis).is_ok())
        .filter(|relay| !relay.endpoints.is_empty())
        .map(|relay| BlobRouteTarget {
            relay_id: relay.relay_id.clone(),
            endpoints: relay.endpoints.clone(),
        })
        .collect::<Vec<_>>();

    if targets.is_empty() {
        Err(HognetSdkError::FileTransferFailed(
            "no valid blob-store relay endpoint available".to_owned(),
        ))
    } else {
        Ok(targets)
    }
}

fn relay_supports_blob(relay: &RelayDescriptor) -> bool {
    relay
        .capabilities
        .iter()
        .any(|capability| capability == "blob-store")
}
