use hognet_protocol::{
    NodeCapability, NodeDescriptor, NodeEndpoint, NodeServices, NodeTransport, RelayDescriptor,
    RouteCandidate, RouteCandidateTarget, RoutePurpose, UserRouteAdvertisement,
};
use hognet_storage::{
    Contact, ContactStore, FileChunkStatus, FileItemStatus, FileTransferDirection,
    FileTransferStatus, MessageCursor, MessageDeliveryStatus, SqliteStorage, StoredCallDirection,
    StoredCallEndReason, StoredCallMediaKind, StoredCallSession, StoredCallSignalEvent,
    StoredCallStatus, StoredContactPresenceDevice, StoredFileChunk, StoredFileItem,
    StoredFileTransfer, StoredLocalPresenceSettings, StoredLocalRoutePolicy, StoredMessage,
    StoredMessageDeleteEvent, StoredMessageEditEvent, StoredMessageEditKind, StoredMessageForward,
    StoredMessageReceiptEvent, StoredMessageReceiptKind, StoredMessageReply,
    StoredNodeDescriptorSource, StoredNodeEndpointScore, StoredNodeScore, StoredOnlinePolicy,
    StoredPresencePolicy, StoredProfileDeliveryState, StoredProfileUpdateDelivery,
    StoredReactionEvent, StoredVideoNoteMessageMetadata, StoredVoiceMessageMetadata,
};
use hognet_types::{
    BlobId, CallEventId, CallId, DeviceId, EndpointId, FileId, FileTransferId, MessageId, NodeId,
    RelayId, Timestamp, UserId,
};
use sqlx::Row;

#[derive(Default)]
struct MemoryContacts {
    contacts: Vec<Contact>,
}

impl ContactStore for MemoryContacts {
    fn save_contact(&mut self, contact: Contact) -> hognet_storage::StorageResult<()> {
        self.contacts.push(contact);
        Ok(())
    }

    fn list_contacts(&self) -> hognet_storage::StorageResult<Vec<Contact>> {
        Ok(self.contacts.clone())
    }
}

#[test]
fn contact_store_trait_can_be_implemented_without_database_dependency() {
    let mut store = MemoryContacts::default();
    store
        .save_contact(Contact {
            user_id: UserId("user".to_owned()),
            display_name: "kit".to_owned(),
            public_key: vec![1; 32],
            encryption_public_key: vec![2; 32],
            trusted_at: Timestamp(1),
        })
        .expect("save contact");

    assert_eq!(store.list_contacts().expect("list contacts").len(), 1);
}

#[test]
fn stored_message_keeps_encrypted_payload() {
    let message = StoredMessage {
        message_id: MessageId("message".to_owned()),
        sender: UserId("sender".to_owned()),
        recipient: UserId("recipient".to_owned()),
        ciphertext: vec![1, 2, 3],
        created_at: Timestamp(1),
        delivery_status: MessageDeliveryStatus::Sent,
        reply: None,
        forwarded: None,
        is_deleted: false,
        pending_delete: false,
        deleted_at: None,
        delete_event_message_id: None,
    };

    assert_eq!(message.ciphertext, vec![1, 2, 3]);
    assert_eq!(message.delivery_status, MessageDeliveryStatus::Sent);
}

#[test]
fn file_transfer_statuses_are_stable_strings() {
    assert_eq!(FileTransferStatus::Offered.as_str(), "offered");
    assert_eq!(FileTransferStatus::Uploading.as_str(), "uploading");
    assert_eq!(FileTransferStatus::Ready.as_str(), "ready");
    assert_eq!(FileTransferStatus::Downloading.as_str(), "downloading");
    assert_eq!(FileTransferStatus::StoredLocal.as_str(), "stored_local");
    assert_eq!(FileTransferStatus::Failed.as_str(), "failed");
    assert_eq!(FileTransferStatus::Expired.as_str(), "expired");
    assert_eq!(FileTransferDirection::Outgoing.as_str(), "outgoing");
    assert_eq!(FileTransferDirection::Incoming.as_str(), "incoming");
    assert_eq!(FileItemStatus::Pending.as_str(), "pending");
    assert_eq!(FileChunkStatus::Archived.as_str(), "archived");

    let _ = std::mem::size_of::<StoredFileTransfer>();
    let _ = std::mem::size_of::<StoredFileItem>();
    let _ = std::mem::size_of::<StoredFileChunk>();
    let _ = std::mem::size_of::<BlobId>();
    let _ = std::mem::size_of::<FileId>();
    let _ = std::mem::size_of::<FileTransferId>();
}

#[tokio::test]
async fn sqlite_storage_persists_identity_vault() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");

    assert_eq!(store.load_identity_vault().await.expect("load empty"), None);

    store
        .save_identity_vault("{\"version\":1}".to_owned(), 42)
        .await
        .expect("save vault");

    assert_eq!(
        store.load_identity_vault().await.expect("load vault"),
        Some("{\"version\":1}".to_owned())
    );
}

#[tokio::test]
async fn sqlite_storage_deletes_identity_vault() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");

    store
        .save_identity_vault("{\"version\":1}".to_owned(), 42)
        .await
        .expect("save vault");
    store.delete_identity_vault().await.expect("delete vault");

    assert_eq!(store.load_identity_vault().await.expect("load vault"), None);
}

#[tokio::test]
async fn sqlite_storage_persists_contacts() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let contact = Contact {
        user_id: UserId("user".to_owned()),
        display_name: "kit".to_owned(),
        public_key: vec![1; 32],
        encryption_public_key: vec![2; 32],
        trusted_at: Timestamp(42),
    };

    store
        .save_contact(contact.clone())
        .await
        .expect("save contact");

    assert_eq!(
        store.list_contacts().await.expect("list contacts"),
        vec![contact]
    );
}

#[tokio::test]
async fn sqlite_storage_persists_call_session() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let session = sample_call_session("persist", "user:contact", 1_000);

    store
        .save_call_session(session.clone())
        .await
        .expect("save call session");

    assert_eq!(
        store
            .get_call_session(&session.call_id)
            .await
            .expect("get call session"),
        Some(session)
    );
}

#[tokio::test]
async fn sqlite_storage_updates_call_session_terminal_state() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let mut session = sample_call_session("terminal", "user:contact", 1_000);

    store
        .save_call_session(session.clone())
        .await
        .expect("save call session");

    session.status = StoredCallStatus::Ended;
    session.answered_at = Some(Timestamp(1_500));
    session.ended_at = Some(Timestamp(2_000));
    session.end_reason = Some(StoredCallEndReason::Completed);

    store
        .save_call_session(session.clone())
        .await
        .expect("update call session");

    assert_eq!(
        store
            .get_call_session(&session.call_id)
            .await
            .expect("get call session"),
        Some(session)
    );
}

#[tokio::test]
async fn sqlite_storage_lists_call_history_for_contact_newest_first() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let old = sample_call_session("old", "user:contact", 1_000);
    let new = sample_call_session("new", "user:contact", 3_000);
    let other = sample_call_session("other", "user:other", 4_000);

    for session in [old.clone(), new.clone(), other] {
        store
            .save_call_session(session)
            .await
            .expect("save call session");
    }

    assert_eq!(
        store
            .list_call_sessions_for_contact(&UserId("user:contact".to_owned()), 10)
            .await
            .expect("list call sessions"),
        vec![new.clone(), old.clone()]
    );
    assert_eq!(
        store
            .list_call_sessions_for_contact(&UserId("user:contact".to_owned()), 1)
            .await
            .expect("list limited call sessions"),
        vec![new]
    );
}

#[tokio::test]
async fn sqlite_storage_persists_selected_call_path_diagnostics() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let mut session = sample_call_session("diagnostics", "user:contact", 1_000);
    session.status = StoredCallStatus::Connected;
    session.selected_candidate_type = Some("relay".to_owned());
    session.used_relay_node_id = Some(NodeId("node:turn-1".to_owned()));
    session.used_turn_transport = Some("udp".to_owned());
    session.setup_time_ms = Some(750);
    session.ice_connected_time_ms = Some(320);
    session.packet_loss_ppm = Some(1_500);
    session.rtt_ms = Some(42);
    session.jitter_ms = Some(7);

    store
        .save_call_session(session.clone())
        .await
        .expect("save call session");

    assert_eq!(
        store
            .get_call_session(&session.call_id)
            .await
            .expect("get call session"),
        Some(session)
    );
}

#[tokio::test]
async fn sqlite_storage_deduplicates_call_signal_event_ids() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let event = sample_call_signal_event("event:duplicate", "call:duplicate", 1);

    assert!(
        store
            .save_call_signal_event_if_new(event.clone())
            .await
            .expect("save call signal event")
    );
    assert!(
        !store
            .save_call_signal_event_if_new(event)
            .await
            .expect("save duplicate call signal event")
    );
}

#[tokio::test]
async fn sqlite_storage_tracks_latest_call_sequence_per_sender_device() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let call_id = CallId("call:sequence".to_owned());
    let sender_user_id = UserId("user:sender".to_owned());
    let sender_device_id = DeviceId("device:sender".to_owned());

    assert_eq!(
        store
            .latest_call_signal_sequence(&call_id, &sender_user_id, &sender_device_id)
            .await
            .expect("empty latest sequence"),
        None
    );

    for (event_id, sequence) in [("event:sequence-2", 2), ("event:sequence-5", 5)] {
        store
            .save_call_signal_event_if_new(StoredCallSignalEvent {
                event_id: CallEventId(event_id.to_owned()),
                call_id: call_id.clone(),
                sender_user_id: sender_user_id.clone(),
                sender_device_id: sender_device_id.clone(),
                sequence,
                received_at: Timestamp(1_000 + sequence as i64),
            })
            .await
            .expect("save call signal event");
    }
    store
        .save_call_signal_event_if_new(StoredCallSignalEvent {
            event_id: CallEventId("event:sequence-other-device".to_owned()),
            call_id: call_id.clone(),
            sender_user_id: sender_user_id.clone(),
            sender_device_id: DeviceId("device:other".to_owned()),
            sequence: 9,
            received_at: Timestamp(1_009),
        })
        .await
        .expect("save other device call signal event");

    assert_eq!(
        store
            .latest_call_signal_sequence(&call_id, &sender_user_id, &sender_device_id)
            .await
            .expect("latest sequence"),
        Some(5)
    );
}

#[tokio::test]
async fn sqlite_storage_does_not_store_sdp_or_ice_candidates() {
    let database_path = temp_database_path("call-schema-no-sdp-ice");
    let _store = SqliteStorage::connect(&database_path)
        .await
        .expect("connect sqlite");
    let probe = open_probe_pool(&database_path).await;

    let call_session_columns = table_columns(&probe, "call_sessions").await;
    let call_signal_event_columns = table_columns(&probe, "call_signal_events").await;
    let all_columns = call_session_columns
        .iter()
        .chain(call_signal_event_columns.iter())
        .cloned()
        .collect::<Vec<_>>();

    assert_eq!(
        call_session_columns,
        vec![
            "call_id",
            "contact_user_id",
            "direction",
            "media_kind",
            "status",
            "local_device_id",
            "remote_device_id",
            "started_at_millis",
            "answered_at_millis",
            "ended_at_millis",
            "end_reason",
            "selected_candidate_type",
            "used_relay_node_id",
            "used_turn_transport",
            "setup_time_ms",
            "ice_connected_time_ms",
            "packet_loss_ppm",
            "rtt_ms",
            "jitter_ms",
        ]
    );
    assert_eq!(
        call_signal_event_columns,
        vec![
            "event_id",
            "call_id",
            "sender_user_id",
            "sender_device_id",
            "sequence",
            "received_at_millis",
        ]
    );
    for forbidden in [
        "sdp",
        "sdp_offer",
        "sdp_answer",
        "offer",
        "answer",
        "ice",
        "ice_candidate",
        "ice_candidates",
        "candidate",
        "candidate_json",
    ] {
        assert!(
            !all_columns.iter().any(|column| column == forbidden),
            "unexpected signaling payload column {forbidden}"
        );
    }

    probe.close().await;
    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn sqlite_storage_persists_relay_descriptors() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let descriptor = relay_descriptor("relay-a");

    store
        .save_relay_descriptor(descriptor.clone(), 42)
        .await
        .expect("save relay descriptor");

    assert_eq!(
        store
            .list_relay_descriptors()
            .await
            .expect("list relay descriptors"),
        vec![descriptor.clone()]
    );

    store
        .delete_relay_descriptor(&descriptor.relay_id)
        .await
        .expect("delete relay descriptor");

    assert!(
        store
            .list_relay_descriptors()
            .await
            .expect("list relay descriptors after delete")
            .is_empty()
    );
}

mod routing {
    use super::*;

    #[tokio::test]
    async fn sqlite_storage_persists_node_descriptors() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let descriptor = node_descriptor("node:a");

        store
            .save_node_descriptor(descriptor.clone(), 100)
            .await
            .expect("save node descriptor");

