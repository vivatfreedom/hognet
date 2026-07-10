use std::cmp::Ordering;
use std::collections::BTreeMap;

use hognet_protocol::{
    NodeCapability, NodeDescriptor, RouteCandidate, RouteCandidateTarget, RoutePurpose,
};
use hognet_types::{NodeId, Timestamp};
use serde::{Deserialize, Serialize};

use crate::{EndpointScore, NodeReachability, NodeScore};

const AUTOMATIC_HYSTERESIS_SCORE_DELTA: u32 = 5;
const MAX_LOCAL_ADVERTISEMENT_CANDIDATES: usize = 6;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreferredRoutePolicy {
    #[default]
    Automatic,
    PinnedPreferred {
        node_id: NodeId,
    },
    PinnedStrict {
        node_id: NodeId,
    },
    PrivacyFirst,
    ResilienceFirst,
}

pub fn select_local_advertisement_candidates(
    descriptors: &[NodeDescriptor],
    node_scores: &[NodeScore],
    endpoint_scores: &[EndpointScore],
    policy: &PreferredRoutePolicy,
    now: Timestamp,
) -> Vec<RouteCandidate> {
    let node_scores = node_scores
        .iter()
        .map(|score| (&score.node_id, score))
        .collect::<BTreeMap<_, _>>();
    let mut candidates = descriptors
        .iter()
        .enumerate()
        .filter(|(_, descriptor)| descriptor_is_valid(descriptor, now))
        .filter(|(_, descriptor)| node_supports_purpose(descriptor, &RoutePurpose::MessageDelivery))
        .filter(|(_, descriptor)| {
            node_is_usable_for_normal_routes(descriptor, &node_scores, endpoint_scores)
        })
        .map(|(index, descriptor)| LocalCandidate {
            descriptor,
            original_index: index,
            score: node_scores
                .get(&descriptor.node_id)
                .map(|score| score.score)
                .unwrap_or(50),
        })
        .collect::<Vec<_>>();

    if let PreferredRoutePolicy::PinnedStrict { node_id } = policy {
        candidates.retain(|candidate| candidate.descriptor.node_id == *node_id);
    }

    apply_policy_order(&mut candidates, policy);

    candidates
        .into_iter()
        .take(MAX_LOCAL_ADVERTISEMENT_CANDIDATES)
        .enumerate()
        .map(|(priority, candidate)| RouteCandidate {
            purpose: RoutePurpose::MessageDelivery,
            target: RouteCandidateTarget::Node {
                node_id: candidate.descriptor.node_id.clone(),
            },
            priority: u16::try_from(priority).unwrap_or(u16::MAX),
            expires_at: candidate.descriptor.expires_at,
        })
        .collect()
}

pub(crate) fn descriptor_is_valid(descriptor: &NodeDescriptor, now: Timestamp) -> bool {
    descriptor.expires_at > now && !descriptor.endpoints.is_empty()
}

pub(crate) fn node_supports_purpose(descriptor: &NodeDescriptor, purpose: &RoutePurpose) -> bool {
    match purpose {
        RoutePurpose::MessageDelivery => {
            descriptor.supports(NodeCapability::Mailbox)
                || descriptor.supports(NodeCapability::RelayForward)
                || descriptor.supports(NodeCapability::TrustedRepeater)
        }
        RoutePurpose::MailboxSync => descriptor.supports(NodeCapability::Mailbox),
        RoutePurpose::Rendezvous => {
            descriptor.supports(NodeCapability::Rendezvous)
                || descriptor.supports(NodeCapability::P2pRendezvous)
        }
        RoutePurpose::BlobTransfer => descriptor.supports(NodeCapability::BlobStore),
        RoutePurpose::Presence => {
            descriptor.supports(NodeCapability::Mailbox)
                || descriptor.supports(NodeCapability::Rendezvous)
                || descriptor.supports(NodeCapability::P2pRendezvous)
        }
        RoutePurpose::CallMediaRelay => descriptor.call_relay_service_is_usable(),
        RoutePurpose::Unknown(_) => false,
    }
}

pub(crate) fn node_is_usable_for_normal_routes(
    descriptor: &NodeDescriptor,
    node_scores: &BTreeMap<&NodeId, &NodeScore>,
    endpoint_scores: &[EndpointScore],
) -> bool {
    let mut saw_endpoint_score = false;

    for endpoint in &descriptor.endpoints {
        let endpoint_score = endpoint_scores.iter().find(|score| {
            score.node_id == descriptor.node_id && score.endpoint_id == endpoint.endpoint_id
        });

        if let Some(score) = endpoint_score {
            saw_endpoint_score = true;
            if score.reachability != NodeReachability::Unreachable {
                return true;
            }
        }
    }

    if saw_endpoint_score {
        return true;
    }

    node_scores
        .get(&descriptor.node_id)
        .is_none_or(|score| score.reachability != NodeReachability::Unreachable)
}

fn apply_policy_order(candidates: &mut [LocalCandidate<'_>], policy: &PreferredRoutePolicy) {
    match policy {
        PreferredRoutePolicy::PinnedPreferred { node_id } => {
            sort_with_pin(candidates, Some(node_id), false);
        }
        PreferredRoutePolicy::PinnedStrict { node_id } => {
            sort_with_pin(candidates, Some(node_id), true);
        }
        // PrivacyFirst intentionally follows Automatic until privacy-specific scoring inputs exist.
        PreferredRoutePolicy::PrivacyFirst | PreferredRoutePolicy::Automatic => {
            sort_automatic(candidates);
        }
        PreferredRoutePolicy::ResilienceFirst => {
            candidates.sort_by(|left, right| {
                right
                    .score
                    .cmp(&left.score)
                    .then(left.original_index.cmp(&right.original_index))
            });
        }
    }
}

fn sort_with_pin(
    candidates: &mut [LocalCandidate<'_>],
    pinned_node_id: Option<&NodeId>,
    strict: bool,
) {
    candidates.sort_by(|left, right| {
        let left_pinned = pinned_node_id == Some(&left.descriptor.node_id);
        let right_pinned = pinned_node_id == Some(&right.descriptor.node_id);

        match (left_pinned, right_pinned) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            _ if strict => left.original_index.cmp(&right.original_index),
            _ => score_order(left, right),
        }
    });
}

fn sort_automatic(candidates: &mut [LocalCandidate<'_>]) {
    candidates.sort_by(score_order);
}

fn score_order(left: &LocalCandidate<'_>, right: &LocalCandidate<'_>) -> Ordering {
    let delta = left.score.abs_diff(right.score);
    if delta <= AUTOMATIC_HYSTERESIS_SCORE_DELTA {
        return left.original_index.cmp(&right.original_index);
    }

    right
        .score
        .cmp(&left.score)
        .then(left.original_index.cmp(&right.original_index))
}

#[derive(Clone, Copy)]
struct LocalCandidate<'a> {
    descriptor: &'a NodeDescriptor,
    original_index: usize,
    score: u32,
}
