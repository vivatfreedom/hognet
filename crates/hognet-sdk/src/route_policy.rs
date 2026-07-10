use hognet_identity::LocalIdentity;
use hognet_protocol::UserRouteAdvertisement;
use hognet_relay_discovery::{PreferredRoutePolicy, select_local_advertisement_candidates};
use hognet_storage::SqliteStorage;
use hognet_types::{NodeId, Timestamp, UserId};

use crate::{HognetSdkError, PreferredRoutePolicySummary, RouteAdvertisementSummary, routing};

const MAX_ADVERTISEMENT_LIFETIME_MILLIS: i64 = 7 * 24 * 60 * 60 * 1_000;
const REFRESH_AFTER_MILLIS: i64 = MAX_ADVERTISEMENT_LIFETIME_MILLIS / 2;
const AUTOMATIC_REFRESH_COOLDOWN_MILLIS: i64 = 10 * 60 * 1_000;

pub(crate) async fn current_route_advertisement(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    now_millis: i64,
) -> Result<RouteAdvertisementSummary, HognetSdkError> {
    if let Some(stored) = storage
        .get_user_route_advertisement(&identity.user_id)
        .await?
        && stored.advertisement.expires_at.0 > now_millis
    {
        return Ok(route_advertisement_summary(stored.advertisement));
    }

    publish_route_advertisement(storage, identity, now_millis).await
}

pub(crate) async fn publish_route_advertisement(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    now_millis: i64,
) -> Result<RouteAdvertisementSummary, HognetSdkError> {
    let advertisement = build_route_advertisement(storage, identity, now_millis).await?;

    storage
        .save_user_route_advertisement(advertisement.clone(), now_millis, None, "local".to_owned())
        .await?;

    Ok(route_advertisement_summary(advertisement))
}

pub(crate) async fn refresh_route_advertisement(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    now_millis: i64,
) -> Result<RouteAdvertisementSummary, HognetSdkError> {
    let Some(stored) = storage
        .get_user_route_advertisement(&identity.user_id)
        .await?
    else {
        return publish_route_advertisement(storage, identity, now_millis).await;
    };
    let advertisement = stored.advertisement;

    if advertisement.expires_at.0 <= now_millis {
        return publish_route_advertisement(storage, identity, now_millis).await;
    }

    let age = now_millis.saturating_sub(advertisement.issued_at.0);
    if age < AUTOMATIC_REFRESH_COOLDOWN_MILLIS || age < REFRESH_AFTER_MILLIS {
        return Ok(route_advertisement_summary(advertisement));
    }

    publish_route_advertisement(storage, identity, now_millis).await
}

pub(crate) async fn set_preferred_route_policy(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    policy: PreferredRoutePolicySummary,
    now_millis: i64,
) -> Result<PreferredRoutePolicySummary, HognetSdkError> {
    let policy = preferred_route_policy_from_summary(policy)?;
    let policy_json = serde_json::to_string(&policy)
        .map_err(|error| HognetSdkError::Storage(error.to_string()))?;

    storage
        .save_local_route_policy(identity.user_id.clone(), policy_json, now_millis)
        .await?;

    // A manual policy change is local intent and bypasses the automatic refresh cooldown.
    publish_route_advertisement(storage, identity, now_millis).await?;

    Ok(preferred_route_policy_summary(&policy))
}

pub(crate) async fn load_preferred_route_policy(
    storage: &SqliteStorage,
    local_user_id: &UserId,
) -> Result<PreferredRoutePolicy, HognetSdkError> {
    let Some(stored) = storage.load_local_route_policy(local_user_id).await? else {
        return Ok(PreferredRoutePolicy::Automatic);
    };

    serde_json::from_str(&stored.policy_json)
        .map_err(|error| HognetSdkError::Storage(error.to_string()))
}