        assert_eq!(
            store
                .get_node_descriptor(&descriptor.node_id)
                .await
                .expect("get node descriptor"),
            Some(descriptor.clone())
        );
        assert_eq!(
            store
                .list_node_descriptors()
                .await
                .expect("list node descriptors"),
            vec![descriptor]
        );
    }

    #[tokio::test]
    async fn sqlite_storage_deletes_node_descriptor_and_related_scores() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let descriptor = node_descriptor("node:delete");
        let endpoint_id = descriptor.endpoints[0].endpoint_id.clone();

        store
            .save_node_descriptor(descriptor.clone(), 100)
            .await
            .expect("save node descriptor");
        store
            .record_node_descriptor_source(StoredNodeDescriptorSource {
                node_id: descriptor.node_id.clone(),
                descriptor_hash: descriptor.descriptor_hash().to_vec(),
                received_from_user_id: None,
                received_at: Timestamp(100),
                source: "manual".to_owned(),
            })
            .await
            .expect("record source");
        store
            .save_node_score(StoredNodeScore {
                node_id: descriptor.node_id.clone(),
                success_count: 1,
                failure_count: 0,
                last_success_at: Some(Timestamp(100)),
                last_failure_at: None,
                last_latency_millis: Some(15),
                last_checked_at: Some(Timestamp(100)),
            })
            .await
            .expect("save node score");
        store
            .save_node_endpoint_score(StoredNodeEndpointScore {
                node_id: descriptor.node_id.clone(),
                endpoint_id,
                success_count: 1,
                failure_count: 0,
                last_success_at: Some(Timestamp(100)),
                last_failure_at: None,
                last_latency_millis: Some(15),
                last_effective_cost: Some(20),
                last_checked_at: Some(Timestamp(100)),
            })
            .await
            .expect("save endpoint score");

        store
            .delete_node_descriptor(&descriptor.node_id)
            .await
            .expect("delete node descriptor");

        assert_eq!(
            store
                .get_node_descriptor(&descriptor.node_id)
                .await
                .expect("get node descriptor after delete"),
            None
        );
        assert!(
            store
                .list_node_descriptor_sources(&descriptor.node_id)
                .await
                .expect("list sources after delete")
                .is_empty()
        );
        assert_eq!(
            store
                .get_node_score(&descriptor.node_id)
                .await
                .expect("get node score after delete"),
            None
        );
        assert!(
            store
                .list_node_endpoint_scores(&descriptor.node_id)
                .await
                .expect("list endpoint scores after delete")
                .is_empty()
        );
    }

    #[tokio::test]
    async fn sqlite_storage_tracks_node_descriptor_sources() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let descriptor = node_descriptor("node:sourced");
        let source = StoredNodeDescriptorSource {
            node_id: descriptor.node_id.clone(),
            descriptor_hash: descriptor.descriptor_hash().to_vec(),
            received_from_user_id: Some(UserId("user:alice".to_owned())),
            received_at: Timestamp(200),
            source: "trusted_contact".to_owned(),
        };

        store
            .record_node_descriptor_source(source.clone())
            .await
            .expect("record node descriptor source");

        assert_eq!(
            store
                .list_node_descriptor_sources(&descriptor.node_id)
                .await
                .expect("list node descriptor sources"),
            vec![source]
        );
    }

    #[tokio::test]
    async fn sqlite_storage_dedupes_anonymous_node_descriptor_sources() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let descriptor = node_descriptor("node:anonymous-source");
        let descriptor_hash = descriptor.descriptor_hash().to_vec();
        let first = StoredNodeDescriptorSource {
            node_id: descriptor.node_id.clone(),
            descriptor_hash: descriptor_hash.clone(),
            received_from_user_id: None,
            received_at: Timestamp(210),
            source: "direct".to_owned(),
        };
        let updated = StoredNodeDescriptorSource {
            node_id: descriptor.node_id.clone(),
            descriptor_hash,
            received_from_user_id: None,
            received_at: Timestamp(220),
            source: "manual".to_owned(),
        };

        store
            .record_node_descriptor_source(first)
            .await
            .expect("record anonymous source");
        store
            .record_node_descriptor_source(updated.clone())
            .await
            .expect("update anonymous source");

        assert_eq!(
            store
                .list_node_descriptor_sources(&descriptor.node_id)
                .await
                .expect("list anonymous descriptor sources"),
            vec![updated]
        );
    }

    #[test]
    fn sqlite_storage_route_advertisement_upsert_sql_is_sequence_guarded() {
        let source = include_str!("../src/routing.rs");
        let normalized = source.split_whitespace().collect::<Vec<_>>().join(" ");

        assert!(normalized.contains("ON CONFLICT(user_id) DO UPDATE SET"));
        assert!(
            normalized.contains("WHERE user_route_advertisements.sequence < excluded.sequence"),
            "route advertisement upsert must guard the SQL update by stored sequence"
        );
    }

    #[tokio::test]
    async fn sqlite_storage_persists_local_route_policy() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let local_user_id = UserId("user:self".to_owned());

        store
            .save_local_route_policy(
                local_user_id.clone(),
                "{\"mode\":\"automatic\"}".to_owned(),
                300,
            )
            .await
            .expect("save local route policy");

        assert_eq!(
            store
                .load_local_route_policy(&local_user_id)
                .await
                .expect("load local route policy"),
            Some(StoredLocalRoutePolicy {
                local_user_id,
                policy_json: "{\"mode\":\"automatic\"}".to_owned(),
                updated_at: Timestamp(300),
            })
        );
    }

    #[tokio::test]
    async fn sqlite_storage_newer_route_advertisement_replaces_older_sequence() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let user_id = UserId("user:routed".to_owned());
        let older = route_advertisement(user_id.clone(), 1, "node:old");
        let newer = route_advertisement(user_id.clone(), 2, "node:new");

        store
            .save_user_route_advertisement(
                older,
                400,
                Some(UserId("user:alice".to_owned())),
                "gossip".to_owned(),
            )
            .await
            .expect("save older route advertisement");
        store
            .save_user_route_advertisement(
                newer.clone(),
                500,
                Some(UserId("user:bob".to_owned())),
                "direct".to_owned(),
            )
            .await
            .expect("save newer route advertisement");

        assert_eq!(
            store
                .get_user_route_advertisement(&user_id)
                .await
                .expect("get route advertisement"),
            Some(hognet_storage::StoredUserRouteAdvertisement {
                advertisement: newer,
                received_at: Timestamp(500),
                received_from_user_id: Some(UserId("user:bob".to_owned())),
                source: "direct".to_owned(),
            })
        );
    }

    #[tokio::test]
    async fn sqlite_storage_older_route_advertisement_cannot_replace_newer_sequence() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let user_id = UserId("user:routed".to_owned());
        let newer = route_advertisement(user_id.clone(), 2, "node:new");
        let older = route_advertisement(user_id.clone(), 1, "node:old");

        store
            .save_user_route_advertisement(newer.clone(), 500, None, "direct".to_owned())
            .await
            .expect("save newer route advertisement");
        store
            .save_user_route_advertisement(
                older,
                600,
                Some(UserId("user:alice".to_owned())),
                "gossip".to_owned(),
            )
            .await
            .expect("ignore older route advertisement");

        assert_eq!(
            store
                .get_user_route_advertisement(&user_id)
                .await
                .expect("get route advertisement")
                .expect("route advertisement exists")
                .advertisement,
            newer
        );
    }

    #[tokio::test]
    async fn sqlite_storage_stale_route_advertisement_saves_do_not_overwrite_current_row() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let user_id = UserId("user:stale-route".to_owned());
        let stale = route_advertisement(user_id.clone(), 4, "node:stale");
        let current = route_advertisement(user_id.clone(), 5, "node:current");
        let stale_retry = route_advertisement(user_id.clone(), 4, "node:stale-retry");
        let equal_conflict = route_advertisement(user_id.clone(), 5, "node:conflict");

        store
            .save_user_route_advertisement(stale, 400, None, "initial".to_owned())
            .await
            .expect("save initial stale route advertisement");
        store
            .save_user_route_advertisement(
                current.clone(),
                500,
                Some(UserId("user:current-source".to_owned())),
                "current".to_owned(),
            )
            .await
            .expect("save current route advertisement");
        store
            .save_user_route_advertisement(
                stale_retry,
                600,
                Some(UserId("user:stale-source".to_owned())),
                "stale-retry".to_owned(),
            )
            .await
            .expect("ignore stale route advertisement retry");

        assert_eq!(
            store
                .get_user_route_advertisement(&user_id)
                .await
                .expect("get route advertisement after stale retry"),
            Some(hognet_storage::StoredUserRouteAdvertisement {
                advertisement: current.clone(),
                received_at: Timestamp(500),
                received_from_user_id: Some(UserId("user:current-source".to_owned())),
                source: "current".to_owned(),
            })
        );

        let error = store
            .save_user_route_advertisement(
                equal_conflict,
                700,
                Some(UserId("user:conflict-source".to_owned())),
                "equal-conflict".to_owned(),
            )
            .await
            .expect_err("equal sequence conflict should be rejected");

        assert_eq!(
            error,
            hognet_storage::StorageError::Backend(
                "route advertisement sequence conflict".to_owned()
            )
        );
        assert_eq!(
            store
                .get_user_route_advertisement(&user_id)
                .await
                .expect("get route advertisement after conflict"),
            Some(hognet_storage::StoredUserRouteAdvertisement {
                advertisement: current,
                received_at: Timestamp(500),
                received_from_user_id: Some(UserId("user:current-source".to_owned())),
                source: "current".to_owned(),
            })
        );
    }

    #[tokio::test]
    async fn sqlite_storage_equal_sequence_different_advertisement_is_rejected() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let user_id = UserId("user:routed".to_owned());
        let original = route_advertisement(user_id.clone(), 7, "node:original");
        let conflicting = route_advertisement(user_id.clone(), 7, "node:conflict");

        store
            .save_user_route_advertisement(original.clone(), 700, None, "direct".to_owned())
            .await
            .expect("save original route advertisement");

        let error = store
            .save_user_route_advertisement(conflicting, 701, None, "direct".to_owned())
            .await
            .expect_err("equal sequence conflict should be rejected");

        assert_eq!(
            error,
            hognet_storage::StorageError::Backend(
                "route advertisement sequence conflict".to_owned()
            )
        );
        assert_eq!(
            store
                .get_user_route_advertisement(&user_id)
                .await
                .expect("get route advertisement")
                .expect("route advertisement exists")
                .advertisement,
            original
        );
    }

    #[tokio::test]
    async fn sqlite_storage_persists_node_scores() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let score = StoredNodeScore {
            node_id: NodeId("node:score".to_owned()),
            success_count: 3,
            failure_count: 1,
            last_success_at: Some(Timestamp(800)),
            last_failure_at: Some(Timestamp(801)),
            last_latency_millis: Some(42),
            last_checked_at: Some(Timestamp(802)),
        };

        store
            .save_node_score(score.clone())
            .await
            .expect("save node score");

        assert_eq!(
            store
                .get_node_score(&score.node_id)
                .await
                .expect("get node score"),
            Some(score)
        );
    }

    #[tokio::test]
    async fn sqlite_storage_persists_endpoint_scores_separately() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let node_id = NodeId("node:endpoint-score".to_owned());
        let first = StoredNodeEndpointScore {
            node_id: node_id.clone(),
            endpoint_id: EndpointId("endpoint:a".to_owned()),
            success_count: 1,
            failure_count: 0,
            last_success_at: Some(Timestamp(900)),
            last_failure_at: None,
            last_latency_millis: Some(25),
            last_effective_cost: Some(5),
            last_checked_at: Some(Timestamp(901)),
        };
        let second = StoredNodeEndpointScore {
            node_id: node_id.clone(),
            endpoint_id: EndpointId("endpoint:b".to_owned()),
            success_count: 0,
            failure_count: 2,
            last_success_at: None,
            last_failure_at: Some(Timestamp(902)),
            last_latency_millis: None,
            last_effective_cost: Some(9),
            last_checked_at: Some(Timestamp(903)),
        };

        store
            .save_node_endpoint_score(second.clone())
            .await
            .expect("save second endpoint score");
        store
            .save_node_endpoint_score(first.clone())
            .await
            .expect("save first endpoint score");

        assert_eq!(
            store
                .get_node_endpoint_score(&node_id, &first.endpoint_id)
                .await
                .expect("get endpoint score"),
            Some(first.clone())
        );
        assert_eq!(
            store
                .list_node_endpoint_scores(&node_id)
                .await
                .expect("list endpoint scores"),
            vec![first, second]
        );
    }

    #[tokio::test]
    async fn sqlite_storage_expires_node_gossip_seen_rows() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");

        store
            .record_node_gossip_seen("gossip:expired".to_owned(), 1000, 1100)
            .await
            .expect("record expired gossip");
        store
            .record_node_gossip_seen("gossip:active".to_owned(), 1001, 1200)
            .await
            .expect("record active gossip");

        assert!(
            store
                .has_seen_node_gossip("gossip:expired", 1099)
                .await
                .expect("check expired before expiration")
        );
        assert!(
            !store
                .has_seen_node_gossip("gossip:expired", 1100)
                .await
                .expect("check expired at expiration")
        );

        store
            .expire_node_gossip_seen(1150)
            .await
            .expect("expire gossip rows");

        assert!(
            !store
                .has_seen_node_gossip("gossip:expired", 1150)
                .await
                .expect("check expired gossip")
        );
        assert!(
            store
                .has_seen_node_gossip("gossip:active", 1150)
                .await
                .expect("check active gossip")
        );
    }

    #[tokio::test]
    async fn route_query_seen_rows_expire() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let expired_query_id = MessageId("message:route-query-expired".to_owned());
        let active_query_id = MessageId("message:route-query-active".to_owned());

        store
            .record_route_query_seen(
                expired_query_id.clone(),
                UserId("user:target".to_owned()),
                Some(UserId("user:previous".to_owned())),
                1_000,
                1_100,
            )
            .await
            .expect("record expired query");
        store
            .record_route_query_seen(
                active_query_id.clone(),
                UserId("user:target".to_owned()),
                None,
                1_001,
                1_300,
            )
            .await
            .expect("record active query");

        assert!(
            store
                .has_seen_route_query(&expired_query_id, 1_099)
                .await
                .expect("check before expiration")
        );
        assert!(
            !store
                .has_seen_route_query(&expired_query_id, 1_100)
                .await
                .expect("check at expiration")
        );

        store
            .expire_route_query_seen(1_200)
            .await
            .expect("expire query rows");

        assert!(
            !store
                .has_seen_route_query(&expired_query_id, 1_200)
                .await
                .expect("check expired query")
        );
        assert!(
            store
                .has_seen_route_query(&active_query_id, 1_200)
                .await
                .expect("check active query")
        );
    }

    #[tokio::test]
    async fn route_query_seen_target_lookup_respects_expiration() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let query_id = MessageId("message:route-query-target".to_owned());
        let target_user_id = UserId("user:target".to_owned());

        store
            .record_route_query_seen(
                query_id.clone(),
                target_user_id.clone(),
                Some(UserId("user:previous".to_owned())),
                1_000,
                1_100,
            )
            .await
            .expect("record query");

        assert_eq!(
            store
                .get_route_query_seen_target_user_id(&query_id, 1_099)
                .await
                .expect("get active query target"),
            Some(target_user_id)
        );
        assert_eq!(
            store
                .get_route_query_seen_target_user_id(&query_id, 1_100)
                .await
                .expect("get expired query target"),
            None
        );
    }

    #[tokio::test]
    async fn route_query_reverse_routes_expire() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let expired_query_id = MessageId("message:reverse-expired".to_owned());
        let active_query_id = MessageId("message:reverse-active".to_owned());
        let expired_previous_hop = UserId("user:expired-hop".to_owned());
        let active_previous_hop = UserId("user:active-hop".to_owned());

        store
            .save_route_query_reverse_route(
                expired_query_id.clone(),
                expired_previous_hop.clone(),
                1_100,
            )
            .await
            .expect("save expired reverse route");
        store
            .save_route_query_reverse_route(
                active_query_id.clone(),
                active_previous_hop.clone(),
                1_300,
            )
            .await
            .expect("save active reverse route");

        assert_eq!(
            store
                .get_route_query_reverse_route(&expired_query_id, 1_099)
                .await
                .expect("get before expiration"),
            Some(expired_previous_hop)
        );
        assert_eq!(
            store
                .get_route_query_reverse_route(&expired_query_id, 1_100)
                .await
                .expect("get at expiration"),
            None
        );

        store
            .expire_route_query_reverse_routes(1_200)
            .await
            .expect("expire reverse routes");

        assert_eq!(
            store
                .get_route_query_reverse_route(&expired_query_id, 1_200)
                .await
                .expect("get expired reverse route"),
            None
        );
        assert_eq!(
            store
                .get_route_query_reverse_route(&active_query_id, 1_200)
                .await
                .expect("get active reverse route"),
            Some(active_previous_hop)
        );
    }

    #[tokio::test]
    async fn delete_network_state_clears_routing_tables() {
        let store = SqliteStorage::connect_in_memory()
            .await
            .expect("connect sqlite");
        let local_user_id = UserId("user:self".to_owned());
        let node_id = NodeId("node:reset".to_owned());
        let descriptor = node_descriptor(&node_id.0);

        store
            .save_identity_vault("{\"version\":1}".to_owned(), 1)
            .await
            .expect("save vault");
        store
            .save_local_route_policy(local_user_id.clone(), "{}".to_owned(), 1)
            .await
            .expect("save local route policy");
        store
            .save_user_route_advertisement(
                route_advertisement(UserId("user:routed".to_owned()), 1, &node_id.0),
                1,
                None,
                "direct".to_owned(),
            )
            .await
            .expect("save route advertisement");
        store
            .save_node_descriptor(descriptor.clone(), 1)
            .await
            .expect("save node descriptor");
        store
            .record_node_descriptor_source(StoredNodeDescriptorSource {
                node_id: node_id.clone(),
                descriptor_hash: descriptor.descriptor_hash().to_vec(),
                received_from_user_id: None,
                received_at: Timestamp(1),
                source: "direct".to_owned(),
            })
            .await
            .expect("record descriptor source");
        store
            .record_node_gossip_seen("gossip:reset".to_owned(), 1, 100)
            .await
            .expect("record gossip");
        store
            .save_node_score(StoredNodeScore {
                node_id: node_id.clone(),
                success_count: 1,
                failure_count: 0,
                last_success_at: Some(Timestamp(1)),
                last_failure_at: None,
                last_latency_millis: Some(10),
                last_checked_at: Some(Timestamp(1)),
            })
            .await
            .expect("save node score");
        store
            .save_node_endpoint_score(StoredNodeEndpointScore {
                node_id: node_id.clone(),
                endpoint_id: EndpointId("endpoint:reset".to_owned()),
                success_count: 1,
                failure_count: 0,
                last_success_at: Some(Timestamp(1)),
                last_failure_at: None,
                last_latency_millis: Some(10),
                last_effective_cost: Some(5),
                last_checked_at: Some(Timestamp(1)),
            })
            .await
            .expect("save endpoint score");

        store
            .delete_network_state()
            .await
            .expect("delete network state");

        assert_eq!(
            store.load_identity_vault().await.expect("load vault"),
            Some("{\"version\":1}".to_owned())
        );
        assert_eq!(
            store
                .load_local_route_policy(&local_user_id)
                .await
                .expect("load local route policy"),
            None
        );
        assert_eq!(
            store
                .get_user_route_advertisement(&UserId("user:routed".to_owned()))
                .await
                .expect("get route advertisement"),
            None
        );
        assert_eq!(
            store
                .get_node_descriptor(&node_id)
                .await
                .expect("get node descriptor"),
            None
        );
        assert_eq!(
            store
                .list_node_descriptor_sources(&node_id)
                .await
                .expect("list descriptor sources"),
            vec![]
        );
        assert!(
            !store
                .has_seen_node_gossip("gossip:reset", 1)
                .await
                .expect("check gossip")
        );
        assert_eq!(
            store
                .get_node_score(&node_id)
                .await
                .expect("get node score"),
            None
        );
        assert_eq!(
            store
                .list_node_endpoint_scores(&node_id)
                .await
                .expect("list endpoint scores"),
            vec![]
        );
    }
}

#[tokio::test]
async fn sqlite_storage_persists_messages_ordered_by_created_at() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let late = StoredMessage {
        message_id: MessageId("message:late".to_owned()),
        sender: UserId("user:self".to_owned()),
        recipient: UserId("user:contact".to_owned()),
        ciphertext: b"late".to_vec(),
        created_at: Timestamp(20),
        delivery_status: MessageDeliveryStatus::Sent,
        reply: None,
        forwarded: None,
        is_deleted: false,
        pending_delete: false,
        deleted_at: None,
        delete_event_message_id: None,
    };
    let early = StoredMessage {
        message_id: MessageId("message:early".to_owned()),
        sender: UserId("user:contact".to_owned()),
        recipient: UserId("user:self".to_owned()),
        ciphertext: b"early".to_vec(),
        created_at: Timestamp(10),
        delivery_status: MessageDeliveryStatus::Sent,
        reply: None,
        forwarded: None,
        is_deleted: false,
        pending_delete: false,
        deleted_at: None,
        delete_event_message_id: None,
    };

    store.save_message(late.clone()).await.expect("save late");
    store.save_message(early.clone()).await.expect("save early");

    assert_eq!(
        store
            .list_messages_for_conversation(
                &UserId("user:self".to_owned()),
                &UserId("user:contact".to_owned()),
            )
            .await
            .expect("list conversation"),
        vec![early, late]
    );
}

#[tokio::test]
async fn sqlite_storage_persists_message_reply_metadata() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());
    let reply = StoredMessageReply {
        reply_to_message_id: MessageId("message:original".to_owned()),
        reply_author_user_id: contact_user_id.clone(),
        reply_preview_text: "original preview".to_owned(),
        reply_file_name: Some("photo.jpg".to_owned()),
    };
    let message = StoredMessage {
        message_id: MessageId("message:reply".to_owned()),
        sender: local_user_id.clone(),
        recipient: contact_user_id.clone(),
        ciphertext: b"reply".to_vec(),
        created_at: Timestamp(30),
        delivery_status: MessageDeliveryStatus::Sent,
        reply: Some(reply.clone()),
        forwarded: None,
        is_deleted: false,
        pending_delete: false,
        deleted_at: None,
        delete_event_message_id: None,
    };

    store
        .save_message(message.clone())
        .await
        .expect("save message");

    assert_eq!(
        store
            .get_message(&message.message_id)
            .await
            .expect("get message")
            .expect("message exists")
            .reply,
        Some(reply.clone())
    );
    let listed = store
        .list_messages_for_conversation(&local_user_id, &contact_user_id)
        .await
        .expect("list conversation");

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].reply, Some(reply));
}

#[tokio::test]
async fn saving_and_listing_message_returns_forward_metadata() {
    let storage = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let forwarded = StoredMessageForward {
        source_message_id: MessageId("message:original".to_owned()),
        source_author_user_id: UserId("user:alice".to_owned()),
        source_author_name: "Alice".to_owned(),
        original_sent_at: Timestamp(1_000),
    };
    let message = StoredMessage {
        message_id: MessageId("message:forwarded".to_owned()),
        sender: UserId("user:bob".to_owned()),
        recipient: UserId("user:me".to_owned()),
        ciphertext: b"hello".to_vec(),
        created_at: Timestamp(2_000),
        delivery_status: MessageDeliveryStatus::Sent,
        reply: None,
        forwarded: Some(forwarded.clone()),
        is_deleted: false,
        pending_delete: false,
        deleted_at: None,
        delete_event_message_id: None,
    };

    storage.save_message(message.clone()).await.unwrap();

    assert_eq!(
        storage
            .get_message(&MessageId("message:forwarded".to_owned()))
            .await
            .unwrap()
            .unwrap()
            .forwarded,
        Some(forwarded.clone())
    );
    assert_eq!(
        storage
            .list_messages_for_conversation(
                &UserId("user:me".to_owned()),
                &UserId("user:bob".to_owned()),
            )
            .await
            .unwrap()[0]
            .forwarded,
        Some(forwarded)
    );
}

