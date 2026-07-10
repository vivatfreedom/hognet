use hognet_crypto::{Ed25519PublicKey, SignatureBytes, verify};
use hognet_identity::LocalIdentity;
use hognet_identity::derive_user_id;
use hognet_protocol::{
    ROUTE_HINT_DEFAULT_HOPS, ROUTE_HINT_HARD_MAX_HOPS, ROUTE_HINT_MAX_FANOUT,
    ROUTE_HINT_QUERY_TTL_MILLIS, RouteCandidateTarget, RouteHintQuery, RouteHintResponse,
    RoutePurpose,
};
use hognet_storage::{Contact, SqliteStorage, StoredUserRouteAdvertisement};
use hognet_types::{MessageId, NodeId, Timestamp, UserId};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

use crate::{HognetSdkError, node_descriptor, route_advertisement};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteHintForward {
    pub recipient_user_id: UserId,
    pub query: RouteHintQuery,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteHintQueryOutcome {
    pub accepted: bool,
    pub duplicate: bool,
    pub response: Option<RouteHintResponse>,
    pub forwarded_queries: Vec<RouteHintForward>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteHintResponseOutcome {
    pub accepted: bool,
    pub forward_to: Option<UserId>,
}

pub fn build_route_hint_query(
    identity: &LocalIdentity,
    target_user_id: UserId,
    wanted_purposes: Vec<RoutePurpose>,
    now_millis: i64,
) -> RouteHintQuery {
    let expires_at = Timestamp(now_millis.saturating_add(ROUTE_HINT_QUERY_TTL_MILLIS));
    let mut query = RouteHintQuery {
        query_id: route_query_id(identity, &target_user_id, &wanted_purposes, now_millis),
        target_user_id,
        wanted_purposes,
        requester_user_id: identity.user_id.clone(),
        created_at: Timestamp(now_millis),
        expires_at,
        remaining_hops: ROUTE_HINT_DEFAULT_HOPS,
        signature: Vec::new(),
    };
    query.signature = identity.sign(&query.signing_bytes());
    query
}

pub async fn handle_route_hint_query(
    storage: &SqliteStorage,
    query: &RouteHintQuery,
    received_from: &UserId,
    now_millis: i64,
) -> Result<RouteHintQueryOutcome, HognetSdkError> {
    storage.expire_route_query_seen(now_millis).await?;
    storage
        .expire_route_query_reverse_routes(now_millis)
        .await?;

    if find_contact(storage, received_from).await?.is_none() {
        return Ok(query_outcome(false, false, None, Vec::new()));
    }

    let Some(requester_contact) = find_contact(storage, &query.requester_user_id).await? else {
        return Ok(query_outcome(false, false, None, Vec::new()));
    };
    if !query_signature_is_valid(query, &requester_contact) {
        return Ok(query_outcome(false, false, None, Vec::new()));
    }

    if !query_bounds_are_valid(query, now_millis) {
        return Ok(query_outcome(false, false, None, Vec::new()));
    }

    let expires_at_millis = query_expires_at_millis(query, now_millis);
    if storage
        .has_seen_route_query(&query.query_id, now_millis)
        .await?
    {
        return Ok(query_outcome(true, true, None, Vec::new()));
    }

    storage
        .record_route_query_seen(
            query.query_id.clone(),
            query.target_user_id.clone(),
            Some(received_from.clone()),
            now_millis,
            expires_at_millis,
        )
        .await?;
    storage
        .save_route_query_reverse_route(
            query.query_id.clone(),
            received_from.clone(),
            expires_at_millis,
        )
        .await?;

    if let Some(response) = build_response_from_cache(storage, query, now_millis).await? {
        return Ok(query_outcome(true, false, Some(response), Vec::new()));
    }

    let forwarded_queries =
        build_forwarded_queries(storage, query, received_from, now_millis).await?;
    Ok(query_outcome(true, false, None, forwarded_queries))
}

pub async fn handle_route_hint_response(
    storage: &SqliteStorage,
    response: RouteHintResponse,
    received_from: &UserId,
    now_millis: i64,
) -> Result<RouteHintResponseOutcome, HognetSdkError> {
    if find_contact(storage, received_from).await?.is_none() {
        return Ok(response_outcome(false, None));
    }

    if response.target_user_id != response.advertisement.user_id {
        return Ok(response_outcome(false, None));
    }

    let Some(target_contact) = find_contact(storage, &response.target_user_id).await? else {
        return Ok(response_outcome(false, None));
    };

    if route_advertisement::validate_user_route_advertisement(
        &response.advertisement,
        &target_contact.public_key,
        now_millis,
    )
    .is_err()
    {
        return Ok(response_outcome(false, None));
    }

    if !response_has_required_node_descriptors(storage, &response, now_millis).await? {
        return Ok(response_outcome(false, None));
    }

    let referenced_node_ids = referenced_node_ids(&response.advertisement, now_millis, &[]);
    for descriptor in response
        .node_descriptors
        .iter()
        .filter(|descriptor| referenced_node_ids.contains(&descriptor.node_id))
    {
        if node_descriptor::validate_node_descriptor(descriptor, now_millis).is_ok() {
            storage
                .save_node_descriptor(descriptor.clone(), now_millis)
                .await?;
        }
    }

    storage
        .save_user_route_advertisement(
            response.advertisement,
            now_millis,
            Some(received_from.clone()),
            "active_route_discovery".to_owned(),
        )
        .await?;

    let forward_to = match storage
        .get_route_query_seen_target_user_id(&response.query_id, now_millis)
        .await?
    {
        Some(target_user_id) if target_user_id == response.target_user_id => {
            match storage
                .get_route_query_reverse_route(&response.query_id, now_millis)
                .await?
            {
                Some(user_id) if find_contact(storage, &user_id).await?.is_some() => Some(user_id),
                _ => None,
            }
        }
        _ => None,
    };

    Ok(response_outcome(true, forward_to))
}

async fn build_response_from_cache(
    storage: &SqliteStorage,
    query: &RouteHintQuery,
    now_millis: i64,
) -> Result<Option<RouteHintResponse>, HognetSdkError> {
    let Some(target_contact) = find_contact(storage, &query.target_user_id).await? else {
        return Ok(None);
    };
    let Some(stored) = storage
        .get_user_route_advertisement(&query.target_user_id)
        .await?
    else {
        return Ok(None);
    };
    if !stored_route_is_valid(&stored, &target_contact.public_key, now_millis) {
        return Ok(None);
    }
    if !has_live_candidate_for_purposes(&stored.advertisement, now_millis, &query.wanted_purposes) {
        return Ok(None);
    }

    let node_ids = referenced_node_ids(&stored.advertisement, now_millis, &query.wanted_purposes);
    let mut node_descriptors = Vec::new();
    for node_id in node_ids {
        let Some(descriptor) = storage.get_node_descriptor(&node_id).await? else {
            return Ok(None);
        };
        if node_descriptor::validate_node_descriptor(&descriptor, now_millis).is_err() {
            return Ok(None);
        }
        node_descriptors.push(descriptor);
    }

    Ok(Some(RouteHintResponse {
        query_id: query.query_id.clone(),
        target_user_id: query.target_user_id.clone(),
        advertisement: stored.advertisement,
        node_descriptors,
        found_at: Timestamp(now_millis),
    }))
}

async fn response_has_required_node_descriptors(
    storage: &SqliteStorage,
    response: &RouteHintResponse,
    now_millis: i64,
) -> Result<bool, HognetSdkError> {
    for node_id in referenced_node_ids(&response.advertisement, now_millis, &[]) {
        let included_valid = response.node_descriptors.iter().any(|descriptor| {
            descriptor.node_id == node_id
                && node_descriptor::validate_node_descriptor(descriptor, now_millis).is_ok()
        });
        if included_valid {
            continue;
        }

        let Some(stored_descriptor) = storage.get_node_descriptor(&node_id).await? else {
            return Ok(false);
        };
        if node_descriptor::validate_node_descriptor(&stored_descriptor, now_millis).is_err() {
            return Ok(false);
        }
    }

    Ok(true)
}

async fn build_forwarded_queries(
    storage: &SqliteStorage,
    query: &RouteHintQuery,
    received_from: &UserId,
    now_millis: i64,
) -> Result<Vec<RouteHintForward>, HognetSdkError> {
    if query.remaining_hops == 0 {
        return Ok(Vec::new());
    }

    let mut candidates = Vec::new();
    for contact in storage.list_contacts().await? {
        if contact.user_id == *received_from
            || contact.user_id == query.requester_user_id
            || contact.user_id == query.target_user_id
        {
            continue;
        }
        let reachability = contact_reachability(storage, &contact, now_millis).await?;
        candidates.push((contact, reachability));
    }

    candidates.sort_by(|left, right| {
        right
            .1
            .cmp(&left.1)
            .then(left.0.user_id.0.cmp(&right.0.user_id.0))
    });

    let mut forwarded = Vec::new();
    for (contact, _) in candidates.into_iter().take(ROUTE_HINT_MAX_FANOUT) {
        let mut forwarded_query = query.clone();
        forwarded_query.remaining_hops = query.remaining_hops.saturating_sub(1);
        forwarded.push(RouteHintForward {
            recipient_user_id: contact.user_id,
            query: forwarded_query,
        });
    }

    Ok(forwarded)
}

fn query_signature_is_valid(query: &RouteHintQuery, requester_contact: &Contact) -> bool {
    if requester_contact.user_id != query.requester_user_id {
        return false;
    }
    if derive_user_id(&requester_contact.public_key) != query.requester_user_id {
        return false;
    }

    let Ok(public_key) = <[u8; 32]>::try_from(requester_contact.public_key.as_slice()) else {
        return false;
    };
    let Ok(signature) = <[u8; 64]>::try_from(query.signature.as_slice()) else {
        return false;
    };

    verify(
        &Ed25519PublicKey(public_key),
        &query.signing_bytes(),
        &SignatureBytes(signature),
    )
    .is_ok()
}

async fn contact_reachability(
    storage: &SqliteStorage,
    contact: &Contact,
    now_millis: i64,
) -> Result<i64, HognetSdkError> {
    let summary = storage
        .contact_presence_summary(&contact.user_id, Timestamp(now_millis))
        .await?;
    let score = summary
        .and_then(|presence| presence.online_until.or(presence.last_seen_at))
        .unwrap_or(contact.trusted_at);

    Ok(score.0)
}

async fn find_contact(
    storage: &SqliteStorage,
    user_id: &UserId,
) -> Result<Option<Contact>, HognetSdkError> {
    Ok(storage
        .list_contacts()
        .await?
        .into_iter()
        .find(|contact| contact.user_id == *user_id))
}

fn stored_route_is_valid(
    stored: &StoredUserRouteAdvertisement,
    target_public_key: &[u8],
    now_millis: i64,
) -> bool {
    route_advertisement::validate_user_route_advertisement(
        &stored.advertisement,
        target_public_key,
        now_millis,
    )
    .is_ok()
        && stored
            .advertisement
            .candidates
            .iter()
            .any(|candidate| candidate.expires_at.0 > now_millis)
}

fn has_live_candidate_for_purposes(
    advertisement: &hognet_protocol::UserRouteAdvertisement,
    now_millis: i64,
    wanted_purposes: &[RoutePurpose],
) -> bool {
    advertisement.candidates.iter().any(|candidate| {
        candidate.expires_at.0 > now_millis
            && (wanted_purposes.is_empty()
                || wanted_purposes
                    .iter()
                    .any(|wanted| wanted == &candidate.purpose))
    })
}

fn referenced_node_ids(
    advertisement: &hognet_protocol::UserRouteAdvertisement,
    now_millis: i64,
    wanted_purposes: &[RoutePurpose],
) -> BTreeSet<NodeId> {
    advertisement
        .candidates
        .iter()
        .filter(|candidate| candidate.expires_at.0 > now_millis)
        .filter(|candidate| {
            wanted_purposes.is_empty()
                || wanted_purposes
                    .iter()
                    .any(|wanted| wanted == &candidate.purpose)
        })
        .filter_map(|candidate| match &candidate.target {
            RouteCandidateTarget::Node { node_id } => Some(node_id.clone()),
            RouteCandidateTarget::Direct { .. } => None,
        })
        .collect()
}

fn query_bounds_are_valid(query: &RouteHintQuery, now_millis: i64) -> bool {
    query.remaining_hops <= ROUTE_HINT_HARD_MAX_HOPS
        && query.expires_at.0 > now_millis
        && query.created_at.0 <= query.expires_at.0
        && query.expires_at.0
            <= query
                .created_at
                .0
                .saturating_add(ROUTE_HINT_QUERY_TTL_MILLIS)
}

fn query_expires_at_millis(query: &RouteHintQuery, now_millis: i64) -> i64 {
    query
        .expires_at
        .0
        .min(now_millis.saturating_add(ROUTE_HINT_QUERY_TTL_MILLIS))
}

fn route_query_id(
    identity: &LocalIdentity,
    target_user_id: &UserId,
    wanted_purposes: &[RoutePurpose],
    now_millis: i64,
) -> MessageId {
    let mut wanted_purposes = wanted_purposes.to_vec();
    wanted_purposes.sort();

    let mut hasher = Sha256::new();
    hasher.update(b"hognet-route-hint-query-id-v1");
    hasher.update(identity.user_id.0.as_bytes());
    hasher.update(target_user_id.0.as_bytes());
    hasher.update(now_millis.to_be_bytes());
    hasher.update(serde_json::to_vec(&wanted_purposes).expect("route purposes serialize"));
    MessageId(format!(
        "message:route-query:{}",
        short_hex(hasher.finalize())
    ))
}

fn short_hex(bytes: impl AsRef<[u8]>) -> String {
    hex::encode(&bytes.as_ref()[..16])
}

fn query_outcome(
    accepted: bool,
    duplicate: bool,
    response: Option<RouteHintResponse>,
    forwarded_queries: Vec<RouteHintForward>,
) -> RouteHintQueryOutcome {
    RouteHintQueryOutcome {
        accepted,
        duplicate,
        response,
        forwarded_queries,
    }
}

fn response_outcome(accepted: bool, forward_to: Option<UserId>) -> RouteHintResponseOutcome {
    RouteHintResponseOutcome {
        accepted,
        forward_to,
    }
}
