use std::collections::BTreeSet;

use hognet_protocol::{
    CallRelayLimits, CallRelayService, EndpointMetadata, IceServerDescriptor, IceServerKind,
    NodeCapability, NodeDescriptor, NodeEndpoint, NodeServices, NodeTransport, RouteCandidate,
    RouteCandidateTarget, RoutePurpose, UserRouteAdvertisement,
};
use hognet_relay_discovery::{
    ActiveDirectSession, EndpointEffectiveCost, EndpointScore, NodeReachability, NodeScore,
    PreferredRoutePolicy, ResolvedRouteSource, ResolvedRouteTarget, RouteResolveRequest,
    RouteResolver, select_local_advertisement_candidates,
};
use hognet_types::{EndpointId, NodeId, Timestamp, UserId};

#[test]
fn resolver_prefers_active_direct_session_for_message_delivery() {
    let now = Timestamp(1_000);
    let target_user_id = user_id("user:target");
    let advertised_node = descriptor("node:advertised", &[NodeCapability::Mailbox], now);
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: target_user_id.clone(),
        purpose: RoutePurpose::MessageDelivery,
        now,
        cached_advertisement: Some(advertisement(
            target_user_id.clone(),
            now,
            vec![candidate_node(
                RoutePurpose::MessageDelivery,
                "node:advertised",
                0,
                Timestamp(2_000),
            )],
        )),
        node_descriptors: vec![advertised_node],
        active_direct_sessions: vec![ActiveDirectSession {
            target_user_id: target_user_id.clone(),
            encrypted_hint: vec![7, 7, 7],
            expires_at: Timestamp(1_500),
        }],
        node_scores: Vec::new(),
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::Automatic,
    });

    assert_eq!(resolution.target_user_id, target_user_id);
    assert_eq!(resolution.purpose, RoutePurpose::MessageDelivery);
    assert_eq!(
        resolution.routes[0].source,
        ResolvedRouteSource::ActiveDirectSession
    );
    assert_eq!(
        resolution.routes[0].target,
        ResolvedRouteTarget::Direct {
            encrypted_hint: vec![7, 7, 7]
        }
    );
}

#[test]
fn resolver_prefers_fresh_advertisement_over_local_pool_order() {
    let now = Timestamp(1_000);
    let target_user_id = user_id("user:target");
    let local_first = descriptor("node:local-first", &[NodeCapability::Mailbox], now);
    let advertised = descriptor("node:advertised", &[NodeCapability::Mailbox], now);
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: target_user_id.clone(),
        purpose: RoutePurpose::MessageDelivery,
        now,
        cached_advertisement: Some(advertisement(
            target_user_id,
            now,
            vec![candidate_node(
                RoutePurpose::MessageDelivery,
                "node:advertised",
                10,
                Timestamp(2_000),
            )],
        )),
        node_descriptors: vec![local_first, advertised],
        active_direct_sessions: Vec::new(),
        node_scores: Vec::new(),
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::Automatic,
    });

    assert_eq!(first_node_id(&resolution.routes[0]), "node:advertised");
    assert_eq!(
        resolution.routes[0].source,
        ResolvedRouteSource::AdvertisementPreferred
    );
}

#[test]
fn resolver_applies_strict_pin_to_advertised_node_candidates() {
    let now = Timestamp(1_000);
    let target_user_id = user_id("user:target");
    let non_pinned = descriptor("node:non-pinned", &[NodeCapability::Mailbox], now);
    let pinned = descriptor("node:pinned", &[NodeCapability::Mailbox], now);
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: target_user_id.clone(),
        purpose: RoutePurpose::MessageDelivery,
        now,
        cached_advertisement: Some(advertisement(
            target_user_id,
            now,
            vec![
                candidate_node(
                    RoutePurpose::MessageDelivery,
                    "node:non-pinned",
                    0,
                    Timestamp(2_000),
                ),
                candidate_node(
                    RoutePurpose::MessageDelivery,
                    "node:pinned",
                    1,
                    Timestamp(2_000),
                ),
            ],
        )),
        node_descriptors: vec![non_pinned, pinned],
        active_direct_sessions: Vec::new(),
        node_scores: Vec::new(),
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::PinnedStrict {
            node_id: node_id("node:pinned"),
        },
    });

    assert_eq!(first_node_id(&resolution.routes[0]), "node:pinned");
    assert_eq!(
        source_for_node(&resolution.routes, "node:pinned"),
        Some(ResolvedRouteSource::AdvertisementPreferred)
    );
    assert_eq!(source_for_node(&resolution.routes, "node:non-pinned"), None);
}

