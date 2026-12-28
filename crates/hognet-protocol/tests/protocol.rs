use std::collections::{BTreeMap, BTreeSet};

use hognet_protocol::{
    AvatarRef, BlobChunkDeclaration, BlobRelayTarget, BlobSessionAck, BlobSessionCancel,
    BlobSessionComplete, BlobSessionCreate, BlobSessionCreated, BlobSessionState,
    BlobSessionStatus, CURRENT_PROTOCOL_VERSION, CallAnswer, CallDecline, CallEndReason,
    CallIceCandidate, CallInvite, CallMediaKind, CallOffer, CallRelayLimits, CallRelayService,
    CallSignalEnvelope, CallSignalPayload, CallSignalValidationError, ContactShareBundle,
    ContactShareProfile, DirectMessageMetadata, DirectMessagePayload, DirectMessagePlaintext,
    EncryptedThumbnail, EndpointMetadata, FileCancel, FileCancelReason, FileChunkManifest,
    FileManifest, FileOffer, FileOfferItem, FilePresentation, FileReady, FileReceivedAck, Hello,
    IceServerDescriptor, IceServerKind, MAX_CALL_SIGNAL_EVENT_BYTES, MAX_ICE_CANDIDATE_BYTES,
    MAX_INVITE_LIFETIME_MILLIS, MAX_NODE_CAPABILITIES_PER_DESCRIPTOR, MAX_NODE_DESCRIPTOR_BYTES,
    MAX_NODE_ENDPOINTS_PER_DESCRIPTOR, MAX_ROUTE_ADVERTISEMENT_BYTES,
    MAX_ROUTE_ADVERTISEMENT_CANDIDATES, MAX_ROUTE_CANDIDATE_HINT_BYTES, MAX_SDP_BYTES,
    MailboxAcknowledge, MailboxMessages, MailboxStreamEvent, MessageAck, MessageDeleteEvent,
    MessageEditContent, MessageEditEvent, MessageForwardRef, MessageReactionEvent,
    MessageReceiptEvent, MessageReplyRef, MessageSend, NodeCapability, NodeDescriptor,
    NodeDescriptorBundle, NodeDescriptorDigest, NodeDescriptorDigestEntry, NodeDescriptorRequest,
    NodeDescriptorValidationError, NodeEndpoint, NodeServices, NodeTransport, OnlinePolicy,
    PresencePolicy, PresenceUpdate, ProfileUpdate, ProfileUpdateAck, ProtocolMessage, ReactionKind,
    RelayPoolSync, RouteAdvertisementValidationError, RouteCandidate, RouteCandidateTarget,
    RouteCandidateValidationError, RouteHintQuery, RouteHintResponse, RoutePurpose,
    UserRouteAdvertisement, Versioned, VideoNoteMessageMetadata, VideoNoteThumbnail,
    VoiceMessageMetadata,
};
use hognet_types::{
    BlobId, BlobSessionId, CallEventId, CallId, DeviceId, EndpointId, FileId, FileTransferId,
    InviteId, MessageId, NodeId, RelayId, Timestamp, UserId,
};

fn roundtrip_direct_message_payload(payload: DirectMessagePayload) -> String {
    let versioned = Versioned::current(payload);
    let json = serde_json::to_string(&versioned).expect("serialize");
    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_str(&json).expect("deserialize");

    assert_eq!(decoded, versioned);

    json
}

fn roundtrip_versioned<T>(payload: T) -> String
where
    T: Clone + std::fmt::Debug + PartialEq + serde::Serialize + serde::de::DeserializeOwned,
{
    let envelope = Versioned::current(payload.clone());
    let json = serde_json::to_string(&envelope).expect("serialize versioned payload");
    let decoded: Versioned<T> = serde_json::from_str(&json).expect("deserialize payload");

    assert_eq!(decoded, envelope);

    json
}

fn call_signal(payload: CallSignalPayload) -> CallSignalEnvelope {
    CallSignalEnvelope {
        event_id: CallEventId("call-event:1".to_owned()),
        call_id: CallId("call:1".to_owned()),
        sender_device_id: DeviceId("device:phone".to_owned()),
        sequence: 1,
        sent_at: Timestamp(1_000),
        payload,
    }
}

#[test]
fn wraps_payloads_with_current_protocol_version() {
    let hello = Hello {
        user_id: UserId("user".to_owned()),
        device_id: DeviceId("device".to_owned()),
        supported_versions: vec![CURRENT_PROTOCOL_VERSION],
    };

    let versioned = Versioned::current(hello);

    assert_eq!(versioned.version, CURRENT_PROTOCOL_VERSION);
}

#[test]
fn invite_issuer_carries_encryption_public_key() {
    let issuer = hognet_protocol::InviteIssuer {
        user_id: UserId("user:issuer".to_owned()),
        display_name: "kit".to_owned(),
        public_key: vec![1; 32],
        encryption_public_key: vec![2; 32],
    };

    assert_eq!(issuer.encryption_public_key, vec![2; 32]);
}

#[test]
fn primary_messages_report_their_version() {
    let send = MessageSend {
        message_id: MessageId("message".to_owned()),
        sender: UserId("sender".to_owned()),
        recipient: UserId("recipient".to_owned()),
        relay_hint: Some(RelayId("relay".to_owned())),
        ciphertext: vec![1, 2, 3],
        created_at: Timestamp(42),
    };

    let message = ProtocolMessage::MessageSend(Versioned::current(send));

    assert_eq!(message.version(), CURRENT_PROTOCOL_VERSION);
}

#[test]
fn relay_pool_sync_is_forward_compatible_json() {
    let sync = RelayPoolSync {
        relays: Vec::new(),
        generated_at: Timestamp(100),
    };
    let json = serde_json::to_string(&Versioned::current(sync)).expect("serialize");

    assert!(json.contains("\"version\":1"));
}

#[test]
fn ack_contains_message_identity_and_time() {
    let ack = MessageAck {
        message_id: MessageId("message".to_owned()),
        received_at: Timestamp(99),
    };

    assert_eq!(ack.message_id.0, "message");
    assert_eq!(ack.received_at.0, 99);
}

#[test]
fn mailbox_messages_are_versioned_json() {
    let message = MessageSend {
        message_id: MessageId("message".to_owned()),
        sender: UserId("sender".to_owned()),
        recipient: UserId("recipient".to_owned()),
        relay_hint: Some(RelayId("relay".to_owned())),
        ciphertext: vec![1, 2, 3],
        created_at: Timestamp(42),
    };
    let mailbox = MailboxMessages {
        recipient: UserId("recipient".to_owned()),
        messages: vec![Versioned::current(message)],
    };
    let ack = MailboxAcknowledge {
        message_ids: vec![MessageId("message".to_owned())],
    };

    let mailbox_json = serde_json::to_string(&Versioned::current(mailbox)).expect("serialize");
    let ack_json = serde_json::to_string(&Versioned::current(ack)).expect("serialize");

    assert!(mailbox_json.contains("\"recipient\""));
    assert!(ack_json.contains("\"message_ids\""));
}

#[test]
fn contact_share_bundle_has_stable_signing_payload() {
    let shared = ContactShareProfile {
        user_id: UserId("user:shared".to_owned()),
        display_name: "Bob".to_owned(),
        public_key: vec![1; 32],
        encryption_public_key: vec![2; 32],
    };
    let introducer = ContactShareProfile {
        user_id: UserId("user:introducer".to_owned()),
        display_name: "Alice".to_owned(),
        public_key: vec![3; 32],
        encryption_public_key: vec![4; 32],
    };
    let bundle = ContactShareBundle {
        share_id: "contact-share:1".to_owned(),
        shared,
        introducer,
        relays: Vec::new(),
        created_at: Timestamp(100),
        expires_at: Timestamp(200),
        signature: vec![9; 64],
    };

    let signing = String::from_utf8(bundle.signing_bytes()).expect("signing bytes utf8");
    let json = serde_json::to_string(&Versioned::current(bundle)).expect("serialize");

    assert!(signing.contains("hognet-contact-share-v1"));
    assert!(!signing.contains("signature"));
    assert!(json.contains("\"version\":1"));
    assert!(json.contains("\"display_name\":\"Bob\""));
}

#[test]
fn text_payload_is_compatible_versioned_json() {
    let payload = DirectMessagePayload::Text {
        text: "hello".to_owned(),
        reply_to: None,
        forwarded_from: None,
    };
    let json = serde_json::to_value(Versioned::current(payload.clone())).expect("serialize");

    assert_eq!(
        json,
        serde_json::json!({
            "version": CURRENT_PROTOCOL_VERSION,
            "payload": {
                "kind": "text",
                "text": "hello",
            },
        })
    );

    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_value(json).expect("deserialize");

    assert_eq!(decoded, Versioned::current(payload));
}

#[test]
fn text_payload_with_reply_round_trips() {
    let reply = MessageReplyRef {
        message_id: MessageId("message:original".to_owned()),
        author_user_id: UserId("user:alice".to_owned()),
        preview_text: "Original message".to_owned(),
        file_name: None,
    };
    let payload = DirectMessagePayload::Text {
        text: "reply".to_owned(),
        reply_to: Some(reply),
        forwarded_from: None,
    };
    let json = roundtrip_direct_message_payload(payload);

    assert!(json.contains("\"kind\":\"text\""));
    assert!(json.contains("\"reply_to\""));
    assert!(json.contains("\"message:original\""));
    assert!(json.contains("\"Original message\""));
}

#[test]
fn text_payload_with_forward_roundtrips() {
    let forwarded = MessageForwardRef {
        source_message_id: MessageId("message:source".to_owned()),
        source_author_user_id: UserId("user:alice".to_owned()),
        source_author_name: "Alice".to_owned(),
        original_sent_at: Timestamp(1_700),
    };
    let payload = DirectMessagePayload::Text {
        text: "forwarded hello".to_owned(),
        reply_to: None,
        forwarded_from: Some(forwarded.clone()),
    };

    let json = roundtrip_direct_message_payload(payload);

    assert!(json.contains("\"forwarded_from\""));
    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_str(&json).expect("decode payload");
    assert_eq!(
        decoded.payload,
        DirectMessagePayload::Text {
            text: "forwarded hello".to_owned(),
            reply_to: None,
            forwarded_from: Some(forwarded),
        }
    );
}