#[tokio::test]
async fn migration_creates_edit_delete_and_local_hidden_tables() {
    let database_path = temp_database_path("edit-delete-migration");
    let _store = SqliteStorage::connect(&database_path)
        .await
        .expect("connect sqlite");
    let probe = open_probe_pool(&database_path).await;

    let rows = sqlx::query(
        r#"
        SELECT name
        FROM sqlite_master
        WHERE type = 'table'
          AND name IN (
              'message_edit_events',
              'message_edits',
              'message_delete_events',
              'message_deletes',
              'local_hidden_messages',
              'message_receipt_events',
              'message_receipt_event_targets',
              'message_receipts'
          )
        ORDER BY name
        "#,
    )
    .fetch_all(&probe)
    .await
    .expect("list tables");
    let table_names = rows
        .into_iter()
        .map(|row| row.get::<String, _>("name"))
        .collect::<Vec<_>>();

    assert_eq!(
        table_names,
        vec![
            "local_hidden_messages",
            "message_delete_events",
            "message_deletes",
            "message_edit_events",
            "message_edits",
            "message_receipt_event_targets",
            "message_receipt_events",
            "message_receipts",
        ]
    );

    let rows = sqlx::query("PRAGMA table_info(messages)")
        .fetch_all(&probe)
        .await
        .expect("message columns");
    let column_names = rows
        .into_iter()
        .map(|row| row.get::<String, _>("name"))
        .collect::<Vec<_>>();

    for expected in [
        "is_deleted",
        "pending_delete",
        "deleted_at_millis",
        "delete_event_message_id",
    ] {
        assert!(column_names.iter().any(|column| column == expected));
    }

    probe.close().await;
    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn sqlite_storage_migrates_profile_and_presence_tables() {
    let database_path = temp_database_path("profile-presence-migration");
    let _storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let probe = open_probe_pool(&database_path).await;

    let tables = table_names(&probe).await;

    for table in [
        "local_profile_state",
        "contact_profiles",
        "profile_update_deliveries",
        "local_presence_settings",
        "contact_presence_devices",
    ] {
        assert!(tables.contains(table), "missing table {table}");
    }

    probe.close().await;
    std::fs::remove_file(database_path).expect("remove sqlite database");
}

fn pending_profile_delivery(
    contact_user_id: UserId,
    avatar_hash: Option<Vec<u8>>,
) -> StoredProfileUpdateDelivery {
    StoredProfileUpdateDelivery {
        contact_user_id,
        profile_version: 2,
        avatar_hash,
        avatar_ref_json: None,
        state: StoredProfileDeliveryState::Pending,
        attempt_count: 0,
        last_sent_at: None,
        next_retry_at: Some(Timestamp(100)),
        acked_at: None,
    }
}

#[tokio::test]
async fn sqlite_storage_enqueues_and_acks_profile_delivery() {
    let database_path = temp_database_path("profile-delivery");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let contact = UserId("user:contact".to_owned());
    let avatar_hash = vec![1; 32];

    storage
        .upsert_profile_update_delivery(pending_profile_delivery(
            contact.clone(),
            Some(avatar_hash.clone()),
        ))
        .await
        .expect("upsert delivery");

    let due = storage
        .list_due_profile_update_deliveries(Timestamp(100), 10)
        .await
        .expect("list due deliveries");
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].contact_user_id, contact);
    assert_eq!(
        storage
            .get_profile_update_delivery(&UserId("user:contact".to_owned()))
            .await
            .expect("get delivery before ack")
            .expect("delivery exists")
            .state,
        StoredProfileDeliveryState::Pending
    );

    storage
        .mark_profile_update_delivery_acked(
            &UserId("user:contact".to_owned()),
            2,
            Some(&avatar_hash),
            Timestamp(110),
        )
        .await
        .expect("mark acked");

    let due_after_ack = storage
        .list_due_profile_update_deliveries(Timestamp(1_000), 10)
        .await
        .expect("list due after ack");
    assert!(due_after_ack.is_empty());
    assert_eq!(
        storage
            .get_profile_update_delivery(&UserId("user:contact".to_owned()))
            .await
            .expect("get delivery after ack")
            .expect("delivery exists")
            .state,
        StoredProfileDeliveryState::Acked
    );

    let stored_hash_ack_different = UserId("user:stored-hash-ack-different".to_owned());
    let stored_hash_ack_none = UserId("user:stored-hash-ack-none".to_owned());
    let stored_none_ack_hash = UserId("user:stored-none-ack-hash".to_owned());
    let stored_none_ack_none = UserId("user:stored-none-ack-none".to_owned());
    let different_hash = vec![2; 32];

    for (contact_user_id, stored_hash) in [
        (stored_hash_ack_different.clone(), Some(avatar_hash.clone())),
        (stored_hash_ack_none.clone(), Some(avatar_hash.clone())),
        (stored_none_ack_hash.clone(), None),
        (stored_none_ack_none.clone(), None),
    ] {
        storage
            .upsert_profile_update_delivery(pending_profile_delivery(contact_user_id, stored_hash))
            .await
            .expect("upsert hash matching case");
    }

    storage
        .mark_profile_update_delivery_acked(
            &stored_hash_ack_different,
            2,
            Some(&different_hash),
            Timestamp(120),
        )
        .await
        .expect("ack with different hash");
    storage
        .mark_profile_update_delivery_acked(&stored_hash_ack_none, 2, None, Timestamp(120))
        .await
        .expect("ack stored hash with none");
    storage
        .mark_profile_update_delivery_acked(
            &stored_none_ack_hash,
            2,
            Some(&avatar_hash),
            Timestamp(120),
        )
        .await
        .expect("ack stored none with hash");
    storage
        .mark_profile_update_delivery_acked(&stored_none_ack_none, 2, None, Timestamp(120))
        .await
        .expect("ack stored none with none");

    let due_after_hash_mismatch_acks = storage
        .list_due_profile_update_deliveries(Timestamp(1_000), 10)
        .await
        .expect("list due after hash mismatch acks")
        .into_iter()
        .map(|delivery| delivery.contact_user_id)
        .collect::<Vec<_>>();
    assert_eq!(
        due_after_hash_mismatch_acks,
        vec![
            stored_hash_ack_different,
            stored_hash_ack_none,
            stored_none_ack_hash
        ]
    );

    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn sqlite_storage_persists_local_presence_settings() {
    let database_path = temp_database_path("local-presence-settings");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let local_user_id = UserId("user:self".to_owned());

    assert_eq!(
        storage
            .get_local_presence_settings(&local_user_id)
            .await
            .expect("get absent settings"),
        None
    );

    storage
        .save_local_presence_settings(StoredLocalPresenceSettings {
            local_user_id: local_user_id.clone(),
            presence_policy: StoredPresencePolicy::Coarse5Min,
            online_policy: StoredOnlinePolicy::RecentContacts,
            updated_at: Timestamp(100),
        })
        .await
        .expect("save settings");

    assert_eq!(
        storage
            .get_local_presence_settings(&local_user_id)
            .await
            .expect("get settings"),
        Some(StoredLocalPresenceSettings {
            local_user_id: local_user_id.clone(),
            presence_policy: StoredPresencePolicy::Coarse5Min,
            online_policy: StoredOnlinePolicy::RecentContacts,
            updated_at: Timestamp(100),
        })
    );

    storage
        .save_local_presence_settings(StoredLocalPresenceSettings {
            local_user_id: local_user_id.clone(),
            presence_policy: StoredPresencePolicy::Disabled,
            online_policy: StoredOnlinePolicy::Disabled,
            updated_at: Timestamp(200),
        })
        .await
        .expect("update settings");

    assert_eq!(
        storage
            .get_local_presence_settings(&local_user_id)
            .await
            .expect("get updated settings"),
        Some(StoredLocalPresenceSettings {
            local_user_id,
            presence_policy: StoredPresencePolicy::Disabled,
            online_policy: StoredOnlinePolicy::Disabled,
            updated_at: Timestamp(200),
        })
    );

    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn sqlite_storage_aggregates_contact_presence_by_device() {
    let database_path = temp_database_path("presence-devices");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let contact = UserId("user:contact".to_owned());

    assert_eq!(
        storage
            .contact_presence_summary(&UserId("user:absent".to_owned()), Timestamp(100))
            .await
            .expect("absent presence summary"),
        None
    );

    let expired_contact = UserId("user:expired".to_owned());
    storage
        .save_contact_presence_device(StoredContactPresenceDevice {
            contact_user_id: expired_contact.clone(),
            device_id: DeviceId("device:expired".to_owned()),
            presence_seq: 1,
            last_seen_at: None,
            online_until: Some(Timestamp(50)),
            updated_at: Timestamp(51),
            source_event_message_id: MessageId("message:expired-presence".to_owned()),
        })
        .await
        .expect("save expired presence");
    assert_eq!(
        storage
            .contact_presence_summary(&expired_contact, Timestamp(100))
            .await
            .expect("expired presence summary"),
        None
    );

    storage
        .save_contact_presence_device(StoredContactPresenceDevice {
            contact_user_id: contact.clone(),
            device_id: DeviceId("device:a".to_owned()),
            presence_seq: 1,
            last_seen_at: Some(Timestamp(10)),
            online_until: None,
            updated_at: Timestamp(11),
            source_event_message_id: MessageId("message:presence-a".to_owned()),
        })
        .await
        .expect("save device a");
    storage
        .save_contact_presence_device(StoredContactPresenceDevice {
            contact_user_id: contact.clone(),
            device_id: DeviceId("device:b".to_owned()),
            presence_seq: 1,
            last_seen_at: Some(Timestamp(20)),
            online_until: Some(Timestamp(200)),
            updated_at: Timestamp(21),
            source_event_message_id: MessageId("message:presence-b".to_owned()),
        })
        .await
        .expect("save device b");

    let summary = storage
        .contact_presence_summary(&contact, Timestamp(100))
        .await
        .expect("presence summary")
        .expect("summary exists");
    assert_eq!(summary.last_seen_at, Some(Timestamp(20)));
    assert_eq!(summary.online_until, Some(Timestamp(200)));

    storage
        .save_contact_presence_device(StoredContactPresenceDevice {
            contact_user_id: contact.clone(),
            device_id: DeviceId("device:b".to_owned()),
            presence_seq: 0,
            last_seen_at: Some(Timestamp(99)),
            online_until: Some(Timestamp(300)),
            updated_at: Timestamp(99),
            source_event_message_id: MessageId("message:old-presence".to_owned()),
        })
        .await
        .expect("older seq ignored");

    let unchanged = storage
        .contact_presence_summary(&contact, Timestamp(100))
        .await
        .expect("presence summary")
        .expect("summary exists");
    assert_eq!(unchanged.last_seen_at, Some(Timestamp(20)));
    assert_eq!(unchanged.online_until, Some(Timestamp(200)));

    storage
        .save_contact_presence_device(StoredContactPresenceDevice {
            contact_user_id: contact.clone(),
            device_id: DeviceId("device:b".to_owned()),
            presence_seq: 1,
            last_seen_at: Some(Timestamp(99)),
            online_until: Some(Timestamp(300)),
            updated_at: Timestamp(99),
            source_event_message_id: MessageId("message:replayed-presence".to_owned()),
        })
        .await
        .expect("equal seq replay ignored");

    let after_replay = storage
        .contact_presence_summary(&contact, Timestamp(100))
        .await
        .expect("presence summary")
        .expect("summary exists");
    assert_eq!(after_replay.last_seen_at, Some(Timestamp(20)));
    assert_eq!(after_replay.online_until, Some(Timestamp(200)));

    storage
        .save_contact_presence_device(StoredContactPresenceDevice {
            contact_user_id: contact.clone(),
            device_id: DeviceId("device:b".to_owned()),
            presence_seq: 2,
            last_seen_at: Some(Timestamp(30)),
            online_until: None,
            updated_at: Timestamp(30),
            source_event_message_id: MessageId("message:last-seen-only".to_owned()),
        })
        .await
        .expect("newer last seen preserves lease");

    let after_last_seen_only = storage
        .contact_presence_summary(&contact, Timestamp(100))
        .await
        .expect("presence summary")
        .expect("summary exists");
    assert_eq!(after_last_seen_only.last_seen_at, Some(Timestamp(30)));
    assert_eq!(after_last_seen_only.online_until, Some(Timestamp(200)));

    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn edit_event_insert_is_idempotent() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let target = MessageId("message:target".to_owned());
    let event = edit_event("event:edit", &target, "user:self", "updated", 100);

    assert!(
        store
            .save_message_edit_event(event.clone())
            .await
            .expect("save edit")
    );
    assert!(
        !store
            .save_message_edit_event(event)
            .await
            .expect("save duplicate edit")
    );
}

#[tokio::test]
async fn latest_edit_wins() {
    let database_path = temp_database_path("latest-edit");
    let store = SqliteStorage::connect(&database_path)
        .await
        .expect("connect sqlite");
    let target = MessageId("message:target".to_owned());

    store
        .save_message(sample_message(
            &target.0,
            "user:self",
            "user:contact",
            b"original",
            10,
        ))
        .await
        .expect("save message");
    store
        .save_message_edit_event(edit_event("event:z", &target, "user:self", "winner", 100))
        .await
        .expect("save winner");
    store
        .save_message_edit_event(edit_event("event:a", &target, "user:self", "loser", 100))
        .await
        .expect("save loser");

    let probe = open_probe_pool(&database_path).await;
    let row = sqlx::query(
        r#"
        SELECT edited_text, edited_at_millis, event_message_id
        FROM message_edits
        WHERE target_message_id = ?
        "#,
    )
    .bind(&target.0)
    .fetch_one(&probe)
    .await
    .expect("read latest edit");

    assert_eq!(row.get::<String, _>("edited_text"), "winner");
    assert_eq!(row.get::<i64, _>("edited_at_millis"), 100);
    assert_eq!(row.get::<String, _>("event_message_id"), "event:z");

    probe.close().await;
    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn delete_event_insert_is_idempotent() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let target = MessageId("message:target".to_owned());
    let event = delete_event("event:delete", &target, "user:contact", 100);

    assert!(
        store
            .save_message_delete_event(event.clone())
            .await
            .expect("save delete")
    );
    assert!(
        !store
            .save_message_delete_event(event)
            .await
            .expect("save duplicate delete")
    );
}

#[tokio::test]
async fn remote_delete_redacts_message_row() {
    let database_path = temp_database_path("remote-delete-redacts");
    let store = SqliteStorage::connect(&database_path)
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:target".to_owned());
    let transfer_id = FileTransferId("transfer:target".to_owned());
    let file_id = FileId("file:target".to_owned());

    let mut message = sample_message(&message_id.0, "user:self", "user:contact", b"secret", 10);
    message.reply = Some(StoredMessageReply {
        reply_to_message_id: MessageId("message:reply-source".to_owned()),
        reply_author_user_id: UserId("user:contact".to_owned()),
        reply_preview_text: "reply preview".to_owned(),
        reply_file_name: Some("reply.txt".to_owned()),
    });
    message.forwarded = Some(StoredMessageForward {
        source_message_id: MessageId("message:forward-source".to_owned()),
        source_author_user_id: UserId("user:source".to_owned()),
        source_author_name: "Source".to_owned(),
        original_sent_at: Timestamp(1),
    });
    store.save_message(message).await.expect("save message");
    store
        .save_message_reaction_event(reaction_event(
            "event:reaction",
            &message_id,
            &UserId("user:contact".to_owned()),
            Some("heart"),
            20,
        ))
        .await
        .expect("save reaction");
    store
        .save_message_edit_event(edit_event(
            "event:edit",
            &message_id,
            "user:self",
            "edited",
            30,
        ))
        .await
        .expect("save edit");
    store
        .save_file_transfer(StoredFileTransfer {
            transfer_id: transfer_id.clone(),
            message_id: message_id.clone(),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:contact".to_owned()),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Ready,
            presentation: "file".to_owned(),
            caption: Some("secret caption".to_owned()),
            total_size: 12,
            created_at: Timestamp(10),
            ready_at: Some(Timestamp(15)),
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save transfer");
    store
        .save_file_item(StoredFileItem {
            file_id: file_id.clone(),
            transfer_id: transfer_id.clone(),
            file_name: "secret.txt".to_owned(),
            mime_type: "text/plain".to_owned(),
            presentation: "file".to_owned(),
            size: 12,
            file_hash: vec![1; 32],
            local_path: Some("/tmp/hognet/secret.txt".to_owned()),
            status: FileItemStatus::StoredLocal,
            file_key: Some(vec![2; 32]),
        })
        .await
        .expect("save item");
    store
        .save_file_chunk(StoredFileChunk {
            file_id: file_id.clone(),
            chunk_index: 0,
            blob_id: BlobId("blob:target".to_owned()),
            relay_id: None,
            size: 12,
            plaintext_hash: vec![3; 32],
            ciphertext_hash: vec![4; 32],
            status: FileChunkStatus::Uploaded,
            nonce: None,
        })
        .await
        .expect("save chunk");

    store
        .save_message_delete_event(delete_event("event:delete", &message_id, "user:self", 40))
        .await
        .expect("save delete");

    let redacted = store
        .get_message(&message_id)
        .await
        .expect("get message")
        .expect("message remains");
    assert_eq!(redacted.ciphertext, Vec::<u8>::new());
    assert!(redacted.is_deleted);
    assert!(!redacted.pending_delete);
    assert_eq!(redacted.deleted_at, Some(Timestamp(40)));
    assert_eq!(
        redacted.delete_event_message_id,
        Some(MessageId("event:delete".to_owned()))
    );
    assert_eq!(redacted.reply, None);
    assert_eq!(redacted.forwarded, None);
    assert!(
        store
            .list_messages_for_conversation(
                &UserId("user:self".to_owned()),
                &UserId("user:contact".to_owned()),
            )
            .await
            .expect("list visible")
            .is_empty()
    );
    assert_eq!(
        store
            .get_file_transfer(&transfer_id)
            .await
            .expect("get transfer"),
        None
    );
    assert_eq!(
        store
            .list_file_items(&transfer_id)
            .await
            .expect("list items"),
        vec![]
    );
    assert_eq!(
        store.list_file_chunks(&file_id).await.expect("list chunks"),
        vec![]
    );

    let probe = open_probe_pool(&database_path).await;
    let reaction_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM message_reactions")
        .fetch_one(&probe)
        .await
        .expect("count reactions");
    let edit_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM message_edits")
        .fetch_one(&probe)
        .await
        .expect("count edits");
    let edit_event_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM message_edit_events")
        .fetch_one(&probe)
        .await
        .expect("count edit events");
    let delete_event_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM message_delete_events")
        .fetch_one(&probe)
        .await
        .expect("count delete events");

    assert_eq!(reaction_count, 0);
    assert_eq!(edit_count, 0);
    assert_eq!(edit_event_count, 1);
    assert_eq!(delete_event_count, 1);

    probe.close().await;
    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn pending_delete_hides_and_restore_reveals_message() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:target".to_owned());
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());

    store
        .save_message(sample_message(
            &message_id.0,
            &local_user_id.0,
            &contact_user_id.0,
            b"visible",
            10,
        ))
        .await
        .expect("save message");
    store
        .mark_message_pending_delete(&message_id)
        .await
        .expect("mark pending");

    assert!(
        store
            .get_message(&message_id)
            .await
            .expect("get pending")
            .expect("message exists")
            .pending_delete
    );
    assert!(
        store
            .list_messages_for_conversation(&local_user_id, &contact_user_id)
            .await
            .expect("list hidden")
            .is_empty()
    );

    store
        .clear_message_pending_delete(&message_id)
        .await
        .expect("clear pending");

    assert!(
        !store
            .get_message(&message_id)
            .await
            .expect("get restored")
            .expect("message exists")
            .pending_delete
    );
    assert_eq!(
        store
            .list_messages_for_conversation(&local_user_id, &contact_user_id)
            .await
            .expect("list restored")
            .len(),
        1
    );
}

#[tokio::test]
async fn older_edit_does_not_resurrect_after_newer_delete() {
    let database_path = temp_database_path("older-edit-after-delete");
    let store = SqliteStorage::connect(&database_path)
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:target".to_owned());

    store
        .save_message(sample_message(
            &message_id.0,
            "user:self",
            "user:contact",
            b"secret",
            10,
        ))
        .await
        .expect("save message");
    store
        .save_message_delete_event(delete_event("event:delete", &message_id, "user:self", 300))
        .await
        .expect("save delete");
    store
        .save_message_edit_event(edit_event(
            "event:old-edit",
            &message_id,
            "user:self",
            "resurrected",
            200,
        ))
        .await
        .expect("save older edit");

    let stored = store
        .get_message(&message_id)
        .await
        .expect("get deleted")
        .expect("message exists");
    assert!(stored.is_deleted);
    assert_eq!(stored.ciphertext, Vec::<u8>::new());
    assert_eq!(
        store
            .list_messages_for_conversation(
                &UserId("user:self".to_owned()),
                &UserId("user:contact".to_owned()),
            )
            .await
            .expect("list visible"),
        vec![]
    );

    let probe = open_probe_pool(&database_path).await;
    let edit_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM message_edits")
        .fetch_one(&probe)
        .await
        .expect("count edits");
    assert_eq!(edit_count, 0);

    probe.close().await;
    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn newer_edit_after_valid_delete_does_not_resurrect_existing_message() {
    let database_path = temp_database_path("newer-edit-after-delete-existing");
    let store = SqliteStorage::connect(&database_path)
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:target".to_owned());
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());

    store
        .save_message(sample_message(
            &message_id.0,
            &local_user_id.0,
            &contact_user_id.0,
            b"visible",
            10,
        ))
        .await
        .expect("save message");
    store
        .save_message_delete_event(delete_event(
            "event:delete",
            &message_id,
            &local_user_id.0,
            100,
        ))
        .await
        .expect("save delete");
    store
        .save_message_edit_event(edit_event(
            "event:newer-edit",
            &message_id,
            &local_user_id.0,
            "resurrected",
            200,
        ))
        .await
        .expect("save newer edit");

    let stored = store
        .get_message(&message_id)
        .await
        .expect("get message")
        .expect("message exists");
    assert!(stored.is_deleted);
    assert_eq!(stored.ciphertext, Vec::<u8>::new());
    assert_eq!(stored.deleted_at, Some(Timestamp(100)));
    assert_eq!(
        stored.delete_event_message_id,
        Some(MessageId("event:delete".to_owned()))
    );
    assert!(
        store
            .list_messages_for_conversation(&local_user_id, &contact_user_id)
            .await
            .expect("list visible")
            .is_empty()
    );

    let probe = open_probe_pool(&database_path).await;
    let materialized_edit_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM message_edits WHERE target_message_id = ?")
            .bind(&message_id.0)
            .fetch_one(&probe)
            .await
            .expect("count materialized edits");
    assert_eq!(materialized_edit_count, 0);

    probe.close().await;
    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn delete_suppresses_after_newer_edit_for_unknown_then_later_message() {
    let database_path = temp_database_path("delete-after-newer-edit-unknown");
    let store = SqliteStorage::connect(&database_path)
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:later".to_owned());
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());

    store
        .save_message_edit_event(edit_event(
            "event:newer-edit",
            &message_id,
            &local_user_id.0,
            "resurrected",
            200,
        ))
        .await
        .expect("save newer edit");
    store
        .save_message_delete_event(delete_event(
            "event:older-delete",
            &message_id,
            &local_user_id.0,
            100,
        ))
        .await
        .expect("save older delete");
    store
        .save_message(sample_message(
            &message_id.0,
            &local_user_id.0,
            &contact_user_id.0,
            b"late visible",
            10,
        ))
        .await
        .expect("save later message");

    let stored = store
        .get_message(&message_id)
        .await
        .expect("get message")
        .expect("message exists");
    assert!(stored.is_deleted);
    assert_eq!(stored.ciphertext, Vec::<u8>::new());
    assert_eq!(stored.deleted_at, Some(Timestamp(100)));
    assert_eq!(
        stored.delete_event_message_id,
        Some(MessageId("event:older-delete".to_owned()))
    );
    assert!(
        store
            .list_messages_for_conversation(&local_user_id, &contact_user_id)
            .await
            .expect("list visible")
            .is_empty()
    );

    let probe = open_probe_pool(&database_path).await;
    let materialized_edit_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM message_edits WHERE target_message_id = ?")
            .bind(&message_id.0)
            .fetch_one(&probe)
            .await
            .expect("count materialized edits");
    assert_eq!(materialized_edit_count, 0);

    probe.close().await;
    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn delete_redacts_after_newer_edit_already_materialized() {
    let database_path = temp_database_path("delete-after-newer-edit");
    let store = SqliteStorage::connect(&database_path)
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:target".to_owned());
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());

    store
        .save_message(sample_message(
            &message_id.0,
            &local_user_id.0,
            &contact_user_id.0,
            b"visible",
            10,
        ))
        .await
        .expect("save message");
    store
        .save_message_edit_event(edit_event(
            "event:newer-edit",
            &message_id,
            &local_user_id.0,
            "edited",
            200,
        ))
        .await
        .expect("save edit");

    store
        .save_message_delete_event(delete_event(
            "event:older-delete",
            &message_id,
            &local_user_id.0,
            100,
        ))
        .await
        .expect("save older delete");

    let stored = store
        .get_message(&message_id)
        .await
        .expect("get message")
        .expect("message exists");
    assert!(stored.is_deleted);
    assert_eq!(stored.ciphertext, Vec::<u8>::new());
    assert_eq!(stored.deleted_at, Some(Timestamp(100)));
    assert_eq!(
        stored.delete_event_message_id,
        Some(MessageId("event:older-delete".to_owned()))
    );
    assert!(
        store
            .list_messages_for_conversation(&local_user_id, &contact_user_id)
            .await
            .expect("list visible")
            .is_empty()
    );

    let probe = open_probe_pool(&database_path).await;
    let materialized_edit_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM message_edits WHERE target_message_id = ?")
            .bind(&message_id.0)
            .fetch_one(&probe)
            .await
            .expect("count materialized edits");
    assert_eq!(materialized_edit_count, 0);

    probe.close().await;
    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn same_timestamp_delete_wins_over_higher_edit_event_id() {
    let database_path = temp_database_path("delete-wins-higher-edit-tie");
    let store = SqliteStorage::connect(&database_path)
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:target".to_owned());
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());

    store
        .save_message(sample_message(
            &message_id.0,
            &local_user_id.0,
            &contact_user_id.0,
            b"visible",
            10,
        ))
        .await
        .expect("save message");
    store
        .save_message_edit_event(edit_event(
            "event:z-edit",
            &message_id,
            &local_user_id.0,
            "edited",
            100,
        ))
        .await
        .expect("save edit");

    store
        .save_message_delete_event(delete_event(
            "event:a-delete",
            &message_id,
            &local_user_id.0,
            100,
        ))
        .await
        .expect("save delete");

    let stored = store
        .get_message(&message_id)
        .await
        .expect("get message")
        .expect("message exists");
    assert!(stored.is_deleted);
    assert_eq!(stored.ciphertext, Vec::<u8>::new());
    assert_eq!(stored.deleted_at, Some(Timestamp(100)));
    assert_eq!(
        stored.delete_event_message_id,
        Some(MessageId("event:a-delete".to_owned()))
    );

    let probe = open_probe_pool(&database_path).await;
    let materialized_edit_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM message_edits WHERE target_message_id = ?")
            .bind(&message_id.0)
            .fetch_one(&probe)
            .await
            .expect("count materialized edits");
    assert_eq!(materialized_edit_count, 0);

    probe.close().await;
    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn same_timestamp_delete_wins_over_lower_edit_event_id() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:target".to_owned());
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());

    store
        .save_message(sample_message(
            &message_id.0,
            &local_user_id.0,
            &contact_user_id.0,
            b"visible",
            10,
        ))
        .await
        .expect("save message");
    store
        .save_message_edit_event(edit_event(
            "event:a-edit",
            &message_id,
            &local_user_id.0,
            "edited",
            100,
        ))
        .await
        .expect("save edit");

    assert!(
        store
            .save_message_delete_event(delete_event(
                "event:z-delete",
                &message_id,
                &local_user_id.0,
                100,
            ))
            .await
            .expect("save delete")
    );

    let stored = store
        .get_message(&message_id)
        .await
        .expect("get message")
        .expect("message exists");
    assert!(stored.is_deleted);
    assert_eq!(stored.ciphertext, Vec::<u8>::new());
    assert_eq!(stored.deleted_at, Some(Timestamp(100)));
    assert_eq!(
        stored.delete_event_message_id,
        Some(MessageId("event:z-delete".to_owned()))
    );
    assert!(
        store
            .list_messages_for_conversation(&local_user_id, &contact_user_id)
            .await
            .expect("list visible")
            .is_empty()
    );
}

#[tokio::test]
async fn delete_for_unknown_target_suppresses_later_message() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:later".to_owned());
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());
    let transfer_id = FileTransferId("transfer:later".to_owned());
    let file_id = FileId("file:later".to_owned());

    store
        .save_message_delete_event(delete_event(
            "event:delete",
            &message_id,
            &local_user_id.0,
            40,
        ))
        .await
        .expect("save delete before target");
    store
        .save_file_transfer(StoredFileTransfer {
            transfer_id: transfer_id.clone(),
            message_id: message_id.clone(),
            sender: local_user_id.clone(),
            recipient: contact_user_id.clone(),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Ready,
            presentation: "file".to_owned(),
            caption: Some("secret caption".to_owned()),
            total_size: 12,
            created_at: Timestamp(10),
            ready_at: Some(Timestamp(15)),
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save transfer");
    store
        .save_file_item(StoredFileItem {
            file_id: file_id.clone(),
            transfer_id: transfer_id.clone(),
            file_name: "secret.txt".to_owned(),
            mime_type: "text/plain".to_owned(),
            presentation: "file".to_owned(),
            size: 12,
            file_hash: vec![1; 32],
            local_path: Some("/tmp/hognet/secret.txt".to_owned()),
            status: FileItemStatus::StoredLocal,
            file_key: Some(vec![2; 32]),
        })
        .await
        .expect("save item");
    store
        .save_file_chunk(StoredFileChunk {
            file_id: file_id.clone(),
            chunk_index: 0,
            blob_id: BlobId("blob:later".to_owned()),
            relay_id: None,
            size: 12,
            plaintext_hash: vec![3; 32],
            ciphertext_hash: vec![4; 32],
            status: FileChunkStatus::Uploaded,
            nonce: None,
        })
        .await
        .expect("save chunk");
    let mut message = sample_message(
        &message_id.0,
        &local_user_id.0,
        &contact_user_id.0,
        b"late secret",
        10,
    );
    message.reply = Some(StoredMessageReply {
        reply_to_message_id: MessageId("message:reply-source".to_owned()),
        reply_author_user_id: contact_user_id.clone(),
        reply_preview_text: "reply preview".to_owned(),
        reply_file_name: Some("reply.txt".to_owned()),
    });
    message.forwarded = Some(StoredMessageForward {
        source_message_id: MessageId("message:forward-source".to_owned()),
        source_author_user_id: UserId("user:source".to_owned()),
        source_author_name: "Source".to_owned(),
        original_sent_at: Timestamp(1),
    });
    store
        .save_message(message)
        .await
        .expect("save later message");

    let stored = store
        .get_message(&message_id)
        .await
        .expect("get message")
        .expect("message exists");
    assert!(stored.is_deleted);
    assert_eq!(stored.ciphertext, Vec::<u8>::new());
    assert_eq!(stored.deleted_at, Some(Timestamp(40)));
    assert_eq!(
        stored.delete_event_message_id,
        Some(MessageId("event:delete".to_owned()))
    );
    assert_eq!(stored.reply, None);
    assert_eq!(stored.forwarded, None);
    assert!(
        store
            .list_messages_for_conversation(&local_user_id, &contact_user_id)
            .await
            .expect("list visible")
            .is_empty()
    );
    assert_eq!(
        store
            .get_file_transfer(&transfer_id)
            .await
            .expect("get transfer"),
        None
    );
    assert_eq!(
        store
            .list_file_items(&transfer_id)
            .await
            .expect("list items"),
        vec![]
    );
    assert_eq!(
        store.list_file_chunks(&file_id).await.expect("list chunks"),
        vec![]
    );
}

#[tokio::test]
async fn delete_for_unknown_target_from_different_author_does_not_suppress_later_message() {
    let database_path = temp_database_path("unknown-delete-wrong-author");
    let store = SqliteStorage::connect(&database_path)
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:later-wrong-author".to_owned());
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());

    assert!(
        store
            .save_message_delete_event(delete_event(
                "event:delete-wrong-author",
                &message_id,
                &contact_user_id.0,
                40,
            ))
            .await
            .expect("save delete before target")
    );
    store
        .save_message(sample_message(
            &message_id.0,
            &local_user_id.0,
            &contact_user_id.0,
            b"late local",
            10,
        ))
        .await
        .expect("save later local message");

    let stored = store
        .get_message(&message_id)
        .await
        .expect("get message")
        .expect("message exists");
    assert!(!stored.is_deleted);
    assert_eq!(stored.ciphertext, b"late local");
    assert_eq!(stored.deleted_at, None);
    assert_eq!(stored.delete_event_message_id, None);
    assert_eq!(
        store
            .list_messages_for_conversation(&local_user_id, &contact_user_id)
            .await
            .expect("list visible")
            .len(),
        1
    );

    let probe = open_probe_pool(&database_path).await;
    let event_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM message_delete_events WHERE target_message_id = ?",
    )
    .bind(&message_id.0)
    .fetch_one(&probe)
    .await
    .expect("count delete events");
    let materialized_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM message_deletes WHERE target_message_id = ?")
            .bind(&message_id.0)
            .fetch_one(&probe)
            .await
            .expect("count materialized deletes");
    assert_eq!(event_count, 1);
    assert_eq!(materialized_count, 0);

    probe.close().await;
    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn newer_invalid_unknown_delete_does_not_shadow_older_valid_delete() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:later-mixed-delete".to_owned());
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());

    store
        .save_message_delete_event(delete_event(
            "event:valid-delete",
            &message_id,
            &local_user_id.0,
            40,
        ))
        .await
        .expect("save valid delete");
    store
        .save_message_delete_event(delete_event(
            "event:newer-invalid-delete",
            &message_id,
            &contact_user_id.0,
            50,
        ))
        .await
        .expect("save invalid delete");
    store
        .save_message(sample_message(
            &message_id.0,
            &local_user_id.0,
            &contact_user_id.0,
            b"late local",
            10,
        ))
        .await
        .expect("save later local message");

    let stored = store
        .get_message(&message_id)
        .await
        .expect("get message")
        .expect("message exists");
    assert!(stored.is_deleted);
    assert_eq!(stored.ciphertext, Vec::<u8>::new());
    assert_eq!(stored.deleted_at, Some(Timestamp(40)));
    assert_eq!(
        stored.delete_event_message_id,
        Some(MessageId("event:valid-delete".to_owned()))
    );
    assert!(
        store
            .list_messages_for_conversation(&local_user_id, &contact_user_id)
            .await
            .expect("list visible")
            .is_empty()
    );
}