async fn build_route_advertisement(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    now_millis: i64,
) -> Result<UserRouteAdvertisement, HognetSdkError> {
    let now = Timestamp(now_millis);
    let expires_at = Timestamp(now_millis.saturating_add(MAX_ADVERTISEMENT_LIFETIME_MILLIS));
    let descriptors = storage.list_node_descriptors().await?;
    let (node_scores, endpoint_scores) =
        routing::load_scores_for_descriptors(storage, &descriptors, now).await?;
    let policy = load_preferred_route_policy(storage, &identity.user_id).await?;
    let mut candidates = select_local_advertisement_candidates(
        &descriptors,
        &node_scores,
        &endpoint_scores,
        &policy,
        now,
    );
    for candidate in &mut candidates {
        if candidate.expires_at > expires_at {
            candidate.expires_at = expires_at;
        }
    }

    let sequence = storage
        .get_user_route_advertisement(&identity.user_id)
        .await?
        .map(|stored| stored.advertisement.sequence.saturating_add(1))
        .unwrap_or(1);
    let mut advertisement = UserRouteAdvertisement {
        user_id: identity.user_id.clone(),
        sequence,
        issued_at: now,
        expires_at,
        candidates,
        signature: Vec::new(),
    };
    advertisement.signature = identity.sign(&advertisement.signing_bytes());
    advertisement
        .validate_bounds()
        .map_err(|_| HognetSdkError::InvalidRouteAdvertisement)?;

    Ok(advertisement)
}

fn route_advertisement_summary(advertisement: UserRouteAdvertisement) -> RouteAdvertisementSummary {
    RouteAdvertisementSummary {
        user_id: advertisement.user_id.0,
        sequence: advertisement.sequence,
        issued_at_millis: advertisement.issued_at.0,
        expires_at_millis: advertisement.expires_at.0,
        candidates: advertisement
            .candidates
            .into_iter()
            .map(routing::route_advertisement_candidate_summary)
            .collect(),
        signature: advertisement.signature,
    }
}

fn preferred_route_policy_from_summary(
    summary: PreferredRoutePolicySummary,
) -> Result<PreferredRoutePolicy, HognetSdkError> {
    match summary.policy.as_str() {
        "automatic" => Ok(PreferredRoutePolicy::Automatic),
        "pinned_preferred" => Ok(PreferredRoutePolicy::PinnedPreferred {
            node_id: required_node_id(summary.pinned_node_id)?,
        }),
        "pinned_strict" => Ok(PreferredRoutePolicy::PinnedStrict {
            node_id: required_node_id(summary.pinned_node_id)?,
        }),
        "privacy_first" => Ok(PreferredRoutePolicy::PrivacyFirst),
        "resilience_first" => Ok(PreferredRoutePolicy::ResilienceFirst),
        _ => Err(HognetSdkError::Storage("invalid route policy".to_owned())),
    }
}

fn preferred_route_policy_summary(policy: &PreferredRoutePolicy) -> PreferredRoutePolicySummary {
    match policy {
        PreferredRoutePolicy::Automatic => PreferredRoutePolicySummary {
            policy: "automatic".to_owned(),
            pinned_node_id: None,
        },
        PreferredRoutePolicy::PinnedPreferred { node_id } => PreferredRoutePolicySummary {
            policy: "pinned_preferred".to_owned(),
            pinned_node_id: Some(node_id.0.clone()),
        },
        PreferredRoutePolicy::PinnedStrict { node_id } => PreferredRoutePolicySummary {
            policy: "pinned_strict".to_owned(),
            pinned_node_id: Some(node_id.0.clone()),
        },
        PreferredRoutePolicy::PrivacyFirst => PreferredRoutePolicySummary {
            policy: "privacy_first".to_owned(),
            pinned_node_id: None,
        },
        PreferredRoutePolicy::ResilienceFirst => PreferredRoutePolicySummary {
            policy: "resilience_first".to_owned(),
            pinned_node_id: None,
        },
    }
}

fn required_node_id(node_id: Option<String>) -> Result<NodeId, HognetSdkError> {
    node_id
        .filter(|node_id| !node_id.trim().is_empty())
        .map(NodeId)
        .ok_or_else(|| HognetSdkError::Storage("pinned node id is required".to_owned()))
}