#[test]
fn file_offer_payload_with_forward_roundtrips() {
    let forwarded = MessageForwardRef {
        source_message_id: MessageId("message:file-source".to_owned()),
        source_author_user_id: UserId("user:alice".to_owned()),
        source_author_name: "Alice".to_owned(),
        original_sent_at: Timestamp(1_700),
    };
    let payload = DirectMessagePayload::FileOffer(FileOffer {
        transfer_id: FileTransferId("transfer:forward".to_owned()),
        files: vec![FileOfferItem {
            file_id: FileId("file:forward".to_owned()),
            file_name: "photo.jpg".to_owned(),
            mime_type: "image/jpeg".to_owned(),
            presentation: FilePresentation::Image,
            size: 42,
            chunk_count: 1,
            voice: None,
            video_note: None,
            video_note_thumbnail: None,
        }],
        presentation: FilePresentation::Image,
        total_size: 42,
        created_at: Timestamp(1_800),
        upload_expires_at: Timestamp(2_800),
        caption: None,
        reply_to: None,
        forwarded_from: Some(forwarded.clone()),
    });

    let json = roundtrip_direct_message_payload(payload);

    assert!(json.contains("\"forwarded_from\""));
    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_str(&json).expect("decode payload");
    assert_eq!(
        decoded.payload,
        DirectMessagePayload::FileOffer(FileOffer {
            transfer_id: FileTransferId("transfer:forward".to_owned()),
            files: vec![FileOfferItem {
                file_id: FileId("file:forward".to_owned()),
                file_name: "photo.jpg".to_owned(),
                mime_type: "image/jpeg".to_owned(),
                presentation: FilePresentation::Image,
                size: 42,
                chunk_count: 1,
                voice: None,
                video_note: None,
                video_note_thumbnail: None,
            }],
            presentation: FilePresentation::Image,
            total_size: 42,
            created_at: Timestamp(1_800),
            upload_expires_at: Timestamp(2_800),
            caption: None,
            reply_to: None,
            forwarded_from: Some(forwarded),
        })
    );
}

#[test]
fn older_text_payload_without_forward_decodes() {
    let json = r#"{"version":1,"payload":{"kind":"text","text":"old","reply_to":null}}"#;
    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_str(json).expect("decode old payload");

    assert_eq!(
        decoded.payload,
        DirectMessagePayload::Text {
            text: "old".to_owned(),
            reply_to: None,
            forwarded_from: None,
        }
    );
}

#[test]
fn legacy_text_payload_without_reply_decodes() {
    let json = serde_json::json!({
        "version": CURRENT_PROTOCOL_VERSION,
        "payload": {
            "kind": "text",
            "text": "hello",
        },
    });
    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_value(json).expect("deserialize legacy text payload");

    assert_eq!(
        decoded,
        Versioned::current(DirectMessagePayload::Text {
            text: "hello".to_owned(),
            reply_to: None,
            forwarded_from: None,
        })
    );
}

#[test]
fn join_ack_payload_is_compatible_versioned_json() {
    let payload = DirectMessagePayload::JoinAck {
        invite_id: InviteId("invite:1".to_owned()),
    };
    let json = serde_json::to_value(Versioned::current(payload.clone())).expect("serialize");

    assert_eq!(
        json,
        serde_json::json!({
            "version": CURRENT_PROTOCOL_VERSION,
            "payload": {
                "kind": "join_ack",
                "invite_id": "invite:1",
            },
        })
    );

    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_value(json).expect("deserialize");

    assert_eq!(decoded, Versioned::current(payload));
}

#[test]
fn call_ids_are_plain_newtype_strings() {
    let call_id = CallId("call:1".to_owned());
    let event_id = CallEventId("call-event:1".to_owned());

    assert_eq!(call_id.0, "call:1");
    assert_eq!(event_id.0, "call-event:1");
}

#[test]
fn call_media_kind_serializes_as_snake_case() {
    assert_eq!(
        serde_json::to_value(CallMediaKind::Audio).expect("serialize audio kind"),
        serde_json::json!("audio")
    );
    assert_eq!(
        serde_json::to_value(CallMediaKind::AudioVideo).expect("serialize audio video kind"),
        serde_json::json!("audio_video")
    );

    let invite = CallInvite {
        media: CallMediaKind::Audio,
        created_at: Timestamp(100),
        expires_at: Timestamp(200),
    };

    assert_eq!(
        serde_json::to_value(invite).expect("serialize invite")["media"],
        serde_json::json!("audio")
    );
}

#[test]
fn call_invite_and_offer_are_separate_payloads() {
    let invite = CallSignalPayload::Invite(CallInvite {
        media: CallMediaKind::Audio,
        created_at: Timestamp(100),
        expires_at: Timestamp(200),
    });
    let offer = CallSignalPayload::Offer(CallOffer {
        sdp_offer: "v=0".to_owned(),
        revision: 1,
        created_at: Timestamp(110),
    });

    let invite_json = serde_json::to_value(invite.clone()).expect("serialize invite payload");
    let offer_json = serde_json::to_value(offer.clone()).expect("serialize offer payload");

    assert_eq!(invite_json["kind"], serde_json::json!("invite"));
    assert_eq!(invite_json["media"], serde_json::json!("audio"));
    assert_eq!(offer_json["kind"], serde_json::json!("offer"));
    assert_eq!(offer_json["sdp_offer"], serde_json::json!("v=0"));
    assert_eq!(
        serde_json::from_value::<CallSignalPayload>(invite_json).expect("decode invite payload"),
        invite
    );
    assert_eq!(
        serde_json::from_value::<CallSignalPayload>(offer_json).expect("decode offer payload"),
        offer
    );
}

#[test]
fn call_signal_envelope_serializes_with_kind_tag() {
    let signal = call_signal(CallSignalPayload::IceCandidate(CallIceCandidate {
        candidate: "candidate:1".to_owned(),
        sdp_mid: Some("audio".to_owned()),
        sdp_mline_index: Some(0),
        revision: 2,
        gathered_at: Timestamp(1_100),
    }));

    assert_eq!(
        serde_json::to_value(signal).expect("serialize call signal"),
        serde_json::json!({
            "event_id": "call-event:1",
            "call_id": "call:1",
            "sender_device_id": "device:phone",
            "sequence": 1,
            "sent_at": 1000,
            "payload": {
                "kind": "ice_candidate",
                "candidate": "candidate:1",
                "sdp_mid": "audio",
                "sdp_mline_index": 0,
                "revision": 2,
                "gathered_at": 1100,
            },
        })
    );
}

#[test]
fn call_signal_rejects_sdp_over_sixty_four_kib() {
    let offer = call_signal(CallSignalPayload::Offer(CallOffer {
        sdp_offer: "s".repeat(MAX_SDP_BYTES + 1),
        revision: 1,
        created_at: Timestamp(100),
    }));
    let answer = call_signal(CallSignalPayload::Answer(CallAnswer {
        sdp_answer: "s".repeat(MAX_SDP_BYTES + 1),
        revision: 1,
        answered_at: Timestamp(120),
    }));

    assert_eq!(
        offer.validate_bounds(),
        Err(CallSignalValidationError::SdpTooLarge {
            actual: MAX_SDP_BYTES + 1,
            max: MAX_SDP_BYTES,
        })
    );
    assert_eq!(
        answer.validate_bounds(),
        Err(CallSignalValidationError::SdpTooLarge {
            actual: MAX_SDP_BYTES + 1,
            max: MAX_SDP_BYTES,
        })
    );
}

#[test]
fn call_signal_rejects_ice_candidate_over_four_kib() {
    let signal = call_signal(CallSignalPayload::IceCandidate(CallIceCandidate {
        candidate: "c".repeat(MAX_ICE_CANDIDATE_BYTES + 1),
        sdp_mid: None,
        sdp_mline_index: None,
        revision: 1,
        gathered_at: Timestamp(100),
    }));

    assert_eq!(
        signal.validate_bounds(),
        Err(CallSignalValidationError::IceCandidateTooLarge {
            actual: MAX_ICE_CANDIDATE_BYTES + 1,
            max: MAX_ICE_CANDIDATE_BYTES,
        })
    );
}