#[tokio::test]
async fn older_valid_delete_materializes_after_newer_invalid_delete_for_existing_target() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:existing-mixed-delete".to_owned());
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());

    store
        .save_message(sample_message(
            &message_id.0,
            &local_user_id.0,
            &contact_user_id.0,
            b"existing local",
            10,
        ))
        .await
        .expect("save existing message");
    store
        .save_message_delete_event(delete_event(
            "event:newer-invalid-delete",
            &message_id,
            &contact_user_id.0,
            50,
        ))
        .await
        .expect("save invalid delete");
    store
        .save_message_delete_event(delete_event(
            "event:older-valid-delete",
            &message_id,
            &local_user_id.0,
            40,
        ))
        .await
        .expect("save valid delete");

    let stored = store
        .get_message(&message_id)
        .await
        .expect("get message")
        .expect("message exists");
    assert!(stored.is_deleted);
    assert_eq!(stored.ciphertext, Vec::<u8>::new());
    assert_eq!(stored.deleted_at, Some(Timestamp(40)));
    assert_eq!(
        stored.delete_event_message_id,
        Some(MessageId("event:older-valid-delete".to_owned()))
    );
    assert!(
        store
            .list_messages_for_conversation(&local_user_id, &contact_user_id)
            .await
            .expect("list visible")
            .is_empty()
    );
}

#[tokio::test]
async fn local_hide_filters_messages_from_lists_search_and_windows() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());
    let before_id = MessageId("message:before".to_owned());
    let hidden_id = MessageId("message:hidden".to_owned());
    let after_id = MessageId("message:after".to_owned());

    for (message_id, text, created_at) in [
        (&before_id, b"alpha before".as_slice(), 10),
        (&hidden_id, b"alpha hidden".as_slice(), 20),
        (&after_id, b"alpha after".as_slice(), 30),
    ] {
        store
            .save_message(sample_message(
                &message_id.0,
                &local_user_id.0,
                &contact_user_id.0,
                text,
                created_at,
            ))
            .await
            .expect("save message");
    }

    store
        .hide_message_locally(&hidden_id, Timestamp(40), "local_delete")
        .await
        .expect("hide message");

    assert_eq!(
        store
            .list_messages_for_conversation(&local_user_id, &contact_user_id)
            .await
            .expect("list conversation")
            .into_iter()
            .map(|message| message.message_id)
            .collect::<Vec<_>>(),
        vec![before_id.clone(), after_id.clone()]
    );
    assert_eq!(
        store
            .list_latest_messages_for_conversation(&local_user_id, &contact_user_id, 3)
            .await
            .expect("list latest")
            .into_iter()
            .map(|message| message.message_id)
            .collect::<Vec<_>>(),
        vec![before_id.clone(), after_id.clone()]
    );

    let cursor_after = MessageCursor {
        created_at: Timestamp(30),
        message_id: after_id.clone(),
    };
    assert_eq!(
        store
            .list_messages_before_cursor(&local_user_id, &contact_user_id, &cursor_after, 10)
            .await
            .expect("list before")
            .into_iter()
            .map(|message| message.message_id)
            .collect::<Vec<_>>(),
        vec![before_id.clone()]
    );

    let cursor_before = MessageCursor {
        created_at: Timestamp(10),
        message_id: before_id.clone(),
    };
    assert_eq!(
        store
            .list_messages_after_cursor(&local_user_id, &contact_user_id, &cursor_before, 10)
            .await
            .expect("list after")
            .into_iter()
            .map(|message| message.message_id)
            .collect::<Vec<_>>(),
        vec![after_id.clone()]
    );

    assert_eq!(
        store
            .search_messages_in_conversation(&local_user_id, &contact_user_id, "alpha", None, 10)
            .await
            .expect("search conversation")
            .into_iter()
            .map(|result| result.message_id)
            .collect::<Vec<_>>(),
        vec![after_id.clone(), before_id.clone()]
    );
    assert_eq!(
        store
            .search_messages_across_conversations(&local_user_id, "alpha", None, 10)
            .await
            .expect("search all")
            .into_iter()
            .map(|result| result.message_id)
            .collect::<Vec<_>>(),
        vec![after_id, before_id]
    );
}