#[test]
fn resolver_strict_pin_falls_back_to_local_pinned_node_when_advertisement_is_not_pinned() {
    let now = Timestamp(1_000);
    let target_user_id = user_id("user:target");
    let non_pinned = descriptor("node:non-pinned", &[NodeCapability::Mailbox], now);
    let pinned = descriptor("node:pinned", &[NodeCapability::Mailbox], now);
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: target_user_id.clone(),
        purpose: RoutePurpose::MessageDelivery,
        now,
        cached_advertisement: Some(advertisement(
            target_user_id,
            now,
            vec![candidate_node(
                RoutePurpose::MessageDelivery,
                "node:non-pinned",
                0,
                Timestamp(2_000),
            )],
        )),
        node_descriptors: vec![non_pinned, pinned],
        active_direct_sessions: Vec::new(),
        node_scores: Vec::new(),
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::PinnedStrict {
            node_id: node_id("node:pinned"),
        },
    });

    assert_eq!(first_node_id(&resolution.routes[0]), "node:pinned");
    assert_eq!(
        source_for_node(&resolution.routes, "node:pinned"),
        Some(ResolvedRouteSource::LocalNodePool)
    );
    assert_eq!(source_for_node(&resolution.routes, "node:non-pinned"), None);
}

#[test]
fn resolver_splits_advertisement_node_candidates_after_filtering_direct_candidates() {
    let now = Timestamp(1_000);
    let target_user_id = user_id("user:target");
    let preferred_node = descriptor("node:preferred", &[NodeCapability::Mailbox], now);
    let second_node = descriptor("node:second", &[NodeCapability::Mailbox], now);
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: target_user_id.clone(),
        purpose: RoutePurpose::MessageDelivery,
        now,
        cached_advertisement: Some(advertisement(
            target_user_id,
            now,
            vec![
                candidate_direct(RoutePurpose::MessageDelivery, vec![1], 0, Timestamp(2_000)),
                candidate_direct(RoutePurpose::MessageDelivery, vec![2], 1, Timestamp(2_000)),
                candidate_node(
                    RoutePurpose::MessageDelivery,
                    "node:preferred",
                    2,
                    Timestamp(2_000),
                ),
                candidate_node(
                    RoutePurpose::MessageDelivery,
                    "node:second",
                    3,
                    Timestamp(2_000),
                ),
            ],
        )),
        node_descriptors: vec![preferred_node, second_node],
        active_direct_sessions: Vec::new(),
        node_scores: Vec::new(),
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::Automatic,
    });

    assert_eq!(
        source_for_node(&resolution.routes, "node:preferred"),
        Some(ResolvedRouteSource::AdvertisementPreferred)
    );
}

#[test]
fn resolver_falls_back_to_local_node_pool_without_advertisement() {
    let now = Timestamp(1_000);
    let local = descriptor("node:local", &[NodeCapability::Mailbox], now);
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: user_id("user:target"),
        purpose: RoutePurpose::MessageDelivery,
        now,
        cached_advertisement: None,
        node_descriptors: vec![local],
        active_direct_sessions: Vec::new(),
        node_scores: Vec::new(),
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::Automatic,
    });

    assert_eq!(first_node_id(&resolution.routes[0]), "node:local");
    assert_eq!(
        resolution.routes[0].source,
        ResolvedRouteSource::LocalNodePool
    );
}

#[test]
fn resolver_ignores_expired_route_candidates() {
    let now = Timestamp(1_000);
    let expired = descriptor("node:expired-candidate", &[NodeCapability::Rendezvous], now);
    let local = descriptor("node:local", &[NodeCapability::Mailbox], now);
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: user_id("user:target"),
        purpose: RoutePurpose::MessageDelivery,
        now,
        cached_advertisement: Some(advertisement(
            user_id("user:target"),
            now,
            vec![candidate_node(
                RoutePurpose::MessageDelivery,
                "node:expired-candidate",
                0,
                now,
            )],
        )),
        node_descriptors: vec![expired, local],
        active_direct_sessions: Vec::new(),
        node_scores: Vec::new(),
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::Automatic,
    });

    assert_eq!(first_node_id(&resolution.routes[0]), "node:local");
    assert_eq!(
        resolution.routes[0].source,
        ResolvedRouteSource::LocalNodePool
    );
}

