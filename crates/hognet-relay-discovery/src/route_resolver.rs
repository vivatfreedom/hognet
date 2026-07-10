use std::collections::{BTreeMap, BTreeSet};

use hognet_protocol::{
    CallRelayService, IceServerKind, NodeDescriptor, NodeEndpoint, NodeTransport, RouteCandidate,
    RouteCandidateTarget, RoutePurpose, UserRouteAdvertisement,
};
use hognet_types::{EndpointId, NodeId, Timestamp, UserId};
use serde::{Deserialize, Serialize};

use crate::{
    EndpointEffectiveCost, EndpointScore, NodeReachability, NodeScore, PreferredRoutePolicy,
    descriptor_is_valid, node_is_usable_for_normal_routes, node_supports_purpose,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteResolveRequest {
    pub target_user_id: UserId,
    pub purpose: RoutePurpose,
    pub now: Timestamp,
    pub cached_advertisement: Option<UserRouteAdvertisement>,
    pub node_descriptors: Vec<NodeDescriptor>,
    pub active_direct_sessions: Vec<ActiveDirectSession>,
    pub node_scores: Vec<NodeScore>,
    pub endpoint_scores: Vec<EndpointScore>,
    pub local_policy: PreferredRoutePolicy,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteResolution {
    pub target_user_id: UserId,
    pub purpose: RoutePurpose,
    pub routes: Vec<ResolvedRoute>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedRoute {
    pub purpose: RoutePurpose,
    pub source: ResolvedRouteSource,
    pub target: ResolvedRouteTarget,
    pub priority: u16,
    pub expires_at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolvedRouteSource {
    ActiveDirectSession,
    AdvertisementPreferred,
    AdvertisementFallback,
    LocalNodePool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "target_kind", rename_all = "snake_case")]
pub enum ResolvedRouteTarget {
    Direct {
        encrypted_hint: Vec<u8>,
    },
    Node {
        node_id: NodeId,
        endpoints: Vec<ResolvedEndpoint>,
    },
    CallRelay {
        node_id: NodeId,
        service: ResolvedCallRelayService,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedEndpoint {
    pub endpoint_id: EndpointId,
    pub transport: NodeTransport,
    pub address: String,
    pub score: u32,
    pub effective_cost: Option<EndpointEffectiveCost>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedCallRelayService {
    pub credential_endpoint: ResolvedEndpoint,
    pub ice_servers: Vec<ResolvedIceServer>,
    pub limits: Option<ResolvedCallRelayLimits>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedIceServer {
    pub kind: String,
    pub urls: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedCallRelayLimits {
    pub max_bandwidth_bps_per_allocation: Option<u64>,
    pub max_relayed_call_seconds: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveDirectSession {
    pub target_user_id: UserId,
    pub encrypted_hint: Vec<u8>,
    pub expires_at: Timestamp,
}

pub struct RouteResolver;

impl RouteResolver {
    pub fn resolve(request: RouteResolveRequest) -> RouteResolution {
        if matches!(request.purpose, RoutePurpose::Unknown(_)) {
            return RouteResolution {
                target_user_id: request.target_user_id,
                purpose: request.purpose,
                routes: Vec::new(),
            };
        }

        let target_user_id = request.target_user_id.clone();
        let purpose = request.purpose.clone();
        let mut state = ResolveState::new(&request);

        if request.purpose == RoutePurpose::MessageDelivery {
            state.push_active_direct_sessions();
        }

        if let Some(advertisement) = fresh_advertisement(&request) {
            if request.purpose == RoutePurpose::MessageDelivery {
                state.push_advertisement_direct_candidates(
                    advertisement,
                    &RoutePurpose::MessageDelivery,
                );
                state.push_advertisement_node_candidates(
                    advertisement,
                    &RoutePurpose::Rendezvous,
                    ResolvedRouteSource::AdvertisementPreferred,
                );
            }

            state.push_advertisement_node_candidates(
                advertisement,
                &request.purpose,
                ResolvedRouteSource::AdvertisementPreferred,
            );
            state.push_advertisement_node_candidates(
                advertisement,
                &request.purpose,
                ResolvedRouteSource::AdvertisementFallback,
            );
        }

        state.push_local_node_pool_candidates();

        RouteResolution {
            target_user_id,
            purpose,
            routes: state.routes,
        }
    }
}

struct ResolveState<'a> {
    request: &'a RouteResolveRequest,
    descriptors: BTreeMap<&'a NodeId, &'a NodeDescriptor>,
    node_scores: BTreeMap<&'a NodeId, &'a NodeScore>,
    endpoint_scores: BTreeMap<(&'a NodeId, &'a EndpointId), &'a EndpointScore>,
    routes: Vec<ResolvedRoute>,
    used_node_route_keys: BTreeSet<(RoutePurpose, NodeId)>,
}

impl<'a> ResolveState<'a> {
    fn new(request: &'a RouteResolveRequest) -> Self {
        Self {
            request,
            descriptors: request
                .node_descriptors
                .iter()
                .map(|descriptor| (&descriptor.node_id, descriptor))
                .collect(),
            node_scores: request
                .node_scores
                .iter()
                .map(|score| (&score.node_id, score))
                .collect(),
            endpoint_scores: request
                .endpoint_scores
                .iter()
                .map(|score| ((&score.node_id, &score.endpoint_id), score))
                .collect(),
            routes: Vec::new(),
            used_node_route_keys: BTreeSet::new(),
        }
    }

    fn push_active_direct_sessions(&mut self) {
        let mut sessions = self
            .request
            .active_direct_sessions
            .iter()
            .filter(|session| session.target_user_id == self.request.target_user_id)
            .filter(|session| session.expires_at > self.request.now)
            .collect::<Vec<_>>();

        sessions.sort_by(|left, right| left.expires_at.cmp(&right.expires_at));

        for (priority, session) in sessions.into_iter().enumerate() {
            self.routes.push(ResolvedRoute {
                purpose: self.request.purpose.clone(),
                source: ResolvedRouteSource::ActiveDirectSession,
                target: ResolvedRouteTarget::Direct {
                    encrypted_hint: session.encrypted_hint.clone(),
                },
                priority: u16::try_from(priority).unwrap_or(u16::MAX),
                expires_at: Some(session.expires_at),
            });
        }
    }

    fn push_advertisement_direct_candidates(
        &mut self,
        advertisement: &UserRouteAdvertisement,
        purpose: &RoutePurpose,
    ) {
        for candidate in sorted_fresh_candidates(advertisement, purpose, self.request.now)
            .into_iter()
            .filter(|candidate| matches!(candidate.target, RouteCandidateTarget::Direct { .. }))
        {
            if let RouteCandidateTarget::Direct { encrypted_hint } = &candidate.target {
                self.routes.push(ResolvedRoute {
                    purpose: purpose.clone(),
                    source: ResolvedRouteSource::AdvertisementPreferred,
                    target: ResolvedRouteTarget::Direct {
                        encrypted_hint: encrypted_hint.clone(),
                    },
                    priority: candidate.priority,
                    expires_at: Some(candidate.expires_at),
                });
            }
        }
    }

    fn push_advertisement_node_candidates(
        &mut self,
        advertisement: &UserRouteAdvertisement,
        purpose: &RoutePurpose,
        source: ResolvedRouteSource,
    ) {
        let candidates = sorted_fresh_candidates(advertisement, purpose, self.request.now)
            .into_iter()
            .filter(|candidate| self.is_resolvable_node_candidate(candidate, purpose))
            .collect::<Vec<_>>();
        let split_index = 2usize.min(candidates.len());
        let selected = match source {
            ResolvedRouteSource::AdvertisementPreferred => &candidates[..split_index],
            ResolvedRouteSource::AdvertisementFallback => &candidates[split_index..],
            ResolvedRouteSource::ActiveDirectSession | ResolvedRouteSource::LocalNodePool => &[],
        };

        for candidate in selected {
            let RouteCandidateTarget::Node { node_id } = &candidate.target else {
                continue;
            };
            if self.has_used_node_route(purpose, node_id) {
                continue;
            }
            let Some(descriptor) = self.descriptors.get(node_id) else {
                continue;
            };
            let Some(target) = self.resolve_route_target(descriptor, purpose) else {
                continue;
            };

            self.mark_node_route_used(purpose, node_id);
            self.routes.push(ResolvedRoute {
                purpose: purpose.clone(),
                source: source.clone(),
                target,
                priority: candidate.priority,
                expires_at: Some(candidate.expires_at),
            });
        }
    }

    fn push_local_node_pool_candidates(&mut self) {
        let mut descriptors = self
            .request
            .node_descriptors
            .iter()
            .enumerate()
            .filter(|(_, descriptor)| {
                !self.has_used_node_route(&self.request.purpose, &descriptor.node_id)
            })
            .filter(|(_, descriptor)| self.node_allowed_by_policy(&descriptor.node_id))
            .filter(|(_, descriptor)| self.node_can_resolve(descriptor, &self.request.purpose))
            .map(|(index, descriptor)| {
                let score = self
                    .node_scores
                    .get(&descriptor.node_id)
                    .map(|score| score.score)
                    .unwrap_or(50);
                (index, score, descriptor)
            })
            .collect::<Vec<_>>();

        sort_local_descriptors(&mut descriptors, &self.request.local_policy);

        for (priority, (_, _, descriptor)) in descriptors.into_iter().enumerate() {
            let route_purpose = self.request.purpose.clone();
            let Some(target) = self.resolve_route_target(descriptor, &route_purpose) else {
                continue;
            };

            self.mark_node_route_used(&route_purpose, &descriptor.node_id);
            self.routes.push(ResolvedRoute {
                purpose: self.request.purpose.clone(),
                source: ResolvedRouteSource::LocalNodePool,
                target,
                priority: u16::try_from(priority).unwrap_or(u16::MAX),
                expires_at: Some(descriptor.expires_at),
            });
        }
    }

    fn node_can_resolve(&self, descriptor: &NodeDescriptor, purpose: &RoutePurpose) -> bool {
        if *purpose == RoutePurpose::CallMediaRelay {
            return descriptor_is_valid(descriptor, self.request.now)
                && descriptor.call_relay_service_is_usable();
        }

        descriptor_is_valid(descriptor, self.request.now)
            && node_supports_purpose(descriptor, purpose)
            && node_is_usable_for_normal_routes(
                descriptor,
                &self.node_scores,
                &self.request.endpoint_scores,
            )
    }

    fn is_resolvable_node_candidate(
        &self,
        candidate: &RouteCandidate,
        purpose: &RoutePurpose,
    ) -> bool {
        let RouteCandidateTarget::Node { node_id } = &candidate.target else {
            return false;
        };
        let Some(descriptor) = self.descriptors.get(node_id) else {
            return false;
        };

        self.node_can_resolve(descriptor, purpose)
            && self.resolve_route_target(descriptor, purpose).is_some()
            && self.node_allowed_by_policy(node_id)
    }

    fn node_allowed_by_policy(&self, node_id: &NodeId) -> bool {
        match &self.request.local_policy {
            PreferredRoutePolicy::PinnedStrict {
                node_id: pinned_node_id,
            } => node_id == pinned_node_id,
            PreferredRoutePolicy::Automatic
            | PreferredRoutePolicy::PinnedPreferred { .. }
            | PreferredRoutePolicy::PrivacyFirst
            | PreferredRoutePolicy::ResilienceFirst => true,
        }
    }

    fn has_used_node_route(&self, purpose: &RoutePurpose, node_id: &NodeId) -> bool {
        self.used_node_route_keys
            .contains(&(purpose.clone(), node_id.clone()))
    }

    fn mark_node_route_used(&mut self, purpose: &RoutePurpose, node_id: &NodeId) {
        self.used_node_route_keys
            .insert((purpose.clone(), node_id.clone()));
    }

    fn resolve_route_target(
        &self,
        descriptor: &NodeDescriptor,
        purpose: &RoutePurpose,
    ) -> Option<ResolvedRouteTarget> {
        if *purpose == RoutePurpose::CallMediaRelay {
            return self.resolve_call_relay_service(descriptor).map(|service| {
                ResolvedRouteTarget::CallRelay {
                    node_id: descriptor.node_id.clone(),
                    service,
                }
            });
        }

        let endpoints = self.resolve_endpoints(descriptor);
        if endpoints.is_empty() {
            return None;
        }

        Some(ResolvedRouteTarget::Node {
            node_id: descriptor.node_id.clone(),
            endpoints,
        })
    }

    fn resolve_call_relay_service(
        &self,
        descriptor: &NodeDescriptor,
    ) -> Option<ResolvedCallRelayService> {
        if !descriptor.call_relay_service_is_usable() {
            return None;
        }

        let service = descriptor.services.call_relay.as_ref()?;
        let endpoint = descriptor.endpoint_by_id(&service.credential_endpoint_id)?;
        let credential_endpoint = self.resolve_endpoint(descriptor, endpoint)?;
        let ice_servers = resolved_ice_servers(service);
        if ice_servers.is_empty() {
            return None;
        }

        Some(ResolvedCallRelayService {
            credential_endpoint,
            ice_servers,
            limits: service
                .limits
                .as_ref()
                .map(|limits| ResolvedCallRelayLimits {
                    max_bandwidth_bps_per_allocation: limits.max_bandwidth_bps_per_allocation,
                    max_relayed_call_seconds: limits.max_relayed_call_seconds,
                }),
        })
    }

    fn resolve_endpoints(&self, descriptor: &NodeDescriptor) -> Vec<ResolvedEndpoint> {
        let mut endpoints = descriptor
            .endpoints
            .iter()
            .filter(|endpoint| !matches!(endpoint.transport, NodeTransport::Unknown(_)))
            .filter(|endpoint| !self.endpoint_is_unreachable(descriptor, endpoint))
            .filter_map(|endpoint| self.resolve_endpoint(descriptor, endpoint))
            .collect::<Vec<_>>();

        if endpoints.is_empty() {
            endpoints = descriptor
                .endpoints
                .iter()
                .filter(|endpoint| !matches!(endpoint.transport, NodeTransport::Unknown(_)))
                .filter_map(|endpoint| self.resolve_endpoint(descriptor, endpoint))
                .collect::<Vec<_>>();
        }

        endpoints.sort_by(|left, right| {
            right
                .score
                .cmp(&left.score)
                .then(
                    left.effective_cost
                        .unwrap_or(EndpointEffectiveCost(u32::from(u16::MAX)))
                        .cmp(
                            &right
                                .effective_cost
                                .unwrap_or(EndpointEffectiveCost(u32::from(u16::MAX))),
                        ),
                )
                .then(left.endpoint_id.cmp(&right.endpoint_id))
        });

        endpoints
    }

    fn endpoint_is_unreachable(
        &self,
        descriptor: &NodeDescriptor,
        endpoint: &NodeEndpoint,
    ) -> bool {
        self.endpoint_scores
            .get(&(&descriptor.node_id, &endpoint.endpoint_id))
            .is_some_and(|score| score.reachability == NodeReachability::Unreachable)
    }

    fn resolve_endpoint(
        &self,
        descriptor: &NodeDescriptor,
        endpoint: &NodeEndpoint,
    ) -> Option<ResolvedEndpoint> {
        let endpoint_score = self
            .endpoint_scores
            .get(&(&descriptor.node_id, &endpoint.endpoint_id));

        let score = endpoint_score
            .map(|score| score.quality_score(self.request.now))
            .unwrap_or(50u32.saturating_sub(u32::from(endpoint.priority).min(30)));
        let effective_cost = endpoint_score
            .and_then(|score| score.last_effective_cost)
            .or(Some(EndpointEffectiveCost(u32::from(
                endpoint.declared_cost,
            ))));

        Some(ResolvedEndpoint {
            endpoint_id: endpoint.endpoint_id.clone(),
            transport: endpoint.transport.clone(),
            address: endpoint.address.clone(),
            score,
            effective_cost,
        })
    }
}

fn resolved_ice_servers(service: &CallRelayService) -> Vec<ResolvedIceServer> {
    service
        .ice_servers
        .iter()
        .filter_map(|server| {
            let kind = match server.kind {
                IceServerKind::Stun => "stun",
                IceServerKind::Turn => "turn",
                IceServerKind::Turns => "turns",
                IceServerKind::Unknown(_) => return None,
            };

            Some(ResolvedIceServer {
                kind: kind.to_owned(),
                urls: server.urls.clone(),
            })
        })
        .collect()
}

fn fresh_advertisement(request: &RouteResolveRequest) -> Option<&UserRouteAdvertisement> {
    request
        .cached_advertisement
        .as_ref()
        .filter(|advertisement| advertisement.user_id == request.target_user_id)
        .filter(|advertisement| advertisement.expires_at > request.now)
}

fn sorted_fresh_candidates<'a>(
    advertisement: &'a UserRouteAdvertisement,
    purpose: &RoutePurpose,
    now: Timestamp,
) -> Vec<&'a RouteCandidate> {
    let mut candidates = advertisement
        .candidates
        .iter()
        .filter(|candidate| candidate.purpose == *purpose)
        .filter(|candidate| candidate.expires_at > now)
        .collect::<Vec<_>>();

    candidates.sort_by(|left, right| {
        left.priority
            .cmp(&right.priority)
            .then(left.expires_at.cmp(&right.expires_at))
    });

    candidates
}

fn sort_local_descriptors(
    descriptors: &mut [(usize, u32, &NodeDescriptor)],
    policy: &PreferredRoutePolicy,
) {
    match policy {
        PreferredRoutePolicy::PinnedPreferred { node_id }
        | PreferredRoutePolicy::PinnedStrict { node_id } => {
            descriptors.sort_by(|left, right| {
                let left_pinned = &left.2.node_id == node_id;
                let right_pinned = &right.2.node_id == node_id;
                match (left_pinned, right_pinned) {
                    (true, false) => std::cmp::Ordering::Less,
                    (false, true) => std::cmp::Ordering::Greater,
                    _ => score_or_stable_order(left, right),
                }
            });
        }
        PreferredRoutePolicy::ResilienceFirst => {
            descriptors.sort_by(|left, right| {
                right
                    .1
                    .cmp(&left.1)
                    .then(left.0.cmp(&right.0))
                    .then(left.2.node_id.cmp(&right.2.node_id))
            });
        }
        PreferredRoutePolicy::Automatic | PreferredRoutePolicy::PrivacyFirst => {
            descriptors.sort_by(score_or_stable_order);
        }
    }
}

fn score_or_stable_order(
    left: &(usize, u32, &NodeDescriptor),
    right: &(usize, u32, &NodeDescriptor),
) -> std::cmp::Ordering {
    if left.1.abs_diff(right.1) <= 5 {
        return left.0.cmp(&right.0);
    }

    right
        .1
        .cmp(&left.1)
        .then(left.0.cmp(&right.0))
        .then(left.2.node_id.cmp(&right.2.node_id))
}