#[tokio::test]
async fn find_last_editable_sent_message_returns_text_or_caption() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());

    let failed_id = MessageId("message:failed".to_owned());
    let inbound_id = MessageId("message:inbound".to_owned());
    let empty_id = MessageId("message:empty".to_owned());
    let caption_id = MessageId("message:caption".to_owned());
    let captionless_file_id = MessageId("message:captionless-file".to_owned());
    let failed_file_id = MessageId("message:failed-file".to_owned());
    let text_id = MessageId("message:text".to_owned());
    let pending_id = MessageId("message:pending".to_owned());

    let mut failed = sample_message(
        &failed_id.0,
        &local_user_id.0,
        &contact_user_id.0,
        b"failed",
        10,
    );
    failed.delivery_status = MessageDeliveryStatus::Failed;

    for message in [
        failed,
        sample_message(
            &inbound_id.0,
            &contact_user_id.0,
            &local_user_id.0,
            b"inbound",
            20,
        ),
        sample_message(&empty_id.0, &local_user_id.0, &contact_user_id.0, b"", 30),
        sample_message(&caption_id.0, &local_user_id.0, &contact_user_id.0, b"", 40),
        sample_message(
            &captionless_file_id.0,
            &local_user_id.0,
            &contact_user_id.0,
            b"",
            45,
        ),
        sample_message(
            &failed_file_id.0,
            &local_user_id.0,
            &contact_user_id.0,
            b"failed caption fallback",
            47,
        ),
    ] {
        store.save_message(message).await.expect("save message");
    }
    store
        .save_file_transfer(StoredFileTransfer {
            transfer_id: FileTransferId("transfer:caption".to_owned()),
            message_id: caption_id.clone(),
            sender: local_user_id.clone(),
            recipient: contact_user_id.clone(),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Offered,
            presentation: "file".to_owned(),
            caption: Some("editable caption".to_owned()),
            total_size: 1,
            created_at: Timestamp(40),
            ready_at: None,
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save caption transfer");
    store
        .save_file_transfer(StoredFileTransfer {
            transfer_id: FileTransferId("transfer:captionless".to_owned()),
            message_id: captionless_file_id.clone(),
            sender: local_user_id.clone(),
            recipient: contact_user_id.clone(),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Offered,
            presentation: "file".to_owned(),
            caption: None,
            total_size: 1,
            created_at: Timestamp(45),
            ready_at: None,
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save captionless transfer");
    store
        .save_file_transfer(StoredFileTransfer {
            transfer_id: FileTransferId("transfer:failed-file".to_owned()),
            message_id: failed_file_id,
            sender: local_user_id.clone(),
            recipient: contact_user_id.clone(),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Failed,
            presentation: "file".to_owned(),
            caption: Some("failed caption".to_owned()),
            total_size: 1,
            created_at: Timestamp(47),
            ready_at: None,
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save failed transfer");

    assert_eq!(
        store
            .find_last_editable_sent_message(&local_user_id, &contact_user_id)
            .await
            .expect("find captionless file")
            .expect("editable message")
            .message_id,
        captionless_file_id
    );

    store
        .save_message(sample_message(
            &text_id.0,
            &local_user_id.0,
            &contact_user_id.0,
            b"latest text",
            50,
        ))
        .await
        .expect("save text");
    store
        .save_message(sample_message(
            &pending_id.0,
            &local_user_id.0,
            &contact_user_id.0,
            b"pending text",
            60,
        ))
        .await
        .expect("save pending");
    store
        .mark_message_pending_delete(&pending_id)
        .await
        .expect("mark pending");

    assert_eq!(
        store
            .find_last_editable_sent_message(&local_user_id, &contact_user_id)
            .await
            .expect("find text")
            .expect("editable message")
            .message_id,
        text_id
    );
}

#[tokio::test]
async fn sqlite_storage_reaction_event_insert_is_idempotent() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let target = MessageId("message:target".to_owned());
    let reactor = UserId("user:reactor".to_owned());
    let event = reaction_event("event:1", &target, &reactor, Some("thumbs_up"), 100);

    store
        .save_message_reaction_event(event.clone())
        .await
        .expect("save reaction");
    store
        .save_message_reaction_event(event)
        .await
        .expect("save duplicate reaction");

    let summaries = store
        .list_reaction_summaries_for_messages(std::slice::from_ref(&target), &reactor)
        .await
        .expect("list reaction summaries");

    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].reaction_key, "thumbs_up");
    assert_eq!(summaries[0].count, 1);
    assert!(summaries[0].reacted_by_local_user);
}

#[tokio::test]
async fn sqlite_storage_latest_reaction_wins_for_replace_and_remove() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let target = MessageId("message:target".to_owned());
    let reactor = UserId("user:reactor".to_owned());

    store
        .save_message_reaction_event(reaction_event(
            "event:1",
            &target,
            &reactor,
            Some("thumbs_up"),
            100,
        ))
        .await
        .expect("save thumbs up");
    store
        .save_message_reaction_event(reaction_event(
            "event:2",
            &target,
            &reactor,
            Some("heart"),
            200,
        ))
        .await
        .expect("save heart");

    let summaries = store
        .list_reaction_summaries_for_messages(std::slice::from_ref(&target), &reactor)
        .await
        .expect("list reaction summaries");

    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].reaction_key, "heart");

    store
        .save_message_reaction_event(reaction_event("event:3", &target, &reactor, None, 300))
        .await
        .expect("save remove");

    assert!(
        store
            .list_reaction_summaries_for_messages(std::slice::from_ref(&target), &reactor)
            .await
            .expect("list reaction summaries")
            .is_empty()
    );
}

#[tokio::test]
async fn sqlite_storage_older_set_does_not_resurrect_after_newer_remove() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let target = MessageId("message:target".to_owned());
    let reactor = UserId("user:reactor".to_owned());

    store
        .save_message_reaction_event(reaction_event("event:remove", &target, &reactor, None, 300))
        .await
        .expect("save remove");
    store
        .save_message_reaction_event(reaction_event(
            "event:set",
            &target,
            &reactor,
            Some("thumbs_up"),
            200,
        ))
        .await
        .expect("save older set");

    assert!(
        store
            .list_reaction_summaries_for_messages(std::slice::from_ref(&target), &reactor)
            .await
            .expect("list reaction summaries")
            .is_empty()
    );
}

#[tokio::test]
async fn sqlite_storage_reaction_targeting_unknown_message_is_retained() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());
    let target = MessageId("message:later".to_owned());

    store
        .save_message_reaction_event(reaction_event(
            "event:1",
            &target,
            &contact_user_id,
            Some("sad"),
            100,
        ))
        .await
        .expect("save reaction before message");
    store
        .save_message(StoredMessage {
            message_id: target.clone(),
            sender: local_user_id.clone(),
            recipient: contact_user_id.clone(),
            ciphertext: b"later".to_vec(),
            created_at: Timestamp(150),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save target message");

    let summaries = store
        .list_reaction_summaries_for_messages(std::slice::from_ref(&target), &local_user_id)
        .await
        .expect("list reaction summaries");

    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].target_message_id, target);
    assert_eq!(summaries[0].reaction_key, "sad");
    assert_eq!(summaries[0].user_ids, vec![contact_user_id]);
    assert!(!summaries[0].reacted_by_local_user);
}

#[tokio::test]
async fn sqlite_storage_reaction_summaries_group_counts() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let target = MessageId("message:target".to_owned());
    let local_user_id = UserId("user:self".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());

    store
        .save_message_reaction_event(reaction_event(
            "event:1",
            &target,
            &local_user_id,
            Some("heart"),
            100,
        ))
        .await
        .expect("save local reaction");
    store
        .save_message_reaction_event(reaction_event(
            "event:2",
            &target,
            &contact_user_id,
            Some("heart"),
            101,
        ))
        .await
        .expect("save contact reaction");

    let summaries = store
        .list_reaction_summaries_for_messages(std::slice::from_ref(&target), &local_user_id)
        .await
        .expect("list reaction summaries");

    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].reaction_key, "heart");
    assert_eq!(summaries[0].count, 2);
    assert!(summaries[0].reacted_by_local_user);
    assert_eq!(summaries[0].user_ids, vec![contact_user_id, local_user_id]);
}

#[tokio::test]
async fn sqlite_storage_lists_latest_conversation_page_in_ascending_order() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let self_id = UserId("user:self".to_owned());
    let contact_id = UserId("user:contact".to_owned());

    for index in 0..5 {
        store
            .save_message(StoredMessage {
                message_id: MessageId(format!("message:{index}")),
                sender: if index % 2 == 0 {
                    self_id.clone()
                } else {
                    contact_id.clone()
                },
                recipient: if index % 2 == 0 {
                    contact_id.clone()
                } else {
                    self_id.clone()
                },
                ciphertext: format!("message {index}").into_bytes(),
                created_at: Timestamp(index),
                delivery_status: MessageDeliveryStatus::Sent,
                reply: None,
                forwarded: None,
                is_deleted: false,
                pending_delete: false,
                deleted_at: None,
                delete_event_message_id: None,
            })
            .await
            .expect("save message");
    }

    let page = store
        .list_latest_messages_for_conversation(&self_id, &contact_id, 3)
        .await
        .expect("list latest page");

    assert_eq!(
        page.iter()
            .map(|message| message.message_id.0.as_str())
            .collect::<Vec<_>>(),
        vec!["message:2", "message:3", "message:4"]
    );
}

#[tokio::test]
async fn sqlite_storage_lists_messages_before_and_after_cursor_without_overlap() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let self_id = UserId("user:self".to_owned());
    let contact_id = UserId("user:contact".to_owned());

    for id in ["a", "b", "c", "d", "e"] {
        store
            .save_message(StoredMessage {
                message_id: MessageId(format!("message:{id}")),
                sender: self_id.clone(),
                recipient: contact_id.clone(),
                ciphertext: id.as_bytes().to_vec(),
                created_at: Timestamp(10),
                delivery_status: MessageDeliveryStatus::Sent,
                reply: None,
                forwarded: None,
                is_deleted: false,
                pending_delete: false,
                deleted_at: None,
                delete_event_message_id: None,
            })
            .await
            .expect("save message");
    }

    let cursor = MessageCursor {
        created_at: Timestamp(10),
        message_id: MessageId("message:c".to_owned()),
    };

    let older = store
        .list_messages_before_cursor(&self_id, &contact_id, &cursor, 10)
        .await
        .expect("list older page");
    let newer = store
        .list_messages_after_cursor(&self_id, &contact_id, &cursor, 10)
        .await
        .expect("list newer page");

    assert_eq!(
        older
            .iter()
            .map(|message| message.message_id.0.as_str())
            .collect::<Vec<_>>(),
        vec!["message:a", "message:b"]
    );
    assert_eq!(
        newer
            .iter()
            .map(|message| message.message_id.0.as_str())
            .collect::<Vec<_>>(),
        vec!["message:d", "message:e"]
    );
}

#[tokio::test]
async fn sqlite_storage_lists_contact_conversations_with_unread_counts() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let self_id = UserId("user:self".to_owned());
    let contact_id = UserId("user:contact".to_owned());

    store
        .save_contact(Contact {
            user_id: contact_id.clone(),
            display_name: "Contact".to_owned(),
            public_key: vec![1; 32],
            encryption_public_key: vec![2; 32],
            trusted_at: Timestamp(1),
        })
        .await
        .expect("save contact");
    store
        .save_message(StoredMessage {
            message_id: MessageId("message:inbound".to_owned()),
            sender: contact_id.clone(),
            recipient: self_id.clone(),
            ciphertext: b"inbound".to_vec(),
            created_at: Timestamp(10),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save inbound");
    store
        .save_message(StoredMessage {
            message_id: MessageId("message:outbound".to_owned()),
            sender: self_id.clone(),
            recipient: contact_id.clone(),
            ciphertext: b"outbound".to_vec(),
            created_at: Timestamp(20),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save outbound");

    let summaries = store
        .list_contact_conversation_summaries(&self_id, Timestamp(20))
        .await
        .expect("list summaries");

    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].contact.user_id, contact_id);
    assert_eq!(summaries[0].unread_count, 1);
    assert_eq!(summaries[0].last_message_text, Some("outbound".to_owned()));
    assert_eq!(summaries[0].last_message_at, Some(Timestamp(20)));
    assert_eq!(
        summaries[0].last_message_id,
        Some(MessageId("message:outbound".to_owned()))
    );
    assert!(summaries[0].last_message_is_outgoing);
}

#[tokio::test]
async fn sqlite_storage_uses_newer_call_session_as_contact_preview() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let self_id = UserId("user:self".to_owned());
    let contact_id = UserId("user:contact".to_owned());

    store
        .save_contact(Contact {
            user_id: contact_id.clone(),
            display_name: "Contact".to_owned(),
            public_key: vec![1; 32],
            encryption_public_key: vec![2; 32],
            trusted_at: Timestamp(1),
        })
        .await
        .expect("save contact");
    store
        .save_message(StoredMessage {
            message_id: MessageId("message:older".to_owned()),
            sender: contact_id.clone(),
            recipient: self_id.clone(),
            ciphertext: b"older text".to_vec(),
            created_at: Timestamp(20),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save older message");
    let mut call = sample_call_session("newer-preview", &contact_id.0, 10);
    call.status = StoredCallStatus::Ended;
    call.answered_at = Some(Timestamp(15));
    call.ended_at = Some(Timestamp(25));
    call.end_reason = Some(StoredCallEndReason::Completed);
    store
        .save_call_session(call)
        .await
        .expect("save call session");

    let summaries = store
        .list_contact_conversation_summaries(&self_id, Timestamp(25))
        .await
        .expect("list summaries");

    assert_eq!(summaries.len(), 1);
    assert_eq!(
        summaries[0].last_message_text.as_deref(),
        Some("HOGNET_CALL_PREVIEW|direction=outgoing|status=ended|reason=completed|duration_ms=10")
    );
    assert_eq!(summaries[0].last_message_at, Some(Timestamp(25)));
    assert_eq!(
        summaries[0].last_message_id,
        Some(MessageId("call:newer-preview".to_owned()))
    );
    assert!(summaries[0].last_message_is_outgoing);
}

#[tokio::test]
async fn sqlite_storage_keeps_newer_message_over_older_call_session_preview() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let self_id = UserId("user:self".to_owned());
    let contact_id = UserId("user:contact".to_owned());

    store
        .save_contact(Contact {
            user_id: contact_id.clone(),
            display_name: "Contact".to_owned(),
            public_key: vec![1; 32],
            encryption_public_key: vec![2; 32],
            trusted_at: Timestamp(1),
        })
        .await
        .expect("save contact");
    let mut call = sample_call_session("older-preview", &contact_id.0, 10);
    call.status = StoredCallStatus::Ended;
    call.ended_at = Some(Timestamp(15));
    call.end_reason = Some(StoredCallEndReason::Declined);
    store
        .save_call_session(call)
        .await
        .expect("save call session");
    store
        .save_message(StoredMessage {
            message_id: MessageId("message:newer".to_owned()),
            sender: self_id.clone(),
            recipient: contact_id.clone(),
            ciphertext: b"newer text".to_vec(),
            created_at: Timestamp(20),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save newer message");

    let summaries = store
        .list_contact_conversation_summaries(&self_id, Timestamp(20))
        .await
        .expect("list summaries");

    assert_eq!(summaries.len(), 1);
    assert_eq!(
        summaries[0].last_message_text,
        Some("newer text".to_owned())
    );
    assert_eq!(summaries[0].last_message_at, Some(Timestamp(20)));
    assert_eq!(
        summaries[0].last_message_id,
        Some(MessageId("message:newer".to_owned()))
    );
    assert!(summaries[0].last_message_is_outgoing);
}

#[tokio::test]
async fn sqlite_storage_marks_conversation_read() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let self_id = UserId("user:self".to_owned());
    let contact_id = UserId("user:contact".to_owned());

    store
        .save_contact(Contact {
            user_id: contact_id.clone(),
            display_name: "Contact".to_owned(),
            public_key: vec![1; 32],
            encryption_public_key: vec![2; 32],
            trusted_at: Timestamp(1),
        })
        .await
        .expect("save contact");
    store
        .save_message(StoredMessage {
            message_id: MessageId("message:inbound".to_owned()),
            sender: contact_id.clone(),
            recipient: self_id.clone(),
            ciphertext: b"inbound".to_vec(),
            created_at: Timestamp(10),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save inbound");

    store
        .mark_conversation_read(&contact_id, Timestamp(10))
        .await
        .expect("mark read");

    let summaries = store
        .list_contact_conversation_summaries(&self_id, Timestamp(10))
        .await
        .expect("list summaries");

    assert_eq!(summaries[0].unread_count, 0);
}

#[tokio::test]
async fn sqlite_storage_persists_message_delivery_status() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:failed".to_owned());

    store
        .save_message(StoredMessage {
            message_id: message_id.clone(),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:contact".to_owned()),
            ciphertext: b"offline".to_vec(),
            created_at: Timestamp(10),
            delivery_status: MessageDeliveryStatus::Failed,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save failed");

    let message = store
        .get_message(&message_id)
        .await
        .expect("get message")
        .expect("message exists");
    assert_eq!(message.delivery_status, MessageDeliveryStatus::Failed);

    store
        .update_message_delivery_status(&message_id, MessageDeliveryStatus::Sent)
        .await
        .expect("mark sent");

    let messages = store
        .list_messages_for_conversation(
            &UserId("user:self".to_owned()),
            &UserId("user:contact".to_owned()),
        )
        .await
        .expect("list messages");
    assert_eq!(messages[0].delivery_status, MessageDeliveryStatus::Sent);
}

#[tokio::test]
async fn sqlite_storage_materializes_delivered_and_read_receipts() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:outgoing".to_owned());
    store
        .save_message(sample_message(
            &message_id.0,
            "user:self",
            "user:contact",
            b"hello",
            10,
        ))
        .await
        .expect("save outgoing");
    let message = store
        .get_message(&message_id)
        .await
        .expect("get message")
        .expect("message exists");

    assert_eq!(
        store
            .display_delivery_status_for_message(&message)
            .await
            .expect("display status")
            .as_str(),
        "sent"
    );

    store
        .save_message_receipt_event(delivered_receipt_event(
            "event:delivered",
            std::slice::from_ref(&message_id),
            20,
        ))
        .await
        .expect("save delivered");

    assert_eq!(
        store
            .display_delivery_status_for_message(&message)
            .await
            .expect("display status")
            .as_str(),
        "delivered"
    );

    store
        .save_message_receipt_event(read_receipt_event(
            "event:read",
            &message_id,
            Timestamp(10),
            30,
        ))
        .await
        .expect("save read");

    assert_eq!(
        store
            .display_delivery_status_for_message(&message)
            .await
            .expect("display status")
            .as_str(),
        "read"
    );
}

#[tokio::test]
async fn sqlite_storage_late_delivered_receipt_does_not_downgrade_read() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let message_id = MessageId("message:outgoing".to_owned());
    store
        .save_message(sample_message(
            &message_id.0,
            "user:self",
            "user:contact",
            b"hello",
            10,
        ))
        .await
        .expect("save outgoing");
    let message = store
        .get_message(&message_id)
        .await
        .expect("get message")
        .expect("message exists");

    store
        .save_message_receipt_event(read_receipt_event(
            "event:read",
            &message_id,
            Timestamp(10),
            30,
        ))
        .await
        .expect("save read");
    store
        .save_message_receipt_event(delivered_receipt_event(
            "event:late-delivered",
            std::slice::from_ref(&message_id),
            40,
        ))
        .await
        .expect("save late delivered");

    assert_eq!(
        store
            .display_delivery_status_for_message(&message)
            .await
            .expect("display status")
            .as_str(),
        "read"
    );
}

#[tokio::test]
async fn sqlite_storage_read_receipt_applies_to_outgoing_messages_up_to_cursor() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let first_id = MessageId("message:first".to_owned());
    let second_id = MessageId("message:second".to_owned());
    let after_id = MessageId("message:after".to_owned());

    for (message_id, created_at) in [(&first_id, 10), (&second_id, 20), (&after_id, 30)] {
        store
            .save_message(sample_message(
                &message_id.0,
                "user:self",
                "user:contact",
                b"hello",
                created_at,
            ))
            .await
            .expect("save outgoing");
    }

    store
        .save_message_receipt_event(read_receipt_event(
            "event:read-up-to-second",
            &second_id,
            Timestamp(20),
            40,
        ))
        .await
        .expect("save read");

    for message_id in [&first_id, &second_id] {
        let message = store
            .get_message(message_id)
            .await
            .expect("get message")
            .expect("message exists");
        assert_eq!(
            store
                .display_delivery_status_for_message(&message)
                .await
                .expect("display status")
                .as_str(),
            "read"
        );
    }

    let after = store
        .get_message(&after_id)
        .await
        .expect("get message")
        .expect("message exists");
    assert_eq!(
        store
            .display_delivery_status_for_message(&after)
            .await
            .expect("display status")
            .as_str(),
        "sent"
    );
}

#[tokio::test]
async fn sqlite_storage_searches_messages_in_one_conversation() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let fixture = seed_search_and_download_fixture(&store).await;

    let conversation_results = store
        .search_messages_in_conversation(
            &fixture.local_user_id,
            &fixture.contact_b_user_id,
            "RESILIENT",
            None,
            10,
        )
        .await
        .expect("search conversation");

    assert_eq!(conversation_results.len(), 1);
    assert_eq!(
        conversation_results[0].message_id,
        MessageId("message:match".to_owned())
    );
}

#[tokio::test]
async fn sqlite_storage_searches_file_transfer_caption() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let local_user_id = UserId("user:local".to_owned());
    let contact_user_id = UserId("user:contact".to_owned());
    let message_id = MessageId("message:caption".to_owned());
    let transfer_id = FileTransferId("transfer:caption".to_owned());

    store
        .save_message(StoredMessage {
            message_id: message_id.clone(),
            sender: local_user_id.clone(),
            recipient: contact_user_id.clone(),
            ciphertext: b"file offer".to_vec(),
            created_at: Timestamp(10),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save message");
    store
        .save_file_transfer(StoredFileTransfer {
            transfer_id: transfer_id.clone(),
            message_id: message_id.clone(),
            sender: local_user_id.clone(),
            recipient: contact_user_id.clone(),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Offered,
            presentation: "image".to_owned(),
            caption: Some("Vacation screenshot".to_owned()),
            total_size: 10,
            created_at: Timestamp(10),
            ready_at: None,
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save transfer");

    let results = store
        .search_messages_in_conversation(&local_user_id, &contact_user_id, "vacation", None, 10)
        .await
        .expect("search conversation");

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].message_id, message_id);
    assert_eq!(results[0].file_transfer_id, Some(transfer_id));
}

#[tokio::test]
async fn sqlite_storage_searches_messages_across_conversations() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let fixture = seed_search_and_download_fixture(&store).await;

    let global_results = store
        .search_messages_across_conversations(&fixture.local_user_id, "resilient", None, 10)
        .await
        .expect("search conversations");

    assert_eq!(
        global_results
            .iter()
            .take(2)
            .map(|result| result.contact_user_id.clone())
            .collect::<Vec<_>>(),
        vec![
            UserId("user:contact-b".to_owned()),
            UserId("user:contact-a".to_owned())
        ]
    );
    assert_eq!(
        global_results
            .iter()
            .take(2)
            .map(|result| result.message_id.clone())
            .collect::<Vec<_>>(),
        vec![
            MessageId("message:match".to_owned()),
            MessageId("message:contact-a".to_owned())
        ]
    );
}

#[tokio::test]
async fn sqlite_storage_lists_auto_download_candidates_without_history_scan() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let fixture = seed_search_and_download_fixture(&store).await;

    let candidates = store
        .list_ready_incoming_file_transfers_for_auto_download(
            &fixture.local_user_id,
            1024,
            1024,
            1024,
            10,
        )
        .await
        .expect("list auto-download candidates");

    assert_eq!(candidates, vec![fixture.ready_transfer]);
}