#[test]
fn resolver_ignores_unknown_route_purposes() {
    let now = Timestamp(1_000);
    let local = descriptor("node:local", &[NodeCapability::Mailbox], now);
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: user_id("user:target"),
        purpose: RoutePurpose::Unknown("emergency_broadcast".to_owned()),
        now,
        cached_advertisement: Some(advertisement(
            user_id("user:target"),
            now,
            vec![candidate_node(
                RoutePurpose::Unknown("emergency_broadcast".to_owned()),
                "node:local",
                0,
                Timestamp(2_000),
            )],
        )),
        node_descriptors: vec![local],
        active_direct_sessions: Vec::new(),
        node_scores: Vec::new(),
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::Automatic,
    });

    assert!(resolution.routes.is_empty());
}

#[test]
fn resolver_requires_mailbox_or_forward_capability_for_message_delivery() {
    let now = Timestamp(1_000);
    let rendezvous_only = descriptor("node:rendezvous", &[NodeCapability::Rendezvous], now);
    let mailbox = descriptor("node:mailbox", &[NodeCapability::Mailbox], now);
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: user_id("user:target"),
        purpose: RoutePurpose::MessageDelivery,
        now,
        cached_advertisement: Some(advertisement(
            user_id("user:target"),
            now,
            vec![candidate_node(
                RoutePurpose::MessageDelivery,
                "node:rendezvous",
                0,
                Timestamp(2_000),
            )],
        )),
        node_descriptors: vec![rendezvous_only, mailbox],
        active_direct_sessions: Vec::new(),
        node_scores: Vec::new(),
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::Automatic,
    });

    assert!(resolution.routes.iter().all(|route| {
        !matches!(
            &route.target,
            ResolvedRouteTarget::Node { node_id, .. } if node_id.0 == "node:rendezvous"
        )
    }));
    assert_eq!(first_node_id(&resolution.routes[0]), "node:mailbox");
}

#[test]
fn resolver_requires_blob_store_for_blob_transfer() {
    let now = Timestamp(1_000);
    let mailbox = descriptor("node:mailbox", &[NodeCapability::Mailbox], now);
    let blob = descriptor("node:blob", &[NodeCapability::BlobStore], now);
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: user_id("user:target"),
        purpose: RoutePurpose::BlobTransfer,
        now,
        cached_advertisement: Some(advertisement(
            user_id("user:target"),
            now,
            vec![
                candidate_node(
                    RoutePurpose::BlobTransfer,
                    "node:mailbox",
                    0,
                    Timestamp(2_000),
                ),
                candidate_node(RoutePurpose::BlobTransfer, "node:blob", 1, Timestamp(2_000)),
            ],
        )),
        node_descriptors: vec![mailbox, blob],
        active_direct_sessions: Vec::new(),
        node_scores: Vec::new(),
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::Automatic,
    });

    assert_eq!(first_node_id(&resolution.routes[0]), "node:blob");
}

#[test]
fn resolver_resolves_call_media_relay_from_call_relay_service() {
    let now = Timestamp(1_000);
    let relay = call_relay_descriptor(
        "node:call-relay",
        now,
        call_relay_service(vec![
            IceServerDescriptor {
                kind: IceServerKind::Turn,
                urls: vec!["turn:relay.example:3478".to_owned()],
            },
            IceServerDescriptor {
                kind: IceServerKind::Turns,
                urls: vec!["turns:relay.example:5349".to_owned()],
            },
        ]),
    );

    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: user_id("user:target"),
        purpose: RoutePurpose::CallMediaRelay,
        now,
        cached_advertisement: None,
        node_descriptors: vec![relay],
        active_direct_sessions: Vec::new(),
        node_scores: Vec::new(),
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::Automatic,
    });

    assert_eq!(resolution.routes.len(), 1);
    assert_eq!(resolution.routes[0].purpose, RoutePurpose::CallMediaRelay);
    match &resolution.routes[0].target {
        ResolvedRouteTarget::CallRelay { node_id, service } => {
            assert_eq!(node_id.0, "node:call-relay");
            assert_eq!(
                service.credential_endpoint.endpoint_id,
                EndpointId("endpoint:credential".to_owned())
            );
            assert_eq!(
                service.credential_endpoint.address,
                "https://node:call-relay.example/calls/credentials"
            );
            assert_eq!(service.ice_servers.len(), 2);
            assert_eq!(service.ice_servers[0].kind, "turn");
            assert_eq!(service.ice_servers[0].urls, ["turn:relay.example:3478"]);
            assert_eq!(service.ice_servers[1].kind, "turns");
            assert_eq!(service.ice_servers[1].urls, ["turns:relay.example:5349"]);
            assert_eq!(
                service
                    .limits
                    .as_ref()
                    .and_then(|limits| limits.max_relayed_call_seconds),
                Some(3_600)
            );
        }
        other => panic!("expected call relay route, got {other:?}"),
    }
}

