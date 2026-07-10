use hognet_crypto::{SigningKeypair, generate_signing_keypair, sign};
use hognet_identity::{LocalIdentity, derive_node_id};
use hognet_protocol::{
    CallAnswer, CallDecline, CallEndReason, CallIceCandidate, CallOffer, CallRelayService,
    CallSignalEnvelope, CallSignalPayload, DirectMessagePayload, EndpointMetadata,
    IceServerDescriptor, IceServerKind, MailboxMessages, MessageAck, MessageSend, NodeCapability,
    NodeDescriptor, NodeEndpoint, NodeServices, NodeTransport, RouteCandidate,
    RouteCandidateTarget, RoutePurpose, UserRouteAdvertisement, Versioned,
};
use hognet_sdk::{HognetSdk, HognetSdkError};
use hognet_storage::{
    Contact, SqliteStorage, StoredCallDirection, StoredCallMediaKind, StoredCallSession,
    StoredCallStatus, StoredNodeEndpointScore,
};
use hognet_types::{CallEventId, CallId, EndpointId, Timestamp, UserId};
use std::{
    collections::BTreeSet,
    io::{Read, Write},
    net::TcpListener,
    sync::mpsc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[tokio::test]
async fn two_clients_exchange_invite_offer_answer_and_candidates() {
    let sdk = HognetSdk::new();
    let alice_database_path = temp_database_path("alice-e2e");
    let bob_database_path = temp_database_path("bob-e2e");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (bob_endpoint, bob_rx) = serve_message_capture(true, 3);
    let (alice_endpoint, alice_rx) = serve_message_capture(true, 3);
    let alice_storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("connect alice storage");
    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");

    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;
    save_call_delivery_route(
        &alice_storage,
        &bob,
        &bob_endpoint,
        "endpoint:bob-call-mailbox",
        now,
    )
    .await;
    save_call_delivery_route(
        &bob_storage,
        &alice,
        &alice_endpoint,
        "endpoint:alice-call-mailbox",
        now,
    )
    .await;

    let started = sdk
        .start_voice_call_for_identity(&alice_database_path, &alice, bob.user_id.0.clone(), now + 1)
        .await
        .expect("start voice call");
    assert_eq!(started.direction, "outgoing");
    assert_eq!(started.status, "outgoing_inviting");

    let invite = recv_call_signal(&bob_rx, &bob);
    assert_eq!(invite.call_id.0, started.call_id);
    assert!(matches!(invite.payload, CallSignalPayload::Invite(_)));
    let bob_invited =
        apply_call_signal(&bob_database_path, &bob, &alice, invite.clone(), now + 2).await;
    assert!(bob_invited.changed);
    assert_eq!(
        bob_invited
            .session
            .as_ref()
            .expect("incoming session")
            .status,
        "incoming_ringing"
    );

    sdk.send_call_offer_for_identity(
        &alice_database_path,
        &alice,
        started.call_id.clone(),
        "v=0\r\ns=fake-hognet-offer\r\n".to_owned(),
        1,
        now + 3,
    )
    .await
    .expect("send offer");
    let offer = recv_call_signal(&bob_rx, &bob);
    match &offer.payload {
        CallSignalPayload::Offer(CallOffer {
            sdp_offer,
            revision,
            ..
        }) => {
            assert_eq!(sdp_offer, "v=0\r\ns=fake-hognet-offer\r\n");
            assert_eq!(*revision, 1);
        }
        other => panic!("expected offer, got {other:?}"),
    }
    let bob_offered = apply_call_signal(&bob_database_path, &bob, &alice, offer, now + 4).await;
    assert!(bob_offered.changed);

    sdk.send_call_ice_candidate_for_identity(
        &alice_database_path,
        &alice,
        started.call_id.clone(),
        "candidate:alice 1 UDP 2122260223 192.0.2.10 54400 typ host".to_owned(),
        Some("audio".to_owned()),
        Some(0),
        1,
        now + 5,
    )
    .await
    .expect("send alice candidate");
    let alice_candidate = recv_call_signal(&bob_rx, &bob);
    match &alice_candidate.payload {
        CallSignalPayload::IceCandidate(CallIceCandidate {
            candidate,
            sdp_mid,
            sdp_mline_index,
            revision,
            ..
        }) => {
            assert!(candidate.contains("candidate:alice"));
            assert_eq!(sdp_mid.as_deref(), Some("audio"));
            assert_eq!(*sdp_mline_index, Some(0));
            assert_eq!(*revision, 1);
        }
        other => panic!("expected alice candidate, got {other:?}"),
    }
    let bob_candidated =
        apply_call_signal(&bob_database_path, &bob, &alice, alice_candidate, now + 6).await;
    assert!(bob_candidated.changed);

    let accepted = sdk
        .accept_call_for_identity(&bob_database_path, &bob, started.call_id.clone(), now + 7)
        .await
        .expect("accept call");
    assert_eq!(accepted.status, "connecting");
    let ringing = recv_call_signal(&alice_rx, &alice);
    assert!(matches!(ringing.payload, CallSignalPayload::Ringing(_)));
    let alice_ringing =
        apply_call_signal(&alice_database_path, &alice, &bob, ringing, now + 8).await;
    assert!(alice_ringing.changed);
    assert_eq!(
        alice_ringing
            .session
            .as_ref()
            .expect("alice session")
            .status,
        "connecting"
    );

    sdk.send_call_answer_for_identity(
        &bob_database_path,
        &bob,
        started.call_id.clone(),
        "v=0\r\ns=fake-hognet-answer\r\n".to_owned(),
        1,
        now + 9,
    )
    .await
    .expect("send answer");
    let answer = recv_call_signal(&alice_rx, &alice);
    match &answer.payload {
        CallSignalPayload::Answer(CallAnswer {
            sdp_answer,
            revision,
            ..
        }) => {
            assert_eq!(sdp_answer, "v=0\r\ns=fake-hognet-answer\r\n");
            assert_eq!(*revision, 1);
        }
        other => panic!("expected answer, got {other:?}"),
    }
    let alice_answered =
        apply_call_signal(&alice_database_path, &alice, &bob, answer, now + 10).await;
    assert!(alice_answered.changed);
    assert_eq!(
        alice_answered
            .session
            .as_ref()
            .expect("alice answered session")
            .answered_at_millis,
        Some(now + 9)
    );

    sdk.send_call_ice_candidate_for_identity(
        &bob_database_path,
        &bob,
        started.call_id.clone(),
        "candidate:bob 1 UDP 2122260223 192.0.2.20 54401 typ host".to_owned(),
        Some("audio".to_owned()),
        Some(0),
        1,
        now + 11,
    )
    .await
    .expect("send bob candidate");
    let bob_candidate = recv_call_signal(&alice_rx, &alice);
    match &bob_candidate.payload {
        CallSignalPayload::IceCandidate(CallIceCandidate {
            candidate,
            revision,
            ..
        }) => {
            assert!(candidate.contains("candidate:bob"));
            assert_eq!(*revision, 1);
        }
        other => panic!("expected bob candidate, got {other:?}"),
    }
    let alice_candidated =
        apply_call_signal(&alice_database_path, &alice, &bob, bob_candidate, now + 12).await;
    assert!(alice_candidated.changed);

    let alice_history = sdk
        .list_call_history_for_identity(&alice_database_path, &alice, bob.user_id.0.clone(), 10)
        .await
        .expect("list alice history");
    let bob_history = sdk
        .list_call_history_for_identity(&bob_database_path, &bob, alice.user_id.0.clone(), 10)
        .await
        .expect("list bob history");
    assert_eq!(alice_history[0].status, "connecting");
    assert_eq!(bob_history[0].status, "connecting");

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn out_of_order_candidate_does_not_make_offer_stale() {
    let sdk = HognetSdk::new();
    let alice_database_path = temp_database_path("alice-out-of-order-offer");
    let bob_database_path = temp_database_path("bob-out-of-order-offer");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (bob_endpoint, bob_rx) = serve_message_capture(true, 3);
    let alice_storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("connect alice storage");

    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;
    save_call_delivery_route(
        &alice_storage,
        &bob,
        &bob_endpoint,
        "endpoint:bob-out-of-order-offer-mailbox",
        now,
    )
    .await;

    let started = sdk
        .start_voice_call_for_identity(&alice_database_path, &alice, bob.user_id.0.clone(), now + 1)
        .await
        .expect("start voice call");
    let invite = recv_call_signal(&bob_rx, &bob);
    assert!(matches!(invite.payload, CallSignalPayload::Invite(_)));
    let bob_invited = apply_call_signal(&bob_database_path, &bob, &alice, invite, now + 2).await;
    assert!(bob_invited.changed);

    sdk.send_call_offer_for_identity(
        &alice_database_path,
        &alice,
        started.call_id.clone(),
        "v=0\r\ns=fake-hognet-offer\r\n".to_owned(),
        1,
        now + 3,
    )
    .await
    .expect("send offer");
    let offer = recv_call_signal(&bob_rx, &bob);
    assert!(matches!(offer.payload, CallSignalPayload::Offer(_)));

    sdk.send_call_ice_candidate_for_identity(
        &alice_database_path,
        &alice,
        started.call_id.clone(),
        "candidate:alice 1 UDP 2122260223 192.0.2.10 54400 typ host".to_owned(),
        Some("audio".to_owned()),
        Some(0),
        1,
        now + 4,
    )
    .await
    .expect("send alice candidate");
    let candidate = recv_call_signal(&bob_rx, &bob);
    assert!(matches!(
        candidate.payload,
        CallSignalPayload::IceCandidate(_)
    ));
    assert!(candidate.sequence > offer.sequence);

    let bob_candidated =
        apply_call_signal(&bob_database_path, &bob, &alice, candidate, now + 5).await;
    assert!(bob_candidated.changed);

    let bob_offered = apply_call_signal(&bob_database_path, &bob, &alice, offer, now + 6).await;
    assert_eq!(bob_offered.ignored_reason.as_deref(), None);
    assert!(bob_offered.changed);
    assert_eq!(bob_offered.signals.len(), 1);
    assert_eq!(bob_offered.signals[0].kind, "offer");

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn answer_delivery_failure_is_reported_to_caller() {
    let sdk = HognetSdk::new();
    let bob_database_path = temp_database_path("bob-answer-delivery-failure");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (alice_endpoint, _alice_rx) = serve_message_capture_once(false);
    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");

    save_contact(&bob_database_path, &alice, now).await;
    save_call_delivery_route(
        &bob_storage,
        &alice,
        &alice_endpoint,
        "endpoint:alice-answer-failure-mailbox",
        now,
    )
    .await;
    bob_storage
        .save_call_session(stored_test_call_session(
            &bob,
            &alice.user_id,
            "call:answer-delivery-failure",
            StoredCallDirection::Incoming,
            StoredCallStatus::Connecting,
            now,
        ))
        .await
        .expect("save bob call session");

    let result = sdk
        .send_call_answer_for_identity(
            &bob_database_path,
            &bob,
            "call:answer-delivery-failure".to_owned(),
            "v=0\r\ns=fake-answer\r\n".to_owned(),
            1,
            now + 1,
        )
        .await;

    assert!(matches!(result, Err(HognetSdkError::RelayDeliveryFailed)));

    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn decline_flow_persists_declined_call_history() {
    let sdk = HognetSdk::new();
    let alice_database_path = temp_database_path("alice-decline");
    let bob_database_path = temp_database_path("bob-decline");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (bob_endpoint, bob_rx) = serve_message_capture_once(true);
    let (alice_endpoint, alice_rx) = serve_message_capture_once(true);
    let alice_storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("connect alice storage");
    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");

    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;
    save_call_delivery_route(
        &alice_storage,
        &bob,
        &bob_endpoint,
        "endpoint:bob-decline-mailbox",
        now,
    )
    .await;
    save_call_delivery_route(
        &bob_storage,
        &alice,
        &alice_endpoint,
        "endpoint:alice-decline-mailbox",
        now,
    )
    .await;

    let started = sdk
        .start_voice_call_for_identity(&alice_database_path, &alice, bob.user_id.0.clone(), now + 1)
        .await
        .expect("start call");
    let invite = recv_call_signal(&bob_rx, &bob);
    apply_call_signal(&bob_database_path, &bob, &alice, invite, now + 2).await;

    let declined = sdk
        .decline_call_for_identity(
            &bob_database_path,
            &bob,
            started.call_id.clone(),
            None,
            now + 3,
        )
        .await
        .expect("decline call");
    assert_eq!(declined.status, "ended");
    assert_eq!(declined.end_reason.as_deref(), Some("declined"));

    let decline = recv_call_signal(&alice_rx, &alice);
    match &decline.payload {
        CallSignalPayload::Decline(CallDecline { reason, .. }) => {
            assert_eq!(*reason, CallEndReason::Declined);
        }
        other => panic!("expected decline, got {other:?}"),
    }
    let alice_declined =
        apply_call_signal(&alice_database_path, &alice, &bob, decline, now + 4).await;
    assert_eq!(alice_declined.signals.len(), 1);
    assert_eq!(alice_declined.signals[0].kind, "decline");
    assert_eq!(alice_declined.signals[0].call_id, started.call_id);
    assert_eq!(
        alice_declined
            .session
            .as_ref()
            .and_then(|session| session.end_reason.as_deref()),
        Some("declined")
    );

    let alice_history = sdk
        .list_call_history_for_identity(&alice_database_path, &alice, bob.user_id.0.clone(), 10)
        .await
        .expect("list alice history");
    let bob_history = sdk
        .list_call_history_for_identity(&bob_database_path, &bob, alice.user_id.0.clone(), 10)
        .await
        .expect("list bob history");
    assert_eq!(alice_history[0].status, "ended");
    assert_eq!(alice_history[0].end_reason.as_deref(), Some("declined"));
    assert_eq!(bob_history[0].status, "ended");
    assert_eq!(bob_history[0].end_reason.as_deref(), Some("declined"));

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn no_answer_flow_persists_outgoing_timeout_and_incoming_missed() {
    let sdk = HognetSdk::new();
    let alice_database_path = temp_database_path("alice-no-answer");
    let bob_database_path = temp_database_path("bob-no-answer");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (bob_endpoint, bob_rx) = serve_message_capture_once(true);
    let alice_storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("connect alice storage");

    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;
    save_call_delivery_route(
        &alice_storage,
        &bob,
        &bob_endpoint,
        "endpoint:bob-no-answer-mailbox",
        now,
    )
    .await;

    let started = sdk
        .start_voice_call_for_identity(&alice_database_path, &alice, bob.user_id.0.clone(), now + 1)
        .await
        .expect("start call");
    let invite = recv_call_signal(&bob_rx, &bob);

    let outgoing_timeout = sdk
        .decline_call_for_identity(
            &alice_database_path,
            &alice,
            started.call_id.clone(),
            Some(CallEndReason::Timeout),
            now + 46_001,
        )
        .await
        .expect("mark outgoing timeout");
    assert_eq!(outgoing_timeout.status, "ended");
    assert_eq!(outgoing_timeout.end_reason.as_deref(), Some("timeout"));

    let missed = apply_call_signal(&bob_database_path, &bob, &alice, invite, now + 46_002).await;
    let missed_session = missed.session.as_ref().expect("missed call session");
    assert_eq!(missed_session.direction, "incoming");
    assert_eq!(missed_session.status, "ended");
    assert_eq!(missed_session.end_reason.as_deref(), Some("timeout"));

    let alice_history = sdk
        .list_call_history_for_identity(&alice_database_path, &alice, bob.user_id.0.clone(), 10)
        .await
        .expect("list alice history");
    let bob_history = sdk
        .list_call_history_for_identity(&bob_database_path, &bob, alice.user_id.0.clone(), 10)
        .await
        .expect("list bob history");
    assert_eq!(alice_history[0].direction, "outgoing");
    assert_eq!(alice_history[0].end_reason.as_deref(), Some("timeout"));
    assert_eq!(bob_history[0].direction, "incoming");
    assert_eq!(bob_history[0].end_reason.as_deref(), Some("timeout"));

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn credential_fetch_failure_allows_failed_decline_signal_without_message_route_penalty() {
    let sdk = HognetSdk::new();
    let alice_database_path = temp_database_path("alice-credential-failure");
    let bob_database_path = temp_database_path("bob-credential-failure");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (bob_endpoint, bob_rx) = serve_message_capture(true, 2);
    let (failing_call_endpoint, credential_request_rx) = serve_call_relay_failure_once();
    let alice_storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("connect alice storage");

    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let (_message_keypair, message_node) = signed_node_descriptor_with(
        "endpoint:bob-message-route",
        &bob_endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    let message_endpoint_id = EndpointId("endpoint:bob-message-route".to_owned());
    let baseline_message_score = StoredNodeEndpointScore {
        node_id: message_node.node_id.clone(),
        endpoint_id: message_endpoint_id.clone(),
        success_count: 3,
        failure_count: 0,
        last_success_at: Some(Timestamp(now - 1)),
        last_failure_at: None,
        last_latency_millis: Some(12),
        last_effective_cost: Some(20),
        last_checked_at: Some(Timestamp(now - 1)),
    };
    alice_storage
        .save_node_descriptor(message_node.clone(), now)
        .await
        .expect("save message route node");
    alice_storage
        .save_node_endpoint_score(baseline_message_score.clone())
        .await
        .expect("save baseline message score");

    let call_node = signed_call_relay_node_descriptor(
        "endpoint:call-relay-failure",
        &failing_call_endpoint,
        now,
        now + 3_600_000,
    );
    alice_storage
        .save_node_descriptor(call_node.clone(), now)
        .await
        .expect("save call relay node");
    save_route_advertisement_with_candidates(
        &alice_storage,
        &bob,
        vec![
            RouteCandidate {
                purpose: RoutePurpose::MessageDelivery,
                target: RouteCandidateTarget::Node {
                    node_id: message_node.node_id.clone(),
                },
                priority: 0,
                expires_at: Timestamp(now + 3_600_000),
            },
            RouteCandidate {
                purpose: RoutePurpose::CallMediaRelay,
                target: RouteCandidateTarget::Node {
                    node_id: call_node.node_id.clone(),
                },
                priority: 1,
                expires_at: Timestamp(now + 3_600_000),
            },
        ],
        now,
    )
    .await;

    let started = sdk
        .start_voice_call_for_identity(&alice_database_path, &alice, bob.user_id.0.clone(), now + 1)
        .await
        .expect("start call");
    let invite = recv_call_signal(&bob_rx, &bob);
    apply_call_signal(&bob_database_path, &bob, &alice, invite, now + 2).await;

    let result = sdk
        .fetch_call_relay_credentials_for_identity(
            &alice_database_path,
            &alice,
            started.call_id.clone(),
            now + 3,
        )
        .await;

    assert!(matches!(result, Err(HognetSdkError::RelayDeliveryFailed)));
    assert_credential_request_was_valid(credential_request_rx).await;

    let failed = sdk
        .decline_call_for_identity(
            &alice_database_path,
            &alice,
            started.call_id.clone(),
            Some(CallEndReason::Failed),
            now + 4,
        )
        .await
        .expect("send failed decline");
    assert_eq!(failed.status, "ended");
    assert_eq!(failed.end_reason.as_deref(), Some("failed"));

    let decline = recv_call_signal(&bob_rx, &bob);
    match &decline.payload {
        CallSignalPayload::Decline(CallDecline { reason, .. }) => {
            assert_eq!(*reason, CallEndReason::Failed);
        }
        other => panic!("expected failed decline, got {other:?}"),
    }
    let bob_failed = apply_call_signal(&bob_database_path, &bob, &alice, decline, now + 5).await;
    assert_eq!(
        bob_failed
            .session
            .as_ref()
            .and_then(|session| session.end_reason.as_deref()),
        Some("failed")
    );

    let message_score = alice_storage
        .get_node_endpoint_score(&message_node.node_id, &message_endpoint_id)
        .await
        .expect("get message score")
        .expect("message score exists");
    assert_eq!(
        message_score.failure_count,
        baseline_message_score.failure_count
    );
    assert_eq!(
        message_score.last_failure_at,
        baseline_message_score.last_failure_at
    );

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn credential_fetch_failure_does_not_overwrite_newer_terminal_state() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("credential-failure-race");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (failing_call_endpoint, credential_request_rx, release_credentials) =
        serve_blocked_call_relay_failure_once();
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:credential-failure-race",
            StoredCallDirection::Outgoing,
            StoredCallStatus::OutgoingInviting,
            now,
        ))
        .await
        .expect("save call session");

    let call_node = signed_call_relay_node_descriptor(
        "endpoint:call-relay-failure",
        &failing_call_endpoint,
        now,
        now + 3_600_000,
    );
    storage
        .save_node_descriptor(call_node.clone(), now)
        .await
        .expect("save call relay node");
    save_route_advertisement_with_candidates(
        &storage,
        &bob,
        vec![RouteCandidate {
            purpose: RoutePurpose::CallMediaRelay,
            target: RouteCandidateTarget::Node {
                node_id: call_node.node_id.clone(),
            },
            priority: 1,
            expires_at: Timestamp(now + 3_600_000),
        }],
        now,
    )
    .await;

    let fetch_sdk = HognetSdk::new();
    let fetch_database_path = database_path.clone();
    let fetch_alice = alice.clone();
    let fetch = tokio::spawn(async move {
        fetch_sdk
            .fetch_call_relay_credentials_for_identity(
                &fetch_database_path,
                &fetch_alice,
                "call:credential-failure-race".to_owned(),
                now + 1,
            )
            .await
    });

    assert_credential_request_was_valid(credential_request_rx).await;

    let remote_decline = CallSignalEnvelope {
        event_id: CallEventId("event:remote-decline-during-credentials".to_owned()),
        call_id: CallId("call:credential-failure-race".to_owned()),
        sender_device_id: bob.devices[0].device_id.clone(),
        sequence: 1,
        sent_at: Timestamp(now + 2),
        payload: CallSignalPayload::Decline(CallDecline {
            reason: CallEndReason::Declined,
            declined_at: Timestamp(now + 2),
        }),
    };
    let declined = apply_call_signal(&database_path, &alice, &bob, remote_decline, now + 2).await;
    assert_eq!(
        declined
            .session
            .as_ref()
            .and_then(|session| session.end_reason.as_deref()),
        Some("declined")
    );

    release_credentials
        .send(())
        .expect("release credential failure response");
    let result = fetch.await.expect("credential fetch task should join");

    assert!(matches!(result, Err(HognetSdkError::RelayDeliveryFailed)));
    let history = sdk
        .list_call_history_for_identity(&database_path, &alice, bob.user_id.0.clone(), 10)
        .await
        .expect("list call history");
    assert_eq!(history[0].call_id, "call:credential-failure-race");
    assert_eq!(history[0].status, "ended");
    assert_eq!(history[0].end_reason.as_deref(), Some("declined"));

    let _ = std::fs::remove_file(database_path);
}

fn temp_database_path(label: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();

    std::env::temp_dir()
        .join(format!("hognet-sdk-calls-{label}-{nanos}.sqlite3"))
        .to_string_lossy()
        .into_owned()
}

fn test_now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_millis()
        .try_into()
        .expect("millis fit i64")
}

async fn save_contact(database_path: &str, identity: &LocalIdentity, trusted_at_millis: i64) {
    SqliteStorage::connect(database_path)
        .await
        .expect("connect storage")
        .save_contact(contact_for_identity(identity, trusted_at_millis))
        .await
        .expect("save contact");
}

fn contact_for_identity(identity: &LocalIdentity, trusted_at_millis: i64) -> Contact {
    Contact {
        user_id: identity.user_id.clone(),
        display_name: identity.display_name.clone(),
        public_key: identity.public_key.clone(),
        encryption_public_key: identity.encryption_public_key.clone(),
        trusted_at: Timestamp(trusted_at_millis),
    }
}

async fn apply_call_signal(
    database_path: &str,
    local_identity: &LocalIdentity,
    sender: &LocalIdentity,
    envelope: CallSignalEnvelope,
    received_at_millis: i64,
) -> hognet_sdk::calls::signaling::CallSignalApplySummary {
    let storage = SqliteStorage::connect(database_path)
        .await
        .expect("connect storage");

    hognet_sdk::calls::signaling::apply_call_signal(
        &storage,
        local_identity,
        sender.user_id.clone(),
        envelope,
        Timestamp(received_at_millis),
    )
    .await
    .expect("apply call signal")
}

async fn save_call_delivery_route(
    storage: &SqliteStorage,
    target: &LocalIdentity,
    endpoint: &str,
    endpoint_id: &str,
    now_millis: i64,
) {
    let (_keypair, node) = signed_node_descriptor_with(
        endpoint_id,
        endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now_millis,
        now_millis + 3_600_000,
    );
    storage
        .save_node_descriptor(node.clone(), now_millis)
        .await
        .expect("save call delivery node");
    save_route_advertisement_with_candidates(
        storage,
        target,
        vec![RouteCandidate {
            purpose: RoutePurpose::MessageDelivery,
            target: RouteCandidateTarget::Node {
                node_id: node.node_id.clone(),
            },
            priority: 0,
            expires_at: Timestamp(now_millis + 3_600_000),
        }],
        now_millis,
    )
    .await;
}

fn recv_call_signal(
    rx: &mpsc::Receiver<Versioned<MessageSend>>,
    recipient: &LocalIdentity,
) -> CallSignalEnvelope {
    let sent = rx
        .recv_timeout(Duration::from_secs(2))
        .expect("call signal should be delivered");
    let decrypted = hognet_sdk::direct_message::decrypt_direct_message(recipient, &sent)
        .expect("decrypt call signal");

    match decrypted.payload {
        DirectMessagePayload::CallSignal(envelope) => envelope,
        other => panic!("expected call signal, got {other:?}"),
    }
}

fn serve_message_capture_once(success: bool) -> (String, mpsc::Receiver<Versioned<MessageSend>>) {
    serve_message_capture(success, 1)
}

fn serve_message_capture(
    success: bool,
    expected_messages: usize,
) -> (String, mpsc::Receiver<Versioned<MessageSend>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind message capture server");
    let address = listener.local_addr().expect("message capture address");
    let (tx, rx) = mpsc::channel();

    std::thread::spawn(move || {
        let mut captured_messages = 0;
        for _ in 0..(expected_messages * 4) {
            let (mut stream, _) = listener.accept().expect("accept message request");
            let request_bytes = read_http_request(&mut stream);

            if request_bytes.starts_with(b"GET /node-descriptor HTTP/1.1")
                || request_bytes.starts_with(b"GET /descriptor HTTP/1.1")
            {
                write_json_response(&mut stream, "HTTP/1.1 404 Not Found", "");
                continue;
            }

            let request = String::from_utf8_lossy(&request_bytes);
            if request.starts_with("GET /v1/mailbox/") {
                let recipient = request
                    .lines()
                    .next()
                    .and_then(|line| line.strip_prefix("GET /v1/mailbox/"))
                    .and_then(|line| line.strip_suffix(" HTTP/1.1"))
                    .map(|recipient| UserId(recipient.to_owned()))
                    .unwrap_or_else(|| UserId("user:test-mailbox-probe".to_owned()));
                let body = serde_json::to_string(&Versioned::current(MailboxMessages {
                    recipient,
                    messages: Vec::new(),
                }))
                .expect("serialize empty mailbox");
                write_json_response(&mut stream, "HTTP/1.1 200 OK", &body);
                continue;
            }

            assert!(
                request.starts_with("POST /v1/messages HTTP/1.1"),
                "unexpected message capture request: {}",
                request.lines().next().unwrap_or("<empty>")
            );

            let body = http_body(&request_bytes);
            let message: Versioned<MessageSend> =
                serde_json::from_slice(body).expect("deserialize sent message");
            let ack_message_id = message.payload.message_id.clone();
            tx.send(message).expect("send captured message");
            captured_messages += 1;

            if success {
                let body = serde_json::to_string(&Versioned::current(MessageAck {
                    message_id: ack_message_id,
                    received_at: Timestamp(test_now_millis()),
                }))
                .expect("serialize ack");
                write_json_response(&mut stream, "HTTP/1.1 200 OK", &body);
            } else {
                write_text_response(&mut stream, "HTTP/1.1 503 Service Unavailable", "failed");
            }

            if captured_messages == expected_messages {
                return;
            }
        }

        panic!("message capture server did not receive expected call signals");
    });

    (format!("http://{address}"), rx)
}

fn serve_call_relay_failure_once() -> (String, mpsc::Receiver<Result<String, String>>) {
    serve_call_relay_failure(None)
}

fn serve_blocked_call_relay_failure_once() -> (
    String,
    mpsc::Receiver<Result<String, String>>,
    mpsc::Sender<()>,
) {
    let (release_tx, release_rx) = mpsc::channel();
    let (endpoint, request_rx) = serve_call_relay_failure(Some(release_rx));

    (endpoint, request_rx, release_tx)
}

fn serve_call_relay_failure(
    release_rx: Option<mpsc::Receiver<()>>,
) -> (String, mpsc::Receiver<Result<String, String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind credential failure server");
    let address = listener.local_addr().expect("credential failure address");
    let (request_tx, request_rx) = mpsc::channel();

    std::thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            let _ = request_tx.send(Err("failed to accept credential request".to_owned()));
            return;
        };
        let request_bytes = read_http_request(&mut stream);
        let request = String::from_utf8_lossy(&request_bytes);
        let request_line = request.lines().next().unwrap_or("<empty>").to_owned();
        let request_result = if request_line == "POST /v1/call-relay/credentials HTTP/1.1" {
            Ok(request_line)
        } else {
            Err(request_line)
        };
        let request_was_valid = request_result.is_ok();
        let _ = request_tx.send(request_result);

        if let Some(release_rx) = release_rx {
            let _ = release_rx.recv_timeout(Duration::from_secs(2));
        }

        if !request_was_valid {
            write_text_response(&mut stream, "HTTP/1.1 404 Not Found", "wrong path");
            return;
        }

        write_text_response(
            &mut stream,
            "HTTP/1.1 503 Service Unavailable",
            "credential unavailable",
        );
    });

    (format!("http://{address}"), request_rx)
}

async fn assert_credential_request_was_valid(request_rx: mpsc::Receiver<Result<String, String>>) {
    tokio::task::spawn_blocking(move || assert_credential_request_was_valid_blocking(request_rx))
        .await
        .expect("credential request validation task should join");
}

fn assert_credential_request_was_valid_blocking(
    request_rx: mpsc::Receiver<Result<String, String>>,
) {
    match request_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("credential request should be captured")
    {
        Ok(request_line) => {
            assert_eq!(request_line, "POST /v1/call-relay/credentials HTTP/1.1");
        }
        Err(request_line) => panic!("unexpected credential request line: {request_line}"),
    }
}

fn read_http_request(stream: &mut std::net::TcpStream) -> Vec<u8> {
    let mut request = Vec::new();
    let mut buffer = [0_u8; 4096];

    loop {
        let read = stream.read(&mut buffer).expect("read request");
        if read == 0 {
            break;
        }
        request.extend_from_slice(&buffer[..read]);

        let Some(headers_end) = find_header_end(&request) else {
            continue;
        };
        let headers = String::from_utf8_lossy(&request[..headers_end]);
        let content_length = headers
            .lines()
            .find_map(|line| line.strip_prefix("content-length:"))
            .or_else(|| {
                headers
                    .lines()
                    .find_map(|line| line.strip_prefix("Content-Length:"))
            })
            .and_then(|value| value.trim().parse::<usize>().ok())
            .unwrap_or(0);
        if request.len() >= headers_end + 4 + content_length {
            break;
        }
    }

    request
}

fn find_header_end(request: &[u8]) -> Option<usize> {
    request.windows(4).position(|window| window == b"\r\n\r\n")
}

fn http_body(request: &[u8]) -> &[u8] {
    let body_start = find_header_end(request).expect("request headers end") + 4;
    &request[body_start..]
}

fn write_json_response(stream: &mut std::net::TcpStream, status: &str, body: &str) {
    let response = format!(
        "{status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(response.as_bytes())
        .expect("write json response");
}

fn write_text_response(stream: &mut std::net::TcpStream, status: &str, body: &str) {
    let response = format!(
        "{status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(response.as_bytes())
        .expect("write text response");
}

fn stored_test_call_session(
    local_identity: &LocalIdentity,
    contact_user_id: &UserId,
    call_id: &str,
    direction: StoredCallDirection,
    status: StoredCallStatus,
    started_at_millis: i64,
) -> StoredCallSession {
    StoredCallSession {
        call_id: CallId(call_id.to_owned()),
        contact_user_id: contact_user_id.clone(),
        direction,
        media_kind: StoredCallMediaKind::Audio,
        status,
        local_device_id: local_identity.devices[0].device_id.clone(),
        remote_device_id: None,
        started_at: Timestamp(started_at_millis),
        answered_at: None,
        ended_at: None,
        end_reason: None,
        selected_candidate_type: None,
        used_relay_node_id: None,
        used_turn_transport: None,
        setup_time_ms: None,
        ice_connected_time_ms: None,
        packet_loss_ppm: None,
        rtt_ms: None,
        jitter_ms: None,
    }
}

async fn save_route_advertisement_with_candidates(
    storage: &SqliteStorage,
    target: &LocalIdentity,
    candidates: Vec<RouteCandidate>,
    now_millis: i64,
) {
    let mut advertisement = UserRouteAdvertisement {
        user_id: target.user_id.clone(),
        sequence: 1,
        issued_at: Timestamp(now_millis),
        expires_at: Timestamp(now_millis + 3_600_000),
        candidates,
        signature: Vec::new(),
    };
    advertisement.signature = target.sign(&advertisement.signing_bytes());
    storage
        .save_user_route_advertisement(
            advertisement,
            now_millis,
            None,
            "calls_integration_test".to_owned(),
        )
        .await
        .expect("save route advertisement");
}

fn signed_node_descriptor_with(
    endpoint_id: &str,
    address: &str,
    capabilities: BTreeSet<NodeCapability>,
    issued_at_millis: i64,
    expires_at_millis: i64,
) -> (SigningKeypair, NodeDescriptor) {
    let keypair = generate_signing_keypair();
    let public_key = keypair.public_key().0.to_vec();
    let mut descriptor = NodeDescriptor {
        node_id: derive_node_id(&public_key),
        public_key,
        endpoints: vec![NodeEndpoint {
            endpoint_id: EndpointId(endpoint_id.to_owned()),
            transport: NodeTransport::Https,
            address: address.to_owned(),
            priority: 10,
            declared_cost: 20,
            metadata: EndpointMetadata::default(),
        }],
        capabilities,
        services: NodeServices::default(),
        issued_at: Timestamp(issued_at_millis),
        expires_at: Timestamp(expires_at_millis),
        signature: Vec::new(),
    };
    sign_node_descriptor(&keypair, &mut descriptor);

    (keypair, descriptor)
}

fn signed_call_relay_node_descriptor(
    endpoint_id: &str,
    address: &str,
    issued_at_millis: i64,
    expires_at_millis: i64,
) -> NodeDescriptor {
    let (keypair, mut descriptor) = signed_node_descriptor_with(
        endpoint_id,
        address,
        BTreeSet::from([NodeCapability::CallRelay]),
        issued_at_millis,
        expires_at_millis,
    );
    descriptor.services = NodeServices {
        call_relay: Some(CallRelayService {
            credential_endpoint_id: EndpointId(endpoint_id.to_owned()),
            ice_servers: vec![IceServerDescriptor {
                kind: IceServerKind::Turn,
                urls: vec!["turn:descriptor.example:3478?transport=udp".to_owned()],
            }],
            limits: None,
        }),
    };
    sign_node_descriptor(&keypair, &mut descriptor);

    descriptor
}

fn sign_node_descriptor(keypair: &SigningKeypair, descriptor: &mut NodeDescriptor) {
    descriptor.signature = sign(keypair, &descriptor.signing_bytes()).0.to_vec();
}