#[tokio::test]
async fn sqlite_storage_auto_download_voice_limit_filters_before_page_limit() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let local_user_id = UserId("user:self".to_owned());
    let sender = UserId("user:friend".to_owned());

    for index in 0..20 {
        let transfer_id = FileTransferId(format!("transfer:oversized-{index}"));
        store
            .save_file_transfer(StoredFileTransfer {
                transfer_id: transfer_id.clone(),
                message_id: MessageId(format!("message:oversized-{index}")),
                sender: sender.clone(),
                recipient: local_user_id.clone(),
                direction: FileTransferDirection::Incoming,
                status: FileTransferStatus::Ready,
                presentation: "file".to_owned(),
                caption: None,
                total_size: 2 * 1024 * 1024,
                created_at: Timestamp(index),
                ready_at: Some(Timestamp(index)),
                expires_at: Some(Timestamp(1000)),
                relay_targets_json: None,
            })
            .await
            .expect("save oversized transfer");
        store
            .save_file_item(StoredFileItem {
                file_id: FileId(format!("file:oversized-{index}")),
                transfer_id,
                file_name: format!("oversized-{index}.bin"),
                mime_type: "application/octet-stream".to_owned(),
                presentation: "file".to_owned(),
                size: 2 * 1024 * 1024,
                file_hash: vec![index as u8; 32],
                local_path: None,
                status: FileItemStatus::Ready,
                file_key: Some(vec![7; 32]),
            })
            .await
            .expect("save oversized item");
    }

    let voice_transfer = StoredFileTransfer {
        transfer_id: FileTransferId("transfer:auto-voice".to_owned()),
        message_id: MessageId("message:auto-voice".to_owned()),
        sender,
        recipient: local_user_id.clone(),
        direction: FileTransferDirection::Incoming,
        status: FileTransferStatus::Ready,
        presentation: "voice".to_owned(),
        caption: None,
        total_size: 12 * 1024 * 1024,
        created_at: Timestamp(100),
        ready_at: Some(Timestamp(100)),
        expires_at: Some(Timestamp(1000)),
        relay_targets_json: None,
    };
    store
        .save_file_transfer(voice_transfer.clone())
        .await
        .expect("save voice transfer");
    store
        .save_file_item(StoredFileItem {
            file_id: FileId("file:auto-voice".to_owned()),
            transfer_id: voice_transfer.transfer_id.clone(),
            file_name: "voice-message.m4a".to_owned(),
            mime_type: "audio/mp4".to_owned(),
            presentation: "voice".to_owned(),
            size: 12 * 1024 * 1024,
            file_hash: vec![42; 32],
            local_path: None,
            status: FileItemStatus::Ready,
            file_key: Some(vec![8; 32]),
        })
        .await
        .expect("save voice item");

    let candidates = store
        .list_ready_incoming_file_transfers_for_auto_download(
            &local_user_id,
            1024,
            16 * 1024 * 1024,
            32 * 1024 * 1024,
            20,
        )
        .await
        .expect("list auto-download candidates");

    assert_eq!(candidates, vec![voice_transfer]);
}

#[tokio::test]
async fn sqlite_storage_auto_download_video_note_limit_filters_before_page_limit() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let local_user_id = UserId("user:self".to_owned());
    let sender = UserId("user:friend".to_owned());

    for index in 0..20 {
        let transfer_id = FileTransferId(format!("transfer:oversized-{index}"));
        store
            .save_file_transfer(StoredFileTransfer {
                transfer_id: transfer_id.clone(),
                message_id: MessageId(format!("message:oversized-{index}")),
                sender: sender.clone(),
                recipient: local_user_id.clone(),
                direction: FileTransferDirection::Incoming,
                status: FileTransferStatus::Ready,
                presentation: "file".to_owned(),
                caption: None,
                total_size: 2 * 1024 * 1024,
                created_at: Timestamp(index),
                ready_at: Some(Timestamp(index)),
                expires_at: Some(Timestamp(1000)),
                relay_targets_json: None,
            })
            .await
            .expect("save oversized transfer");
        store
            .save_file_item(StoredFileItem {
                file_id: FileId(format!("file:oversized-{index}")),
                transfer_id,
                file_name: format!("oversized-{index}.bin"),
                mime_type: "application/octet-stream".to_owned(),
                presentation: "file".to_owned(),
                size: 2 * 1024 * 1024,
                file_hash: vec![index as u8; 32],
                local_path: None,
                status: FileItemStatus::Ready,
                file_key: Some(vec![7; 32]),
            })
            .await
            .expect("save oversized item");
    }

    let video_note_transfer = StoredFileTransfer {
        transfer_id: FileTransferId("transfer:auto-video-note".to_owned()),
        message_id: MessageId("message:auto-video-note".to_owned()),
        sender,
        recipient: local_user_id.clone(),
        direction: FileTransferDirection::Incoming,
        status: FileTransferStatus::Ready,
        presentation: "video_note".to_owned(),
        caption: None,
        total_size: 24 * 1024 * 1024,
        created_at: Timestamp(100),
        ready_at: Some(Timestamp(100)),
        expires_at: Some(Timestamp(1000)),
        relay_targets_json: None,
    };
    store
        .save_file_transfer(video_note_transfer.clone())
        .await
        .expect("save video note transfer");
    store
        .save_file_item(StoredFileItem {
            file_id: FileId("file:auto-video-note".to_owned()),
            transfer_id: video_note_transfer.transfer_id.clone(),
            file_name: "video-note.mp4".to_owned(),
            mime_type: "video/mp4".to_owned(),
            presentation: "video_note".to_owned(),
            size: 24 * 1024 * 1024,
            file_hash: vec![42; 32],
            local_path: None,
            status: FileItemStatus::Ready,
            file_key: Some(vec![8; 32]),
        })
        .await
        .expect("save video note item");

    let candidates = store
        .list_ready_incoming_file_transfers_for_auto_download(
            &local_user_id,
            1024,
            16 * 1024 * 1024,
            32 * 1024 * 1024,
            20,
        )
        .await
        .expect("list auto-download candidates");

    assert_eq!(candidates, vec![video_note_transfer]);
}

#[tokio::test]
async fn sqlite_storage_auto_download_voice_limit_overrides_generic_limit() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let local_user_id = UserId("user:self".to_owned());
    let sender = UserId("user:friend".to_owned());

    let voice_transfer = StoredFileTransfer {
        transfer_id: FileTransferId("transfer:oversized-voice".to_owned()),
        message_id: MessageId("message:oversized-voice".to_owned()),
        sender,
        recipient: local_user_id.clone(),
        direction: FileTransferDirection::Incoming,
        status: FileTransferStatus::Ready,
        presentation: "voice".to_owned(),
        caption: None,
        total_size: 18 * 1024 * 1024,
        created_at: Timestamp(100),
        ready_at: Some(Timestamp(100)),
        expires_at: Some(Timestamp(1000)),
        relay_targets_json: None,
    };
    store
        .save_file_transfer(voice_transfer.clone())
        .await
        .expect("save voice transfer");
    store
        .save_file_item(StoredFileItem {
            file_id: FileId("file:oversized-voice".to_owned()),
            transfer_id: voice_transfer.transfer_id.clone(),
            file_name: "voice-message.m4a".to_owned(),
            mime_type: "audio/mp4".to_owned(),
            presentation: "voice".to_owned(),
            size: 18 * 1024 * 1024,
            file_hash: vec![42; 32],
            local_path: None,
            status: FileItemStatus::Ready,
            file_key: Some(vec![8; 32]),
        })
        .await
        .expect("save voice item");

    let candidates = store
        .list_ready_incoming_file_transfers_for_auto_download(
            &local_user_id,
            20 * 1024 * 1024,
            16 * 1024 * 1024,
            32 * 1024 * 1024,
            20,
        )
        .await
        .expect("list auto-download candidates");

    assert!(candidates.is_empty());
}

#[tokio::test]
async fn sqlite_storage_persists_file_transfer_items_and_chunks() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let transfer = StoredFileTransfer {
        transfer_id: FileTransferId("transfer:1".to_owned()),
        message_id: MessageId("message:file".to_owned()),
        sender: UserId("user:sender".to_owned()),
        recipient: UserId("user:recipient".to_owned()),
        direction: FileTransferDirection::Outgoing,
        status: FileTransferStatus::Offered,
        presentation: "image".to_owned(),
        caption: None,
        total_size: 1_048_576,
        created_at: Timestamp(10),
        ready_at: None,
        expires_at: Some(Timestamp(100)),
        relay_targets_json: None,
    };
    let item = StoredFileItem {
        file_id: FileId("file:1".to_owned()),
        transfer_id: transfer.transfer_id.clone(),
        file_name: "cat.jpg".to_owned(),
        mime_type: "image/jpeg".to_owned(),
        presentation: "image".to_owned(),
        size: 1_048_576,
        file_hash: vec![1; 32],
        local_path: None,
        status: FileItemStatus::Pending,
        file_key: None,
    };
    let chunk = StoredFileChunk {
        file_id: item.file_id.clone(),
        chunk_index: 0,
        blob_id: BlobId("blob:1".to_owned()),
        relay_id: Some(RelayId("relay:1".to_owned())),
        size: 1_048_576,
        plaintext_hash: vec![2; 32],
        ciphertext_hash: vec![3; 32],
        status: FileChunkStatus::Uploaded,
        nonce: None,
    };

    store
        .save_file_transfer(transfer.clone())
        .await
        .expect("save transfer");
    store.save_file_item(item.clone()).await.expect("save item");
    store
        .save_file_chunk(chunk.clone())
        .await
        .expect("save chunk");

    assert_eq!(
        store
            .get_file_transfer(&transfer.transfer_id)
            .await
            .expect("get transfer"),
        Some(transfer.clone())
    );
    assert_eq!(
        store
            .list_file_items(&transfer.transfer_id)
            .await
            .expect("list items"),
        vec![item.clone()]
    );
    assert_eq!(
        store
            .list_file_chunks(&item.file_id)
            .await
            .expect("list chunks"),
        vec![chunk]
    );
}

#[tokio::test]
async fn sqlite_storage_persists_file_transfer_caption() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let mut transfer = sample_file_transfer();
    transfer.caption = Some("Important screenshot".to_owned());

    store
        .save_file_transfer(transfer.clone())
        .await
        .expect("save transfer");

    let stored = store
        .get_file_transfer(&transfer.transfer_id)
        .await
        .expect("get transfer")
        .expect("transfer exists");

    assert_eq!(stored.caption, Some("Important screenshot".to_owned()));
}

#[tokio::test]
async fn sqlite_storage_persists_voice_message_metadata() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let file_id = FileId("file:voice-meta".to_owned());

    store
        .save_voice_message_metadata(StoredVoiceMessageMetadata {
            file_id: file_id.clone(),
            duration_millis: 12_345,
            waveform: vec![0, 32, 128, 255],
        })
        .await
        .expect("save voice metadata");

    assert_eq!(
        store
            .get_voice_message_metadata(&file_id)
            .await
            .expect("get voice metadata"),
        Some(StoredVoiceMessageMetadata {
            file_id,
            duration_millis: 12_345,
            waveform: vec![0, 32, 128, 255],
        })
    );
}

#[tokio::test]
async fn sqlite_storage_persists_video_note_message_metadata() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let file_id = FileId("file:video-note-meta".to_owned());

    store
        .save_video_note_message_metadata(StoredVideoNoteMessageMetadata {
            file_id: file_id.clone(),
            duration_millis: 12_345,
            width: 480,
            height: 640,
            thumbnail_mime_type: "image/jpeg".to_owned(),
            thumbnail_width: 128,
            thumbnail_height: 128,
            thumbnail_bytes: vec![1, 3, 5, 7, 9],
            thumbnail_hash: vec![2; 32],
        })
        .await
        .expect("save video note metadata");

    assert_eq!(
        store
            .get_video_note_message_metadata(&file_id)
            .await
            .expect("get video note metadata"),
        Some(StoredVideoNoteMessageMetadata {
            file_id,
            duration_millis: 12_345,
            width: 480,
            height: 640,
            thumbnail_mime_type: "image/jpeg".to_owned(),
            thumbnail_width: 128,
            thumbnail_height: 128,
            thumbnail_bytes: vec![1, 3, 5, 7, 9],
            thumbnail_hash: vec![2; 32],
        })
    );
}

#[tokio::test]
async fn sqlite_storage_clears_voice_message_metadata_when_saving_non_voice_item() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let transfer = sample_file_transfer();
    let file_id = FileId("file:voice-clear".to_owned());
    let voice_item = StoredFileItem {
        file_id: file_id.clone(),
        transfer_id: transfer.transfer_id.clone(),
        file_name: "voice-message.m4a".to_owned(),
        mime_type: "audio/mp4".to_owned(),
        presentation: "voice".to_owned(),
        size: 4096,
        file_hash: vec![1; 32],
        local_path: Some("/tmp/voice-message.m4a".to_owned()),
        status: FileItemStatus::Pending,
        file_key: None,
    };
    let non_voice_item = StoredFileItem {
        file_id: file_id.clone(),
        transfer_id: transfer.transfer_id.clone(),
        file_name: "note.txt".to_owned(),
        mime_type: "text/plain".to_owned(),
        presentation: "file".to_owned(),
        size: 4096,
        file_hash: vec![2; 32],
        local_path: Some("/tmp/note.txt".to_owned()),
        status: FileItemStatus::Pending,
        file_key: None,
    };

    store
        .save_file_transfer(transfer)
        .await
        .expect("save transfer");
    store
        .save_file_item_with_voice_metadata(
            voice_item,
            Some(StoredVoiceMessageMetadata {
                file_id: file_id.clone(),
                duration_millis: 1_000,
                waveform: vec![128; 64],
            }),
        )
        .await
        .expect("save voice item and metadata");
    assert!(
        store
            .get_voice_message_metadata(&file_id)
            .await
            .expect("get voice metadata")
            .is_some()
    );

    store
        .save_file_item_with_voice_metadata(non_voice_item, None)
        .await
        .expect("save non-voice item and clear metadata");

    assert_eq!(
        store
            .get_voice_message_metadata(&file_id)
            .await
            .expect("get metadata after non-voice save"),
        None
    );
}