#[test]
fn resolver_rejects_call_relay_capability_without_service() {
    let now = Timestamp(1_000);
    let relay = descriptor("node:call-relay", &[NodeCapability::CallRelay], now);

    let resolution = RouteResolver::resolve(call_media_request(now, vec![relay]));

    assert!(resolution.routes.is_empty());
}

#[test]
fn resolver_rejects_call_relay_service_without_capability() {
    let now = Timestamp(1_000);
    let mut relay = descriptor("node:call-relay", &[NodeCapability::Mailbox], now);
    relay.services = NodeServices {
        call_relay: Some(call_relay_service(vec![IceServerDescriptor {
            kind: IceServerKind::Turn,
            urls: vec!["turn:relay.example:3478".to_owned()],
        }])),
    };

    let resolution = RouteResolver::resolve(call_media_request(now, vec![relay]));

    assert!(resolution.routes.is_empty());
}

#[test]
fn resolver_rejects_stun_only_call_relay_service() {
    let now = Timestamp(1_000);
    let relay = call_relay_descriptor(
        "node:call-relay",
        now,
        call_relay_service(vec![IceServerDescriptor {
            kind: IceServerKind::Stun,
            urls: vec!["stun:relay.example:3478".to_owned()],
        }]),
    );

    let resolution = RouteResolver::resolve(call_media_request(now, vec![relay]));

    assert!(resolution.routes.is_empty());
}

#[test]
fn resolver_rejects_malformed_ice_server_urls() {
    let now = Timestamp(1_000);
    let relay = call_relay_descriptor(
        "node:call-relay",
        now,
        call_relay_service(vec![IceServerDescriptor {
            kind: IceServerKind::Turn,
            urls: vec!["stun:relay.example:3478".to_owned()],
        }]),
    );

    let resolution = RouteResolver::resolve(call_media_request(now, vec![relay]));

    assert!(resolution.routes.is_empty());
}

#[test]
fn resolver_ignores_ice_server_urls_for_message_delivery() {
    let now = Timestamp(1_000);
    let mut relay = call_relay_descriptor(
        "node:dual-purpose",
        now,
        call_relay_service(vec![IceServerDescriptor {
            kind: IceServerKind::Turn,
            urls: vec!["turn:relay.example:3478".to_owned()],
        }]),
    );
    relay.capabilities.insert(NodeCapability::Mailbox);

    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: user_id("user:target"),
        purpose: RoutePurpose::MessageDelivery,
        now,
        cached_advertisement: None,
        node_descriptors: vec![relay],
        active_direct_sessions: Vec::new(),
        node_scores: Vec::new(),
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::Automatic,
    });

    assert_eq!(resolution.routes.len(), 1);
    match &resolution.routes[0].target {
        ResolvedRouteTarget::Node { endpoints, .. } => {
            assert_eq!(endpoints.len(), 1);
            assert_eq!(
                endpoints[0].address,
                "https://node:dual-purpose.example/calls/credentials"
            );
            assert!(
                !endpoints
                    .iter()
                    .any(|endpoint| endpoint.address.starts_with("turn:"))
            );
        }
        other => panic!("expected node route, got {other:?}"),
    }
}