#[test]
fn call_signal_rejects_event_over_ninety_six_kib() {
    let signal = CallSignalEnvelope {
        event_id: CallEventId(format!(
            "call-event:{}",
            "x".repeat(MAX_CALL_SIGNAL_EVENT_BYTES)
        )),
        call_id: CallId("call:1".to_owned()),
        sender_device_id: DeviceId("device:phone".to_owned()),
        sequence: 1,
        sent_at: Timestamp(100),
        payload: CallSignalPayload::Decline(CallDecline {
            reason: CallEndReason::Declined,
            declined_at: Timestamp(110),
        }),
    };

    let err = signal
        .validate_bounds()
        .expect_err("oversized call signal should fail");
    match err {
        CallSignalValidationError::EventTooLarge { actual, max } => {
            assert!(actual > MAX_CALL_SIGNAL_EVENT_BYTES);
            assert_eq!(max, MAX_CALL_SIGNAL_EVENT_BYTES);
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn call_invite_rejects_lifetime_over_sixty_seconds() {
    let signal = call_signal(CallSignalPayload::Invite(CallInvite {
        media: CallMediaKind::Audio,
        created_at: Timestamp(10),
        expires_at: Timestamp(10 + MAX_INVITE_LIFETIME_MILLIS + 1),
    }));

    assert_eq!(
        signal.validate_bounds(),
        Err(CallSignalValidationError::InviteLifetimeTooLong {
            actual_millis: MAX_INVITE_LIFETIME_MILLIS + 1,
            max_millis: MAX_INVITE_LIFETIME_MILLIS,
        })
    );
}

#[test]
fn call_invite_rejects_expiry_before_created() {
    let signal = call_signal(CallSignalPayload::Invite(CallInvite {
        media: CallMediaKind::Audio,
        created_at: Timestamp(200),
        expires_at: Timestamp(100),
    }));

    assert_eq!(
        signal.validate_bounds(),
        Err(CallSignalValidationError::InviteExpiresBeforeCreated {
            created_at: Timestamp(200),
            expires_at: Timestamp(100),
        })
    );
}

#[test]
fn direct_message_payload_serializes_call_signal() {
    let payload =
        DirectMessagePayload::CallSignal(call_signal(CallSignalPayload::Invite(CallInvite {
            media: CallMediaKind::Audio,
            created_at: Timestamp(100),
            expires_at: Timestamp(145),
        })));
    let json = serde_json::to_value(Versioned::current(payload.clone())).expect("serialize");

    assert_eq!(json["payload"]["kind"], serde_json::json!("call_signal"));
    assert_eq!(
        json["payload"]["payload"]["kind"],
        serde_json::json!("invite")
    );
    assert_eq!(
        json["payload"]["payload"]["media"],
        serde_json::json!("audio")
    );

    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_value(json).expect("deserialize call signal");

    assert_eq!(decoded, Versioned::current(payload));
}

#[test]
fn file_offer_payload_is_versioned_json() {
    let payload = DirectMessagePayload::FileOffer(FileOffer {
        transfer_id: FileTransferId("transfer:1".to_owned()),
        files: vec![FileOfferItem {
            file_id: FileId("file:1".to_owned()),
            file_name: "cat.jpg".to_owned(),
            mime_type: "image/jpeg".to_owned(),
            presentation: FilePresentation::Image,
            size: 15_000_000,
            chunk_count: 15,
            voice: None,
            video_note: None,
            video_note_thumbnail: None,
        }],
        presentation: FilePresentation::Image,
        total_size: 15_000_000,
        created_at: Timestamp(100),
        upload_expires_at: Timestamp(200),
        caption: None,
        reply_to: None,
        forwarded_from: None,
    });

    let json = roundtrip_direct_message_payload(payload);

    assert!(json.contains("\"kind\":\"file_offer\""));
    assert!(json.contains("\"file_name\":\"cat.jpg\""));
    assert!(json.contains("\"presentation\":\"image\""));
}

#[test]
fn file_offer_payload_with_reply_round_trips() {
    let reply = MessageReplyRef {
        message_id: MessageId("message:photo-context".to_owned()),
        author_user_id: UserId("user:bob".to_owned()),
        preview_text: "Look at this".to_owned(),
        file_name: Some("context.jpg".to_owned()),
    };
    let payload = DirectMessagePayload::FileOffer(FileOffer {
        transfer_id: FileTransferId("transfer:reply".to_owned()),
        files: vec![FileOfferItem {
            file_id: FileId("file:reply".to_owned()),
            file_name: "cat.jpg".to_owned(),
            mime_type: "image/jpeg".to_owned(),
            presentation: FilePresentation::Image,
            size: 1024,
            chunk_count: 1,
            voice: None,
            video_note: None,
            video_note_thumbnail: None,
        }],
        presentation: FilePresentation::Image,
        total_size: 1024,
        created_at: Timestamp(100),
        upload_expires_at: Timestamp(200),
        caption: Some("Look at the cat".to_owned()),
        reply_to: Some(reply),
        forwarded_from: None,
    });
    let json = roundtrip_direct_message_payload(payload);

    assert!(json.contains("\"kind\":\"file_offer\""));
    assert!(json.contains("\"caption\":\"Look at the cat\""));
    assert!(json.contains("\"reply_to\""));
    assert!(json.contains("\"context.jpg\""));
}

#[test]
fn older_file_offer_payload_without_caption_decodes() {
    let json = r#"{"version":1,"payload":{"kind":"file_offer","transfer_id":"transfer:old","files":[{"file_id":"file:old","file_name":"old.jpg","mime_type":"image/jpeg","presentation":"image","size":100,"chunk_count":1}],"presentation":"image","total_size":100,"created_at":10,"upload_expires_at":20,"reply_to":null,"forwarded_from":null}}"#;

    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_str(json).expect("deserialize old file offer");

    match decoded.payload {
        DirectMessagePayload::FileOffer(offer) => assert_eq!(offer.caption, None),
        payload => panic!("unexpected payload: {payload:?}"),
    }
}

#[test]
fn reaction_set_and_remove_payloads_round_trip() {
    let set = DirectMessagePayload::Reaction(MessageReactionEvent {
        target_message_id: MessageId("message:target".to_owned()),
        reaction_key: Some("thumbs_up".to_owned()),
        reacted_at: Timestamp(500),
    });
    let remove = DirectMessagePayload::Reaction(MessageReactionEvent {
        target_message_id: MessageId("message:target".to_owned()),
        reaction_key: None,
        reacted_at: Timestamp(501),
    });
    let set_json = roundtrip_direct_message_payload(set);
    let remove_json = roundtrip_direct_message_payload(remove);

    assert!(set_json.contains("\"kind\":\"reaction\""));
    assert!(set_json.contains("\"reaction_key\":\"thumbs_up\""));
    assert!(remove_json.contains("\"kind\":\"reaction\""));
    assert!(!remove_json.contains("reaction_key"));
}

#[test]
fn text_edit_payload_round_trips() {
    let payload = DirectMessagePayload::MessageEdit(MessageEditEvent {
        target_message_id: MessageId("message:target".to_owned()),
        content: MessageEditContent::Text {
            text: "updated text".to_owned(),
        },
        edited_at: Timestamp(700),
    });
    let json = serde_json::to_value(Versioned::current(payload.clone())).expect("serialize");

    assert_eq!(
        json,
        serde_json::json!({
            "version": CURRENT_PROTOCOL_VERSION,
            "payload": {
                "kind": "message_edit",
                "target_message_id": "message:target",
                "content": {
                    "edit_kind": "text",
                    "text": "updated text",
                },
                "edited_at": 700,
            },
        })
    );

    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_value(json).expect("deserialize");

    assert_eq!(decoded, Versioned::current(payload));
}

#[test]
fn caption_edit_payload_round_trips_with_caption() {
    let payload = DirectMessagePayload::MessageEdit(MessageEditEvent {
        target_message_id: MessageId("message:file".to_owned()),
        content: MessageEditContent::FileCaption {
            caption: Some("updated caption".to_owned()),
        },
        edited_at: Timestamp(701),
    });
    let json = roundtrip_direct_message_payload(payload);

    assert!(json.contains("\"kind\":\"message_edit\""));
    assert!(json.contains("\"edit_kind\":\"file_caption\""));
    assert!(json.contains("\"caption\":\"updated caption\""));
}

#[test]
fn caption_edit_payload_round_trips_without_caption() {
    let payload = DirectMessagePayload::MessageEdit(MessageEditEvent {
        target_message_id: MessageId("message:file".to_owned()),
        content: MessageEditContent::FileCaption { caption: None },
        edited_at: Timestamp(702),
    });
    let json = roundtrip_direct_message_payload(payload);
    let value: serde_json::Value = serde_json::from_str(&json).expect("parse json");

    assert!(json.contains("\"kind\":\"message_edit\""));
    assert!(json.contains("\"edit_kind\":\"file_caption\""));
    assert_eq!(
        value["payload"]["content"],
        serde_json::json!({
            "edit_kind": "file_caption",
        })
    );
}

#[test]
fn delete_payload_round_trips() {
    let payload = DirectMessagePayload::MessageDelete(MessageDeleteEvent {
        target_message_id: MessageId("message:target".to_owned()),
        deleted_at: Timestamp(703),
    });
    let json = serde_json::to_value(Versioned::current(payload.clone())).expect("serialize");

    assert_eq!(
        json,
        serde_json::json!({
            "version": CURRENT_PROTOCOL_VERSION,
            "payload": {
                "kind": "message_delete",
                "target_message_id": "message:target",
                "deleted_at": 703,
            },
        })
    );

    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_value(json).expect("deserialize");

    assert_eq!(decoded, Versioned::current(payload));
}

#[test]
fn delivery_receipt_payload_round_trips() {
    let payload = DirectMessagePayload::MessageReceipt(MessageReceiptEvent::Delivered {
        message_ids: vec![
            MessageId("message:one".to_owned()),
            MessageId("message:two".to_owned()),
        ],
        delivered_at: Timestamp(800),
    });
    let json = serde_json::to_value(Versioned::current(payload.clone())).expect("serialize");

    assert_eq!(
        json,
        serde_json::json!({
            "version": CURRENT_PROTOCOL_VERSION,
            "payload": {
                "kind": "message_receipt",
                "receipt_kind": "delivered",
                "message_ids": ["message:one", "message:two"],
                "delivered_at": 800,
            },
        })
    );

    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_value(json).expect("deserialize");

    assert_eq!(decoded, Versioned::current(payload));
}

#[test]
fn read_receipt_payload_round_trips() {
    let payload = DirectMessagePayload::MessageReceipt(MessageReceiptEvent::Read {
        read_up_to_message_id: MessageId("message:latest".to_owned()),
        read_up_to_created_at: Timestamp(801),
        read_at: Timestamp(802),
    });
    let json = serde_json::to_value(Versioned::current(payload.clone())).expect("serialize");

    assert_eq!(
        json,
        serde_json::json!({
            "version": CURRENT_PROTOCOL_VERSION,
            "payload": {
                "kind": "message_receipt",
                "receipt_kind": "read",
                "read_up_to_message_id": "message:latest",
                "read_up_to_created_at": 801,
                "read_at": 802,
            },
        })
    );

    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_value(json).expect("deserialize");

    assert_eq!(decoded, Versioned::current(payload));
}

#[test]
fn direct_message_plaintext_metadata_round_trips() {
    let plaintext = DirectMessagePlaintext {
        metadata: DirectMessageMetadata {
            sender_device_id: Some(DeviceId("device:phone".to_owned())),
            sender_activity_seen_at: Some(Timestamp(42)),
            route_advertisement: None,
        },
        payload: DirectMessagePayload::PresenceUpdate(PresenceUpdate {
            device_id: DeviceId("device:phone".to_owned()),
            presence_seq: 7,
            last_seen_at: Some(Timestamp(42)),
            online_until: Some(Timestamp(100)),
        }),
    };

    let json = serde_json::to_string(&Versioned::current(plaintext)).expect("serialize");
    assert!(json.contains("\"sender_device_id\""));
    assert!(json.contains("\"sender_activity_seen_at\""));
    assert!(json.contains("\"presence_update\""));

    let decoded: Versioned<DirectMessagePlaintext> =
        serde_json::from_str(&json).expect("deserialize");
    assert_eq!(
        decoded.payload.metadata.sender_device_id,
        Some(DeviceId("device:phone".to_owned()))
    );
    assert_eq!(
        decoded.payload.metadata.sender_activity_seen_at,
        Some(Timestamp(42))
    );
}

#[test]
fn direct_message_metadata_can_attach_route_advertisement() {
    let advertisement = UserRouteAdvertisement {
        user_id: UserId("user:alice".to_owned()),
        sequence: 4,
        issued_at: Timestamp(100),
        expires_at: Timestamp(200),
        candidates: vec![route_candidate(RouteCandidateTarget::Node {
            node_id: NodeId("node:abc".to_owned()),
        })],
        signature: vec![7; 64],
    };
    let plaintext = DirectMessagePlaintext {
        metadata: DirectMessageMetadata {
            sender_device_id: None,
            sender_activity_seen_at: None,
            route_advertisement: Some(advertisement.clone()),
        },
        payload: DirectMessagePayload::Text {
            text: "hello".to_owned(),
            reply_to: None,
            forwarded_from: None,
        },
    };

    let json = serde_json::to_value(Versioned::current(plaintext)).expect("serialize");

    assert_eq!(
        json["payload"]["metadata"]["route_advertisement"]["user_id"],
        "user:alice"
    );
    let decoded: Versioned<DirectMessagePlaintext> =
        serde_json::from_value(json).expect("deserialize");
    assert_eq!(
        decoded.payload.metadata.route_advertisement,
        Some(advertisement)
    );
}

#[test]
fn direct_message_payload_can_carry_node_descriptor_digest() {
    let payload = DirectMessagePayload::NodeDescriptorDigest(NodeDescriptorDigest {
        digest_id: MessageId("message:digest".to_owned()),
        entries: vec![NodeDescriptorDigestEntry {
            node_id: NodeId("node:abc".to_owned()),
            descriptor_hash: [3; 32],
            expires_at: Timestamp(200),
        }],
        generated_at: Timestamp(110),
        remaining_hops: 4,
    });

    let json = serde_json::to_value(Versioned::current(payload.clone())).expect("serialize");

    assert_eq!(json["payload"]["kind"], "node_descriptor_digest");
    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_value(json).expect("deserialize");
    assert_eq!(decoded.payload, payload);
}

#[test]
fn direct_message_payload_can_carry_node_descriptor_request() {
    let payload = DirectMessagePayload::NodeDescriptorRequest(NodeDescriptorRequest {
        request_id: MessageId("message:request".to_owned()),
        descriptor_hashes: vec![[5; 32]],
        requested_at: Timestamp(120),
        expires_at: Timestamp(180),
    });

    let json = serde_json::to_value(Versioned::current(payload.clone())).expect("serialize");

    assert_eq!(json["payload"]["kind"], "node_descriptor_request");
    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_value(json).expect("deserialize");
    assert_eq!(decoded.payload, payload);
}

#[test]
fn direct_message_payload_can_carry_node_descriptor_bundle() {
    let descriptor = node_descriptor_with(
        vec![node_endpoint(
            "endpoint:1",
            NodeTransport::Https,
            "https://node.example",
        )],
        BTreeSet::from([NodeCapability::Mailbox]),
    );
    let payload = DirectMessagePayload::NodeDescriptorBundle(NodeDescriptorBundle {
        bundle_id: MessageId("message:bundle".to_owned()),
        descriptors: vec![descriptor],
        generated_at: Timestamp(130),
        remaining_hops: 3,
    });

    let json = serde_json::to_value(Versioned::current(payload.clone())).expect("serialize");

    assert_eq!(json["payload"]["kind"], "node_descriptor_bundle");
    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_value(json).expect("deserialize");
    assert_eq!(decoded.payload, payload);
}

#[test]
fn legacy_direct_message_metadata_without_route_fields_decodes() {
    let json = serde_json::json!({
        "version": CURRENT_PROTOCOL_VERSION,
        "payload": {
            "metadata": {
                "sender_device_id": "device:phone",
                "sender_activity_seen_at": 42
            },
            "payload": {
                "kind": "text",
                "text": "legacy metadata"
            }
        }
    });

    let decoded: Versioned<DirectMessagePlaintext> =
        serde_json::from_value(json).expect("deserialize");

    assert_eq!(
        decoded.payload.metadata.sender_device_id,
        Some(DeviceId("device:phone".to_owned()))
    );
    assert_eq!(decoded.payload.metadata.route_advertisement, None);
}

#[test]
fn profile_update_with_avatar_ref_round_trips() {
    let update = DirectMessagePayload::ProfileUpdate(ProfileUpdate {
        profile_version: 3,
        display_name: "Alice".to_owned(),
        avatar_ref: Some(AvatarRef {
            transfer_id: FileTransferId("transfer:avatar".to_owned()),
            relay_targets: vec![BlobRelayTarget {
                relay_id: RelayId("relay:one".to_owned()),
                endpoints: vec!["http://127.0.0.1:8080".to_owned()],
                session_id: BlobSessionId("blob-session:avatar".to_owned()),
            }],
            blob_id: BlobId("blob:avatar".to_owned()),
            hash: vec![1; 32],
            ciphertext_hash: vec![2; 32],
            mime_type: "image/webp".to_owned(),
            size: 1024,
            encrypted_size: 1052,
            width: 256,
            height: 256,
            encrypted_key: vec![3; 32],
            nonce: vec![4; 24],
            expires_at: Timestamp(10_000),
        }),
        updated_at: Timestamp(5),
    });

    let json = serde_json::to_string(&Versioned::current(update)).expect("serialize");
    assert!(json.contains("\"kind\":\"profile_update\""));
    assert!(json.contains("\"avatar_ref\""));

    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_str(&json).expect("deserialize");
    match decoded.payload {
        DirectMessagePayload::ProfileUpdate(update) => {
            assert_eq!(update.profile_version, 3);
            assert_eq!(update.avatar_ref.expect("avatar ref").hash, vec![1; 32]);
        }
        other => panic!("expected profile update, got {other:?}"),
    }
}

#[test]
fn profile_update_ack_round_trips() {
    let ack = DirectMessagePayload::ProfileUpdateAck(ProfileUpdateAck {
        profile_version: 3,
        avatar_hash: Some(vec![1; 32]),
        acknowledged_at: Timestamp(50),
    });

    let json = serde_json::to_string(&Versioned::current(ack)).expect("serialize");
    assert!(json.contains("\"kind\":\"profile_update_ack\""));

    let decoded: Versioned<DirectMessagePayload> =
        serde_json::from_str(&json).expect("deserialize");
    match decoded.payload {
        DirectMessagePayload::ProfileUpdateAck(ack) => {
            assert_eq!(ack.profile_version, 3);
            assert_eq!(ack.avatar_hash, Some(vec![1; 32]));
        }
        other => panic!("expected profile update ack, got {other:?}"),
    }
}

#[test]
fn presence_policy_values_are_snake_case() {
    assert_eq!(
        serde_json::to_string(&PresencePolicy::Coarse5Min).expect("serialize"),
        "\"coarse5_min\""
    );
    assert_eq!(
        serde_json::to_string(&OnlinePolicy::ActiveChatOnly).expect("serialize"),
        "\"active_chat_only\""
    );
}

#[test]
fn reaction_kind_parses_canonical_keys() {
    assert_eq!(
        ReactionKind::from_key("thumbs_up"),
        Some(ReactionKind::ThumbsUp)
    );
    assert_eq!(ReactionKind::from_key("heart"), Some(ReactionKind::Heart));
    assert_eq!(ReactionKind::from_key("laugh"), Some(ReactionKind::Laugh));
    assert_eq!(
        ReactionKind::from_key("surprise"),
        Some(ReactionKind::Surprise)
    );
    assert_eq!(ReactionKind::from_key("sad"), Some(ReactionKind::Sad));
    assert_eq!(ReactionKind::from_key("pray"), Some(ReactionKind::Pray));
    assert_eq!(ReactionKind::from_key("angry"), Some(ReactionKind::Angry));
    assert_eq!(ReactionKind::ThumbsUp.key(), "thumbs_up");
    assert_eq!(ReactionKind::ThumbsUp.emoji(), "👍");
    assert_eq!(ReactionKind::from_key("👍"), None);
    assert_eq!(ReactionKind::from_key("thumbs_up🏻"), None);
}

#[test]
fn file_ready_payload_carries_file_key_inside_direct_message_payload() {
    let payload = DirectMessagePayload::FileReady(FileReady {
        transfer_id: FileTransferId("transfer:1".to_owned()),
        files: vec![FileManifest {
            file_id: FileId("file:1".to_owned()),
            file_name: "cat.jpg".to_owned(),
            mime_type: "image/jpeg".to_owned(),
            presentation: FilePresentation::Image,
            size: 1_048_576,
            file_hash: [1; 32],
            file_key: [2; 32],
            chunks: vec![FileChunkManifest {
                index: 0,
                size: 1_048_576,
                blob_id: BlobId("blob:1".to_owned()),
                plaintext_hash: [3; 32],
                ciphertext_hash: [4; 32],
                nonce: [5; 24],
            }],
            thumbnail: Some(EncryptedThumbnail {
                mime_type: "image/jpeg".to_owned(),
                nonce: [6; 24],
                ciphertext: vec![7, 8, 9],
            }),
            voice: None,
            video_note: None,
        }],
        relay_targets: vec![BlobRelayTarget {
            relay_id: RelayId("relay:1".to_owned()),
            endpoints: vec!["https://relay.example".to_owned()],
            session_id: BlobSessionId("blob-session:1".to_owned()),
        }],
        ready_at: Timestamp(300),
        expires_at: Timestamp(400),
    });

    let json = roundtrip_direct_message_payload(payload);

    assert!(json.contains("\"kind\":\"file_ready\""));
    assert!(json.contains("\"file_key\""));
    assert!(!json.contains("encryption_key"));
    assert!(json.contains("\"blob-session:1\""));
}

#[test]
fn file_chunk_manifest_size_is_u32() {
    fn accepts_u32(_: u32) {}

    let chunk = FileChunkManifest {
        index: 0,
        size: 1_048_576,
        blob_id: BlobId("blob:1".to_owned()),
        plaintext_hash: [3; 32],
        ciphertext_hash: [4; 32],
        nonce: [5; 24],
    };

    accepts_u32(chunk.size);
}

#[test]
fn voice_file_offer_item_round_trips_with_metadata() {
    let voice = VoiceMessageMetadata {
        duration_millis: 12_345,
        waveform: vec![0, 64, 128, 255],
    };
    let payload = DirectMessagePayload::FileOffer(FileOffer {
        transfer_id: FileTransferId("transfer:voice".to_owned()),
        files: vec![FileOfferItem {
            file_id: FileId("file:voice".to_owned()),
            file_name: "voice-message.m4a".to_owned(),
            mime_type: "audio/mp4".to_owned(),
            presentation: FilePresentation::Voice,
            size: 4096,
            chunk_count: 1,
            voice: Some(voice.clone()),
            video_note: None,
            video_note_thumbnail: None,
        }],
        presentation: FilePresentation::Voice,
        total_size: 4096,
        created_at: Timestamp(100),
        upload_expires_at: Timestamp(200),
        caption: None,
        reply_to: None,
        forwarded_from: None,
    });

    let json = roundtrip_direct_message_payload(payload);

    assert!(json.contains("\"presentation\":\"voice\""));
    assert!(json.contains("\"duration_millis\":12345"));
    assert!(json.contains("\"waveform\":[0,64,128,255]"));
}

#[test]
fn voice_file_manifest_round_trips_with_metadata() {
    let manifest = FileManifest {
        file_id: FileId("file:voice-ready".to_owned()),
        file_name: "voice-message.m4a".to_owned(),
        mime_type: "audio/mp4".to_owned(),
        presentation: FilePresentation::Voice,
        size: 4096,
        file_hash: [7; 32],
        file_key: [9; 32],
        chunks: vec![FileChunkManifest {
            index: 0,
            size: 4112,
            blob_id: BlobId("blob:voice-ready".to_owned()),
            plaintext_hash: [1; 32],
            ciphertext_hash: [2; 32],
            nonce: [3; 24],
        }],
        thumbnail: None,
        voice: Some(VoiceMessageMetadata {
            duration_millis: 8_000,
            waveform: vec![1, 2, 3, 4],
        }),
        video_note: None,
    };
    let ready = FileReady {
        transfer_id: FileTransferId("transfer:voice-ready".to_owned()),
        files: vec![manifest],
        relay_targets: vec![BlobRelayTarget {
            relay_id: RelayId("relay:voice".to_owned()),
            endpoints: vec!["https://relay.voice".to_owned()],
            session_id: BlobSessionId("blob-session:voice".to_owned()),
        }],
        ready_at: Timestamp(300),
        expires_at: Timestamp(400),
    };

    let json = roundtrip_direct_message_payload(DirectMessagePayload::FileReady(ready));

    assert!(json.contains("\"kind\":\"file_ready\""));
    assert!(json.contains("\"voice\""));
    assert!(json.contains("\"duration_millis\":8000"));
}

#[test]
fn video_note_file_offer_item_round_trips_with_metadata_and_thumbnail_hash() {
    let metadata = VideoNoteMessageMetadata {
        duration_millis: 4_200,
        width: 480,
        height: 480,
    };
    let thumbnail = VideoNoteThumbnail {
        mime_type: "image/jpeg".to_owned(),
        width: 128,
        height: 128,
        bytes: vec![1, 2, 3, 4],
        thumbnail_hash: [7; 32],
    };
    let payload = DirectMessagePayload::FileOffer(FileOffer {
        transfer_id: FileTransferId("transfer:video-note".to_owned()),
        files: vec![FileOfferItem {
            file_id: FileId("file:video-note".to_owned()),
            file_name: "video-note.mp4".to_owned(),
            mime_type: "video/mp4".to_owned(),
            presentation: FilePresentation::VideoNote,
            size: 8192,
            chunk_count: 1,
            voice: None,
            video_note: Some(metadata.clone()),
            video_note_thumbnail: Some(thumbnail.clone()),
        }],
        presentation: FilePresentation::VideoNote,
        total_size: 8192,
        created_at: Timestamp(100),
        upload_expires_at: Timestamp(200),
        caption: None,
        reply_to: None,
        forwarded_from: None,
    });

    let json = roundtrip_direct_message_payload(payload);

    assert!(json.contains("\"presentation\":\"video_note\""));
    assert!(json.contains("\"duration_millis\":4200"));
    assert!(json.contains("\"width\":480"));
    assert!(json.contains("\"height\":480"));
    assert!(json.contains("\"video_note_thumbnail\""));
    assert!(json.contains("\"thumbnail_hash\""));
}

#[test]
fn video_note_file_manifest_round_trips_with_metadata_and_no_thumbnail() {
    let manifest = FileManifest {
        file_id: FileId("file:video-note-ready".to_owned()),
        file_name: "video-note.mp4".to_owned(),
        mime_type: "video/mp4".to_owned(),
        presentation: FilePresentation::VideoNote,
        size: 8192,
        file_hash: [7; 32],
        file_key: [9; 32],
        chunks: vec![FileChunkManifest {
            index: 0,
            size: 8208,
            blob_id: BlobId("blob:video-note-ready".to_owned()),
            plaintext_hash: [1; 32],
            ciphertext_hash: [2; 32],
            nonce: [3; 24],
        }],
        thumbnail: None,
        voice: None,
        video_note: Some(VideoNoteMessageMetadata {
            duration_millis: 4_200,
            width: 480,
            height: 480,
        }),
    };
    let ready = FileReady {
        transfer_id: FileTransferId("transfer:video-note-ready".to_owned()),
        files: vec![manifest],
        relay_targets: vec![BlobRelayTarget {
            relay_id: RelayId("relay:video".to_owned()),
            endpoints: vec!["https://relay.video".to_owned()],
            session_id: BlobSessionId("blob-session:video".to_owned()),
        }],
        ready_at: Timestamp(300),
        expires_at: Timestamp(400),
    };

    let json = roundtrip_direct_message_payload(DirectMessagePayload::FileReady(ready));

    assert!(json.contains("\"kind\":\"file_ready\""));
    assert!(json.contains("\"presentation\":\"video_note\""));
    assert!(json.contains("\"video_note\""));
    assert!(json.contains("\"thumbnail\":null"));
    assert!(!json.contains("video_note_thumbnail"));
}

#[test]
fn file_cancel_and_received_ack_are_versioned_json() {
    let cancel = DirectMessagePayload::FileCancel(FileCancel {
        transfer_id: FileTransferId("transfer:1".to_owned()),
        reason: FileCancelReason::SenderCanceled,
        canceled_at: Timestamp(500),
    });
    let ack = DirectMessagePayload::FileReceivedAck(FileReceivedAck {
        transfer_id: FileTransferId("transfer:1".to_owned()),
        file_ids: vec![FileId("file:1".to_owned())],
        received_at: Timestamp(600),
    });

    let cancel_json = roundtrip_direct_message_payload(cancel);
    let ack_json = roundtrip_direct_message_payload(ack);

    assert!(cancel_json.contains("\"kind\":\"file_cancel\""));
    assert!(cancel_json.contains("\"reason\":\"sender_canceled\""));
    assert!(ack_json.contains("\"kind\":\"file_received_ack\""));
    assert!(ack_json.contains("\"file:1\""));
}

#[test]
fn blob_session_create_is_versioned_json() {
    let json = roundtrip_versioned(BlobSessionCreate {
        transfer_id: FileTransferId("transfer:blob".to_owned()),
        sender: UserId("user:sender".to_owned()),
        recipient: UserId("user:recipient".to_owned()),
        total_encrypted_bytes: 5,
        chunks: vec![
            BlobChunkDeclaration {
                blob_id: BlobId("blob:1".to_owned()),
                size: 2,
            },
            BlobChunkDeclaration {
                blob_id: BlobId("blob:2".to_owned()),
                size: 3,
            },
        ],
        requested_at: Timestamp(10),
    });
    let value: serde_json::Value = serde_json::from_str(&json).expect("parse blob session json");

    assert_eq!(
        value,
        serde_json::json!({
            "version": CURRENT_PROTOCOL_VERSION,
            "payload": {
                "transfer_id": "transfer:blob",
                "sender": "user:sender",
                "recipient": "user:recipient",
                "total_encrypted_bytes": 5,
                "chunks": [
                    {
                        "blob_id": "blob:1",
                        "size": 2,
                    },
                    {
                        "blob_id": "blob:2",
                        "size": 3,
                    },
                ],
                "requested_at": 10,
            },
        })
    );
}

#[test]
fn blob_session_control_messages_are_versioned_json() {
    roundtrip_versioned(BlobSessionCreated {
        transfer_id: FileTransferId("transfer:blob".to_owned()),
        session_id: BlobSessionId("blob-session:1".to_owned()),
        upload_expires_at: Timestamp(100),
        blob_expires_at: Timestamp(200),
    });
    roundtrip_versioned(BlobSessionComplete {
        transfer_id: FileTransferId("transfer:blob".to_owned()),
    });
    roundtrip_versioned(BlobSessionAck {
        transfer_id: FileTransferId("transfer:blob".to_owned()),
    });
    roundtrip_versioned(BlobSessionCancel {
        transfer_id: FileTransferId("transfer:blob".to_owned()),
    });
}

#[test]
fn blob_session_state_uses_snake_case_status() {
    let json = roundtrip_versioned(BlobSessionState {
        transfer_id: FileTransferId("transfer:blob".to_owned()),
        session_id: BlobSessionId("blob-session:1".to_owned()),
        status: BlobSessionStatus::Ready,
        expected_chunks: 2,
        received_chunks: 2,
        total_encrypted_bytes: 5,
        received_bytes: 5,
        upload_expires_at: Timestamp(100),
        blob_expires_at: Timestamp(200),
    });

    assert!(json.contains("\"ready\""));
}

fn node_endpoint(endpoint_id: &str, transport: NodeTransport, address: &str) -> NodeEndpoint {
    NodeEndpoint {
        endpoint_id: EndpointId(endpoint_id.to_owned()),
        transport,
        address: address.to_owned(),
        priority: 10,
        declared_cost: 20,
        metadata: EndpointMetadata {
            values: BTreeMap::new(),
        },
    }
}

fn node_descriptor_with(
    endpoints: Vec<NodeEndpoint>,
    capabilities: BTreeSet<NodeCapability>,
) -> NodeDescriptor {
    NodeDescriptor {
        node_id: NodeId("node:abc".to_owned()),
        public_key: vec![1; 32],
        endpoints,
        capabilities,
        services: NodeServices::default(),
        issued_at: Timestamp(100),
        expires_at: Timestamp(200),
        signature: vec![9; 64],
    }
}

fn call_relay_service(ice_servers: Vec<IceServerDescriptor>) -> CallRelayService {
    CallRelayService {
        credential_endpoint_id: EndpointId("endpoint:credential".to_owned()),
        ice_servers,
        limits: None,
    }
}

fn call_relay_descriptor(service: CallRelayService) -> NodeDescriptor {
    let mut descriptor = node_descriptor_with(
        vec![node_endpoint(
            "endpoint:credential",
            NodeTransport::Https,
            "https://node.example/calls/credentials",
        )],
        BTreeSet::from([NodeCapability::CallRelay]),
    );
    descriptor.services = NodeServices {
        call_relay: Some(service),
    };
    descriptor
}

fn route_candidate(target: RouteCandidateTarget) -> RouteCandidate {
    RouteCandidate {
        purpose: RoutePurpose::MessageDelivery,
        target,
        priority: 10,
        expires_at: Timestamp(200),
    }
}

#[test]
fn node_id_and_endpoint_id_are_stable_newtype_strings() {
    let node_id = NodeId("node:abc".to_owned());
    let endpoint_id = EndpointId("endpoint:def".to_owned());

    assert_eq!(
        serde_json::to_value(&node_id).expect("serialize node id"),
        serde_json::json!("node:abc")
    );
    assert_eq!(
        serde_json::to_value(&endpoint_id).expect("serialize endpoint id"),
        serde_json::json!("endpoint:def")
    );
    assert_eq!(
        serde_json::from_value::<NodeId>(serde_json::json!("node:abc"))
            .expect("deserialize node id"),
        node_id
    );
    assert_eq!(
        serde_json::from_value::<EndpointId>(serde_json::json!("endpoint:def"))
            .expect("deserialize endpoint id"),
        endpoint_id
    );
}

#[test]
fn node_transport_serializes_known_values_as_snake_case_strings() {
    assert_eq!(
        serde_json::to_value(serde_json::json!({ "transport": NodeTransport::Https }))
            .expect("serialize https transport"),
        serde_json::json!({ "transport": "https" })
    );
    assert_eq!(
        serde_json::to_value(serde_json::json!({ "transport": NodeTransport::WebSocket }))
            .expect("serialize web socket transport"),
        serde_json::json!({ "transport": "web_socket" })
    );
}

#[test]
fn node_transport_unknown_round_trips() {
    let transport = NodeTransport::Unknown("packet_radio".to_owned());
    let json = serde_json::to_value(&transport).expect("serialize transport");
    let decoded: NodeTransport = serde_json::from_value(json.clone()).expect("deserialize");

    assert_eq!(json, serde_json::json!("packet_radio"));
    assert_eq!(decoded, transport);
}

#[test]
fn node_capability_unknown_round_trips_without_satisfying_matches() {
    let descriptor = node_descriptor_with(
        vec![node_endpoint(
            "endpoint:1",
            NodeTransport::Https,
            "https://node.example",
        )],
        BTreeSet::from([NodeCapability::Unknown("packet_mailbox".to_owned())]),
    );
    let json = serde_json::to_value(&descriptor.capabilities).expect("serialize capabilities");
    let decoded: BTreeSet<NodeCapability> =
        serde_json::from_value(json.clone()).expect("deserialize capabilities");

    assert_eq!(json, serde_json::json!(["packet_mailbox"]));
    assert_eq!(decoded, descriptor.capabilities);
    assert!(!descriptor.supports(NodeCapability::Mailbox));
    assert!(!descriptor.supports(NodeCapability::Unknown("packet_mailbox".to_owned())));
}

#[test]
fn node_capability_call_relay_serializes_as_call_relay() {
    assert_eq!(
        serde_json::to_value(NodeCapability::CallRelay).expect("serialize call relay capability"),
        serde_json::json!("call_relay")
    );
}

#[test]
fn node_services_default_to_empty_for_legacy_descriptors() {
    let json = serde_json::json!({
        "node_id": "node:legacy",
        "public_key": [1, 2, 3],
        "endpoints": [{
            "endpoint_id": "endpoint:legacy",
            "transport": "https",
            "address": "https://legacy.example",
            "priority": 1,
            "declared_cost": 2
        }],
        "capabilities": ["mailbox"],
        "issued_at": 100,
        "expires_at": 200,
        "signature": [9, 9, 9]
    });

    let descriptor: NodeDescriptor =
        serde_json::from_value(json).expect("deserialize legacy descriptor");

    assert_eq!(descriptor.services, NodeServices::default());
}

#[test]
fn node_descriptor_signing_bytes_include_services() {
    let mut service = call_relay_service(vec![IceServerDescriptor {
        kind: IceServerKind::Turn,
        urls: vec!["turn:relay.example:3478".to_owned()],
    }]);
    service.limits = Some(CallRelayLimits {
        max_bandwidth_bps_per_allocation: Some(256_000),
        max_relayed_call_seconds: Some(3_600),
    });
    let descriptor = call_relay_descriptor(service);

    let signing = String::from_utf8(descriptor.signing_bytes()).expect("signing bytes utf8");

    assert!(signing.contains(r#""services":{"call_relay":{"#));
    assert!(signing.contains(r#""credential_endpoint_id":"endpoint:credential""#));
    assert!(signing.contains(r#""kind":"turn""#));
    assert!(signing.contains(r#""max_bandwidth_bps_per_allocation":256000"#));
}

#[test]
fn call_relay_service_rejects_stun_only() {
    let service = call_relay_service(vec![IceServerDescriptor {
        kind: IceServerKind::Stun,
        urls: vec!["stun:relay.example:3478".to_owned()],
    }]);
    let descriptor = call_relay_descriptor(service.clone());

    assert!(service.validate_ice_servers().is_ok());
    assert!(!service.has_usable_turn_url());
    assert!(!descriptor.call_relay_service_is_usable());
}

#[test]
fn call_relay_service_rejects_mismatched_kind_and_url_scheme() {
    let service = call_relay_service(vec![IceServerDescriptor {
        kind: IceServerKind::Turn,
        urls: vec!["stun:relay.example:3478".to_owned()],
    }]);
    let descriptor = call_relay_descriptor(service.clone());

    assert!(service.validate_ice_servers().is_err());
    assert!(!descriptor.call_relay_service_is_usable());
}

#[test]
fn call_relay_service_rejects_empty_target_turn_urls() {
    for url in [
        "turn:",
        "turn:?transport=udp",
        "turn:/relay.example:3478",
        "turn://relay.example:3478",
        "turn:relay example:3478",
    ] {
        let service = call_relay_service(vec![IceServerDescriptor {
            kind: IceServerKind::Turn,
            urls: vec![url.to_owned()],
        }]);
        let descriptor = call_relay_descriptor(service.clone());

        assert!(service.validate_ice_servers().is_err());
        assert!(!service.has_usable_turn_url());
        assert!(!descriptor.call_relay_service_is_usable());
    }
}

#[test]
fn call_relay_service_rejects_unknown_kind_for_call_relay() {
    let service = call_relay_service(vec![IceServerDescriptor {
        kind: IceServerKind::Unknown("future_relay".to_owned()),
        urls: vec!["turn:relay.example:3478".to_owned()],
    }]);
    let descriptor = call_relay_descriptor(service.clone());
    let json = serde_json::to_value(&service.ice_servers[0].kind).expect("serialize kind");
    let decoded: IceServerKind = serde_json::from_value(json.clone()).expect("deserialize kind");

    assert_eq!(json, serde_json::json!("future_relay"));
    assert_eq!(decoded, IceServerKind::Unknown("future_relay".to_owned()));
    assert!(service.validate_ice_servers().is_ok());
    assert!(!service.has_usable_turn_url());
    assert!(!descriptor.call_relay_service_is_usable());
}

#[test]
fn node_endpoint_preserves_endpoint_id_transport_address_priority_cost_and_metadata() {
    let metadata = EndpointMetadata {
        values: BTreeMap::from([("region".to_owned(), "us-east".to_owned())]),
    };
    let endpoint = NodeEndpoint {
        endpoint_id: EndpointId("endpoint:1".to_owned()),
        transport: NodeTransport::Quic,
        address: "quic://node.example:443".to_owned(),
        priority: 7,
        declared_cost: 42,
        metadata,
    };
    let json = serde_json::to_value(&endpoint).expect("serialize endpoint");

    assert_eq!(
        json,
        serde_json::json!({
            "endpoint_id": "endpoint:1",
            "transport": "quic",
            "address": "quic://node.example:443",
            "priority": 7,
            "declared_cost": 42,
            "metadata": {
                "values": {
                    "region": "us-east",
                },
            },
        })
    );
    assert_eq!(
        serde_json::from_value::<NodeEndpoint>(json).expect("deserialize endpoint"),
        endpoint
    );
}

#[test]
fn node_endpoint_defaults_and_skips_empty_metadata_values() {
    let json = serde_json::json!({
        "endpoint_id": "endpoint:minimal",
        "transport": "https",
        "address": "https://node.example",
        "priority": 1,
        "declared_cost": 2,
    });
    let endpoint: NodeEndpoint = serde_json::from_value(json).expect("deserialize endpoint");

    assert_eq!(endpoint.metadata, EndpointMetadata::default());
    assert_eq!(
        serde_json::to_value(endpoint.metadata).expect("serialize metadata"),
        serde_json::json!({})
    );
}

#[test]
fn node_descriptor_rejects_encoded_payloads_over_limit() {
    let oversized_value = "x".repeat(MAX_NODE_DESCRIPTOR_BYTES);
    let descriptor = node_descriptor_with(
        vec![node_endpoint(
            "endpoint:1",
            NodeTransport::Https,
            "https://node.example",
        )],
        BTreeSet::from([NodeCapability::Mailbox]),
    );
    let mut descriptor = descriptor;
    descriptor.endpoints[0]
        .metadata
        .values
        .insert("oversized".to_owned(), oversized_value);

    let err = descriptor
        .validate_bounds()
        .expect_err("oversized descriptor should fail");
    match err {
        NodeDescriptorValidationError::EncodedPayloadTooLarge { max, .. } => {
            assert_eq!(max, MAX_NODE_DESCRIPTOR_BYTES);
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn node_descriptor_rejects_more_than_sixteen_endpoints() {
    let endpoints = (0..=MAX_NODE_ENDPOINTS_PER_DESCRIPTOR)
        .map(|index| {
            node_endpoint(
                &format!("endpoint:{index}"),
                NodeTransport::Https,
                "https://node.example",
            )
        })
        .collect();
    let descriptor = node_descriptor_with(endpoints, BTreeSet::from([NodeCapability::Mailbox]));

    assert_eq!(
        descriptor.validate_bounds(),
        Err(NodeDescriptorValidationError::TooManyEndpoints {
            actual: MAX_NODE_ENDPOINTS_PER_DESCRIPTOR + 1,
            max: MAX_NODE_ENDPOINTS_PER_DESCRIPTOR,
        })
    );
}

#[test]
fn node_descriptor_rejects_more_than_thirty_two_capabilities() {
    let capabilities = (0..=MAX_NODE_CAPABILITIES_PER_DESCRIPTOR)
        .map(|index| NodeCapability::Unknown(format!("capability:{index}")))
        .collect();
    let descriptor = node_descriptor_with(
        vec![node_endpoint(
            "endpoint:1",
            NodeTransport::Https,
            "https://node.example",
        )],
        capabilities,
    );

    assert_eq!(
        descriptor.validate_bounds(),
        Err(NodeDescriptorValidationError::TooManyCapabilities {
            actual: MAX_NODE_CAPABILITIES_PER_DESCRIPTOR + 1,
            max: MAX_NODE_CAPABILITIES_PER_DESCRIPTOR,
        })
    );
}

#[test]
fn route_purpose_unknown_round_trips() {
    let purpose = RoutePurpose::Unknown("emergency_broadcast".to_owned());
    let json = serde_json::to_value(&purpose).expect("serialize route purpose");
    let decoded: RoutePurpose = serde_json::from_value(json.clone()).expect("deserialize purpose");

    assert_eq!(json, serde_json::json!("emergency_broadcast"));
    assert_eq!(decoded, purpose);
    assert_eq!(
        serde_json::to_value(serde_json::json!({ "purpose": RoutePurpose::MessageDelivery }))
            .expect("serialize message delivery purpose"),
        serde_json::json!({ "purpose": "message_delivery" })
    );
}

#[test]
fn route_purpose_call_media_relay_serializes_as_call_media_relay() {
    assert_eq!(
        serde_json::to_value(RoutePurpose::CallMediaRelay)
            .expect("serialize call media relay purpose"),
        serde_json::json!("call_media_relay")
    );
}

#[test]
fn route_candidate_target_serializes_node_and_direct_distinctly() {
    assert_eq!(
        serde_json::to_value(RouteCandidateTarget::Node {
            node_id: NodeId("node:abc".to_owned()),
        })
        .expect("serialize node target"),
        serde_json::json!({ "target_kind": "node", "node_id": "node:abc" })
    );
    assert_eq!(
        serde_json::to_value(RouteCandidateTarget::Direct {
            encrypted_hint: vec![1, 2, 3],
        })
        .expect("serialize direct target"),
        serde_json::json!({ "target_kind": "direct", "encrypted_hint": [1, 2, 3] })
    );
}

#[test]
fn route_candidate_serializes_full_wire_shape() {
    let candidate = RouteCandidate {
        purpose: RoutePurpose::MessageDelivery,
        target: RouteCandidateTarget::Node {
            node_id: NodeId("node:abc".to_owned()),
        },
        priority: 5,
        expires_at: Timestamp(900),
    };

    assert_eq!(
        serde_json::to_value(candidate).expect("serialize route candidate"),
        serde_json::json!({
            "purpose": "message_delivery",
            "target": {
                "target_kind": "node",
                "node_id": "node:abc",
            },
            "priority": 5,
            "expires_at": 900,
        })
    );
}

#[test]
fn route_advertisement_rejects_more_than_eight_candidates() {
    let advertisement = UserRouteAdvertisement {
        user_id: UserId("user:alice".to_owned()),
        sequence: 1,
        issued_at: Timestamp(100),
        expires_at: Timestamp(200),
        candidates: (0..=MAX_ROUTE_ADVERTISEMENT_CANDIDATES)
            .map(|index| {
                route_candidate(RouteCandidateTarget::Node {
                    node_id: NodeId(format!("node:{index}")),
                })
            })
            .collect(),
        signature: vec![9; 64],
    };

    assert_eq!(
        advertisement.validate_bounds(),
        Err(RouteAdvertisementValidationError::TooManyCandidates {
            actual: MAX_ROUTE_ADVERTISEMENT_CANDIDATES + 1,
            max: MAX_ROUTE_ADVERTISEMENT_CANDIDATES,
        })
    );
}

#[test]
fn route_advertisement_rejects_encoded_payloads_over_limit() {
    let advertisement = UserRouteAdvertisement {
        user_id: UserId("user:alice".to_owned()),
        sequence: 1,
        issued_at: Timestamp(100),
        expires_at: Timestamp(200),
        candidates: Vec::new(),
        signature: vec![9; MAX_ROUTE_ADVERTISEMENT_BYTES],
    };

    let err = advertisement
        .validate_bounds()
        .expect_err("oversized advertisement should fail");
    match err {
        RouteAdvertisementValidationError::EncodedPayloadTooLarge { max, .. } => {
            assert_eq!(max, MAX_ROUTE_ADVERTISEMENT_BYTES);
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn route_advertisement_signing_bytes_are_stable() {
    let advertisement = UserRouteAdvertisement {
        user_id: UserId("user:alice".to_owned()),
        sequence: 3,
        issued_at: Timestamp(100),
        expires_at: Timestamp(300),
        candidates: vec![
            RouteCandidate {
                purpose: RoutePurpose::Presence,
                target: RouteCandidateTarget::Direct {
                    encrypted_hint: vec![3, 2, 1],
                },
                priority: 1,
                expires_at: Timestamp(210),
            },
            RouteCandidate {
                purpose: RoutePurpose::MessageDelivery,
                target: RouteCandidateTarget::Node {
                    node_id: NodeId("node:b".to_owned()),
                },
                priority: 9,
                expires_at: Timestamp(220),
            },
            RouteCandidate {
                purpose: RoutePurpose::MessageDelivery,
                target: RouteCandidateTarget::Node {
                    node_id: NodeId("node:a".to_owned()),
                },
                priority: 7,
                expires_at: Timestamp(230),
            },
        ],
        signature: vec![7; 64],
    };

    assert_eq!(
        String::from_utf8(advertisement.signing_bytes()).expect("signing bytes utf8"),
        r#"{"domain":"hognet-user-route-advertisement-v1","user_id":"user:alice","sequence":3,"issued_at":100,"expires_at":300,"candidates":[{"purpose":"message_delivery","target":{"target_kind":"node","node_id":"node:a"},"priority":7,"expires_at":230},{"purpose":"message_delivery","target":{"target_kind":"node","node_id":"node:b"},"priority":9,"expires_at":220},{"purpose":"presence","target":{"target_kind":"direct","encrypted_hint":[3,2,1]},"priority":1,"expires_at":210}]}"#
    );
}

#[test]
fn route_advertisement_signing_bytes_order_direct_hints_by_bytes() {
    let advertisement = UserRouteAdvertisement {
        user_id: UserId("user:alice".to_owned()),
        sequence: 4,
        issued_at: Timestamp(100),
        expires_at: Timestamp(300),
        candidates: vec![
            RouteCandidate {
                purpose: RoutePurpose::Presence,
                target: RouteCandidateTarget::Direct {
                    encrypted_hint: vec![10],
                },
                priority: 1,
                expires_at: Timestamp(210),
            },
            RouteCandidate {
                purpose: RoutePurpose::Presence,
                target: RouteCandidateTarget::Direct {
                    encrypted_hint: vec![2],
                },
                priority: 1,
                expires_at: Timestamp(210),
            },
        ],
        signature: vec![7; 64],
    };

    assert_eq!(
        String::from_utf8(advertisement.signing_bytes()).expect("signing bytes utf8"),
        r#"{"domain":"hognet-user-route-advertisement-v1","user_id":"user:alice","sequence":4,"issued_at":100,"expires_at":300,"candidates":[{"purpose":"presence","target":{"target_kind":"direct","encrypted_hint":[2]},"priority":1,"expires_at":210},{"purpose":"presence","target":{"target_kind":"direct","encrypted_hint":[10]},"priority":1,"expires_at":210}]}"#
    );
}

#[test]
fn route_candidate_rejects_direct_hints_over_one_kib() {
    let candidate = route_candidate(RouteCandidateTarget::Direct {
        encrypted_hint: vec![7; MAX_ROUTE_CANDIDATE_HINT_BYTES + 1],
    });

    assert_eq!(
        candidate.validate_bounds(),
        Err(RouteCandidateValidationError::DirectHintTooLarge {
            actual: MAX_ROUTE_CANDIDATE_HINT_BYTES + 1,
            max: MAX_ROUTE_CANDIDATE_HINT_BYTES,
        })
    );
}

#[test]
fn node_descriptor_digest_hash_is_stable() {
    let mut endpoint_b = node_endpoint("endpoint:b", NodeTransport::Https, "https://b.example");
    endpoint_b.priority = 20;
    endpoint_b.declared_cost = 30;
    endpoint_b
        .metadata
        .values
        .insert("zone".to_owned(), "b".to_owned());
    let mut endpoint_a = node_endpoint("endpoint:a", NodeTransport::Quic, "quic://a.example");
    endpoint_a.priority = 10;
    endpoint_a.declared_cost = 11;

    let descriptor = NodeDescriptor {
        node_id: NodeId("node:hash".to_owned()),
        public_key: vec![1, 2, 3],
        endpoints: vec![endpoint_b, endpoint_a],
        capabilities: BTreeSet::from([NodeCapability::RelayForward, NodeCapability::Mailbox]),
        services: NodeServices::default(),
        issued_at: Timestamp(100),
        expires_at: Timestamp(200),
        signature: vec![9; 64],
    };

    assert_eq!(
        descriptor.descriptor_hash(),
        [
            201, 26, 72, 233, 196, 80, 131, 64, 65, 235, 69, 1, 173, 225, 212, 250, 22, 29, 123, 9,
            122, 29, 185, 91, 164, 137, 234, 153, 36, 229, 185, 121,
        ]
    );
    assert_eq!(
        String::from_utf8(descriptor.signing_bytes()).expect("signing bytes utf8"),
        r#"{"domain":"hognet-node-descriptor-v1","node_id":"node:hash","public_key":[1,2,3],"endpoints":[{"endpoint_id":"endpoint:a","transport":"quic","address":"quic://a.example","priority":10,"declared_cost":11,"metadata":{}},{"endpoint_id":"endpoint:b","transport":"https","address":"https://b.example","priority":20,"declared_cost":30,"metadata":{"values":{"zone":"b"}}}],"capabilities":["mailbox","relay_forward"],"services":{},"issued_at":100,"expires_at":200}"#
    );
}

#[test]
fn node_descriptor_hash_changes_when_only_signature_changes() {
    let descriptor = node_descriptor_with(
        vec![node_endpoint(
            "endpoint:1",
            NodeTransport::Https,
            "https://node.example",
        )],
        BTreeSet::from([NodeCapability::Mailbox]),
    );
    let mut changed_signature = descriptor.clone();
    changed_signature.signature = vec![8; 64];

    assert_eq!(
        descriptor.signing_bytes(),
        changed_signature.signing_bytes()
    );
    assert_ne!(
        descriptor.descriptor_hash(),
        changed_signature.descriptor_hash()
    );
}

#[test]
fn node_descriptor_legacy_signing_bytes_omit_services() {
    let descriptor = node_descriptor_with(
        vec![node_endpoint(
            "endpoint:1",
            NodeTransport::Https,
            "https://node.example",
        )],
        BTreeSet::from([NodeCapability::Mailbox]),
    );

    let signing = String::from_utf8(descriptor.signing_bytes()).expect("signing bytes utf8");
    let legacy_signing = String::from_utf8(descriptor.legacy_signing_bytes_without_services())
        .expect("legacy signing bytes utf8");

    assert!(signing.contains(r#""services":{}"#));
    assert!(!legacy_signing.contains("services"));
    assert_eq!(
        legacy_signing,
        r#"{"domain":"hognet-node-descriptor-v1","node_id":"node:abc","public_key":[1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1],"endpoints":[{"endpoint_id":"endpoint:1","transport":"https","address":"https://node.example","priority":10,"declared_cost":20,"metadata":{}}],"capabilities":["mailbox"],"issued_at":100,"expires_at":200}"#
    );
}

#[test]
fn node_descriptor_legacy_hash_omits_services() {
    let descriptor = node_descriptor_with(
        vec![node_endpoint(
            "endpoint:1",
            NodeTransport::Https,
            "https://node.example",
        )],
        BTreeSet::from([NodeCapability::Mailbox]),
    );

    assert_ne!(
        descriptor.descriptor_hash(),
        descriptor.legacy_descriptor_hash_without_services()
    );
    assert_eq!(
        descriptor.legacy_descriptor_hash_without_services(),
        [
            225, 180, 177, 133, 143, 17, 159, 215, 0, 164, 66, 108, 193, 86, 2, 134, 21, 250, 226,
            240, 6, 142, 250, 70, 234, 176, 168, 217, 171, 1, 41, 114,
        ]
    );
}

#[test]
fn node_descriptor_signing_bytes_orders_capabilities_by_wire_string() {
    let descriptor = NodeDescriptor {
        node_id: NodeId("node:capabilities".to_owned()),
        public_key: vec![1, 2, 3],
        endpoints: vec![node_endpoint(
            "endpoint:1",
            NodeTransport::Https,
            "https://node.example",
        )],
        capabilities: BTreeSet::from([
            NodeCapability::Mailbox,
            NodeCapability::Unknown("aaa_future".to_owned()),
        ]),
        services: NodeServices::default(),
        issued_at: Timestamp(100),
        expires_at: Timestamp(200),
        signature: vec![9; 64],
    };

    assert_eq!(
        String::from_utf8(descriptor.signing_bytes()).expect("signing bytes utf8"),
        r#"{"domain":"hognet-node-descriptor-v1","node_id":"node:capabilities","public_key":[1,2,3],"endpoints":[{"endpoint_id":"endpoint:1","transport":"https","address":"https://node.example","priority":10,"declared_cost":20,"metadata":{}}],"capabilities":["aaa_future","mailbox"],"services":{},"issued_at":100,"expires_at":200}"#
    );
}

#[test]
fn node_descriptor_signing_bytes_orders_duplicate_endpoint_keys_by_all_signed_fields() {
    let mut endpoint_low = node_endpoint(
        "endpoint:same",
        NodeTransport::Https,
        "https://same.example",
    );
    endpoint_low.priority = 1;
    endpoint_low.declared_cost = 2;
    endpoint_low
        .metadata
        .values
        .insert("zone".to_owned(), "a".to_owned());
    let mut endpoint_high = node_endpoint(
        "endpoint:same",
        NodeTransport::Https,
        "https://same.example",
    );
    endpoint_high.priority = 2;
    endpoint_high.declared_cost = 1;
    endpoint_high
        .metadata
        .values
        .insert("zone".to_owned(), "b".to_owned());

    let descriptor = NodeDescriptor {
        node_id: NodeId("node:sort".to_owned()),
        public_key: vec![1, 2, 3],
        endpoints: vec![endpoint_high, endpoint_low],
        capabilities: BTreeSet::from([NodeCapability::Mailbox]),
        services: NodeServices::default(),
        issued_at: Timestamp(100),
        expires_at: Timestamp(200),
        signature: vec![9; 64],
    };

    assert_eq!(
        String::from_utf8(descriptor.signing_bytes()).expect("signing bytes utf8"),
        r#"{"domain":"hognet-node-descriptor-v1","node_id":"node:sort","public_key":[1,2,3],"endpoints":[{"endpoint_id":"endpoint:same","transport":"https","address":"https://same.example","priority":1,"declared_cost":2,"metadata":{"values":{"zone":"a"}}},{"endpoint_id":"endpoint:same","transport":"https","address":"https://same.example","priority":2,"declared_cost":1,"metadata":{"values":{"zone":"b"}}}],"capabilities":["mailbox"],"services":{},"issued_at":100,"expires_at":200}"#
    );
}

#[test]
fn active_route_discovery_messages_round_trip() {
    let descriptor = node_descriptor_with(
        vec![node_endpoint(
            "endpoint:1",
            NodeTransport::Https,
            "https://node.example",
        )],
        BTreeSet::from([NodeCapability::Mailbox]),
    );
    let advertisement = UserRouteAdvertisement {
        user_id: UserId("user:target".to_owned()),
        sequence: 4,
        issued_at: Timestamp(100),
        expires_at: Timestamp(200),
        candidates: vec![route_candidate(RouteCandidateTarget::Node {
            node_id: NodeId("node:abc".to_owned()),
        })],
        signature: vec![8; 64],
    };
    let digest = NodeDescriptorDigest {
        digest_id: MessageId("message:digest".to_owned()),
        entries: vec![NodeDescriptorDigestEntry {
            node_id: NodeId("node:abc".to_owned()),
            descriptor_hash: descriptor.descriptor_hash(),
            expires_at: Timestamp(200),
        }],
        generated_at: Timestamp(110),
        remaining_hops: 4,
    };
    let request = NodeDescriptorRequest {
        request_id: MessageId("message:request".to_owned()),
        descriptor_hashes: vec![descriptor.descriptor_hash()],
        requested_at: Timestamp(111),
        expires_at: Timestamp(130),
    };
    let bundle = NodeDescriptorBundle {
        bundle_id: MessageId("message:bundle".to_owned()),
        descriptors: vec![descriptor.clone()],
        generated_at: Timestamp(112),
        remaining_hops: 3,
    };
    let query = RouteHintQuery {
        query_id: MessageId("message:query".to_owned()),
        target_user_id: UserId("user:target".to_owned()),
        wanted_purposes: vec![RoutePurpose::MessageDelivery],
        requester_user_id: UserId("user:requester".to_owned()),
        created_at: Timestamp(113),
        expires_at: Timestamp(140),
        remaining_hops: 2,
        signature: vec![7; 64],
    };
    let response = RouteHintResponse {
        query_id: MessageId("message:query".to_owned()),
        target_user_id: UserId("user:target".to_owned()),
        advertisement,
        node_descriptors: vec![descriptor],
        found_at: Timestamp(114),
    };

    roundtrip_versioned(digest);
    roundtrip_versioned(request);
    roundtrip_versioned(bundle);
    roundtrip_versioned(query);
    roundtrip_versioned(response);
}

#[test]
fn route_hint_query_signing_bytes_survive_hop_decrement() {
    let query = RouteHintQuery {
        query_id: MessageId("message:query".to_owned()),
        target_user_id: UserId("user:target".to_owned()),
        wanted_purposes: vec![RoutePurpose::MessageDelivery],
        requester_user_id: UserId("user:requester".to_owned()),
        created_at: Timestamp(113),
        expires_at: Timestamp(140),
        remaining_hops: 3,
        signature: vec![7; 64],
    };
    let mut forwarded = query.clone();
    forwarded.remaining_hops = 2;

    assert_eq!(query.signing_bytes(), forwarded.signing_bytes());
}

#[test]
fn mailbox_stream_capability_and_event_round_trip() {
    let encoded = serde_json::to_string(&NodeCapability::MailboxStream).expect("serialize");
    assert_eq!(encoded, "\"mailbox_stream\"");

    let decoded: NodeCapability = serde_json::from_str(&encoded).expect("deserialize");
    assert_eq!(decoded, NodeCapability::MailboxStream);

    let event = MailboxStreamEvent {
        recipient: UserId("user:bob".to_owned()),
        message_id: Some(MessageId("message:1".to_owned())),
        received_at: Timestamp(1_700_000_000_000),
    };
    roundtrip_versioned(event);

    let ready_event = MailboxStreamEvent {
        recipient: UserId("user:bob".to_owned()),
        message_id: None,
        received_at: Timestamp(1_700_000_000_123),
    };
    roundtrip_versioned(ready_event);
}

#[test]
fn node_descriptor_signs_mailbox_stream_capability() {
    let mut capabilities = BTreeSet::new();
    capabilities.insert(NodeCapability::Mailbox);
    capabilities.insert(NodeCapability::MailboxStream);

    let descriptor = NodeDescriptor {
        node_id: NodeId("node:stream".to_owned()),
        public_key: vec![1; 32],
        endpoints: vec![NodeEndpoint {
            endpoint_id: EndpointId("endpoint:1".to_owned()),
            transport: NodeTransport::Https,
            address: "https://node.example.com".to_owned(),
            priority: 0,
            declared_cost: 0,
            metadata: EndpointMetadata::default(),
        }],
        capabilities,
        services: NodeServices::default(),
        issued_at: Timestamp(100),
        expires_at: Timestamp(200),
        signature: vec![2; 64],
    };

    let bytes = descriptor.signing_bytes();
    let signing_text = String::from_utf8(bytes).expect("utf8 signing payload");
    assert!(signing_text.contains("mailbox_stream"));
}