#[tokio::test]
async fn sqlite_storage_clears_video_note_message_metadata_when_saving_non_video_note_item() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let transfer = sample_file_transfer();
    let file_id = FileId("file:video-note-clear".to_owned());
    let video_note_item = StoredFileItem {
        file_id: file_id.clone(),
        transfer_id: transfer.transfer_id.clone(),
        file_name: "video-note.mp4".to_owned(),
        mime_type: "video/mp4".to_owned(),
        presentation: "video_note".to_owned(),
        size: 4096,
        file_hash: vec![1; 32],
        local_path: Some("/tmp/video-note.mp4".to_owned()),
        status: FileItemStatus::Pending,
        file_key: None,
    };
    let non_video_note_item = StoredFileItem {
        file_id: file_id.clone(),
        transfer_id: transfer.transfer_id.clone(),
        file_name: "note.txt".to_owned(),
        mime_type: "text/plain".to_owned(),
        presentation: "file".to_owned(),
        size: 4096,
        file_hash: vec![2; 32],
        local_path: Some("/tmp/note.txt".to_owned()),
        status: FileItemStatus::Pending,
        file_key: None,
    };

    store
        .save_file_transfer(transfer)
        .await
        .expect("save transfer");
    store
        .save_file_item_with_media_metadata(
            video_note_item,
            None,
            Some(StoredVideoNoteMessageMetadata {
                file_id: file_id.clone(),
                duration_millis: 2_000,
                width: 480,
                height: 640,
                thumbnail_mime_type: "image/png".to_owned(),
                thumbnail_width: 128,
                thumbnail_height: 128,
                thumbnail_bytes: vec![128; 64],
                thumbnail_hash: vec![9; 32],
            }),
        )
        .await
        .expect("save video-note item and metadata");
    assert!(
        store
            .get_video_note_message_metadata(&file_id)
            .await
            .expect("get video-note metadata")
            .is_some()
    );

    store
        .save_file_item_with_media_metadata(non_video_note_item, None, None)
        .await
        .expect("save non-video-note item and clear metadata");

    assert_eq!(
        store
            .get_video_note_message_metadata(&file_id)
            .await
            .expect("get metadata after non-video-note save"),
        None
    );
}

#[tokio::test]
async fn sqlite_storage_removes_voice_message_metadata_with_file_items() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let file_id = FileId("file:voice-delete".to_owned());
    let transfer_id = FileTransferId("transfer:voice-delete".to_owned());

    store
        .save_file_transfer(StoredFileTransfer {
            transfer_id: transfer_id.clone(),
            message_id: MessageId("message:voice-delete".to_owned()),
            sender: UserId("user:a".to_owned()),
            recipient: UserId("user:b".to_owned()),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Offered,
            presentation: "voice".to_owned(),
            caption: None,
            total_size: 4,
            created_at: Timestamp(10),
            ready_at: None,
            expires_at: Some(Timestamp(20)),
            relay_targets_json: None,
        })
        .await
        .expect("save transfer");
    store
        .save_file_item(StoredFileItem {
            file_id: file_id.clone(),
            transfer_id,
            file_name: "voice-message.m4a".to_owned(),
            mime_type: "audio/mp4".to_owned(),
            presentation: "voice".to_owned(),
            size: 4,
            file_hash: vec![1; 32],
            local_path: None,
            status: FileItemStatus::Pending,
            file_key: None,
        })
        .await
        .expect("save item");
    store
        .save_voice_message_metadata(StoredVoiceMessageMetadata {
            file_id: file_id.clone(),
            duration_millis: 1_000,
            waveform: vec![10, 20, 30, 40],
        })
        .await
        .expect("save metadata");

    store
        .delete_file_transfer_for_message(&MessageId("message:voice-delete".to_owned()))
        .await
        .expect("delete transfer");

    assert_eq!(
        store
            .get_voice_message_metadata(&file_id)
            .await
            .expect("get metadata after delete"),
        None
    );
}

#[tokio::test]
async fn sqlite_storage_removes_video_note_message_metadata_with_file_items() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let file_id = FileId("file:video-note-delete".to_owned());
    let transfer_id = FileTransferId("transfer:video-note-delete".to_owned());

    store
        .save_file_transfer(StoredFileTransfer {
            transfer_id: transfer_id.clone(),
            message_id: MessageId("message:video-note-delete".to_owned()),
            sender: UserId("user:a".to_owned()),
            recipient: UserId("user:b".to_owned()),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Offered,
            presentation: "video_note".to_owned(),
            caption: None,
            total_size: 4,
            created_at: Timestamp(10),
            ready_at: None,
            expires_at: Some(Timestamp(20)),
            relay_targets_json: None,
        })
        .await
        .expect("save transfer");
    store
        .save_file_item(StoredFileItem {
            file_id: file_id.clone(),
            transfer_id,
            file_name: "video-note.mp4".to_owned(),
            mime_type: "video/mp4".to_owned(),
            presentation: "video_note".to_owned(),
            size: 4,
            file_hash: vec![1; 32],
            local_path: None,
            status: FileItemStatus::Pending,
            file_key: None,
        })
        .await
        .expect("save item");
    store
        .save_video_note_message_metadata(StoredVideoNoteMessageMetadata {
            file_id: file_id.clone(),
            duration_millis: 1_000,
            width: 480,
            height: 640,
            thumbnail_mime_type: "image/jpeg".to_owned(),
            thumbnail_width: 128,
            thumbnail_height: 128,
            thumbnail_bytes: vec![10, 20, 30, 40],
            thumbnail_hash: vec![4; 32],
        })
        .await
        .expect("save metadata");

    store
        .delete_file_transfer_for_message(&MessageId("message:video-note-delete".to_owned()))
        .await
        .expect("delete transfer");

    assert_eq!(
        store
            .get_video_note_message_metadata(&file_id)
            .await
            .expect("get metadata after delete"),
        None
    );
}