#[test]
fn resolver_uses_endpoint_scores_before_aggregate_node_score() {
    let now = Timestamp(1_000);
    let node = descriptor_with_endpoints(
        "node:multi",
        &[NodeCapability::Mailbox],
        now,
        &[("endpoint:slow", 0), ("endpoint:fast", 1)],
    );
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: user_id("user:target"),
        purpose: RoutePurpose::MessageDelivery,
        now,
        cached_advertisement: None,
        node_descriptors: vec![node.clone()],
        active_direct_sessions: Vec::new(),
        node_scores: vec![node_score("node:multi", NodeReachability::Reachable, 95)],
        endpoint_scores: vec![
            endpoint_success("node:multi", "endpoint:slow", 200, 50, now),
            endpoint_success("node:multi", "endpoint:fast", 20, 3, now),
        ],
        local_policy: PreferredRoutePolicy::Automatic,
    });

    match &resolution.routes[0].target {
        ResolvedRouteTarget::Node { endpoints, .. } => {
            assert_eq!(
                endpoints[0].endpoint_id,
                EndpointId("endpoint:fast".to_owned())
            );
        }
        ResolvedRouteTarget::Direct { .. } => panic!("expected node route"),
        ResolvedRouteTarget::CallRelay { .. } => panic!("expected node route"),
    }
}

#[test]
fn local_policy_allows_reachable_endpoint_despite_stale_unreachable_node_score() {
    let now = Timestamp(1_000);
    let candidates = select_local_advertisement_candidates(
        &[descriptor(
            "node:recovered",
            &[NodeCapability::Mailbox],
            now,
        )],
        &[node_score(
            "node:recovered",
            NodeReachability::Unreachable,
            90,
        )],
        &[endpoint_success(
            "node:recovered",
            "endpoint:node:recovered",
            30,
            4,
            now,
        )],
        &PreferredRoutePolicy::Automatic,
        now,
    );

    assert_eq!(candidate_node_id(&candidates[0]), "node:recovered");
}

#[test]
fn local_policy_keeps_only_unreachable_node_as_recovery_candidate() {
    let now = Timestamp(1_000);
    let mut score = endpoint_success(
        "node:only-relay",
        "endpoint:node:only-relay",
        30,
        4,
        Timestamp(900),
    );
    score.record_failure(now);

    let candidates = select_local_advertisement_candidates(
        &[descriptor(
            "node:only-relay",
            &[NodeCapability::Mailbox],
            now,
        )],
        &[],
        &[score],
        &PreferredRoutePolicy::Automatic,
        now,
    );

    assert_eq!(candidate_node_id(&candidates[0]), "node:only-relay");
}

#[test]
fn resolver_keeps_only_unreachable_endpoint_as_recovery_route() {
    let now = Timestamp(1_000);
    let node = descriptor("node:only-relay", &[NodeCapability::Mailbox], now);
    let mut score = endpoint_success(
        "node:only-relay",
        "endpoint:node:only-relay",
        30,
        4,
        Timestamp(900),
    );
    score.record_failure(now);

    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: user_id("user:target"),
        purpose: RoutePurpose::MessageDelivery,
        now,
        cached_advertisement: None,
        node_descriptors: vec![node],
        active_direct_sessions: Vec::new(),
        node_scores: Vec::new(),
        endpoint_scores: vec![score],
        local_policy: PreferredRoutePolicy::Automatic,
    });

    match &resolution.routes[0].target {
        ResolvedRouteTarget::Node { node_id, endpoints } => {
            assert_eq!(node_id.0, "node:only-relay");
            assert_eq!(
                endpoints[0].endpoint_id,
                EndpointId("endpoint:node:only-relay".to_owned())
            );
        }
        other => panic!("expected node route, got {other:?}"),
    }
}

#[test]
fn resolver_demotes_all_unreachable_endpoints_without_erasing_node_score() {
    let now = Timestamp(1_000);
    let mut first = endpoint_success("node:unstable", "endpoint:a", 40, 10, Timestamp(900));
    let mut second = endpoint_success("node:unstable", "endpoint:b", 50, 10, Timestamp(900));
    first.record_failure(now);
    second.record_failure(now);

    let score = NodeScore::from_endpoint_scores(true, &[first, second], now);

    assert_eq!(score.reachability, NodeReachability::Unreachable);
    assert!(score.score > 0);

    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: user_id("user:target"),
        purpose: RoutePurpose::MessageDelivery,
        now,
        cached_advertisement: None,
        node_descriptors: vec![descriptor("node:unstable", &[NodeCapability::Mailbox], now)],
        active_direct_sessions: Vec::new(),
        node_scores: vec![score],
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::Automatic,
    });

    assert!(resolution.routes.is_empty());
}