#[tokio::test]
async fn sqlite_storage_rolls_back_voice_message_metadata_delete_when_transfer_delete_fails() {
    let database_path = temp_database_path("voice-delete-rollback");
    let store = SqliteStorage::connect(&database_path)
        .await
        .expect("connect sqlite");
    let transfer = StoredFileTransfer {
        transfer_id: FileTransferId("transfer:voice-rollback".to_owned()),
        message_id: MessageId("message:voice-rollback".to_owned()),
        sender: UserId("user:a".to_owned()),
        recipient: UserId("user:b".to_owned()),
        direction: FileTransferDirection::Outgoing,
        status: FileTransferStatus::Offered,
        presentation: "voice".to_owned(),
        caption: None,
        total_size: 4,
        created_at: Timestamp(10),
        ready_at: None,
        expires_at: Some(Timestamp(20)),
        relay_targets_json: None,
    };
    let item = StoredFileItem {
        file_id: FileId("file:voice-rollback".to_owned()),
        transfer_id: transfer.transfer_id.clone(),
        file_name: "voice-message.m4a".to_owned(),
        mime_type: "audio/mp4".to_owned(),
        presentation: "voice".to_owned(),
        size: 4,
        file_hash: vec![1; 32],
        local_path: None,
        status: FileItemStatus::Pending,
        file_key: None,
    };
    let chunk = StoredFileChunk {
        file_id: item.file_id.clone(),
        chunk_index: 0,
        blob_id: BlobId("blob:voice-rollback".to_owned()),
        relay_id: None,
        size: 4,
        plaintext_hash: vec![2; 32],
        ciphertext_hash: vec![3; 32],
        status: FileChunkStatus::Uploaded,
        nonce: None,
    };
    let metadata = StoredVoiceMessageMetadata {
        file_id: item.file_id.clone(),
        duration_millis: 1_000,
        waveform: vec![10, 20, 30, 40],
    };

    store
        .save_file_transfer(transfer.clone())
        .await
        .expect("save transfer");
    store.save_file_item(item.clone()).await.expect("save item");
    store
        .save_file_chunk(chunk.clone())
        .await
        .expect("save chunk");
    store
        .save_voice_message_metadata(metadata.clone())
        .await
        .expect("save metadata");

    let probe = open_probe_pool(&database_path).await;
    sqlx::query(
        r#"
        CREATE TRIGGER fail_voice_transfer_delete
        BEFORE DELETE ON file_transfers
        BEGIN
            SELECT RAISE(FAIL, 'blocked transfer delete');
        END
        "#,
    )
    .execute(&probe)
    .await
    .expect("create delete trigger");
    probe.close().await;

    store
        .delete_file_transfer_for_message(&transfer.message_id)
        .await
        .expect_err("delete should fail");

    assert_eq!(
        store
            .get_file_transfer(&transfer.transfer_id)
            .await
            .expect("get transfer"),
        Some(transfer)
    );
    assert_eq!(
        store
            .list_file_items(&item.transfer_id)
            .await
            .expect("list items"),
        vec![item.clone()]
    );
    assert_eq!(
        store
            .list_file_chunks(&item.file_id)
            .await
            .expect("list chunks"),
        vec![chunk]
    );
    assert_eq!(
        store
            .get_voice_message_metadata(&item.file_id)
            .await
            .expect("get metadata"),
        Some(metadata)
    );

    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn sqlite_storage_rolls_back_video_note_message_metadata_delete_when_transfer_delete_fails() {
    let database_path = temp_database_path("video-note-delete-rollback");
    let store = SqliteStorage::connect(&database_path)
        .await
        .expect("connect sqlite");
    let transfer = StoredFileTransfer {
        transfer_id: FileTransferId("transfer:video-note-rollback".to_owned()),
        message_id: MessageId("message:video-note-rollback".to_owned()),
        sender: UserId("user:a".to_owned()),
        recipient: UserId("user:b".to_owned()),
        direction: FileTransferDirection::Outgoing,
        status: FileTransferStatus::Offered,
        presentation: "video_note".to_owned(),
        caption: None,
        total_size: 4,
        created_at: Timestamp(10),
        ready_at: None,
        expires_at: Some(Timestamp(20)),
        relay_targets_json: None,
    };
    let item = StoredFileItem {
        file_id: FileId("file:video-note-rollback".to_owned()),
        transfer_id: transfer.transfer_id.clone(),
        file_name: "video-note.mp4".to_owned(),
        mime_type: "video/mp4".to_owned(),
        presentation: "video_note".to_owned(),
        size: 4,
        file_hash: vec![1; 32],
        local_path: None,
        status: FileItemStatus::Pending,
        file_key: None,
    };
    let chunk = StoredFileChunk {
        file_id: item.file_id.clone(),
        chunk_index: 0,
        blob_id: BlobId("blob:video-note-rollback".to_owned()),
        relay_id: None,
        size: 4,
        plaintext_hash: vec![2; 32],
        ciphertext_hash: vec![3; 32],
        status: FileChunkStatus::Uploaded,
        nonce: None,
    };
    let metadata = StoredVideoNoteMessageMetadata {
        file_id: item.file_id.clone(),
        duration_millis: 1_000,
        width: 480,
        height: 640,
        thumbnail_mime_type: "image/jpeg".to_owned(),
        thumbnail_width: 128,
        thumbnail_height: 128,
        thumbnail_bytes: vec![10, 20, 30, 40],
        thumbnail_hash: vec![4; 32],
    };

    store
        .save_file_transfer(transfer.clone())
        .await
        .expect("save transfer");
    store.save_file_item(item.clone()).await.expect("save item");
    store
        .save_file_chunk(chunk.clone())
        .await
        .expect("save chunk");
    store
        .save_video_note_message_metadata(metadata.clone())
        .await
        .expect("save metadata");

    let probe = open_probe_pool(&database_path).await;
    sqlx::query(
        r#"
        CREATE TRIGGER fail_video_note_transfer_delete
        BEFORE DELETE ON file_transfers
        BEGIN
            SELECT RAISE(FAIL, 'blocked transfer delete');
        END
        "#,
    )
    .execute(&probe)
    .await
    .expect("create delete trigger");
    probe.close().await;

    store
        .delete_file_transfer_for_message(&transfer.message_id)
        .await
        .expect_err("delete should fail");

    assert_eq!(
        store
            .get_file_transfer(&transfer.transfer_id)
            .await
            .expect("get transfer"),
        Some(transfer)
    );
    assert_eq!(
        store
            .list_file_items(&item.transfer_id)
            .await
            .expect("list items"),
        vec![item.clone()]
    );
    assert_eq!(
        store
            .list_file_chunks(&item.file_id)
            .await
            .expect("list chunks"),
        vec![chunk]
    );
    assert_eq!(
        store
            .get_video_note_message_metadata(&item.file_id)
            .await
            .expect("get metadata"),
        Some(metadata)
    );

    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn sqlite_storage_reloads_file_transfer_ready_metadata() {
    let database_path = temp_database_path("ready-metadata");
    let transfer = ready_file_transfer("ready", "relay:ready");
    let item = ready_file_item("ready", transfer.transfer_id.clone());
    let chunk = ready_file_chunk("ready", item.file_id.clone(), "relay:ready");

    {
        let store = SqliteStorage::connect(&database_path)
            .await
            .expect("connect sqlite");
        store
            .save_file_transfer(transfer.clone())
            .await
            .expect("save transfer");
        store.save_file_item(item.clone()).await.expect("save item");
        store
            .save_file_chunk(chunk.clone())
            .await
            .expect("save chunk");
    }

    let reloaded_store = SqliteStorage::connect(&database_path)
        .await
        .expect("reconnect sqlite");

    assert_eq!(
        reloaded_store
            .get_file_transfer(&transfer.transfer_id)
            .await
            .expect("get transfer"),
        Some(transfer.clone())
    );
    assert_eq!(
        reloaded_store
            .list_file_items(&transfer.transfer_id)
            .await
            .expect("list items"),
        vec![item.clone()]
    );
    assert_eq!(
        reloaded_store
            .list_file_chunks(&item.file_id)
            .await
            .expect("list chunks"),
        vec![chunk]
    );

    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn sqlite_storage_migrates_legacy_file_transfer_metadata_columns() {
    let database_path = temp_database_path("legacy-ready-metadata");
    create_legacy_file_transfer_database(&database_path).await;

    let transfer = ready_file_transfer("legacy-ready", "relay:legacy-ready");
    let item = ready_file_item("legacy-ready", transfer.transfer_id.clone());
    let chunk = ready_file_chunk("legacy-ready", item.file_id.clone(), "relay:legacy-ready");
    let store = SqliteStorage::connect(&database_path)
        .await
        .expect("connect sqlite");

    store
        .save_file_transfer(transfer.clone())
        .await
        .expect("save transfer");
    store.save_file_item(item.clone()).await.expect("save item");
    store
        .save_file_chunk(chunk.clone())
        .await
        .expect("save chunk");

    assert_eq!(
        store
            .get_file_transfer(&transfer.transfer_id)
            .await
            .expect("get transfer"),
        Some(transfer.clone())
    );
    assert_eq!(
        store
            .list_file_items(&transfer.transfer_id)
            .await
            .expect("list items"),
        vec![item.clone()]
    );
    assert_eq!(
        store
            .list_file_chunks(&item.file_id)
            .await
            .expect("list chunks"),
        vec![chunk]
    );

    std::fs::remove_file(database_path).expect("remove sqlite database");
}

#[tokio::test]
async fn sqlite_storage_updates_file_transfer_local_state() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let transfer = sample_file_transfer();
    let item = sample_file_item(transfer.transfer_id.clone());

    store
        .save_file_transfer(transfer.clone())
        .await
        .expect("save transfer");
    store.save_file_item(item.clone()).await.expect("save item");

    store
        .update_file_transfer_status(&transfer.transfer_id, FileTransferStatus::Downloading)
        .await
        .expect("mark downloading");
    store
        .mark_file_item_stored_local(
            &item.file_id,
            "/tmp/hognet/document.pdf",
            FileItemStatus::StoredLocal,
        )
        .await
        .expect("mark stored");
    store
        .update_file_transfer_status(&transfer.transfer_id, FileTransferStatus::StoredLocal)
        .await
        .expect("mark stored local");

    let updated_transfer = store
        .get_file_transfer(&transfer.transfer_id)
        .await
        .expect("get transfer")
        .expect("transfer exists");
    let updated_items = store
        .list_file_items(&transfer.transfer_id)
        .await
        .expect("list items");

    assert_eq!(updated_transfer.status, FileTransferStatus::StoredLocal);
    assert_eq!(updated_items[0].status, FileItemStatus::StoredLocal);
    assert_eq!(
        updated_items[0].local_path,
        Some("/tmp/hognet/document.pdf".to_owned())
    );
}

#[tokio::test]
async fn sqlite_storage_archives_file_chunks() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let transfer = sample_file_transfer();
    let item = sample_file_item(transfer.transfer_id.clone());
    let chunk = StoredFileChunk {
        file_id: item.file_id.clone(),
        chunk_index: 0,
        blob_id: BlobId("blob:status".to_owned()),
        relay_id: None,
        size: 2,
        plaintext_hash: vec![2; 32],
        ciphertext_hash: vec![3; 32],
        status: FileChunkStatus::Verified,
        nonce: None,
    };

    store
        .save_file_transfer(transfer)
        .await
        .expect("save transfer");
    store.save_file_item(item.clone()).await.expect("save item");
    store.save_file_chunk(chunk).await.expect("save chunk");

    store
        .archive_file_chunks(&item.file_id)
        .await
        .expect("archive chunks");

    let chunks = store
        .list_file_chunks(&item.file_id)
        .await
        .expect("list chunks");

    assert_eq!(chunks[0].status, FileChunkStatus::Archived);
}

#[tokio::test]
async fn sqlite_storage_deletes_network_state_with_identity_reset() {
    let store = SqliteStorage::connect_in_memory()
        .await
        .expect("connect sqlite");
    let contact = Contact {
        user_id: UserId("user".to_owned()),
        display_name: "kit".to_owned(),
        public_key: vec![1; 32],
        encryption_public_key: vec![2; 32],
        trusted_at: Timestamp(42),
    };
    let descriptor = relay_descriptor("relay-a");
    let transfer = StoredFileTransfer {
        transfer_id: FileTransferId("transfer:reset".to_owned()),
        message_id: MessageId("message:file-reset".to_owned()),
        sender: UserId("user:sender".to_owned()),
        recipient: UserId("user:recipient".to_owned()),
        direction: FileTransferDirection::Outgoing,
        status: FileTransferStatus::Offered,
        presentation: "image".to_owned(),
        caption: None,
        total_size: 1_048_576,
        created_at: Timestamp(10),
        ready_at: None,
        expires_at: Some(Timestamp(100)),
        relay_targets_json: None,
    };
    let item = StoredFileItem {
        file_id: FileId("file:reset".to_owned()),
        transfer_id: transfer.transfer_id.clone(),
        file_name: "reset.jpg".to_owned(),
        mime_type: "image/jpeg".to_owned(),
        presentation: "image".to_owned(),
        size: 1_048_576,
        file_hash: vec![1; 32],
        local_path: None,
        status: FileItemStatus::Pending,
        file_key: None,
    };
    let chunk = StoredFileChunk {
        file_id: item.file_id.clone(),
        chunk_index: 0,
        blob_id: BlobId("blob:reset".to_owned()),
        relay_id: Some(RelayId("relay:reset".to_owned())),
        size: 1_048_576,
        plaintext_hash: vec![2; 32],
        ciphertext_hash: vec![3; 32],
        status: FileChunkStatus::Uploaded,
        nonce: None,
    };

    store
        .save_identity_vault("{\"version\":1}".to_owned(), 1)
        .await
        .expect("save vault");
    store.save_contact(contact).await.expect("save contact");
    store
        .save_relay_descriptor(descriptor, 2)
        .await
        .expect("save relay descriptor");
    store
        .save_file_transfer(transfer.clone())
        .await
        .expect("save transfer");
    store.save_file_item(item.clone()).await.expect("save item");
    store.save_file_chunk(chunk).await.expect("save chunk");

    store
        .delete_network_state()
        .await
        .expect("delete network state");

    assert_eq!(store.list_contacts().await.expect("list contacts"), vec![]);
    assert_eq!(
        store
            .list_relay_descriptors()
            .await
            .expect("list relay descriptors"),
        vec![]
    );
    assert_eq!(
        store.load_identity_vault().await.expect("load vault"),
        Some("{\"version\":1}".to_owned())
    );
    assert_eq!(
        store
            .get_file_transfer(&transfer.transfer_id)
            .await
            .expect("get transfer"),
        None
    );
    assert_eq!(
        store
            .list_file_items(&transfer.transfer_id)
            .await
            .expect("list items"),
        vec![]
    );
    assert_eq!(
        store
            .list_file_chunks(&item.file_id)
            .await
            .expect("list chunks"),
        vec![]
    );
}

struct SearchDownloadFixture {
    local_user_id: UserId,
    contact_b_user_id: UserId,
    ready_transfer: StoredFileTransfer,
}

async fn seed_search_and_download_fixture(store: &SqliteStorage) -> SearchDownloadFixture {
    let local_user_id = UserId("user:self".to_owned());
    let contact_a_user_id = UserId("user:contact-a".to_owned());
    let contact_b_user_id = UserId("user:contact-b".to_owned());

    for (user_id, display_name, trusted_at) in [
        (contact_a_user_id.clone(), "Contact A", Timestamp(10)),
        (contact_b_user_id.clone(), "Contact B", Timestamp(20)),
    ] {
        store
            .save_contact(Contact {
                user_id,
                display_name: display_name.to_owned(),
                public_key: vec![1; 32],
                encryption_public_key: vec![2; 32],
                trusted_at,
            })
            .await
            .expect("save contact");
    }

    for message in [
        StoredMessage {
            message_id: MessageId("message:contact-a".to_owned()),
            sender: local_user_id.clone(),
            recipient: contact_a_user_id.clone(),
            ciphertext: b"resilient orchard relay note".to_vec(),
            created_at: Timestamp(20),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        },
        StoredMessage {
            message_id: MessageId("message:match".to_owned()),
            sender: contact_b_user_id.clone(),
            recipient: local_user_id.clone(),
            ciphertext: b"resilient route update".to_vec(),
            created_at: Timestamp(20),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        },
        StoredMessage {
            message_id: MessageId("message:stored".to_owned()),
            sender: contact_b_user_id.clone(),
            recipient: local_user_id.clone(),
            ciphertext: b"stored archive".to_vec(),
            created_at: Timestamp(30),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        },
        StoredMessage {
            message_id: MessageId("message:oversized".to_owned()),
            sender: contact_b_user_id.clone(),
            recipient: local_user_id.clone(),
            ciphertext: b"large archive".to_vec(),
            created_at: Timestamp(40),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        },
    ] {
        store.save_message(message).await.expect("save message");
    }

    let ready_transfer = StoredFileTransfer {
        transfer_id: FileTransferId("transfer:auto-ready".to_owned()),
        message_id: MessageId("message:match".to_owned()),
        sender: contact_b_user_id.clone(),
        recipient: local_user_id.clone(),
        direction: FileTransferDirection::Incoming,
        status: FileTransferStatus::Ready,
        presentation: "file".to_owned(),
        caption: None,
        total_size: 512,
        created_at: Timestamp(20),
        ready_at: Some(Timestamp(25)),
        expires_at: Some(Timestamp(100)),
        relay_targets_json: None,
    };
    let stored_transfer = StoredFileTransfer {
        transfer_id: FileTransferId("transfer:auto-stored".to_owned()),
        message_id: MessageId("message:stored".to_owned()),
        sender: contact_b_user_id.clone(),
        recipient: local_user_id.clone(),
        direction: FileTransferDirection::Incoming,
        status: FileTransferStatus::StoredLocal,
        presentation: "file".to_owned(),
        caption: None,
        total_size: 256,
        created_at: Timestamp(30),
        ready_at: Some(Timestamp(35)),
        expires_at: Some(Timestamp(100)),
        relay_targets_json: None,
    };
    let oversized_transfer = StoredFileTransfer {
        transfer_id: FileTransferId("transfer:auto-oversized".to_owned()),
        message_id: MessageId("message:oversized".to_owned()),
        sender: contact_b_user_id.clone(),
        recipient: local_user_id.clone(),
        direction: FileTransferDirection::Incoming,
        status: FileTransferStatus::Ready,
        presentation: "file".to_owned(),
        caption: None,
        total_size: 2048,
        created_at: Timestamp(40),
        ready_at: Some(Timestamp(45)),
        expires_at: Some(Timestamp(100)),
        relay_targets_json: None,
    };

    for transfer in [
        ready_transfer.clone(),
        stored_transfer.clone(),
        oversized_transfer.clone(),
    ] {
        store
            .save_file_transfer(transfer)
            .await
            .expect("save transfer");
    }

    for item in [
        StoredFileItem {
            file_id: FileId("file:auto-ready-a".to_owned()),
            transfer_id: ready_transfer.transfer_id.clone(),
            file_name: "resilient-map.txt".to_owned(),
            mime_type: "text/plain".to_owned(),
            presentation: "file".to_owned(),
            size: 256,
            file_hash: vec![1; 32],
            local_path: None,
            status: FileItemStatus::Ready,
            file_key: Some(vec![7; 32]),
        },
        StoredFileItem {
            file_id: FileId("file:auto-ready-b".to_owned()),
            transfer_id: ready_transfer.transfer_id.clone(),
            file_name: "resilient-notes.txt".to_owned(),
            mime_type: "text/plain".to_owned(),
            presentation: "file".to_owned(),
            size: 256,
            file_hash: vec![2; 32],
            local_path: None,
            status: FileItemStatus::Ready,
            file_key: Some(vec![8; 32]),
        },
        StoredFileItem {
            file_id: FileId("file:auto-stored".to_owned()),
            transfer_id: stored_transfer.transfer_id,
            file_name: "stored.bin".to_owned(),
            mime_type: "application/octet-stream".to_owned(),
            presentation: "file".to_owned(),
            size: 256,
            file_hash: vec![3; 32],
            local_path: Some("/tmp/hognet/stored.bin".to_owned()),
            status: FileItemStatus::StoredLocal,
            file_key: Some(vec![9; 32]),
        },
        StoredFileItem {
            file_id: FileId("file:auto-oversized".to_owned()),
            transfer_id: oversized_transfer.transfer_id,
            file_name: "oversized.bin".to_owned(),
            mime_type: "application/octet-stream".to_owned(),
            presentation: "file".to_owned(),
            size: 2048,
            file_hash: vec![4; 32],
            local_path: None,
            status: FileItemStatus::Ready,
            file_key: Some(vec![10; 32]),
        },
    ] {
        store.save_file_item(item).await.expect("save item");
    }

    SearchDownloadFixture {
        local_user_id,
        contact_b_user_id,
        ready_transfer,
    }
}

fn sample_file_transfer() -> StoredFileTransfer {
    StoredFileTransfer {
        transfer_id: FileTransferId("transfer:status".to_owned()),
        message_id: MessageId("message:file-status".to_owned()),
        sender: UserId("user:sender".to_owned()),
        recipient: UserId("user:recipient".to_owned()),
        direction: FileTransferDirection::Incoming,
        status: FileTransferStatus::Ready,
        presentation: "file".to_owned(),
        caption: None,
        total_size: 2,
        created_at: Timestamp(10),
        ready_at: Some(Timestamp(20)),
        expires_at: Some(Timestamp(30)),
        relay_targets_json: None,
    }
}

fn sample_file_item(transfer_id: FileTransferId) -> StoredFileItem {
    StoredFileItem {
        file_id: FileId("file:status".to_owned()),
        transfer_id,
        file_name: "document.pdf".to_owned(),
        mime_type: "application/pdf".to_owned(),
        presentation: "file".to_owned(),
        size: 2,
        file_hash: vec![1; 32],
        local_path: None,
        status: FileItemStatus::Ready,
        file_key: None,
    }
}

fn ready_file_transfer(suffix: &str, relay_id: &str) -> StoredFileTransfer {
    StoredFileTransfer {
        transfer_id: FileTransferId(format!("transfer:{suffix}")),
        message_id: MessageId(format!("message:file-{suffix}")),
        sender: UserId("user:sender".to_owned()),
        recipient: UserId("user:recipient".to_owned()),
        direction: FileTransferDirection::Outgoing,
        status: FileTransferStatus::Ready,
        presentation: "file".to_owned(),
        caption: None,
        total_size: 12,
        created_at: Timestamp(10),
        ready_at: Some(Timestamp(20)),
        expires_at: Some(Timestamp(100)),
        relay_targets_json: Some(format!(r#"[{{"relay_id":"{relay_id}"}}]"#)),
    }
}

fn ready_file_item(suffix: &str, transfer_id: FileTransferId) -> StoredFileItem {
    StoredFileItem {
        file_id: FileId(format!("file:{suffix}")),
        transfer_id,
        file_name: "ready.bin".to_owned(),
        mime_type: "application/octet-stream".to_owned(),
        presentation: "file".to_owned(),
        size: 12,
        file_hash: vec![1; 32],
        local_path: None,
        status: FileItemStatus::Ready,
        file_key: Some(vec![7; 32]),
    }
}

fn ready_file_chunk(suffix: &str, file_id: FileId, relay_id: &str) -> StoredFileChunk {
    StoredFileChunk {
        file_id,
        chunk_index: 0,
        blob_id: BlobId(format!("blob:{suffix}")),
        relay_id: Some(RelayId(relay_id.to_owned())),
        size: 12,
        plaintext_hash: vec![2; 32],
        ciphertext_hash: vec![3; 32],
        status: FileChunkStatus::Uploaded,
        nonce: Some(vec![9; 24]),
    }
}

fn temp_database_path(test_name: &str) -> std::path::PathBuf {
    let unique = format!(
        "hognet-storage-{test_name}-{}-{}.sqlite",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock after unix epoch")
            .as_nanos()
    );
    std::env::temp_dir().join(unique)
}

async fn create_legacy_file_transfer_database(database_path: &std::path::Path) {
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(database_path)
        .create_if_missing(true);
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .expect("connect legacy sqlite");

    sqlx::query(
        r#"
        CREATE TABLE file_transfers (
            transfer_id TEXT PRIMARY KEY,
            message_id TEXT NOT NULL,
            sender TEXT NOT NULL,
            recipient TEXT NOT NULL,
            direction TEXT NOT NULL,
            status TEXT NOT NULL,
            presentation TEXT NOT NULL,
            total_size INTEGER NOT NULL,
            created_at_millis INTEGER NOT NULL,
            ready_at_millis INTEGER,
            expires_at_millis INTEGER
        )
        "#,
    )
    .execute(&pool)
    .await
    .expect("create legacy file_transfers");

    sqlx::query(
        r#"
        CREATE TABLE file_items (
            file_id TEXT PRIMARY KEY,
            transfer_id TEXT NOT NULL,
            file_name TEXT NOT NULL,
            mime_type TEXT NOT NULL,
            presentation TEXT NOT NULL,
            size INTEGER NOT NULL,
            file_hash BLOB NOT NULL,
            local_path TEXT,
            status TEXT NOT NULL
        )
        "#,
    )
    .execute(&pool)
    .await
    .expect("create legacy file_items");

    sqlx::query(
        r#"
        CREATE TABLE file_chunks (
            file_id TEXT NOT NULL,
            chunk_index INTEGER NOT NULL,
            blob_id TEXT NOT NULL,
            relay_id TEXT,
            size INTEGER NOT NULL,
            plaintext_hash BLOB NOT NULL,
            ciphertext_hash BLOB NOT NULL,
            status TEXT NOT NULL,
            PRIMARY KEY(file_id, chunk_index)
        )
        "#,
    )
    .execute(&pool)
    .await
    .expect("create legacy file_chunks");
}

async fn open_probe_pool(database_path: &std::path::Path) -> sqlx::SqlitePool {
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(database_path)
        .create_if_missing(false);

    sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .expect("connect probe sqlite")
}

async fn table_names(pool: &sqlx::SqlitePool) -> std::collections::BTreeSet<String> {
    sqlx::query_scalar::<_, String>(
        "SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name",
    )
    .fetch_all(pool)
    .await
    .expect("fetch table names")
    .into_iter()
    .collect()
}

async fn table_columns(pool: &sqlx::SqlitePool, table: &str) -> Vec<String> {
    let pragma = format!("PRAGMA table_info({table})");
    sqlx::query(&pragma)
        .fetch_all(pool)
        .await
        .expect("fetch table columns")
        .into_iter()
        .map(|row| row.get::<String, _>("name"))
        .collect()
}

fn sample_call_session(suffix: &str, contact_user_id: &str, started_at: i64) -> StoredCallSession {
    StoredCallSession {
        call_id: CallId(format!("call:{suffix}")),
        contact_user_id: UserId(contact_user_id.to_owned()),
        direction: StoredCallDirection::Outgoing,
        media_kind: StoredCallMediaKind::Audio,
        status: StoredCallStatus::OutgoingInviting,
        local_device_id: DeviceId("device:local".to_owned()),
        remote_device_id: Some(DeviceId(format!("device:remote-{suffix}"))),
        started_at: Timestamp(started_at),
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

fn sample_call_signal_event(event_id: &str, call_id: &str, sequence: u64) -> StoredCallSignalEvent {
    StoredCallSignalEvent {
        event_id: CallEventId(event_id.to_owned()),
        call_id: CallId(call_id.to_owned()),
        sender_user_id: UserId("user:sender".to_owned()),
        sender_device_id: DeviceId("device:sender".to_owned()),
        sequence,
        received_at: Timestamp(1_000),
    }
}

fn sample_message(
    message_id: &str,
    sender: &str,
    recipient: &str,
    ciphertext: &[u8],
    created_at_millis: i64,
) -> StoredMessage {
    StoredMessage {
        message_id: MessageId(message_id.to_owned()),
        sender: UserId(sender.to_owned()),
        recipient: UserId(recipient.to_owned()),
        ciphertext: ciphertext.to_vec(),
        created_at: Timestamp(created_at_millis),
        delivery_status: MessageDeliveryStatus::Sent,
        reply: None,
        forwarded: None,
        is_deleted: false,
        pending_delete: false,
        deleted_at: None,
        delete_event_message_id: None,
    }
}

fn relay_descriptor(id: &str) -> RelayDescriptor {
    RelayDescriptor {
        relay_id: RelayId(id.to_owned()),
        public_key: vec![1, 2, 3],
        endpoints: vec!["https://relay.example".to_owned()],
        capabilities: vec!["mailbox".to_owned()],
        expires_at: Timestamp(123),
        signature: vec![4, 5, 6],
    }
}

fn node_descriptor(id: &str) -> NodeDescriptor {
    NodeDescriptor {
        node_id: NodeId(id.to_owned()),
        public_key: vec![1, 2, 3],
        endpoints: vec![NodeEndpoint {
            endpoint_id: EndpointId(format!("endpoint:{id}")),
            transport: NodeTransport::Https,
            address: format!("https://{id}.example"),
            priority: 10,
            declared_cost: 20,
            metadata: Default::default(),
        }],
        capabilities: std::collections::BTreeSet::from([NodeCapability::Mailbox]),
        services: NodeServices::default(),
        issued_at: Timestamp(10),
        expires_at: Timestamp(1_000),
        signature: vec![4, 5, 6],
    }
}

fn route_advertisement(
    user_id: UserId,
    sequence: u64,
    target_node_id: &str,
) -> UserRouteAdvertisement {
    UserRouteAdvertisement {
        user_id,
        sequence,
        issued_at: Timestamp(20),
        expires_at: Timestamp(2_000),
        candidates: vec![RouteCandidate {
            purpose: RoutePurpose::MessageDelivery,
            target: RouteCandidateTarget::Node {
                node_id: NodeId(target_node_id.to_owned()),
            },
            priority: 1,
            expires_at: Timestamp(2_000),
        }],
        signature: vec![7, 8, 9],
    }
}

fn reaction_event(
    event_message_id: &str,
    target_message_id: &MessageId,
    reactor_user_id: &UserId,
    reaction_key: Option<&str>,
    reacted_at_millis: i64,
) -> StoredReactionEvent {
    StoredReactionEvent {
        event_message_id: MessageId(event_message_id.to_owned()),
        target_message_id: target_message_id.clone(),
        reactor_user_id: reactor_user_id.clone(),
        reaction_key: reaction_key.map(str::to_owned),
        reacted_at: Timestamp(reacted_at_millis),
        sender: reactor_user_id.clone(),
        recipient: UserId("user:recipient".to_owned()),
    }
}

fn edit_event(
    event_message_id: &str,
    target_message_id: &MessageId,
    editor_user_id: &str,
    edited_text: &str,
    edited_at_millis: i64,
) -> StoredMessageEditEvent {
    StoredMessageEditEvent {
        event_message_id: MessageId(event_message_id.to_owned()),
        target_message_id: target_message_id.clone(),
        editor_user_id: UserId(editor_user_id.to_owned()),
        edit_kind: StoredMessageEditKind::Text,
        edited_text: Some(edited_text.to_owned()),
        edited_caption: None,
        edited_at: Timestamp(edited_at_millis),
        sender: UserId(editor_user_id.to_owned()),
        recipient: UserId("user:recipient".to_owned()),
    }
}

fn delete_event(
    event_message_id: &str,
    target_message_id: &MessageId,
    deleter_user_id: &str,
    deleted_at_millis: i64,
) -> StoredMessageDeleteEvent {
    StoredMessageDeleteEvent {
        event_message_id: MessageId(event_message_id.to_owned()),
        target_message_id: target_message_id.clone(),
        deleter_user_id: UserId(deleter_user_id.to_owned()),
        deleted_at: Timestamp(deleted_at_millis),
        sender: UserId(deleter_user_id.to_owned()),
        recipient: UserId("user:recipient".to_owned()),
    }
}

fn delivered_receipt_event(
    event_message_id: &str,
    target_message_ids: &[MessageId],
    delivered_at_millis: i64,
) -> StoredMessageReceiptEvent {
    StoredMessageReceiptEvent {
        event_message_id: MessageId(event_message_id.to_owned()),
        receipt_kind: StoredMessageReceiptKind::Delivered,
        target_message_ids: target_message_ids.to_vec(),
        read_up_to_message_id: None,
        read_up_to_created_at: None,
        receipt_at: Timestamp(delivered_at_millis),
        sender: UserId("user:contact".to_owned()),
        recipient: UserId("user:self".to_owned()),
    }
}

fn read_receipt_event(
    event_message_id: &str,
    read_up_to_message_id: &MessageId,
    read_up_to_created_at: Timestamp,
    read_at_millis: i64,
) -> StoredMessageReceiptEvent {
    StoredMessageReceiptEvent {
        event_message_id: MessageId(event_message_id.to_owned()),
        receipt_kind: StoredMessageReceiptKind::Read,
        target_message_ids: Vec::new(),
        read_up_to_message_id: Some(read_up_to_message_id.clone()),
        read_up_to_created_at: Some(read_up_to_created_at),
        receipt_at: Timestamp(read_at_millis),
        sender: UserId("user:contact".to_owned()),
        recipient: UserId("user:self".to_owned()),
    }
}