#[test]
fn resolver_keeps_rendezvous_and_message_delivery_routes_for_same_node() {
    let now = Timestamp(1_000);
    let target_user_id = user_id("user:target");
    let shared = descriptor(
        "node:shared",
        &[NodeCapability::Mailbox, NodeCapability::Rendezvous],
        now,
    );
    let resolution = RouteResolver::resolve(RouteResolveRequest {
        target_user_id: target_user_id.clone(),
        purpose: RoutePurpose::MessageDelivery,
        now,
        cached_advertisement: Some(advertisement(
            target_user_id,
            now,
            vec![
                candidate_node(RoutePurpose::Rendezvous, "node:shared", 0, Timestamp(2_000)),
                candidate_node(
                    RoutePurpose::MessageDelivery,
                    "node:shared",
                    1,
                    Timestamp(2_000),
                ),
            ],
        )),
        node_descriptors: vec![shared],
        active_direct_sessions: Vec::new(),
        node_scores: Vec::new(),
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::Automatic,
    });

    assert_eq!(
        source_for_node_and_purpose(&resolution.routes, "node:shared", &RoutePurpose::Rendezvous),
        Some(ResolvedRouteSource::AdvertisementPreferred)
    );
    assert_eq!(
        source_for_node_and_purpose(
            &resolution.routes,
            "node:shared",
            &RoutePurpose::MessageDelivery,
        ),
        Some(ResolvedRouteSource::AdvertisementPreferred)
    );
    assert_eq!(
        resolution
            .routes
            .iter()
            .filter(|route| {
                route.purpose == RoutePurpose::MessageDelivery
                    && matches!(
                        &route.target,
                        ResolvedRouteTarget::Node { node_id, .. } if node_id.0 == "node:shared"
                    )
            })
            .count(),
        1
    );
}

#[test]
fn node_score_aggregation_saturates_high_endpoint_counters() {
    let now = Timestamp(1_000);
    let scores = vec![
        EndpointScore {
            node_id: node_id("node:huge"),
            endpoint_id: EndpointId("endpoint:a".to_owned()),
            reachability: NodeReachability::Unreachable,
            success_count: u64::MAX,
            failure_count: u64::MAX,
            last_success_at: Some(Timestamp(900)),
            last_failure_at: Some(Timestamp(950)),
            last_latency_millis: Some(10),
            last_effective_cost: Some(EndpointEffectiveCost(1)),
            last_checked_at: Some(Timestamp(950)),
        },
        EndpointScore {
            node_id: node_id("node:huge"),
            endpoint_id: EndpointId("endpoint:b".to_owned()),
            reachability: NodeReachability::Unreachable,
            success_count: 10,
            failure_count: 10,
            last_success_at: Some(Timestamp(901)),
            last_failure_at: Some(Timestamp(951)),
            last_latency_millis: Some(20),
            last_effective_cost: Some(EndpointEffectiveCost(2)),
            last_checked_at: Some(Timestamp(951)),
        },
    ];

    let score = NodeScore::from_endpoint_scores(true, &scores, now);

    assert_eq!(score.success_count, u64::MAX);
    assert_eq!(score.failure_count, u64::MAX);
    assert!(score.score <= 30);
}

#[test]
fn automatic_policy_uses_hysteresis_for_small_score_differences() {
    let now = Timestamp(1_000);
    let candidates = select_local_advertisement_candidates(
        &[
            descriptor("node:current", &[NodeCapability::Mailbox], now),
            descriptor("node:slightly-better", &[NodeCapability::Mailbox], now),
        ],
        &[
            node_score("node:current", NodeReachability::Reachable, 80),
            node_score("node:slightly-better", NodeReachability::Reachable, 83),
        ],
        &[
            endpoint_success("node:current", "endpoint:node:current", 40, 10, now),
            endpoint_success(
                "node:slightly-better",
                "endpoint:node:slightly-better",
                30,
                10,
                now,
            ),
        ],
        &PreferredRoutePolicy::Automatic,
        now,
    );

    assert_eq!(candidate_node_id(&candidates[0]), "node:current");
}

#[test]
fn pinned_preferred_node_orders_first_when_valid() {
    let now = Timestamp(1_000);
    let candidates = select_local_advertisement_candidates(
        &[
            descriptor("node:automatic-best", &[NodeCapability::Mailbox], now),
            descriptor("node:pinned", &[NodeCapability::Mailbox], now),
        ],
        &[
            node_score("node:automatic-best", NodeReachability::Reachable, 95),
            node_score("node:pinned", NodeReachability::Reachable, 60),
        ],
        &[
            endpoint_success(
                "node:automatic-best",
                "endpoint:node:automatic-best",
                10,
                1,
                now,
            ),
            endpoint_success("node:pinned", "endpoint:node:pinned", 50, 20, now),
        ],
        &PreferredRoutePolicy::PinnedPreferred {
            node_id: node_id("node:pinned"),
        },
        now,
    );

    assert_eq!(candidate_node_id(&candidates[0]), "node:pinned");
}

#[test]
fn invalid_pinned_node_is_not_advertised_as_usable() {
    let now = Timestamp(1_000);
    let candidates = select_local_advertisement_candidates(
        &[
            descriptor_expiring_at(
                "node:expired-pin",
                &[NodeCapability::Mailbox],
                Timestamp(900),
            ),
            descriptor("node:fallback", &[NodeCapability::Mailbox], now),
        ],
        &[
            node_score("node:expired-pin", NodeReachability::Reachable, 99),
            node_score("node:fallback", NodeReachability::Reachable, 70),
        ],
        &[endpoint_success(
            "node:fallback",
            "endpoint:node:fallback",
            50,
            10,
            now,
        )],
        &PreferredRoutePolicy::PinnedPreferred {
            node_id: node_id("node:expired-pin"),
        },
        now,
    );

    assert!(!candidates.iter().any(|candidate| {
        matches!(
            &candidate.target,
            RouteCandidateTarget::Node { node_id } if node_id.0 == "node:expired-pin"
        )
    }));
    assert_eq!(candidate_node_id(&candidates[0]), "node:fallback");
}

fn descriptor(id: &str, capabilities: &[NodeCapability], now: Timestamp) -> NodeDescriptor {
    descriptor_with_endpoints(
        id,
        capabilities,
        now,
        &[(format!("endpoint:{id}").as_str(), 0)],
    )
}

fn descriptor_expiring_at(
    id: &str,
    capabilities: &[NodeCapability],
    expires_at: Timestamp,
) -> NodeDescriptor {
    let mut descriptor = descriptor_with_endpoints(
        id,
        capabilities,
        Timestamp(1_000),
        &[(format!("endpoint:{id}").as_str(), 0)],
    );
    descriptor.expires_at = expires_at;
    descriptor
}

fn descriptor_with_endpoints(
    id: &str,
    capabilities: &[NodeCapability],
    now: Timestamp,
    endpoints: &[(&str, u16)],
) -> NodeDescriptor {
    NodeDescriptor {
        node_id: node_id(id),
        public_key: vec![1, 2, 3],
        endpoints: endpoints
            .iter()
            .map(|(endpoint_id, priority)| NodeEndpoint {
                endpoint_id: EndpointId((*endpoint_id).to_owned()),
                transport: NodeTransport::Https,
                address: format!("https://{endpoint_id}.example"),
                priority: *priority,
                declared_cost: 10,
                metadata: EndpointMetadata::default(),
            })
            .collect(),
        capabilities: capabilities.iter().cloned().collect::<BTreeSet<_>>(),
        services: NodeServices::default(),
        issued_at: Timestamp(now.0 - 100),
        expires_at: Timestamp(now.0 + 1_000),
        signature: vec![9, 9, 9],
    }
}

fn call_relay_descriptor(id: &str, now: Timestamp, service: CallRelayService) -> NodeDescriptor {
    let mut descriptor = descriptor_with_endpoints(
        id,
        &[NodeCapability::CallRelay],
        now,
        &[("endpoint:credential", 0)],
    );
    descriptor.endpoints[0].address = format!("https://{id}.example/calls/credentials");
    descriptor.services = NodeServices {
        call_relay: Some(service),
    };
    descriptor
}

fn call_relay_service(ice_servers: Vec<IceServerDescriptor>) -> CallRelayService {
    CallRelayService {
        credential_endpoint_id: EndpointId("endpoint:credential".to_owned()),
        ice_servers,
        limits: Some(CallRelayLimits {
            max_bandwidth_bps_per_allocation: Some(512_000),
            max_relayed_call_seconds: Some(3_600),
        }),
    }
}

fn call_media_request(
    now: Timestamp,
    node_descriptors: Vec<NodeDescriptor>,
) -> RouteResolveRequest {
    RouteResolveRequest {
        target_user_id: user_id("user:target"),
        purpose: RoutePurpose::CallMediaRelay,
        now,
        cached_advertisement: None,
        node_descriptors,
        active_direct_sessions: Vec::new(),
        node_scores: Vec::new(),
        endpoint_scores: Vec::new(),
        local_policy: PreferredRoutePolicy::Automatic,
    }
}

fn advertisement(
    user_id: UserId,
    now: Timestamp,
    candidates: Vec<RouteCandidate>,
) -> UserRouteAdvertisement {
    UserRouteAdvertisement {
        user_id,
        sequence: 1,
        issued_at: Timestamp(now.0 - 10),
        expires_at: Timestamp(now.0 + 1_000),
        candidates,
        signature: vec![1, 1, 1],
    }
}

fn candidate_node(
    purpose: RoutePurpose,
    node_id: &str,
    priority: u16,
    expires_at: Timestamp,
) -> RouteCandidate {
    RouteCandidate {
        purpose,
        target: RouteCandidateTarget::Node {
            node_id: NodeId(node_id.to_owned()),
        },
        priority,
        expires_at,
    }
}

fn candidate_direct(
    purpose: RoutePurpose,
    encrypted_hint: Vec<u8>,
    priority: u16,
    expires_at: Timestamp,
) -> RouteCandidate {
    RouteCandidate {
        purpose,
        target: RouteCandidateTarget::Direct { encrypted_hint },
        priority,
        expires_at,
    }
}

fn endpoint_success(
    node_id: &str,
    endpoint_id: &str,
    latency_millis: u64,
    cost: u32,
    checked_at: Timestamp,
) -> EndpointScore {
    let mut score = EndpointScore::new(
        NodeId(node_id.to_owned()),
        EndpointId(endpoint_id.to_owned()),
    );
    score.record_success(latency_millis, EndpointEffectiveCost(cost), checked_at);
    score
}

fn node_score(id: &str, reachability: NodeReachability, score: u32) -> NodeScore {
    NodeScore {
        node_id: node_id(id),
        reachability,
        score,
        success_count: u64::from(score > 0),
        failure_count: 0,
        last_success_at: Some(Timestamp(900)),
        last_failure_at: None,
        last_latency_millis: Some(50),
        last_checked_at: Some(Timestamp(900)),
    }
}

fn first_node_id(route: &hognet_relay_discovery::ResolvedRoute) -> &str {
    match &route.target {
        ResolvedRouteTarget::Node { node_id, .. } => &node_id.0,
        ResolvedRouteTarget::Direct { .. } => panic!("expected node route"),
        ResolvedRouteTarget::CallRelay { .. } => panic!("expected node route"),
    }
}

fn candidate_node_id(candidate: &RouteCandidate) -> &str {
    match &candidate.target {
        RouteCandidateTarget::Node { node_id } => &node_id.0,
        RouteCandidateTarget::Direct { .. } => panic!("expected node candidate"),
    }
}

fn source_for_node(
    routes: &[hognet_relay_discovery::ResolvedRoute],
    expected_node_id: &str,
) -> Option<ResolvedRouteSource> {
    routes.iter().find_map(|route| match &route.target {
        ResolvedRouteTarget::Node { node_id, .. } if node_id.0 == expected_node_id => {
            Some(route.source.clone())
        }
        ResolvedRouteTarget::Node { .. }
        | ResolvedRouteTarget::Direct { .. }
        | ResolvedRouteTarget::CallRelay { .. } => None,
    })
}

fn source_for_node_and_purpose(
    routes: &[hognet_relay_discovery::ResolvedRoute],
    expected_node_id: &str,
    expected_purpose: &RoutePurpose,
) -> Option<ResolvedRouteSource> {
    routes
        .iter()
        .filter(|route| route.purpose == *expected_purpose)
        .find_map(|route| match &route.target {
            ResolvedRouteTarget::Node { node_id, .. } if node_id.0 == expected_node_id => {
                Some(route.source.clone())
            }
            ResolvedRouteTarget::Node { .. }
            | ResolvedRouteTarget::Direct { .. }
            | ResolvedRouteTarget::CallRelay { .. } => None,
        })
}

fn node_id(id: &str) -> NodeId {
    NodeId(id.to_owned())
}

fn user_id(id: &str) -> UserId {
    UserId(id.to_owned())
}
