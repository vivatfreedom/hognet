use base64::{Engine, engine::general_purpose::STANDARD};
use hognet_core::HognetCore;
use hognet_crypto::{
    SigningKeypair, X25519PublicKey, X25519Secret, derive_shared_key, encrypt_file_chunk,
    encrypt_message, generate_signing_keypair, sign,
};
use hognet_identity::{LocalIdentity, derive_node_id, derive_user_id};
use hognet_protocol::{
    AvatarRef, BlobChunkDeclaration, BlobRelayTarget, BlobSessionAck, BlobSessionCancel,
    BlobSessionComplete, BlobSessionCreate, BlobSessionStatus, CURRENT_PROTOCOL_VERSION,
    CallAnswer, CallAnsweredElsewhere, CallDecline, CallEndReason, CallIceCandidate, CallInvite,
    CallMediaKind, CallOffer, CallRelayCredentialRequest, CallRelayCredentials, CallRelayService,
    CallSignalEnvelope, CallSignalPayload, DirectMessageMetadata, DirectMessagePayload,
    EncryptedDirectMessage, EncryptedThumbnail, EndpointMetadata, FileChunkManifest, FileManifest,
    FileOffer, FileOfferItem, FilePresentation, FileReady, IceServerDescriptor, IceServerKind,
    InviteBundle, InviteIssuer, MAX_ICE_CANDIDATE_BYTES, MAX_SDP_BYTES, MailboxMessages,
    MessageAck, MessageReceiptEvent, MessageSend, NodeCapability, NodeDescriptor,
    NodeDescriptorBundle, NodeDescriptorDigest, NodeDescriptorDigestEntry, NodeDescriptorRequest,
    NodeEndpoint, NodeServices, NodeTransport, PresenceUpdate, ProfileUpdate, ProfileUpdateAck,
    PublicProfile, ROUTE_HINT_QUERY_TTL_MILLIS, RelayAuth, RelayDescriptor, RouteCandidate,
    RouteCandidateTarget, RouteHintResponse, RoutePurpose, UserRouteAdvertisement, Versioned,
};
use hognet_sdk::{
    BackupExportOptions, BackupSummary, CreateFileOfferRequest, FileDownloadCancelToken,
    FileDownloadOptions, FileTransferInput, FileTransferThumbnailInput, FileUploadCancelToken,
    FileUploadOptions, HognetSdk, HognetSdkError, MAX_VIDEO_NOTE_THUMBNAIL_BYTES,
    PreferredRoutePolicySummary, VideoNoteMessageMetadata, VoiceMessageMetadata,
    backup::{
        BackupCoreV1, BackupEnvelopeV1, BackupManifestV1, BackupMediaFileV1, BackupPayloadV1,
        decrypt_payload, encrypt_payload,
    },
    blob_client,
    contact_code::{CONTACT_CODE_PREFIX_V2, DecodedContactCode},
    invite_codec::{
        DecodedInviteCode, INVITE_CODE_PREFIX, INVITE_CODE_PREFIX_V2, decode_invite_code,
        decode_invite_code_any, encode_invite_code,
    },
    profile::{AvatarInput, MAX_AVATAR_BYTES},
    relay_client::fetch_relay_descriptor,
};
use hognet_storage::{
    Contact, FileChunkStatus, FileItemStatus, FileTransferDirection, FileTransferStatus,
    MessageDeliveryStatus, SqliteStorage, StoredCallDirection, StoredCallMediaKind,
    StoredCallSession, StoredCallStatus, StoredContactPresenceDevice, StoredContactProfile,
    StoredFileChunk, StoredFileItem, StoredFileTransfer, StoredLocalPresenceSettings,
    StoredLocalProfile, StoredMessage, StoredMessageDeleteEvent, StoredMessageEditEvent,
    StoredMessageEditKind, StoredMessageForward, StoredMessageReceiptEvent,
    StoredMessageReceiptKind, StoredNodeDescriptorSource, StoredNodeEndpointScore, StoredNodeScore,
    StoredOnlinePolicy, StoredPresencePolicy, StoredProfileDeliveryState,
    StoredProfileUpdateDelivery, StoredReactionEvent, StoredVideoNoteMessageMetadata,
    StoredVoiceMessageMetadata,
};
use hognet_types::{
    BlobId, BlobSessionId, CallEventId, CallId, DeviceId, EndpointId, FileId, FileTransferId,
    InviteId, MessageId, NodeId, RelayId, Timestamp, UserId,
};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    io::{Read, Write},
    net::TcpListener,
    sync::mpsc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[path = "../src/mailbox_client.rs"]
#[allow(dead_code)]
mod mailbox_client;
#[path = "../src/node_client.rs"]
#[allow(dead_code)]
mod node_client;
#[path = "../src/node_descriptor.rs"]
mod node_descriptor;
#[path = "../src/node_gossip.rs"]
mod node_gossip;
#[allow(dead_code)]
#[path = "../src/relay_client.rs"]
mod relay_client;
#[path = "../src/route_advertisement.rs"]
mod route_advertisement;

const TEST_FUTURE_EXPIRES_AT: i64 = 4_102_444_800_000;

#[test]
fn sdk_exposes_client_facing_version() {
    let sdk = HognetSdk::new();

    assert_eq!(sdk.sdk_version(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn video_note_default_policy_constants_match_product_limits() {
    assert_eq!(hognet_sdk::MIN_VIDEO_NOTE_DURATION_MILLIS, 700);
    assert_eq!(hognet_sdk::MAX_VIDEO_NOTE_DURATION_MILLIS, 60_000);
    assert_eq!(hognet_sdk::MAX_VIDEO_NOTE_TRANSFER_BYTES, 32 * 1024 * 1024);
    assert_eq!(hognet_sdk::MAX_VIDEO_NOTE_THUMBNAIL_BYTES, 64 * 1024);
    assert_eq!(hognet_sdk::VIDEO_NOTE_THUMBNAIL_DIMENSION, 128);
}

#[test]
fn sdk_generates_client_identity_summary() {
    let sdk = HognetSdk::new();

    let identity = sdk.generate_identity("kit".to_owned(), 1);

    assert_eq!(identity.display_name, "kit");
    assert!(identity.user_id.starts_with("user:"));
    assert_eq!(identity.device_count, 1);
}

#[tokio::test]
async fn sdk_persists_identity_vault_in_sqlite() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("persist");

    assert!(
        !sdk.startup_state(&database_path)
            .await
            .expect("startup state")
            .has_identity_vault
    );

    let created = sdk
        .create_identity(
            &database_path,
            "kit".to_owned(),
            "correct horse battery staple".to_owned(),
            1,
        )
        .await
        .expect("create identity");

    assert!(
        sdk.startup_state(&database_path)
            .await
            .expect("startup state")
            .has_identity_vault
    );

    let unlocked = sdk
        .unlock_identity(&database_path, "correct horse battery staple".to_owned())
        .await
        .expect("unlock identity");

    assert_eq!(unlocked.user_id, created.user_id);
    assert_eq!(unlocked.display_name, "kit");

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn identity_summary_includes_local_avatar_state() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("identity-avatar-summary");
    let passphrase = "correct horse battery staple".to_owned();
    let avatar_bytes = tiny_png_bytes();

    sdk.create_identity(&database_path, "kit".to_owned(), passphrase.clone(), 1)
        .await
        .expect("create identity");
    let identity = sdk
        .load_identity(&database_path, passphrase.clone())
        .await
        .expect("load identity");
    let updated = sdk
        .update_avatar_for_identity(
            &database_path,
            &identity,
            AvatarInput {
                mime_type: "image/png".to_owned(),
                bytes: avatar_bytes.clone(),
                width: 1,
                height: 1,
            },
            2,
        )
        .await
        .expect("update avatar");
    let avatar_hash = Sha256::digest(&avatar_bytes).to_vec();

    assert_eq!(updated.avatar_hash, Some(avatar_hash.clone()));
    assert_eq!(updated.avatar_mime_type, Some("image/png".to_owned()));
    assert_eq!(updated.avatar_bytes, Some(avatar_bytes.clone()));

    let unlocked = sdk
        .unlock_identity(&database_path, passphrase.clone())
        .await
        .expect("unlock identity");

    assert_eq!(unlocked.avatar_hash, Some(avatar_hash.clone()));
    assert_eq!(unlocked.avatar_mime_type, Some("image/png".to_owned()));
    assert_eq!(unlocked.avatar_bytes, Some(avatar_bytes));

    let renamed = sdk
        .rename_identity(&database_path, passphrase.clone(), "kit pc".to_owned(), 3)
        .await
        .expect("rename identity");

    assert_eq!(renamed.display_name, "kit pc");
    assert_eq!(renamed.avatar_hash, Some(avatar_hash));

    let renamed_identity = sdk
        .load_identity(&database_path, passphrase)
        .await
        .expect("load renamed identity");
    let removed = sdk
        .remove_avatar_for_identity(&database_path, &renamed_identity, 4)
        .await
        .expect("remove avatar");

    assert_eq!(removed.display_name, "kit pc");
    assert_eq!(removed.avatar_hash, None);
    assert_eq!(removed.avatar_mime_type, None);
    assert_eq!(removed.avatar_bytes, None);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_exports_and_imports_identity_vault() {
    let sdk = HognetSdk::new();
    let source_database_path = temp_database_path("source");
    let target_database_path = temp_database_path("target");

    let created = sdk
        .create_identity(
            &source_database_path,
            "kit".to_owned(),
            "correct horse battery staple".to_owned(),
            1,
        )
        .await
        .expect("create identity");
    let bundle = sdk
        .export_identity(
            &source_database_path,
            "correct horse battery staple".to_owned(),
        )
        .await
        .expect("export identity");
    let imported = sdk
        .import_identity(
            &target_database_path,
            bundle,
            "correct horse battery staple".to_owned(),
            2,
        )
        .await
        .expect("import identity");

    assert_eq!(imported.user_id, created.user_id);

    let _ = std::fs::remove_file(source_database_path);
    let _ = std::fs::remove_file(target_database_path);
}

#[tokio::test]
async fn backup_container_rejects_wrong_passphrase() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("backup-wrong-passphrase");
    let passphrase = "correct horse battery staple".to_owned();
    sdk.create_identity(&database_path, "kit".to_owned(), passphrase.clone(), 1)
        .await
        .expect("create identity");

    let backup = sdk
        .export_backup(
            &database_path,
            passphrase,
            BackupExportOptions {
                include_messages: false,
                include_media: false,
                media_base_directory: None,
            },
            2,
        )
        .await
        .expect("export backup");

    let err = sdk
        .inspect_backup(backup.bytes.clone(), "wrong passphrase".to_owned())
        .await
        .expect_err("wrong passphrase rejected");

    assert_eq!(err, HognetSdkError::InvalidPassphrase);
    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn backup_container_round_trips_manifest_after_decryption() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("backup-manifest");
    let passphrase = "correct horse battery staple".to_owned();
    sdk.create_identity(&database_path, "kit".to_owned(), passphrase.clone(), 1)
        .await
        .expect("create identity");

    let backup = sdk
        .export_backup(
            &database_path,
            passphrase.clone(),
            BackupExportOptions {
                include_messages: true,
                include_media: false,
                media_base_directory: None,
            },
            2,
        )
        .await
        .expect("export backup");
    let summary: BackupSummary = sdk
        .inspect_backup(backup.bytes, passphrase)
        .await
        .expect("inspect backup");

    assert_eq!(summary.display_name, "kit");
    assert!(summary.includes_messages);
    assert!(!summary.includes_media);
    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn backup_restore_always_restores_contacts_relays_nodes_and_routes() {
    let sdk = HognetSdk::new();
    let source_database_path = temp_database_path("backup-core-source");
    let target_database_path = temp_database_path("backup-core-target");
    let passphrase = "correct horse battery staple".to_owned();
    let now = test_now_millis();
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(now));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(now + 1));
    let relay = signed_descriptor("relay:backup", now + 3_600_000, required_capabilities());
    let (_node_keypair, node) = signed_node_descriptor(now, now + 3_600_000);
    let node_source = StoredNodeDescriptorSource {
        node_id: node.node_id.clone(),
        descriptor_hash: node.descriptor_hash().to_vec(),
        received_from_user_id: Some(bob.user_id.clone()),
        received_at: Timestamp(now),
        source: "backup-test".to_owned(),
    };

    let source_storage = SqliteStorage::connect(&source_database_path)
        .await
        .expect("connect source storage");
    source_storage
        .save_identity_vault(
            alice
                .export_encrypted(&passphrase)
                .expect("export identity"),
            now,
        )
        .await
        .expect("save identity");
    source_storage
        .save_local_profile(StoredLocalProfile {
            local_user_id: alice.user_id.clone(),
            profile_version: 7,
            display_name: "alice profile".to_owned(),
            avatar_hash: Some(vec![1, 2, 3]),
            avatar_mime_type: Some("image/png".to_owned()),
            avatar_bytes: Some(tiny_png_bytes()),
            avatar_width: Some(1),
            avatar_height: Some(1),
            updated_at: Timestamp(now + 10),
        })
        .await
        .expect("save local profile");
    source_storage
        .save_local_presence_settings(StoredLocalPresenceSettings {
            local_user_id: alice.user_id.clone(),
            presence_policy: StoredPresencePolicy::Coarse5Min,
            online_policy: StoredOnlinePolicy::RecentContacts,
            updated_at: Timestamp(now + 11),
        })
        .await
        .expect("save presence settings");
    save_contact(&source_database_path, &bob, now + 12).await;
    source_storage
        .save_contact_profile(StoredContactProfile {
            contact_user_id: bob.user_id.clone(),
            profile_version: 3,
            display_name: "bob profile".to_owned(),
            avatar_hash: Some(vec![4, 5, 6]),
            avatar_mime_type: Some("image/png".to_owned()),
            avatar_width: Some(1),
            avatar_height: Some(1),
            avatar_ref_json: Some("{\"kind\":\"test\"}".to_owned()),
            avatar_cache_bytes: Some(tiny_png_bytes()),
            avatar_cached_at: Some(Timestamp(now + 13)),
            updated_at: Timestamp(now + 14),
            source_event_message_id: MessageId("message:profile-source".to_owned()),
        })
        .await
        .expect("save contact profile");
    persist_relay(&source_database_path, relay.clone()).await;
    source_storage
        .save_node_descriptor(node.clone(), now + 15)
        .await
        .expect("save node");
    source_storage
        .record_node_descriptor_source(node_source.clone())
        .await
        .expect("save source");
    save_route_advertisement(&source_storage, &bob, &node, now + 16).await;
    sdk.set_preferred_route_policy(
        &source_database_path,
        &alice,
        PreferredRoutePolicySummary {
            policy: "pinned_preferred".to_owned(),
            pinned_node_id: Some(node.node_id.0.clone()),
        },
        now + 17,
    )
    .await
    .expect("set policy");

    let backup = sdk
        .export_backup(
            &source_database_path,
            passphrase.clone(),
            BackupExportOptions {
                include_messages: false,
                include_media: false,
                media_base_directory: None,
            },
            now + 18,
        )
        .await
        .expect("export backup");
    let summary = sdk
        .import_backup(
            &target_database_path,
            backup.bytes,
            passphrase,
            now + 19,
            None,
        )
        .await
        .expect("import backup");

    let target_storage = SqliteStorage::connect(&target_database_path)
        .await
        .expect("connect target");
    assert_eq!(summary.user_id, alice.user_id.0);
    assert_eq!(summary.display_name, "alice");
    assert_eq!(summary.contacts_count, 1);
    assert_eq!(summary.relays_count, 1);
    assert_eq!(summary.nodes_count, 1);
    let restored_identity = LocalIdentity::import_encrypted(
        &target_storage
            .load_identity_vault()
            .await
            .expect("vault")
            .expect("vault exists"),
        "correct horse battery staple",
    )
    .expect("decrypt restored identity");
    assert_eq!(restored_identity.user_id, alice.user_id);
    assert_eq!(
        target_storage
            .get_local_profile(&alice.user_id)
            .await
            .expect("local profile")
            .expect("local profile exists")
            .display_name,
        "alice profile"
    );
    assert_eq!(
        target_storage
            .list_contacts()
            .await
            .expect("contacts")
            .len(),
        1
    );
    assert_eq!(
        target_storage
            .get_contact_profile(&bob.user_id)
            .await
            .expect("contact profile")
            .expect("contact profile exists")
            .avatar_cache_bytes,
        Some(tiny_png_bytes())
    );
    assert_eq!(
        target_storage
            .get_local_presence_settings(&alice.user_id)
            .await
            .expect("presence")
            .expect("presence exists")
            .presence_policy,
        StoredPresencePolicy::Coarse5Min
    );
    assert_eq!(
        target_storage
            .list_relay_descriptors()
            .await
            .expect("relays"),
        vec![relay]
    );
    assert_eq!(
        target_storage
            .get_node_descriptor(&node.node_id)
            .await
            .expect("node"),
        Some(node.clone())
    );
    assert_eq!(
        target_storage
            .list_node_descriptor_sources(&node.node_id)
            .await
            .expect("sources"),
        vec![node_source]
    );
    assert!(
        target_storage
            .load_local_route_policy(&alice.user_id)
            .await
            .expect("route policy")
            .expect("route policy exists")
            .policy_json
            .contains(&node.node_id.0)
    );
    assert!(
        target_storage
            .get_user_route_advertisement(&bob.user_id)
            .await
            .expect("route advertisement")
            .is_some()
    );

    let _ = std::fs::remove_file(source_database_path);
    let _ = std::fs::remove_file(target_database_path);
}

#[tokio::test]
async fn backup_import_accepts_legacy_signed_node_descriptor_and_source_hash() {
    let sdk = HognetSdk::new();
    let target_database_path = temp_database_path("backup-legacy-node-target");
    let passphrase = "correct horse battery staple".to_owned();
    let now = test_now_millis();
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(now));
    let (node_keypair, mut node) = signed_node_descriptor(now, now + 3_600_000);
    node.signature = sign(&node_keypair, &node.legacy_signing_bytes_without_services())
        .0
        .to_vec();
    let legacy_hash = node.legacy_descriptor_hash_without_services();
    let node_source = StoredNodeDescriptorSource {
        node_id: node.node_id.clone(),
        descriptor_hash: legacy_hash.to_vec(),
        received_from_user_id: None,
        received_at: Timestamp(now),
        source: "legacy-backup-test".to_owned(),
    };
    let payload = BackupPayloadV1 {
        manifest: BackupManifestV1 {
            version: hognet_sdk::backup::BACKUP_VERSION,
            created_at_millis: now,
            includes_messages: false,
            includes_media: false,
            user_id: alice.user_id.clone(),
            display_name: alice.display_name.clone(),
        },
        identity_vault_json: alice
            .export_encrypted(&passphrase)
            .expect("export identity"),
        core: BackupCoreV1 {
            node_descriptors: vec![node.clone()],
            node_descriptor_sources: vec![node_source.clone()],
            ..BackupCoreV1::default()
        },
        messages: None,
        media: Vec::new(),
    };
    let backup_bytes = encrypt_payload(&payload, &passphrase).expect("encrypt backup");

    let summary = sdk
        .import_backup(
            &target_database_path,
            backup_bytes,
            passphrase,
            now + 1,
            None,
        )
        .await
        .expect("import legacy node backup");

    let target_storage = SqliteStorage::connect(&target_database_path)
        .await
        .expect("connect target");
    assert_eq!(summary.nodes_count, 1);
    assert_eq!(
        target_storage
            .get_node_descriptor(&node.node_id)
            .await
            .expect("get node"),
        Some(node.clone())
    );
    assert_eq!(
        target_storage
            .list_node_descriptor_sources(&node.node_id)
            .await
            .expect("sources"),
        vec![node_source]
    );

    let _ = std::fs::remove_file(target_database_path);
}

#[tokio::test]
async fn backup_without_messages_restores_contacts_but_not_chat_history() {
    let sdk = HognetSdk::new();
    let source_database_path = temp_database_path("backup-no-messages-source");
    let target_database_path = temp_database_path("backup-no-messages-target");
    let passphrase = "correct horse battery staple".to_owned();
    let now = test_now_millis();
    sdk.create_identity(
        &source_database_path,
        "alice".to_owned(),
        passphrase.clone(),
        1,
    )
    .await
    .expect("create identity");
    let alice = sdk
        .load_identity(&source_database_path, passphrase.clone())
        .await
        .expect("load identity");
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(now + 1));
    let message_id = MessageId("message:backup-no-history".to_owned());
    let source_storage = SqliteStorage::connect(&source_database_path)
        .await
        .expect("connect source");
    source_storage
        .save_contact(contact_for_identity(&bob, now + 2))
        .await
        .expect("save contact");
    source_storage
        .save_message(backup_test_message(
            &message_id,
            &alice.user_id,
            &bob.user_id,
            vec![9, 8, 7],
            now + 3,
        ))
        .await
        .expect("save message");

    let backup = sdk
        .export_backup(
            &source_database_path,
            passphrase.clone(),
            BackupExportOptions {
                include_messages: false,
                include_media: false,
                media_base_directory: None,
            },
            now + 4,
        )
        .await
        .expect("export backup");
    let summary = sdk
        .import_backup(
            &target_database_path,
            backup.bytes,
            passphrase,
            now + 5,
            None,
        )
        .await
        .expect("import backup");

    let target_storage = SqliteStorage::connect(&target_database_path)
        .await
        .expect("connect target");
    assert_eq!(summary.contacts_count, 1);
    assert_eq!(summary.messages_count, 0);
    assert_eq!(
        target_storage
            .list_contacts()
            .await
            .expect("contacts")
            .len(),
        1
    );
    assert!(
        target_storage
            .get_message(&message_id)
            .await
            .expect("message lookup")
            .is_none()
    );
    assert!(
        target_storage
            .list_messages_for_conversation(&alice.user_id, &bob.user_id)
            .await
            .expect("conversation")
            .is_empty()
    );

    let _ = std::fs::remove_file(source_database_path);
    let _ = std::fs::remove_file(target_database_path);
}

#[tokio::test]
async fn backup_with_messages_restores_chat_history() {
    let sdk = HognetSdk::new();
    let source_database_path = temp_database_path("backup-with-messages-source");
    let target_database_path = temp_database_path("backup-with-messages-target");
    let passphrase = "correct horse battery staple".to_owned();
    let now = test_now_millis();
    sdk.create_identity(
        &source_database_path,
        "alice".to_owned(),
        passphrase.clone(),
        1,
    )
    .await
    .expect("create identity");
    let alice = sdk
        .load_identity(&source_database_path, passphrase.clone())
        .await
        .expect("load identity");
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(now + 1));
    let message_id = MessageId("message:backup-with-history".to_owned());
    let receipt_event_id = MessageId("message:backup-delivered-receipt".to_owned());
    let ciphertext = vec![42, 24, 7];
    let source_storage = SqliteStorage::connect(&source_database_path)
        .await
        .expect("connect source");
    source_storage
        .save_contact(contact_for_identity(&bob, now + 2))
        .await
        .expect("save contact");
    source_storage
        .save_message(backup_test_message(
            &message_id,
            &alice.user_id,
            &bob.user_id,
            ciphertext.clone(),
            now + 3,
        ))
        .await
        .expect("save message");
    source_storage
        .save_message_receipt_event(StoredMessageReceiptEvent {
            event_message_id: receipt_event_id.clone(),
            receipt_kind: StoredMessageReceiptKind::Delivered,
            target_message_ids: vec![message_id.clone()],
            read_up_to_message_id: None,
            read_up_to_created_at: None,
            receipt_at: Timestamp(now + 4),
            sender: bob.user_id.clone(),
            recipient: alice.user_id.clone(),
        })
        .await
        .expect("save receipt event");

    let backup = sdk
        .export_backup(
            &source_database_path,
            passphrase.clone(),
            BackupExportOptions {
                include_messages: true,
                include_media: false,
                media_base_directory: None,
            },
            now + 5,
        )
        .await
        .expect("export backup");
    let summary = sdk
        .import_backup(
            &target_database_path,
            backup.bytes,
            passphrase,
            now + 6,
            None,
        )
        .await
        .expect("import backup");

    let target_storage = SqliteStorage::connect(&target_database_path)
        .await
        .expect("connect target");
    let restored_message = target_storage
        .get_message(&message_id)
        .await
        .expect("message lookup")
        .expect("message restored");
    let receipt_status = target_storage
        .get_message_receipt_status(&message_id)
        .await
        .expect("receipt status")
        .expect("receipt restored");
    assert_eq!(summary.contacts_count, 1);
    assert_eq!(summary.messages_count, 1);
    assert_eq!(restored_message.ciphertext, ciphertext);
    assert_eq!(receipt_status.delivered_at, Some(Timestamp(now + 4)));
    assert_eq!(
        receipt_status.delivered_event_message_id,
        Some(receipt_event_id)
    );

    let _ = std::fs::remove_file(source_database_path);
    let _ = std::fs::remove_file(target_database_path);
}

#[tokio::test]
async fn backup_with_messages_without_media_restores_message_side_state() {
    let sdk = HognetSdk::new();
    let source_database_path = temp_database_path("backup-side-state-source");
    let target_database_path = temp_database_path("backup-side-state-target");
    let passphrase = "correct horse battery staple".to_owned();
    let now = test_now_millis();
    sdk.create_identity(
        &source_database_path,
        "alice".to_owned(),
        passphrase.clone(),
        1,
    )
    .await
    .expect("create identity");
    let alice = sdk
        .load_identity(&source_database_path, passphrase.clone())
        .await
        .expect("load identity");
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(now + 1));
    let visible_message_id = MessageId("message:backup-side-visible".to_owned());
    let deleted_message_id = MessageId("message:backup-side-deleted".to_owned());
    let hidden_message_id = MessageId("message:backup-side-hidden".to_owned());
    let file_message_id = MessageId("message:backup-side-file".to_owned());
    let transfer_id = FileTransferId("transfer:backup-side-file".to_owned());
    let file_id = FileId("file:backup-side-voice".to_owned());

    let source_storage = SqliteStorage::connect(&source_database_path)
        .await
        .expect("connect source");
    source_storage
        .save_contact(contact_for_identity(&bob, now + 2))
        .await
        .expect("save contact");
    for (message_id, text, created_at) in [
        (&visible_message_id, "original visible", now + 3),
        (&deleted_message_id, "delete me", now + 4),
        (&hidden_message_id, "hide me", now + 5),
        (&file_message_id, "voice note", now + 6),
    ] {
        source_storage
            .save_message(backup_test_message(
                message_id,
                &alice.user_id,
                &bob.user_id,
                text.as_bytes().to_vec(),
                created_at,
            ))
            .await
            .expect("save message");
    }
    source_storage
        .save_message_reaction_event(StoredReactionEvent {
            event_message_id: MessageId("message:backup-side-reaction".to_owned()),
            target_message_id: visible_message_id.clone(),
            reactor_user_id: bob.user_id.clone(),
            reaction_key: Some("heart".to_owned()),
            reacted_at: Timestamp(now + 7),
            sender: bob.user_id.clone(),
            recipient: alice.user_id.clone(),
        })
        .await
        .expect("save reaction event");
    source_storage
        .save_message_edit_event(StoredMessageEditEvent {
            event_message_id: MessageId("message:backup-side-edit".to_owned()),
            target_message_id: visible_message_id.clone(),
            editor_user_id: alice.user_id.clone(),
            edit_kind: StoredMessageEditKind::Text,
            edited_text: Some("edited visible".to_owned()),
            edited_caption: None,
            edited_at: Timestamp(now + 8),
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
        })
        .await
        .expect("save edit event");
    source_storage
        .save_message_delete_event(StoredMessageDeleteEvent {
            event_message_id: MessageId("message:backup-side-delete".to_owned()),
            target_message_id: deleted_message_id.clone(),
            deleter_user_id: alice.user_id.clone(),
            deleted_at: Timestamp(now + 9),
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
        })
        .await
        .expect("save delete event");
    source_storage
        .hide_message_locally(&hidden_message_id, Timestamp(now + 10), "delete_for_me")
        .await
        .expect("hide message locally");
    source_storage
        .mark_conversation_read(&bob.user_id, Timestamp(now + 11))
        .await
        .expect("mark read");
    source_storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: transfer_id.clone(),
            message_id: file_message_id.clone(),
            sender: bob.user_id.clone(),
            recipient: alice.user_id.clone(),
            direction: FileTransferDirection::Incoming,
            status: FileTransferStatus::StoredLocal,
            presentation: "voice".to_owned(),
            caption: Some("voice backup".to_owned()),
            total_size: 12,
            created_at: Timestamp(now + 6),
            ready_at: Some(Timestamp(now + 12)),
            expires_at: Some(Timestamp(now + 3_600_000)),
            relay_targets_json: Some(r#"[{"relay_id":"relay:backup"}]"#.to_owned()),
        })
        .await
        .expect("save file transfer");
    source_storage
        .save_file_item(StoredFileItem {
            file_id: file_id.clone(),
            transfer_id: transfer_id.clone(),
            file_name: "clip.ogg".to_owned(),
            mime_type: "audio/ogg".to_owned(),
            presentation: "voice".to_owned(),
            size: 12,
            file_hash: vec![1, 2, 3, 4],
            local_path: Some("/tmp/hognet/clip.ogg".to_owned()),
            status: FileItemStatus::StoredLocal,
            file_key: Some(vec![9, 8, 7]),
        })
        .await
        .expect("save file item");
    source_storage
        .save_voice_message_metadata(StoredVoiceMessageMetadata {
            file_id: file_id.clone(),
            duration_millis: 1_500,
            waveform: vec![1, 3, 5, 7],
        })
        .await
        .expect("save voice metadata");
    source_storage
        .save_file_chunk(StoredFileChunk {
            file_id: file_id.clone(),
            chunk_index: 0,
            blob_id: BlobId("blob:backup-side-voice-0".to_owned()),
            relay_id: Some(RelayId("relay:backup".to_owned())),
            size: 12,
            plaintext_hash: vec![1; 32],
            ciphertext_hash: vec![2; 32],
            status: FileChunkStatus::Downloaded,
            nonce: Some(vec![3; 24]),
        })
        .await
        .expect("save file chunk");

    let backup = sdk
        .export_backup(
            &source_database_path,
            passphrase.clone(),
            BackupExportOptions {
                include_messages: true,
                include_media: false,
                media_base_directory: None,
            },
            now + 13,
        )
        .await
        .expect("export backup");
    sdk.import_backup(
        &target_database_path,
        backup.bytes,
        passphrase,
        now + 14,
        None,
    )
    .await
    .expect("import backup");

    let restored_messages = sdk
        .list_chat_messages(
            &target_database_path,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
        )
        .await
        .expect("list restored messages");
    let visible_summary = restored_messages
        .iter()
        .find(|summary| summary.message_id == visible_message_id.0)
        .expect("visible message restored");
    assert_eq!(visible_summary.text, "edited visible");
    assert!(visible_summary.is_edited);
    assert_eq!(visible_summary.edited_at_millis, Some(now + 8));
    assert_eq!(visible_summary.reactions.len(), 1);
    assert_eq!(visible_summary.reactions[0].reaction_key, "heart");
    assert_eq!(visible_summary.reactions[0].emoji, "❤️");
    assert_eq!(visible_summary.reactions[0].count, 1);
    assert_eq!(
        visible_summary.reactions[0].user_ids,
        vec![bob.user_id.0.clone()]
    );
    assert!(
        restored_messages
            .iter()
            .all(|summary| summary.message_id != deleted_message_id.0)
    );
    assert!(
        restored_messages
            .iter()
            .all(|summary| summary.message_id != hidden_message_id.0)
    );

    let restored_transfer = sdk
        .get_file_transfer(&target_database_path, transfer_id.0.clone())
        .await
        .expect("restored file transfer");
    assert_eq!(restored_transfer.status, "ready");
    assert_eq!(restored_transfer.files.len(), 1);
    assert_eq!(restored_transfer.files[0].status, "ready");
    assert_eq!(restored_transfer.files[0].local_path, None);
    assert_eq!(
        restored_transfer.files[0].voice_duration_millis,
        Some(1_500)
    );
    assert_eq!(
        restored_transfer.files[0].voice_waveform,
        Some(vec![1, 3, 5, 7])
    );

    let target_storage = SqliteStorage::connect(&target_database_path)
        .await
        .expect("connect target");
    let restored_deleted_message = target_storage
        .get_message(&deleted_message_id)
        .await
        .expect("deleted message lookup")
        .expect("deleted message restored");
    assert!(restored_deleted_message.is_deleted);
    assert_eq!(
        restored_deleted_message.deleted_at,
        Some(Timestamp(now + 9))
    );
    assert_eq!(
        restored_deleted_message.delete_event_message_id,
        Some(MessageId("message:backup-side-delete".to_owned()))
    );
    assert_eq!(
        target_storage
            .list_all_message_delete_events()
            .await
            .expect("list delete events")
            .len(),
        1
    );
    assert!(
        target_storage
            .is_message_locally_hidden(&hidden_message_id)
            .await
            .expect("hidden state")
    );
    assert_eq!(
        target_storage
            .list_all_local_hidden_messages()
            .await
            .expect("list hidden messages"),
        vec![hognet_storage::StoredLocalHiddenMessage {
            message_id: hidden_message_id,
            hidden_at: Timestamp(now + 10),
            reason: "delete_for_me".to_owned(),
        }]
    );
    assert_eq!(
        target_storage
            .list_all_conversation_read_states()
            .await
            .expect("list read states"),
        vec![hognet_storage::StoredConversationReadState {
            contact_user_id: bob.user_id.clone(),
            last_read_at: Timestamp(now + 11),
        }]
    );
    assert_eq!(
        target_storage
            .list_file_chunks(&file_id)
            .await
            .expect("list file chunks")
            .len(),
        1
    );
    assert_eq!(
        target_storage
            .get_voice_message_metadata(&file_id)
            .await
            .expect("voice metadata"),
        Some(StoredVoiceMessageMetadata {
            file_id,
            duration_millis: 1_500,
            waveform: vec![1, 3, 5, 7],
        })
    );

    let _ = std::fs::remove_file(source_database_path);
    let _ = std::fs::remove_file(target_database_path);
}

#[tokio::test]
async fn backup_with_media_restores_local_files_to_restore_directory() {
    let sdk = HognetSdk::new();
    let source_database_path = temp_database_path("backup-media-source");
    let target_database_path = temp_database_path("backup-media-target");
    let source_media_dir = temp_file_path("backup-media-source-dir", "media");
    let restore_media_dir = temp_file_path("backup-media-restore-dir", "media");
    std::fs::create_dir_all(&source_media_dir).expect("create source dir");
    std::fs::create_dir_all(&restore_media_dir).expect("create restore dir");
    let source_file_path = format!("{source_media_dir}/photo.jpg");
    let media_bytes = b"image-bytes".to_vec();
    std::fs::write(&source_file_path, &media_bytes).expect("write media");

    let passphrase = "correct horse battery staple".to_owned();
    let now = test_now_millis();
    sdk.create_identity(
        &source_database_path,
        "alice".to_owned(),
        passphrase.clone(),
        1,
    )
    .await
    .expect("create identity");
    let alice = sdk
        .load_identity(&source_database_path, passphrase.clone())
        .await
        .expect("load identity");
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(now + 1));
    let message_id = MessageId("message:backup-media".to_owned());
    let transfer_id = FileTransferId("transfer:backup-media".to_owned());
    let file_id = FileId("file:backup-media".to_owned());

    let source_storage = SqliteStorage::connect(&source_database_path)
        .await
        .expect("connect source");
    source_storage
        .save_contact(contact_for_identity(&bob, now + 2))
        .await
        .expect("save contact");
    source_storage
        .save_message(backup_test_message(
            &message_id,
            &alice.user_id,
            &bob.user_id,
            b"photo".to_vec(),
            now + 3,
        ))
        .await
        .expect("save message");
    source_storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: transfer_id.clone(),
            message_id,
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::StoredLocal,
            presentation: "file".to_owned(),
            caption: None,
            total_size: media_bytes.len() as u64,
            created_at: Timestamp(now + 4),
            ready_at: Some(Timestamp(now + 5)),
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save transfer");
    source_storage
        .save_file_item(StoredFileItem {
            file_id: file_id.clone(),
            transfer_id: transfer_id.clone(),
            file_name: "photo.jpg".to_owned(),
            mime_type: "image/jpeg".to_owned(),
            presentation: "photo".to_owned(),
            size: media_bytes.len() as u64,
            file_hash: Sha256::digest(&media_bytes).to_vec(),
            local_path: Some(source_file_path),
            status: FileItemStatus::StoredLocal,
            file_key: None,
        })
        .await
        .expect("save item");

    let backup = sdk
        .export_backup(
            &source_database_path,
            passphrase.clone(),
            BackupExportOptions {
                include_messages: true,
                include_media: true,
                media_base_directory: None,
            },
            now + 6,
        )
        .await
        .expect("export backup");
    let missing_directory_err = sdk
        .import_backup(
            &target_database_path,
            backup.bytes.clone(),
            passphrase.clone(),
            now + 7,
            None,
        )
        .await
        .expect_err("media restore directory required");
    assert_eq!(missing_directory_err, HognetSdkError::InvalidBackup);

    let summary = sdk
        .import_backup(
            &target_database_path,
            backup.bytes,
            passphrase,
            now + 8,
            Some(restore_media_dir.clone()),
        )
        .await
        .expect("import backup");

    let target_storage = SqliteStorage::connect(&target_database_path)
        .await
        .expect("connect target");
    let restored_transfer = target_storage
        .get_file_transfer(&transfer_id)
        .await
        .expect("get transfer")
        .expect("transfer restored");
    let restored_files = target_storage
        .list_file_items(&transfer_id)
        .await
        .expect("list restored files");
    let restored_file = restored_files
        .iter()
        .find(|item| item.file_id == file_id)
        .expect("file item restored");
    let restored_path = restored_file.local_path.as_ref().expect("local path");

    assert_eq!(summary.media_files_count, 1);
    assert_eq!(restored_transfer.status, FileTransferStatus::StoredLocal);
    assert_eq!(restored_file.status, FileItemStatus::StoredLocal);
    assert!(restored_path.starts_with(&restore_media_dir));
    assert_eq!(
        std::fs::read(restored_path).expect("read restored media"),
        media_bytes
    );

    let _ = std::fs::remove_file(source_database_path);
    let _ = std::fs::remove_file(target_database_path);
    let _ = std::fs::remove_dir_all(source_media_dir);
    let _ = std::fs::remove_dir_all(restore_media_dir);
}

#[tokio::test]
async fn backup_with_media_rejects_export_when_stored_hash_mismatches_local_file() {
    let sdk = HognetSdk::new();
    let source_database_path = temp_database_path("backup-media-export-hash-mismatch-source");
    let source_media_dir = temp_file_path("backup-media-export-hash-mismatch-dir", "media");
    std::fs::create_dir_all(&source_media_dir).expect("create source media dir");
    let source_file_path = format!("{source_media_dir}/photo.jpg");
    let media_bytes = b"image-bytes".to_vec();
    std::fs::write(&source_file_path, &media_bytes).expect("write media");

    let passphrase = "correct horse battery staple".to_owned();
    let now = test_now_millis();
    sdk.create_identity(
        &source_database_path,
        "alice".to_owned(),
        passphrase.clone(),
        now,
    )
    .await
    .expect("create identity");
    let alice = sdk
        .load_identity(&source_database_path, passphrase.clone())
        .await
        .expect("load identity");
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(now + 1));
    let message_id = MessageId("message:backup-media-export-hash-mismatch".to_owned());
    let transfer_id = FileTransferId("transfer:backup-media-export-hash-mismatch".to_owned());
    let file_id = FileId("file:backup-media-export-hash-mismatch".to_owned());

    let source_storage = SqliteStorage::connect(&source_database_path)
        .await
        .expect("connect source");
    source_storage
        .save_contact(contact_for_identity(&bob, now + 2))
        .await
        .expect("save contact");
    source_storage
        .save_message(backup_test_message(
            &message_id,
            &alice.user_id,
            &bob.user_id,
            b"photo".to_vec(),
            now + 3,
        ))
        .await
        .expect("save message");
    source_storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: transfer_id.clone(),
            message_id,
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::StoredLocal,
            presentation: "file".to_owned(),
            caption: None,
            total_size: media_bytes.len() as u64,
            created_at: Timestamp(now + 4),
            ready_at: Some(Timestamp(now + 5)),
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save transfer");
    source_storage
        .save_file_item(StoredFileItem {
            file_id,
            transfer_id,
            file_name: "photo.jpg".to_owned(),
            mime_type: "image/jpeg".to_owned(),
            presentation: "photo".to_owned(),
            size: media_bytes.len() as u64,
            file_hash: vec![0; 32],
            local_path: Some(source_file_path),
            status: FileItemStatus::StoredLocal,
            file_key: None,
        })
        .await
        .expect("save item");

    let err = sdk
        .export_backup(
            &source_database_path,
            passphrase,
            BackupExportOptions {
                include_messages: true,
                include_media: true,
                media_base_directory: None,
            },
            now + 6,
        )
        .await
        .expect_err("export should reject media hash mismatch");

    assert_eq!(err, HognetSdkError::InvalidBackup);

    let _ = std::fs::remove_file(source_database_path);
    let _ = std::fs::remove_dir_all(source_media_dir);
}

#[cfg(unix)]
#[tokio::test]
async fn backup_with_media_rejects_preexisting_restore_symlink_without_overwriting_target() {
    let fixture = export_backup_with_stored_media(
        "backup-media-symlink",
        vec![("photo.jpg", "image/jpeg", "photo", b"image-bytes".to_vec())],
    )
    .await;
    let sdk = HognetSdk::new();
    let target_database_path = temp_database_path("backup-media-symlink-target");
    let restore_media_dir = temp_file_path("backup-media-symlink-restore-dir", "media");
    std::fs::create_dir_all(&restore_media_dir).expect("create restore dir");
    let outside_path = temp_file_path("backup-media-symlink-outside", "outside.bin");
    std::fs::write(&outside_path, b"outside-before").expect("write outside target");

    let payload = decrypt_payload(&fixture.backup_bytes, &fixture.passphrase)
        .expect("decrypt exported backup payload");
    let restore_entry_path = std::path::Path::new(&restore_media_dir)
        .join(&payload.media.first().expect("media entry").relative_path);
    std::os::unix::fs::symlink(&outside_path, &restore_entry_path).expect("create restore symlink");

    let err = sdk
        .import_backup(
            &target_database_path,
            fixture.backup_bytes,
            fixture.passphrase,
            test_now_millis(),
            Some(restore_media_dir.clone()),
        )
        .await
        .expect_err("restore should reject preexisting symlink");

    assert_eq!(err, HognetSdkError::InvalidBackup);
    assert_eq!(
        std::fs::read(&outside_path).expect("read outside target"),
        b"outside-before"
    );

    let _ = std::fs::remove_file(fixture.source_database_path);
    let _ = std::fs::remove_file(target_database_path);
    let _ = std::fs::remove_dir_all(fixture.source_media_dir);
    let _ = std::fs::remove_dir_all(restore_media_dir);
    let _ = std::fs::remove_file(outside_path);
}

#[tokio::test]
async fn backup_with_media_rejects_unmatched_media_before_writing() {
    let fixture = export_backup_with_stored_media(
        "backup-media-unmatched",
        vec![("photo.jpg", "image/jpeg", "photo", b"image-bytes".to_vec())],
    )
    .await;
    let sdk = HognetSdk::new();
    let target_database_path = temp_database_path("backup-media-unmatched-target");
    let restore_media_dir = temp_file_path("backup-media-unmatched-restore-dir", "media");
    std::fs::create_dir_all(&restore_media_dir).expect("create restore dir");
    let mut payload = decrypt_payload(&fixture.backup_bytes, &fixture.passphrase)
        .expect("decrypt exported backup payload");
    let extra_bytes = b"extra-media".to_vec();
    payload.media.push(BackupMediaFileV1 {
        file_id: "file:backup-media-unmatched:extra".to_owned(),
        relative_path: "extra.bin".to_owned(),
        sha256: Sha256::digest(&extra_bytes).to_vec(),
        bytes: extra_bytes,
    });
    let invalid_backup =
        encrypt_payload(&payload, &fixture.passphrase).expect("encrypt invalid backup");

    let err = sdk
        .import_backup(
            &target_database_path,
            invalid_backup,
            fixture.passphrase,
            test_now_millis(),
            Some(restore_media_dir.clone()),
        )
        .await
        .expect_err("restore should reject unmatched media");

    assert_eq!(err, HognetSdkError::InvalidBackup);
    assert!(
        std::fs::read_dir(&restore_media_dir)
            .expect("read restore dir")
            .next()
            .is_none()
    );

    let _ = std::fs::remove_file(fixture.source_database_path);
    let _ = std::fs::remove_file(target_database_path);
    let _ = std::fs::remove_dir_all(fixture.source_media_dir);
    let _ = std::fs::remove_dir_all(restore_media_dir);
}

#[tokio::test]
async fn backup_with_media_rejects_file_item_hash_mismatch_before_writing() {
    let fixture = export_backup_with_stored_media(
        "backup-media-hash-mismatch",
        vec![("photo.jpg", "image/jpeg", "photo", b"image-bytes".to_vec())],
    )
    .await;
    let sdk = HognetSdk::new();
    let target_database_path = temp_database_path("backup-media-hash-mismatch-target");
    let restore_media_dir = temp_file_path("backup-media-hash-mismatch-restore-dir", "media");
    std::fs::create_dir_all(&restore_media_dir).expect("create restore dir");
    let mut payload = decrypt_payload(&fixture.backup_bytes, &fixture.passphrase)
        .expect("decrypt exported backup payload");
    payload
        .messages
        .as_mut()
        .expect("messages")
        .file_items
        .first_mut()
        .expect("file item")
        .file_hash = vec![0; 32];
    let invalid_backup =
        encrypt_payload(&payload, &fixture.passphrase).expect("encrypt invalid backup");

    let err = sdk
        .import_backup(
            &target_database_path,
            invalid_backup,
            fixture.passphrase,
            test_now_millis(),
            Some(restore_media_dir.clone()),
        )
        .await
        .expect_err("restore should reject mismatched file hash");

    assert_eq!(err, HognetSdkError::InvalidBackup);
    assert!(
        std::fs::read_dir(&restore_media_dir)
            .expect("read restore dir")
            .next()
            .is_none()
    );

    let _ = std::fs::remove_file(fixture.source_database_path);
    let _ = std::fs::remove_file(target_database_path);
    let _ = std::fs::remove_dir_all(fixture.source_media_dir);
    let _ = std::fs::remove_dir_all(restore_media_dir);
}

#[tokio::test]
async fn backup_with_media_downgrades_transfer_when_one_stored_local_item_is_missing() {
    let fixture = export_backup_with_stored_media(
        "backup-media-missing-item",
        vec![
            ("photo-a.jpg", "image/jpeg", "photo", b"image-a".to_vec()),
            ("photo-b.jpg", "image/jpeg", "photo", b"image-b".to_vec()),
        ],
    )
    .await;
    let sdk = HognetSdk::new();
    let target_database_path = temp_database_path("backup-media-missing-item-target");
    let restore_media_dir = temp_file_path("backup-media-missing-item-restore-dir", "media");
    let mut payload = decrypt_payload(&fixture.backup_bytes, &fixture.passphrase)
        .expect("decrypt exported backup payload");
    let missing_file_id = fixture.file_ids[1].clone();
    payload
        .media
        .retain(|file| file.file_id != missing_file_id.0);
    let partial_backup =
        encrypt_payload(&payload, &fixture.passphrase).expect("encrypt partial backup");

    let summary = sdk
        .import_backup(
            &target_database_path,
            partial_backup,
            fixture.passphrase,
            test_now_millis(),
            Some(restore_media_dir.clone()),
        )
        .await
        .expect("restore partial media backup");

    let target_storage = SqliteStorage::connect(&target_database_path)
        .await
        .expect("connect target");
    let restored_transfer = target_storage
        .get_file_transfer(&fixture.transfer_id)
        .await
        .expect("get transfer")
        .expect("transfer restored");
    let restored_files = target_storage
        .list_file_items(&fixture.transfer_id)
        .await
        .expect("list files");
    let restored_item = restored_files
        .iter()
        .find(|item| item.file_id == fixture.file_ids[0])
        .expect("restored file item");
    let missing_item = restored_files
        .iter()
        .find(|item| item.file_id == missing_file_id)
        .expect("missing file item");

    assert_eq!(summary.media_files_count, 1);
    assert_eq!(restored_transfer.status, FileTransferStatus::Ready);
    assert_eq!(restored_item.status, FileItemStatus::StoredLocal);
    assert_eq!(missing_item.status, FileItemStatus::Ready);
    assert!(missing_item.local_path.is_none());

    let _ = std::fs::remove_file(fixture.source_database_path);
    let _ = std::fs::remove_file(target_database_path);
    let _ = std::fs::remove_dir_all(fixture.source_media_dir);
    let _ = std::fs::remove_dir_all(restore_media_dir);
}

#[tokio::test]
async fn backup_with_media_cleans_up_restored_file_when_message_restore_fails() {
    let fixture = export_backup_with_stored_media(
        "backup-media-cleanup-on-message-failure",
        vec![("photo.jpg", "image/jpeg", "photo", b"image-bytes".to_vec())],
    )
    .await;
    let sdk = HognetSdk::new();
    let target_database_path = temp_database_path("backup-media-cleanup-target");
    let restore_media_dir = temp_file_path("backup-media-cleanup-restore-dir", "media");
    let mut payload = decrypt_payload(&fixture.backup_bytes, &fixture.passphrase)
        .expect("decrypt exported backup payload");
    let restored_file_path = std::path::Path::new(&restore_media_dir).join(
        payload
            .media
            .first()
            .expect("media entry")
            .relative_path
            .clone(),
    );
    payload
        .messages
        .as_mut()
        .expect("messages")
        .file_transfers
        .first_mut()
        .expect("file transfer")
        .total_size = i64::MAX as u64 + 1;
    let invalid_backup =
        encrypt_payload(&payload, &fixture.passphrase).expect("encrypt invalid backup");

    let err = sdk
        .import_backup(
            &target_database_path,
            invalid_backup,
            fixture.passphrase,
            test_now_millis(),
            Some(restore_media_dir.clone()),
        )
        .await
        .expect_err("message restore should fail after media write");

    assert!(matches!(err, HognetSdkError::Storage(_)));
    assert!(
        !restored_file_path.exists(),
        "restored media should be removed after failed message restore"
    );

    let _ = std::fs::remove_file(fixture.source_database_path);
    let _ = std::fs::remove_file(target_database_path);
    let _ = std::fs::remove_dir_all(fixture.source_media_dir);
    let _ = std::fs::remove_dir_all(restore_media_dir);
}

#[tokio::test]
async fn backup_import_failure_during_message_restore_keeps_target_retryable() {
    let fixture = export_backup_with_stored_media(
        "backup-message-restore-retryable",
        vec![("photo.jpg", "image/jpeg", "photo", b"image-bytes".to_vec())],
    )
    .await;
    let sdk = HognetSdk::new();
    let target_database_path = temp_database_path("backup-message-restore-retryable-target");
    let restore_media_dir = temp_file_path("backup-message-restore-retryable-dir", "media");
    let mut payload = decrypt_payload(&fixture.backup_bytes, &fixture.passphrase)
        .expect("decrypt exported backup payload");
    let restored_file_path = std::path::Path::new(&restore_media_dir).join(
        payload
            .media
            .first()
            .expect("media entry")
            .relative_path
            .clone(),
    );
    payload
        .messages
        .as_mut()
        .expect("messages")
        .file_transfers
        .first_mut()
        .expect("file transfer")
        .total_size = i64::MAX as u64 + 1;
    let invalid_backup =
        encrypt_payload(&payload, &fixture.passphrase).expect("encrypt invalid backup");

    let err = sdk
        .import_backup(
            &target_database_path,
            invalid_backup,
            fixture.passphrase.clone(),
            test_now_millis(),
            Some(restore_media_dir.clone()),
        )
        .await
        .expect_err("message restore should fail");

    assert!(matches!(err, HognetSdkError::Storage(_)));
    assert!(
        !restored_file_path.exists(),
        "restored media should be removed after failed message restore"
    );

    let summary = sdk
        .import_backup(
            &target_database_path,
            fixture.backup_bytes,
            fixture.passphrase,
            test_now_millis(),
            Some(restore_media_dir.clone()),
        )
        .await
        .expect("valid backup should import after failed retry");

    assert_eq!(summary.media_files_count, 1);

    let _ = std::fs::remove_file(fixture.source_database_path);
    let _ = std::fs::remove_file(target_database_path);
    let _ = std::fs::remove_dir_all(fixture.source_media_dir);
    let _ = std::fs::remove_dir_all(restore_media_dir);
}

#[tokio::test]
async fn backup_with_media_cleans_up_restored_file_when_core_restore_fails() {
    let fixture = export_backup_with_stored_media(
        "backup-media-cleanup-on-core-failure",
        vec![("photo.jpg", "image/jpeg", "photo", b"image-bytes".to_vec())],
    )
    .await;
    let sdk = HognetSdk::new();
    let target_database_path = temp_database_path("backup-media-cleanup-core-target");
    let restore_media_dir = temp_file_path("backup-media-cleanup-core-restore-dir", "media");
    let mut payload = decrypt_payload(&fixture.backup_bytes, &fixture.passphrase)
        .expect("decrypt exported backup payload");
    let restored_file_path = std::path::Path::new(&restore_media_dir).join(
        payload
            .media
            .first()
            .expect("media entry")
            .relative_path
            .clone(),
    );
    payload.core.local_profile = Some(StoredLocalProfile {
        local_user_id: payload.manifest.user_id.clone(),
        profile_version: u64::MAX,
        display_name: payload.manifest.display_name.clone(),
        avatar_hash: None,
        avatar_mime_type: None,
        avatar_bytes: None,
        avatar_width: None,
        avatar_height: None,
        updated_at: Timestamp(test_now_millis()),
    });
    let invalid_backup =
        encrypt_payload(&payload, &fixture.passphrase).expect("encrypt invalid backup");

    let err = sdk
        .import_backup(
            &target_database_path,
            invalid_backup,
            fixture.passphrase,
            test_now_millis(),
            Some(restore_media_dir.clone()),
        )
        .await
        .expect_err("core restore should fail after media write");

    assert!(matches!(err, HognetSdkError::Storage(_)));
    assert!(
        !restored_file_path.exists(),
        "restored media should be removed after failed core restore"
    );
    let target_storage = SqliteStorage::connect(&target_database_path)
        .await
        .expect("connect target storage");
    assert!(
        target_storage
            .load_identity_vault()
            .await
            .expect("load target vault")
            .is_none()
    );

    let _ = std::fs::remove_file(fixture.source_database_path);
    let _ = std::fs::remove_file(target_database_path);
    let _ = std::fs::remove_dir_all(fixture.source_media_dir);
    let _ = std::fs::remove_dir_all(restore_media_dir);
}

#[tokio::test]
async fn backup_with_media_downgrades_empty_stored_local_transfer_to_ready() {
    let fixture = export_backup_with_stored_media(
        "backup-media-empty-transfer",
        vec![("photo.jpg", "image/jpeg", "photo", b"image-bytes".to_vec())],
    )
    .await;
    let sdk = HognetSdk::new();
    let target_database_path = temp_database_path("backup-media-empty-transfer-target");
    let restore_media_dir = temp_file_path("backup-media-empty-transfer-restore-dir", "media");
    let mut payload = decrypt_payload(&fixture.backup_bytes, &fixture.passphrase)
        .expect("decrypt exported backup payload");
    payload.media.clear();
    payload
        .messages
        .as_mut()
        .expect("messages")
        .file_items
        .retain(|item| item.transfer_id != fixture.transfer_id);
    let backup = encrypt_payload(&payload, &fixture.passphrase).expect("encrypt backup");

    sdk.import_backup(
        &target_database_path,
        backup,
        fixture.passphrase,
        test_now_millis(),
        Some(restore_media_dir.clone()),
    )
    .await
    .expect("restore backup with empty stored local transfer");

    let target_storage = SqliteStorage::connect(&target_database_path)
        .await
        .expect("connect target");
    let restored_transfer = target_storage
        .get_file_transfer(&fixture.transfer_id)
        .await
        .expect("get transfer")
        .expect("transfer restored");

    assert_eq!(restored_transfer.status, FileTransferStatus::Ready);

    let _ = std::fs::remove_file(fixture.source_database_path);
    let _ = std::fs::remove_file(target_database_path);
    let _ = std::fs::remove_dir_all(fixture.source_media_dir);
    let _ = std::fs::remove_dir_all(restore_media_dir);
}

#[tokio::test]
async fn backup_import_rejects_non_empty_target_without_identity_vault() {
    let sdk = HognetSdk::new();
    let source_database_path = temp_database_path("backup-non-empty-source");
    let target_database_path = temp_database_path("backup-non-empty-target");
    let passphrase = "correct horse battery staple".to_owned();
    let now = test_now_millis();
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(now));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(now + 1));

    let source_storage = SqliteStorage::connect(&source_database_path)
        .await
        .expect("connect source storage");
    source_storage
        .save_identity_vault(
            alice
                .export_encrypted(&passphrase)
                .expect("export identity"),
            now,
        )
        .await
        .expect("save source identity");

    let target_storage = SqliteStorage::connect(&target_database_path)
        .await
        .expect("connect target storage");
    target_storage
        .save_contact(contact_for_identity(&bob, now + 2))
        .await
        .expect("save orphan contact");

    let backup = sdk
        .export_backup(
            &source_database_path,
            passphrase.clone(),
            BackupExportOptions {
                include_messages: false,
                include_media: false,
                media_base_directory: None,
            },
            now + 3,
        )
        .await
        .expect("export backup");

    let err = sdk
        .import_backup(
            &target_database_path,
            backup.bytes,
            passphrase,
            now + 4,
            None,
        )
        .await
        .expect_err("non-empty target rejected");

    assert_eq!(err, HognetSdkError::IdentityAlreadyExists);
    assert!(
        target_storage
            .load_identity_vault()
            .await
            .expect("load target vault")
            .is_none()
    );

    let _ = std::fs::remove_file(source_database_path);
    let _ = std::fs::remove_file(target_database_path);
}

#[tokio::test]
async fn backup_import_rejects_core_for_different_local_user_without_partial_restore() {
    let sdk = HognetSdk::new();
    let source_database_path = temp_database_path("backup-invalid-core-source");
    let target_database_path = temp_database_path("backup-invalid-core-target");
    let passphrase = "correct horse battery staple".to_owned();
    let now = test_now_millis();
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(now));
    let mallory = LocalIdentity::generate("mallory".to_owned(), Timestamp(now + 1));

    let source_storage = SqliteStorage::connect(&source_database_path)
        .await
        .expect("connect source storage");
    source_storage
        .save_identity_vault(
            alice
                .export_encrypted(&passphrase)
                .expect("export identity"),
            now,
        )
        .await
        .expect("save source identity");

    let backup = sdk
        .export_backup(
            &source_database_path,
            passphrase.clone(),
            BackupExportOptions {
                include_messages: false,
                include_media: false,
                media_base_directory: None,
            },
            now + 2,
        )
        .await
        .expect("export backup");
    let mut payload =
        decrypt_payload(&backup.bytes, &passphrase).expect("decrypt exported backup payload");
    payload.core.local_profile = Some(StoredLocalProfile {
        local_user_id: mallory.user_id,
        profile_version: 1,
        display_name: "mallory profile".to_owned(),
        avatar_hash: None,
        avatar_mime_type: None,
        avatar_bytes: None,
        avatar_width: None,
        avatar_height: None,
        updated_at: Timestamp(now + 3),
    });
    let invalid_backup = encrypt_payload(&payload, &passphrase).expect("encrypt invalid backup");

    let err = sdk
        .import_backup(
            &target_database_path,
            invalid_backup,
            passphrase,
            now + 4,
            None,
        )
        .await
        .expect_err("invalid core rejected");

    assert_eq!(err, HognetSdkError::InvalidBackup);
    let target_storage = SqliteStorage::connect(&target_database_path)
        .await
        .expect("connect target storage");
    assert!(
        target_storage
            .load_identity_vault()
            .await
            .expect("load target vault")
            .is_none()
    );

    let _ = std::fs::remove_file(source_database_path);
    let _ = std::fs::remove_file(target_database_path);
}

#[tokio::test]
async fn backup_import_rolls_back_identity_vault_when_core_restore_fails() {
    let sdk = HognetSdk::new();
    let source_database_path = temp_database_path("backup-rollback-source");
    let target_database_path = temp_database_path("backup-rollback-target");
    let passphrase = "correct horse battery staple".to_owned();
    let now = test_now_millis();
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(now));

    let source_storage = SqliteStorage::connect(&source_database_path)
        .await
        .expect("connect source storage");
    source_storage
        .save_identity_vault(
            alice
                .export_encrypted(&passphrase)
                .expect("export identity"),
            now,
        )
        .await
        .expect("save source identity");

    let backup = sdk
        .export_backup(
            &source_database_path,
            passphrase.clone(),
            BackupExportOptions {
                include_messages: false,
                include_media: false,
                media_base_directory: None,
            },
            now + 1,
        )
        .await
        .expect("export backup");
    let mut payload =
        decrypt_payload(&backup.bytes, &passphrase).expect("decrypt exported backup payload");
    payload.core.local_profile = Some(StoredLocalProfile {
        local_user_id: alice.user_id,
        profile_version: u64::MAX,
        display_name: "alice profile".to_owned(),
        avatar_hash: None,
        avatar_mime_type: None,
        avatar_bytes: None,
        avatar_width: None,
        avatar_height: None,
        updated_at: Timestamp(now + 2),
    });
    let invalid_backup = encrypt_payload(&payload, &passphrase).expect("encrypt invalid backup");

    let err = sdk
        .import_backup(
            &target_database_path,
            invalid_backup,
            passphrase,
            now + 3,
            None,
        )
        .await
        .expect_err("core restore failure rejected");

    assert!(matches!(err, HognetSdkError::Storage(_)));
    let target_storage = SqliteStorage::connect(&target_database_path)
        .await
        .expect("connect target storage");
    assert!(
        target_storage
            .load_identity_vault()
            .await
            .expect("load target vault")
            .is_none()
    );

    let _ = std::fs::remove_file(source_database_path);
    let _ = std::fs::remove_file(target_database_path);
}

#[test]
fn backup_container_rejects_unsupported_kdf_params_as_invalid_backup() {
    let bytes = encrypt_payload(
        &test_backup_payload(false, false),
        "correct horse battery staple",
    )
    .expect("encrypt backup payload");
    let mut envelope: BackupEnvelopeV1 =
        serde_json::from_slice(&bytes).expect("deserialize backup envelope");
    envelope.kdf.memory_cost_kib += 1;
    let bytes = serde_json::to_vec(&envelope).expect("serialize backup envelope");

    let err = decrypt_payload(&bytes, "correct horse battery staple")
        .expect_err("unsupported kdf params rejected");

    assert_eq!(err, HognetSdkError::InvalidBackup);
}

#[test]
fn backup_container_rejects_invalid_manifest_invariants_after_decryption() {
    let bytes = encrypt_payload(
        &test_backup_payload(false, true),
        "correct horse battery staple",
    )
    .expect("encrypt backup payload");

    let err = decrypt_payload(&bytes, "correct horse battery staple")
        .expect_err("invalid manifest invariants rejected");

    assert_eq!(err, HognetSdkError::InvalidBackup);
}

fn test_backup_payload(include_messages: bool, include_media: bool) -> BackupPayloadV1 {
    BackupPayloadV1 {
        manifest: BackupManifestV1 {
            version: hognet_sdk::backup::BACKUP_VERSION,
            created_at_millis: 1,
            includes_messages: include_messages,
            includes_media: include_media,
            user_id: UserId("user:test-backup".to_owned()),
            display_name: "kit".to_owned(),
        },
        identity_vault_json: "{}".to_owned(),
        core: BackupCoreV1::default(),
        messages: None,
        media: Vec::new(),
    }
}

#[tokio::test]
async fn sdk_renames_identity_without_changing_key_material() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("rename-identity");
    let created = sdk
        .create_identity(
            &database_path,
            "kit".to_owned(),
            "correct horse battery staple".to_owned(),
            1,
        )
        .await
        .expect("create identity");

    let renamed = sdk
        .rename_identity(
            &database_path,
            "correct horse battery staple".to_owned(),
            "Nikita".to_owned(),
            2,
        )
        .await
        .expect("rename identity");
    let unlocked = sdk
        .unlock_identity(&database_path, "correct horse battery staple".to_owned())
        .await
        .expect("unlock renamed identity");

    assert_eq!(renamed.user_id, created.user_id);
    assert_eq!(renamed.public_key, created.public_key);
    assert_eq!(renamed.display_name, "Nikita");
    assert_eq!(unlocked.display_name, "Nikita");

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_rejects_rename_identity_with_invalid_passphrase() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("rename-identity-invalid-passphrase");
    let created = sdk
        .create_identity(
            &database_path,
            "kit".to_owned(),
            "correct horse battery staple".to_owned(),
            1,
        )
        .await
        .expect("create identity");

    let error = sdk
        .rename_identity(
            &database_path,
            "wrong passphrase".to_owned(),
            "Nikita".to_owned(),
            2,
        )
        .await
        .expect_err("rename should reject invalid passphrase");
    let unlocked = sdk
        .unlock_identity(&database_path, "correct horse battery staple".to_owned())
        .await
        .expect("unlock unchanged identity");

    assert_eq!(error, HognetSdkError::InvalidPassphrase);
    assert_eq!(unlocked.user_id, created.user_id);
    assert_eq!(unlocked.display_name, "kit");

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_resets_local_identity_vault() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("reset");

    sdk.create_identity(
        &database_path,
        "kit".to_owned(),
        "correct horse battery staple".to_owned(),
        1,
    )
    .await
    .expect("create identity");

    assert!(
        sdk.startup_state(&database_path)
            .await
            .expect("startup state")
            .has_identity_vault
    );

    sdk.reset_identity(&database_path)
        .await
        .expect("reset identity");

    assert!(
        !sdk.startup_state(&database_path)
            .await
            .expect("startup state")
            .has_identity_vault
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_bootstrap_state_counts_persisted_contacts_and_relays() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("bootstrap-state");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    storage
        .save_contact(Contact {
            user_id: UserId("user:trusted".to_owned()),
            display_name: "kit".to_owned(),
            public_key: vec![1; 32],
            encryption_public_key: vec![2; 32],
            trusted_at: Timestamp(1),
        })
        .await
        .expect("save contact");
    storage
        .save_relay_descriptor(
            signed_descriptor("relay:a", 2_000, required_capabilities()),
            1,
        )
        .await
        .expect("save relay");

    let state = sdk
        .bootstrap_state(&database_path)
        .await
        .expect("bootstrap state");

    assert_eq!(state.contact_count, 1);
    assert_eq!(state.relay_count, 1);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_lists_persisted_contacts() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("list-contacts");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    storage
        .save_contact(Contact {
            user_id: UserId("user:trusted".to_owned()),
            display_name: "Nikita".to_owned(),
            public_key: vec![1; 32],
            encryption_public_key: vec![2; 32],
            trusted_at: Timestamp(1),
        })
        .await
        .expect("save contact");

    let contacts = sdk
        .list_contacts(&database_path)
        .await
        .expect("list contacts");

    assert_eq!(contacts.len(), 1);
    assert_eq!(contacts[0].user_id, "user:trusted");
    assert_eq!(contacts[0].display_name, "Nikita");
    assert_eq!(contacts[0].public_key, vec![1; 32]);
    assert_eq!(contacts[0].encryption_public_key, vec![2; 32]);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn avatar_update_enqueues_profile_delivery_for_all_contacts() {
    let database_path = temp_database_path("avatar-enqueue-all");
    let identity = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("storage");
    let mut bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(2));
    bob.user_id = UserId("user:bob".to_owned());
    let mut carol = LocalIdentity::generate("Carol".to_owned(), Timestamp(3));
    carol.user_id = UserId("user:carol".to_owned());
    let avatar_bytes = tiny_png_bytes();
    save_contact(&database_path, &bob, 10).await;
    save_contact(&database_path, &carol, 11).await;

    HognetSdk::new()
        .update_avatar_for_identity(
            &database_path,
            &identity,
            AvatarInput {
                mime_type: "image/png".to_owned(),
                bytes: avatar_bytes.clone(),
                width: 1,
                height: 1,
            },
            20,
        )
        .await
        .expect("update avatar");

    let local_profile = storage
        .get_local_profile(&identity.user_id)
        .await
        .expect("get local profile")
        .expect("local profile");
    let expected_avatar_hash = Sha256::digest(&avatar_bytes).to_vec();

    assert_eq!(local_profile.profile_version, 1);
    assert_eq!(local_profile.display_name, identity.display_name);
    assert_eq!(local_profile.avatar_mime_type, Some("image/png".to_owned()));
    assert_eq!(local_profile.avatar_bytes, Some(avatar_bytes));
    assert_eq!(local_profile.avatar_width, Some(1));
    assert_eq!(local_profile.avatar_height, Some(1));
    assert_eq!(local_profile.updated_at, Timestamp(20));
    assert_eq!(local_profile.avatar_hash, Some(expected_avatar_hash));

    let due = storage
        .list_due_profile_update_deliveries(Timestamp(20), 10)
        .await
        .expect("due deliveries");
    assert_eq!(due.len(), 2);
    let due_by_contact = due
        .into_iter()
        .map(|delivery| (delivery.contact_user_id.0.clone(), delivery))
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(
        due_by_contact
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>(),
        ["user:bob".to_owned(), "user:carol".to_owned()]
            .into_iter()
            .collect()
    );

    for contact_user_id in ["user:bob", "user:carol"] {
        let delivery = due_by_contact
            .get(contact_user_id)
            .expect("profile delivery");

        assert_eq!(delivery.profile_version, 1);
        assert_eq!(delivery.avatar_hash, local_profile.avatar_hash);
        assert_eq!(delivery.avatar_ref_json, None);
        assert_eq!(delivery.state, StoredProfileDeliveryState::Pending);
        assert_eq!(delivery.attempt_count, 0);
        assert_eq!(delivery.last_sent_at, None);
        assert_eq!(delivery.next_retry_at, Some(Timestamp(20)));
        assert_eq!(delivery.acked_at, None);
    }
}

#[tokio::test]
async fn avatar_update_rejects_invalid_avatar_inputs() {
    let cases = [
        (
            "empty-bytes",
            AvatarInput {
                mime_type: "image/png".to_owned(),
                bytes: Vec::new(),
                width: 1,
                height: 1,
            },
        ),
        (
            "oversized-bytes",
            AvatarInput {
                mime_type: "image/png".to_owned(),
                bytes: vec![0; MAX_AVATAR_BYTES + 1],
                width: 1,
                height: 1,
            },
        ),
        (
            "zero-width",
            AvatarInput {
                mime_type: "image/png".to_owned(),
                bytes: tiny_png_bytes(),
                width: 0,
                height: 1,
            },
        ),
        (
            "zero-height",
            AvatarInput {
                mime_type: "image/png".to_owned(),
                bytes: tiny_png_bytes(),
                width: 1,
                height: 0,
            },
        ),
        (
            "oversized-width",
            AvatarInput {
                mime_type: "image/png".to_owned(),
                bytes: tiny_png_bytes(),
                width: 513,
                height: 1,
            },
        ),
        (
            "oversized-height",
            AvatarInput {
                mime_type: "image/png".to_owned(),
                bytes: tiny_png_bytes(),
                width: 1,
                height: 513,
            },
        ),
        (
            "unsupported-mime",
            AvatarInput {
                mime_type: "image/gif".to_owned(),
                bytes: tiny_png_bytes(),
                width: 1,
                height: 1,
            },
        ),
    ];

    for (label, avatar) in cases {
        let database_path = temp_database_path(label);
        let identity = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));
        let storage = SqliteStorage::connect(&database_path)
            .await
            .expect("storage");

        let error = HognetSdk::new()
            .update_avatar_for_identity(&database_path, &identity, avatar, 20)
            .await
            .expect_err("avatar input should be rejected");

        assert_eq!(error, HognetSdkError::InvalidAvatarInput);
        assert_eq!(
            storage
                .get_local_profile(&identity.user_id)
                .await
                .expect("get local profile"),
            None
        );

        let _ = std::fs::remove_file(database_path);
    }
}

#[tokio::test]
async fn avatar_update_increments_version_and_resets_delivery() {
    let database_path = temp_database_path("avatar-version-reset");
    let identity = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("storage");
    let mut bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(2));
    bob.user_id = UserId("user:bob".to_owned());
    save_contact(&database_path, &bob, 10).await;

    HognetSdk::new()
        .update_avatar_for_identity(
            &database_path,
            &identity,
            AvatarInput {
                mime_type: "image/png".to_owned(),
                bytes: tiny_png_bytes(),
                width: 1,
                height: 1,
            },
            20,
        )
        .await
        .expect("first avatar update");

    storage
        .upsert_profile_update_delivery(StoredProfileUpdateDelivery {
            contact_user_id: UserId("user:bob".to_owned()),
            profile_version: 1,
            avatar_hash: Some(vec![9; 32]),
            avatar_ref_json: Some(r#"{"old":true}"#.to_owned()),
            state: StoredProfileDeliveryState::Acked,
            attempt_count: 7,
            last_sent_at: Some(Timestamp(30)),
            next_retry_at: None,
            acked_at: Some(Timestamp(40)),
        })
        .await
        .expect("seed existing delivery");

    let updated_avatar_bytes = vec![1, 2, 3, 4];
    HognetSdk::new()
        .update_avatar_for_identity(
            &database_path,
            &identity,
            AvatarInput {
                mime_type: "image/png".to_owned(),
                bytes: updated_avatar_bytes.clone(),
                width: 2,
                height: 2,
            },
            50,
        )
        .await
        .expect("second avatar update");

    let local_profile = storage
        .get_local_profile(&identity.user_id)
        .await
        .expect("get local profile")
        .expect("local profile");
    let expected_avatar_hash = Sha256::digest(&updated_avatar_bytes).to_vec();

    assert_eq!(local_profile.profile_version, 2);
    assert_eq!(local_profile.avatar_hash, Some(expected_avatar_hash));
    assert_eq!(local_profile.avatar_bytes, Some(updated_avatar_bytes));
    assert_eq!(local_profile.avatar_width, Some(2));
    assert_eq!(local_profile.avatar_height, Some(2));
    assert_eq!(local_profile.updated_at, Timestamp(50));

    let due = storage
        .list_due_profile_update_deliveries(Timestamp(50), 10)
        .await
        .expect("due deliveries");
    assert_eq!(due.len(), 1);
    let delivery = &due[0];

    assert_eq!(delivery.contact_user_id, UserId("user:bob".to_owned()));
    assert_eq!(delivery.profile_version, 2);
    assert_eq!(delivery.avatar_hash, local_profile.avatar_hash);
    assert_eq!(delivery.avatar_ref_json, None);
    assert_eq!(delivery.state, StoredProfileDeliveryState::Pending);
    assert_eq!(delivery.attempt_count, 0);
    assert_eq!(delivery.last_sent_at, None);
    assert_eq!(delivery.next_retry_at, Some(Timestamp(50)));
    assert_eq!(delivery.acked_at, None);
}

#[tokio::test]
async fn avatar_updates_serialize_profile_versions() {
    let database_path = temp_database_path("avatar-concurrent-versions");
    let identity = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));
    let mut bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(2));
    bob.user_id = UserId("user:bob".to_owned());
    save_contact(&database_path, &bob, 10).await;

    let first_sdk = HognetSdk::new();
    let second_sdk = HognetSdk::new();
    let first_update = first_sdk.update_avatar_for_identity(
        &database_path,
        &identity,
        AvatarInput {
            mime_type: "image/png".to_owned(),
            bytes: vec![1, 2, 3, 4],
            width: 1,
            height: 1,
        },
        20,
    );
    let second_update = second_sdk.update_avatar_for_identity(
        &database_path,
        &identity,
        AvatarInput {
            mime_type: "image/png".to_owned(),
            bytes: vec![5, 6, 7, 8],
            width: 1,
            height: 1,
        },
        21,
    );

    let (first_result, second_result) = tokio::join!(first_update, second_update);
    first_result.expect("first concurrent avatar update");
    second_result.expect("second concurrent avatar update");

    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("storage");
    let local_profile = storage
        .get_local_profile(&identity.user_id)
        .await
        .expect("get local profile")
        .expect("local profile");

    assert_eq!(local_profile.profile_version, 2);

    let due = storage
        .list_due_profile_update_deliveries(Timestamp(21), 10)
        .await
        .expect("due deliveries");
    assert_eq!(due.len(), 1);
    let delivery = &due[0];

    assert_eq!(delivery.contact_user_id, UserId("user:bob".to_owned()));
    assert_eq!(delivery.profile_version, 2);
    assert_eq!(delivery.avatar_hash, local_profile.avatar_hash);
    assert_eq!(delivery.avatar_ref_json, None);
    assert_eq!(delivery.state, StoredProfileDeliveryState::Pending);
    assert_eq!(delivery.attempt_count, 0);
    assert_eq!(delivery.last_sent_at, None);
    assert!(matches!(
        delivery.next_retry_at,
        Some(Timestamp(20)) | Some(Timestamp(21))
    ));
    assert_eq!(delivery.acked_at, None);
}

#[tokio::test]
async fn profile_delivery_sends_small_event_and_ack_stops_retry() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-profile-delivery");
    let bob_database_path = temp_database_path("bob-profile-delivery");
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(2));

    sdk.add_relay(&alice_database_path, &relay_endpoint, test_now_millis())
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, test_now_millis())
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, 3).await;
    save_contact(&bob_database_path, &alice, 4).await;

    sdk.update_avatar_for_identity(
        &alice_database_path,
        &alice,
        AvatarInput {
            mime_type: "image/png".to_owned(),
            bytes: tiny_png_bytes(),
            width: 1,
            height: 1,
        },
        10,
    )
    .await
    .expect("update avatar");

    sdk.drain_profile_updates_for_identity(&alice_database_path, &alice, 11)
        .await
        .expect("drain profile updates");

    let bob_sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, 12)
        .await
        .expect("bob sync profile");
    assert_eq!(bob_sync.received_messages, 0);
    assert_eq!(bob_sync.acknowledged_messages, 1);

    let alice_sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, 13)
        .await
        .expect("alice sync profile ack");
    assert_eq!(alice_sync.received_messages, 0);
    assert_eq!(alice_sync.acknowledged_messages, 1);

    let storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("alice storage");
    assert!(
        storage
            .contact_presence_summary(&bob.user_id, Timestamp(13))
            .await
            .expect("bob presence summary")
            .is_none(),
        "profile update acknowledgements must not publish sender activity"
    );
    assert!(
        storage
            .list_due_profile_update_deliveries(Timestamp(1_000_000), 10)
            .await
            .expect("due deliveries")
            .is_empty()
    );

    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("bob storage");
    let alice_profile = bob_storage
        .get_contact_profile(&alice.user_id)
        .await
        .expect("get alice profile")
        .expect("alice profile cached");
    assert_eq!(alice_profile.display_name, "Alice");
    assert_eq!(alice_profile.avatar_cache_bytes, Some(tiny_png_bytes()));

    let alice_presence = bob_storage
        .contact_presence_summary(&alice.user_id, Timestamp(12))
        .await
        .expect("get alice presence")
        .expect("alice presence cached");
    assert_eq!(alice_presence.last_seen_at, Some(Timestamp(10)));
    assert_eq!(alice_presence.online_until, None);
}

#[tokio::test]
async fn profile_drain_cancels_fresh_avatar_upload_when_profile_event_fails() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-profile-cancel-after-upload");
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    let storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("connect alice storage");
    storage
        .save_contact(Contact {
            user_id: bob.user_id.clone(),
            display_name: bob.display_name.clone(),
            public_key: bob.public_key.clone(),
            encryption_public_key: vec![1],
            trusted_at: Timestamp(now),
        })
        .await
        .expect("save malformed contact");

    sdk.update_avatar_for_identity(
        &alice_database_path,
        &alice,
        AvatarInput {
            mime_type: "image/png".to_owned(),
            bytes: tiny_png_bytes(),
            width: 1,
            height: 1,
        },
        now + 1,
    )
    .await
    .expect("update avatar");

    sdk.drain_profile_updates_for_identity(&alice_database_path, &alice, now + 2)
        .await
        .expect("drain profile updates");

    let due = storage
        .list_due_profile_update_deliveries(Timestamp(now + 6 * 60 * 60 * 1000 + 2), 10)
        .await
        .expect("due retry");
    assert_eq!(due.len(), 1);
    if let Some(avatar_ref_json) = due[0].avatar_ref_json.as_ref() {
        let avatar_ref: AvatarRef =
            serde_json::from_str(avatar_ref_json).expect("decode avatar ref");
        let download_after_failed_handoff = blob_client::download_chunk_limited(
            &relay_endpoint,
            &bob,
            &avatar_ref.transfer_id,
            &avatar_ref.blob_id,
            avatar_ref.encrypted_size,
            now + 3,
        )
        .await;
        assert!(matches!(
            download_after_failed_handoff,
            Err(HognetSdkError::RelayDeliveryFailed)
        ));
    }

    let _ = std::fs::remove_file(alice_database_path);
}

#[tokio::test]
async fn sdk_lists_contacts_with_unread_conversation_state() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("list-contacts-unread");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    storage
        .save_contact(Contact {
            user_id: UserId("user:friend".to_owned()),
            display_name: "Friend".to_owned(),
            public_key: vec![1; 32],
            encryption_public_key: vec![2; 32],
            trusted_at: Timestamp(1),
        })
        .await
        .expect("save contact");
    storage
        .save_message(hognet_storage::StoredMessage {
            message_id: hognet_types::MessageId("message:inbound".to_owned()),
            sender: UserId("user:friend".to_owned()),
            recipient: UserId("user:self".to_owned()),
            ciphertext: b"hello".to_vec(),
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

    let contacts = sdk
        .list_contacts_for_identity(&database_path, "user:self".to_owned())
        .await
        .expect("list contacts");

    assert_eq!(contacts[0].unread_count, 1);
    assert_eq!(contacts[0].last_message_text, Some("hello".to_owned()));
    assert_eq!(contacts[0].last_message_at_millis, Some(10));
    assert_eq!(
        contacts[0].last_message_id,
        Some("message:inbound".to_owned())
    );

    sdk.mark_conversation_read(&database_path, "user:friend".to_owned(), 10)
        .await
        .expect("mark read");
    let contacts = sdk
        .list_contacts_for_identity(&database_path, "user:self".to_owned())
        .await
        .expect("list contacts after read");
    assert_eq!(contacts[0].unread_count, 0);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn contact_summary_includes_cached_avatar_and_presence() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("contact-summary-profile-presence");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let now = test_now_millis();
    let avatar_hash = Sha256::digest(tiny_png_bytes()).to_vec();
    let avatar_bytes = tiny_png_bytes();

    storage
        .save_contact(Contact {
            user_id: UserId("user:friend".to_owned()),
            display_name: "Friend".to_owned(),
            public_key: vec![1; 32],
            encryption_public_key: vec![2; 32],
            trusted_at: Timestamp(now),
        })
        .await
        .expect("save contact");
    storage
        .save_contact_profile(StoredContactProfile {
            contact_user_id: UserId("user:friend".to_owned()),
            profile_version: 1,
            display_name: "Friend Profile".to_owned(),
            avatar_hash: Some(avatar_hash.clone()),
            avatar_mime_type: Some("image/png".to_owned()),
            avatar_width: Some(1),
            avatar_height: Some(1),
            avatar_ref_json: None,
            avatar_cache_bytes: Some(avatar_bytes.clone()),
            avatar_cached_at: Some(Timestamp(now + 1)),
            updated_at: Timestamp(now + 1),
            source_event_message_id: MessageId("message:profile-source".to_owned()),
        })
        .await
        .expect("save contact profile");
    storage
        .save_contact_presence_device(StoredContactPresenceDevice {
            contact_user_id: UserId("user:friend".to_owned()),
            device_id: DeviceId("device:friend-phone".to_owned()),
            presence_seq: 1,
            last_seen_at: Some(Timestamp(now - 2_000)),
            online_until: Some(Timestamp(now + 3_600_000)),
            updated_at: Timestamp(now + 2),
            source_event_message_id: MessageId("message:presence-phone".to_owned()),
        })
        .await
        .expect("save active presence");
    storage
        .save_contact_presence_device(StoredContactPresenceDevice {
            contact_user_id: UserId("user:friend".to_owned()),
            device_id: DeviceId("device:friend-laptop".to_owned()),
            presence_seq: 1,
            last_seen_at: Some(Timestamp(now - 1_000)),
            online_until: Some(Timestamp(now - 500)),
            updated_at: Timestamp(now + 3),
            source_event_message_id: MessageId("message:presence-laptop".to_owned()),
        })
        .await
        .expect("save expired presence");

    let contacts = sdk
        .list_contacts_for_identity(&database_path, "user:self".to_owned())
        .await
        .expect("list contacts");

    assert_eq!(contacts.len(), 1);
    assert_eq!(contacts[0].avatar_hash, Some(avatar_hash));
    assert_eq!(contacts[0].avatar_mime_type, Some("image/png".to_owned()));
    assert_eq!(contacts[0].avatar_bytes, Some(avatar_bytes));
    assert_eq!(contacts[0].last_seen_at_millis, Some(now - 1_000));
    assert_eq!(contacts[0].online_until_millis, Some(now + 3_600_000));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn contact_preview_uses_edited_text_message() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("contact-preview-edited-text");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    storage
        .save_contact(Contact {
            user_id: UserId("user:friend".to_owned()),
            display_name: "Friend".to_owned(),
            public_key: vec![1; 32],
            encryption_public_key: vec![2; 32],
            trusted_at: Timestamp(1),
        })
        .await
        .expect("save contact");
    storage
        .save_message(StoredMessage {
            message_id: MessageId("message:edited-text-preview".to_owned()),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:friend".to_owned()),
            ciphertext: b"raw original text".to_vec(),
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
    storage
        .save_message_edit_event(StoredMessageEditEvent {
            event_message_id: MessageId("event:edit-text-preview".to_owned()),
            target_message_id: MessageId("message:edited-text-preview".to_owned()),
            editor_user_id: UserId("user:self".to_owned()),
            edit_kind: StoredMessageEditKind::Text,
            edited_text: Some("edited preview text".to_owned()),
            edited_caption: None,
            edited_at: Timestamp(11),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:friend".to_owned()),
        })
        .await
        .expect("save text edit");

    let contacts = sdk
        .list_contacts_for_identity(&database_path, "user:self".to_owned())
        .await
        .expect("list contacts");

    assert_eq!(
        contacts[0].last_message_text,
        Some("edited preview text".to_owned())
    );
    assert_eq!(
        contacts[0].last_message_id,
        Some("message:edited-text-preview".to_owned())
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn contact_preview_uses_edited_file_caption_and_fallback_when_removed() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("contact-preview-edited-caption");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    storage
        .save_contact(Contact {
            user_id: UserId("user:friend".to_owned()),
            display_name: "Friend".to_owned(),
            public_key: vec![1; 32],
            encryption_public_key: vec![2; 32],
            trusted_at: Timestamp(1),
        })
        .await
        .expect("save contact");
    storage
        .save_message(StoredMessage {
            message_id: MessageId("message:file-preview".to_owned()),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:friend".to_owned()),
            ciphertext: b"old caption".to_vec(),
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
        .expect("save file message");
    storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: FileTransferId("transfer:file-preview".to_owned()),
            message_id: MessageId("message:file-preview".to_owned()),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:friend".to_owned()),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Offered,
            presentation: "file".to_owned(),
            caption: Some("old caption".to_owned()),
            total_size: 64,
            created_at: Timestamp(10),
            ready_at: None,
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save transfer");
    storage
        .save_file_item(StoredFileItem {
            file_id: FileId("file:file-preview".to_owned()),
            transfer_id: FileTransferId("transfer:file-preview".to_owned()),
            file_name: "note.txt".to_owned(),
            mime_type: "text/plain".to_owned(),
            presentation: "file".to_owned(),
            size: 64,
            file_hash: vec![1; 32],
            local_path: Some("/tmp/note.txt".to_owned()),
            status: FileItemStatus::Pending,
            file_key: None,
        })
        .await
        .expect("save item");
    storage
        .save_message_edit_event(StoredMessageEditEvent {
            event_message_id: MessageId("event:edit-caption-preview".to_owned()),
            target_message_id: MessageId("message:file-preview".to_owned()),
            editor_user_id: UserId("user:self".to_owned()),
            edit_kind: StoredMessageEditKind::FileCaption,
            edited_text: None,
            edited_caption: Some("edited caption".to_owned()),
            edited_at: Timestamp(11),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:friend".to_owned()),
        })
        .await
        .expect("save caption edit");

    let contacts = sdk
        .list_contacts_for_identity(&database_path, "user:self".to_owned())
        .await
        .expect("list contacts after caption edit");
    assert_eq!(
        contacts[0].last_message_text,
        Some("edited caption".to_owned())
    );

    storage
        .save_message_edit_event(StoredMessageEditEvent {
            event_message_id: MessageId("event:remove-caption-preview".to_owned()),
            target_message_id: MessageId("message:file-preview".to_owned()),
            editor_user_id: UserId("user:self".to_owned()),
            edit_kind: StoredMessageEditKind::FileCaption,
            edited_text: None,
            edited_caption: None,
            edited_at: Timestamp(12),
            sender: UserId("user:self".to_owned()),
            recipient: UserId("user:friend".to_owned()),
        })
        .await
        .expect("save caption removal");

    let contacts = sdk
        .list_contacts_for_identity(&database_path, "user:self".to_owned())
        .await
        .expect("list contacts after caption removal");
    assert_eq!(
        contacts[0].last_message_text,
        Some("File: note.txt".to_owned())
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_previews_invite_contact_code() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("preview-invite-code");
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));

    persist_relay(
        &database_path,
        signed_descriptor("relay:alice", 2_000, required_capabilities()),
    )
    .await;
    let invite = sdk
        .create_invite_for_identity(&database_path, &alice, 1_000, 2_000)
        .await
        .expect("create invite");
    let preview = sdk
        .preview_contact_code(&database_path, invite, 1_000)
        .await
        .expect("preview invite");

    assert_eq!(preview.code_kind, "invite");
    assert_eq!(preview.display_name, "Alice");
    assert_eq!(preview.user_id, alice.user_id.0);
    assert_eq!(preview.introducer_display_name, None);
    assert_eq!(preview.relay_count, 1);
    assert!(!preview.already_contact);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_rejects_invite_contact_code_when_no_relay_is_reachable() {
    let sdk = HognetSdk::new();
    let alice_database_path = temp_database_path("alice-offline-invite");
    let bob_database_path = temp_database_path("bob-offline-invite");
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(2));

    persist_relay(
        &alice_database_path,
        signed_descriptor(
            "relay:offline",
            test_now_millis() + 3_600_000,
            required_capabilities(),
        ),
    )
    .await;
    let invite = sdk
        .create_invite_for_identity(
            &alice_database_path,
            &alice,
            test_now_millis(),
            test_now_millis() + 3_600_000,
        )
        .await
        .expect("create invite");
    let error = sdk
        .add_contact_code_for_identity(&bob_database_path, &bob, invite, test_now_millis())
        .await
        .expect_err("offline invite should not be accepted");

    assert_eq!(error, HognetSdkError::NoReachableRelay);
    assert!(
        sdk.bootstrap_state(&bob_database_path)
            .await
            .expect("bootstrap state")
            .contact_count
            == 0
    );
    let contacts = sdk
        .list_contacts_for_identity(&bob_database_path, bob.user_id.0.clone())
        .await
        .expect("list bob contacts");
    assert!(contacts.is_empty());

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sdk_creates_previews_and_adds_contact_share_code() {
    let sdk = HognetSdk::new();
    let alice_database_path = temp_database_path("alice-share-contact");
    let nikita_database_path = temp_database_path("nikita-share-contact");
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(2));
    let nikita = LocalIdentity::generate("Nikita".to_owned(), Timestamp(3));
    let relay_endpoint = serve_relay().await;

    sdk.add_relay(&alice_database_path, &relay_endpoint, test_now_millis())
        .await
        .expect("add relay");
    save_contact(&alice_database_path, &bob, 10).await;

    let code = sdk
        .create_contact_share_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            1_000,
            2_000,
        )
        .await
        .expect("create contact share");
    assert!(code.starts_with(CONTACT_CODE_PREFIX_V2));
    match hognet_sdk::contact_code::decode_contact_code(&code).expect("decode contact share") {
        DecodedContactCode::CompactContactShare(share) => {
            assert_eq!(share.payload.shared.user_id, bob.user_id);
            assert_eq!(share.payload.relay_endpoints, vec![relay_endpoint]);
        }
        _ => panic!("SDK should generate compact v2 contact share codes"),
    }

    let preview = sdk
        .preview_contact_code(&nikita_database_path, &code, 1_000)
        .await
        .expect("preview contact share");
    assert_eq!(preview.code_kind, "contact");
    assert_eq!(preview.display_name, "Bob");
    assert_eq!(preview.user_id, bob.user_id.0);
    assert_eq!(preview.introducer_display_name, Some("Alice".to_owned()));
    assert_eq!(preview.relay_count, 1);

    let added = sdk
        .add_contact_code_for_identity(&nikita_database_path, &nikita, code, 1_000)
        .await
        .expect("add contact share");
    assert_eq!(added.user_id, bob.user_id.0);
    assert_eq!(added.display_name, "Bob");

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(nikita_database_path);
}

#[tokio::test]
async fn contact_share_import_enqueues_current_profile_delivery() {
    let sdk = HognetSdk::new();
    let alice_database_path = temp_database_path("alice-share-profile-delivery");
    let nikita_database_path = temp_database_path("nikita-share-profile-delivery");
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(2));
    let nikita = LocalIdentity::generate("Nikita".to_owned(), Timestamp(3));
    let relay_endpoint = serve_relay().await;

    sdk.add_relay(&alice_database_path, &relay_endpoint, test_now_millis())
        .await
        .expect("add relay");
    save_contact(&alice_database_path, &bob, 10).await;
    sdk.update_avatar_for_identity(
        &nikita_database_path,
        &nikita,
        AvatarInput {
            mime_type: "image/png".to_owned(),
            bytes: tiny_png_bytes(),
            width: 1,
            height: 1,
        },
        20,
    )
    .await
    .expect("create nikita profile");

    let code = sdk
        .create_contact_share_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            1_000,
            2_000,
        )
        .await
        .expect("create contact share");

    sdk.add_contact_code_for_identity(&nikita_database_path, &nikita, code, 30)
        .await
        .expect("add contact share");

    let storage = SqliteStorage::connect(&nikita_database_path)
        .await
        .expect("connect nikita storage");
    let local_profile = storage
        .get_local_profile(&nikita.user_id)
        .await
        .expect("get local profile")
        .expect("local profile");
    let delivery = storage
        .get_profile_update_delivery(&bob.user_id)
        .await
        .expect("get delivery")
        .expect("delivery exists");

    assert_eq!(delivery.profile_version, local_profile.profile_version);
    assert_eq!(delivery.avatar_hash, local_profile.avatar_hash);
    assert_eq!(delivery.state, StoredProfileDeliveryState::Pending);
    assert_eq!(delivery.attempt_count, 0);
    assert_eq!(delivery.next_retry_at, Some(Timestamp(30)));

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(nikita_database_path);
}

#[tokio::test]
async fn sdk_lists_persisted_relays_with_endpoint_and_expiration() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("list-relays");
    let relay = signed_descriptor("relay:list", 2_000, required_capabilities());

    SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage")
        .save_relay_descriptor(relay, 1)
        .await
        .expect("save relay");

    let relays = sdk.list_relays(&database_path).await.expect("list relays");

    assert_eq!(relays.len(), 1);
    assert_eq!(relays[0].relay_id, "relay:list");
    assert_eq!(relays[0].endpoint_count, 1);
    assert_eq!(relays[0].endpoints, vec!["https://relay.example"]);
    assert_eq!(relays[0].expires_at_millis, 2_000);
    assert_eq!(
        relays[0].capabilities,
        vec!["relay-forward", "rendezvous", "mailbox"]
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_saves_and_lists_local_chat_messages() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("local-chat");

    let saved = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "hello".to_owned(),
            42,
            None,
        )
        .await
        .expect("save local chat message");
    let messages = sdk
        .list_chat_messages(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
        )
        .await
        .expect("list chat messages");

    assert_eq!(saved.text, "hello");
    assert_eq!(saved.sender_user_id, "user:self");
    assert_eq!(saved.recipient_user_id, "user:contact");
    assert_eq!(saved.created_at_millis, 42);
    assert!(saved.is_outgoing);
    assert_eq!(messages, vec![saved]);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_rejects_empty_local_chat_message() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("local-chat-empty");

    let error = sdk
        .save_local_chat_message(
            &database_path,
            "user:self".to_owned(),
            "user:contact".to_owned(),
            "   ".to_owned(),
            42,
            None,
        )
        .await
        .expect_err("empty message should fail");

    assert_eq!(error, HognetSdkError::InvalidMessageText);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn direct_messages_carry_activity_metadata_and_decode_legacy_payloads() {
    let alice = LocalIdentity::generate("alice".to_owned(), hognet_types::Timestamp(10));
    let bob = LocalIdentity::generate("bob".to_owned(), hognet_types::Timestamp(11));
    let bob_contact = hognet_storage::Contact {
        user_id: bob.user_id.clone(),
        display_name: bob.display_name.clone(),
        public_key: bob.public_key.clone(),
        encryption_public_key: bob.encryption_public_key.clone(),
        trusted_at: hognet_types::Timestamp(12),
    };

    let message = hognet_sdk::direct_message::encrypt_direct_message_with_metadata(
        &alice,
        &bob_contact,
        hognet_protocol::DirectMessageMetadata {
            sender_device_id: Some(alice.devices[0].device_id.clone()),
            sender_activity_seen_at: Some(hognet_types::Timestamp(123)),
            route_advertisement: None,
        },
        hognet_protocol::DirectMessagePayload::Text {
            text: "hello".to_owned(),
            reply_to: None,
            forwarded_from: None,
        },
        hognet_types::Timestamp(124),
    )
    .expect("encrypt message with metadata");

    let decrypted =
        hognet_sdk::direct_message::decrypt_direct_message(&bob, &message).expect("decrypt");
    assert_eq!(
        decrypted.metadata.sender_device_id,
        Some(alice.devices[0].device_id.clone())
    );
    assert_eq!(
        decrypted.metadata.sender_activity_seen_at,
        Some(hognet_types::Timestamp(123))
    );

    let legacy_plaintext = serde_json::to_vec(&Versioned::current(
        hognet_protocol::DirectMessagePayload::Text {
            text: "legacy".to_owned(),
            reply_to: None,
            forwarded_from: None,
        },
    ))
    .expect("serialize legacy plaintext");
    let alice_secret_key: [u8; 32] = alice
        .encryption_secret_key
        .as_slice()
        .try_into()
        .expect("alice encryption secret");
    let bob_public_key = X25519PublicKey(
        bob.encryption_public_key
            .as_slice()
            .try_into()
            .expect("bob encryption public key"),
    );
    let shared_key =
        derive_shared_key(&X25519Secret::from_bytes(alice_secret_key), &bob_public_key);
    let encrypted_legacy =
        encrypt_message(&shared_key, &legacy_plaintext).expect("encrypt legacy plaintext");
    let mut sender_profile = PublicProfile {
        user_id: alice.user_id.clone(),
        display_name: alice.display_name.clone(),
        public_key: alice.public_key.clone(),
        encryption_public_key: alice.encryption_public_key.clone(),
        signature: Vec::new(),
    };
    sender_profile.signature = alice.sign(&sender_profile.signing_bytes());
    let legacy_envelope = Versioned::current(EncryptedDirectMessage {
        sender_profile,
        recipient: bob.user_id.clone(),
        nonce: encrypted_legacy.nonce.to_vec(),
        ciphertext: encrypted_legacy.ciphertext,
    });
    let legacy = Versioned::current(MessageSend {
        message_id: MessageId("message:legacy".to_owned()),
        sender: alice.user_id.clone(),
        recipient: bob.user_id.clone(),
        relay_hint: None,
        ciphertext: serde_json::to_vec(&legacy_envelope).expect("serialize legacy envelope"),
        created_at: hognet_types::Timestamp(125),
    });
    let legacy_decrypted =
        hognet_sdk::direct_message::decrypt_direct_message(&bob, &legacy).expect("decrypt legacy");
    assert_eq!(
        legacy_decrypted.metadata,
        hognet_protocol::DirectMessageMetadata::default()
    );
}

#[tokio::test]
async fn sync_mailbox_fetches_from_native_node_descriptor_without_legacy_relay() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let bob_database_path = temp_database_path("sync-native-node-mailbox-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (_node_keypair, node) = signed_node_descriptor_with(
        "endpoint:native-mailbox-sync",
        &relay_endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");
    bob_storage
        .save_node_descriptor(node, now)
        .await
        .expect("save native mailbox node");

    let message = encrypted_gossip_message(
        &alice,
        &bob,
        DirectMessagePayload::Text {
            text: "native mailbox".to_owned(),
            reply_to: None,
            forwarded_from: None,
        },
        now + 1,
    );
    post_direct_message_to_relay(&relay_endpoint, &alice, &message, now + 1)
        .await
        .expect("post direct message");

    assert!(
        bob_storage
            .list_relay_descriptors()
            .await
            .expect("list legacy relays")
            .is_empty()
    );

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync native node mailbox");
    assert_eq!(sync.received_messages, 1);
    assert_eq!(sync.acknowledged_messages, 1);

    let messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].text, "native mailbox");

    let empty = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync native node mailbox again");
    assert_eq!(empty.received_messages, 0);
    assert_eq!(empty.acknowledged_messages, 0);

    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sync_mailbox_acks_unsupported_call_signal_without_storing_chat_message() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let bob_database_path = temp_database_path("sync-call-signal-unsupported-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (_node_keypair, node) = signed_node_descriptor_with(
        "endpoint:native-call-signal-sync",
        &relay_endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");
    bob_storage
        .save_node_descriptor(node, now)
        .await
        .expect("save native mailbox node");

    let message = encrypted_gossip_message(
        &alice,
        &bob,
        DirectMessagePayload::CallSignal(CallSignalEnvelope {
            event_id: CallEventId("call-event:unsupported".to_owned()),
            call_id: CallId("call:unsupported".to_owned()),
            sender_device_id: DeviceId("device:alice-phone".to_owned()),
            sequence: 1,
            sent_at: Timestamp(now + 1),
            payload: CallSignalPayload::Decline(CallDecline {
                reason: CallEndReason::Unsupported,
                declined_at: Timestamp(now + 1),
            }),
        }),
        now + 1,
    );
    post_direct_message_to_relay(&relay_endpoint, &alice, &message, now + 1)
        .await
        .expect("post call signal");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync call signal");
    assert_eq!(sync.received_messages, 0);
    assert_eq!(sync.acknowledged_messages, 1);

    let messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");
    assert!(messages.is_empty());

    let empty = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync after call signal ack");
    assert_eq!(empty.acknowledged_messages, 0);

    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sync_mailbox_returns_call_signal_application_summary() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let bob_database_path = temp_database_path("sync-call-signal-application-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (_node_keypair, node) = signed_node_descriptor_with(
        "endpoint:native-call-signal-application",
        &relay_endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");
    bob_storage
        .save_node_descriptor(node, now)
        .await
        .expect("save native mailbox node");
    save_contact(&bob_database_path, &alice, now).await;

    let message = encrypted_gossip_message(
        &alice,
        &bob,
        DirectMessagePayload::CallSignal(call_invite_envelope(
            &alice,
            "call-event:mailbox-application",
            "call:mailbox-application",
            1,
            now + 1,
        )),
        now + 1,
    );
    post_direct_message_to_relay(&relay_endpoint, &alice, &message, now + 1)
        .await
        .expect("post call signal");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync call signal");

    assert_eq!(sync.received_messages, 0);
    assert_eq!(sync.acknowledged_messages, 1);
    assert_eq!(sync.call_signal_applications.len(), 1);
    let application = &sync.call_signal_applications[0];
    assert!(application.changed);
    assert!(!application.buffered);
    assert_eq!(application.ignored_reason, None);
    let session = application.session.as_ref().expect("call session");
    assert_eq!(session.call_id, "call:mailbox-application");
    assert_eq!(session.status, "incoming_ringing");

    let messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");
    assert!(messages.is_empty());

    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sdk_apply_call_signal_message_ignores_materialized_chat_message() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("apply-call-signal-materialized-chat");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&database_path, &bob, now).await;
    let stored = sdk
        .send_chat_message_for_identity(
            &database_path,
            &alice,
            bob.user_id.0.clone(),
            "plain display text".to_owned(),
            now + 1,
            None,
        )
        .await
        .expect("save materialized chat message");

    let applied = sdk
        .apply_call_signal_message_for_identity(&database_path, &alice, stored.message_id, now + 2)
        .await
        .expect("apply call signal message");

    assert!(!applied.changed);
    assert!(!applied.buffered);
    assert_eq!(applied.applied_buffered_events, 0);
    assert_eq!(
        applied.ignored_reason.as_deref(),
        Some("call_signals_applied_during_mailbox_sync")
    );
    assert!(applied.session.is_none());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_start_voice_call_creates_outgoing_session() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("start-voice-call");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (endpoint, rx) = serve_message_capture_once(true);

    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let (_node_keypair, node) = signed_node_descriptor_with(
        "endpoint:voice-call-start",
        &endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    storage
        .save_node_descriptor(node.clone(), now)
        .await
        .expect("save call delivery node");
    save_route_advertisement(&storage, &bob, &node, now).await;

    let summary = sdk
        .start_voice_call_for_identity(&database_path, &alice, bob.user_id.0.clone(), now + 1)
        .await
        .expect("start voice call");

    assert_eq!(summary.contact_user_id, bob.user_id.0);
    assert_eq!(summary.direction, "outgoing");
    assert_eq!(summary.media_kind, "audio");
    assert_eq!(summary.status, "outgoing_inviting");
    assert_eq!(summary.started_at_millis, now + 1);
    assert!(summary.answered_at_millis.is_none());
    assert!(summary.ended_at_millis.is_none());

    let sent = rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("call invite should be delivered");
    let decrypted = hognet_sdk::direct_message::decrypt_direct_message(&bob, &sent)
        .expect("decrypt call invite");
    match decrypted.payload {
        DirectMessagePayload::CallSignal(envelope) => match envelope.payload {
            CallSignalPayload::Invite(invite) => {
                assert_eq!(envelope.call_id.0, summary.call_id);
                assert_eq!(envelope.sender_device_id, alice.devices[0].device_id);
                assert_eq!(invite.media, CallMediaKind::Audio);
            }
            other => panic!("expected call invite, got {other:?}"),
        },
        other => panic!("expected call signal, got {other:?}"),
    }

    let history = sdk
        .list_call_history_for_identity(&database_path, &alice, bob.user_id.0.clone(), 10)
        .await
        .expect("list call history");
    assert_eq!(history, vec![summary]);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_rejects_start_video_call_in_phase_one() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("start-video-call");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&database_path, &bob, now).await;

    let result = sdk
        .start_audio_video_call_for_identity_for_test(
            &database_path,
            &alice,
            bob.user_id.0.clone(),
            now + 1,
        )
        .await;

    assert!(result.is_err());
    let history = sdk
        .list_call_history_for_identity(&database_path, &alice, bob.user_id.0, 10)
        .await
        .expect("list call history");
    assert!(history.is_empty());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_applies_incoming_invite_from_trusted_contact() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("incoming-call-trusted");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&database_path, &alice, now).await;

    let applied = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:invite-trusted",
            "call:trusted",
            1,
            now + 1,
        ),
        now + 2,
    )
    .await;

    assert!(applied.changed);
    let summary = applied.session.expect("incoming call summary");
    assert_eq!(summary.call_id, "call:trusted");
    assert_eq!(summary.contact_user_id, alice.user_id.0);
    assert_eq!(summary.direction, "incoming");
    assert_eq!(summary.media_kind, "audio");
    assert_eq!(summary.status, "incoming_ringing");

    let history = sdk
        .list_call_history_for_identity(&database_path, &bob, alice.user_id.0, 10)
        .await
        .expect("list call history");
    assert_eq!(history, vec![summary]);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_rejects_incoming_invite_from_untrusted_sender() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("incoming-call-untrusted");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    let applied = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:invite-untrusted",
            "call:untrusted",
            1,
            now + 1,
        ),
        now + 2,
    )
    .await;

    assert!(!applied.changed);
    assert_eq!(applied.ignored_reason.as_deref(), Some("untrusted_sender"));
    assert!(applied.session.is_none());
    let history = sdk
        .list_call_history_for_identity(&database_path, &bob, alice.user_id.0, 10)
        .await
        .expect("list call history");
    assert!(history.is_empty());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_buffers_offer_before_invite_for_five_seconds() {
    let database_path = temp_database_path("call-offer-before-invite");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&database_path, &alice, now).await;

    let offered = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_offer_envelope(
            &alice,
            "call-event:offer-before-invite",
            "call:offer-before-invite",
            2,
            1,
            now + 1,
        ),
        now + 1,
    )
    .await;
    assert!(!offered.changed);
    assert!(offered.buffered);
    assert!(offered.session.is_none());

    let invited = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:invite-after-offer",
            "call:offer-before-invite",
            1,
            now + 2,
        ),
        now + 5_000,
    )
    .await;

    assert_eq!(invited.ignored_reason.as_deref(), None);
    assert!(invited.changed);
    assert_eq!(invited.applied_buffered_events, 1);
    assert_eq!(
        invited.session.expect("incoming call").status,
        "incoming_ringing"
    );
    assert_eq!(invited.signals.len(), 2);
    assert_eq!(invited.signals[0].kind, "invite");
    assert_eq!(invited.signals[0].call_id, "call:offer-before-invite");
    assert_eq!(
        invited.signals[0].contact_user_id.as_deref(),
        Some(alice.user_id.0.as_str())
    );
    assert_eq!(invited.signals[1].kind, "offer");
    assert_eq!(invited.signals[1].call_id, "call:offer-before-invite");
    assert_eq!(
        invited.signals[1].sdp.as_deref(),
        Some("v=0\r\ns=hognet-test\r\n")
    );
    assert_eq!(invited.signals[1].revision, Some(1));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_buffers_ice_candidate_before_invite_without_poisoning_sequence() {
    let database_path = temp_database_path("call-candidate-before-invite");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&database_path, &alice, now).await;

    let candidated = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_ice_candidate_envelope(
            &alice,
            "call-event:candidate-before-invite",
            "call:candidate-before-invite",
            2,
            1,
            now + 1,
        ),
        now + 1,
    )
    .await;
    assert!(!candidated.changed);
    assert!(candidated.buffered);
    assert!(candidated.session.is_none());

    let invited = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:invite-after-candidate",
            "call:candidate-before-invite",
            1,
            now + 2,
        ),
        now + 5_000,
    )
    .await;

    assert_eq!(invited.ignored_reason.as_deref(), None);
    assert!(invited.changed);
    assert_eq!(invited.applied_buffered_events, 1);
    assert_eq!(
        invited.session.expect("incoming call").status,
        "incoming_ringing"
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_redelivered_buffered_ice_candidate_is_duplicate_after_invite() {
    let database_path = temp_database_path("call-redelivered-buffered-candidate");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&database_path, &alice, now).await;

    let candidate = call_ice_candidate_envelope(
        &alice,
        "call-event:redelivered-buffered-candidate",
        "call:redelivered-buffered-candidate",
        2,
        1,
        now + 1,
    );
    let buffered =
        apply_test_call_signal(&database_path, &bob, &alice, candidate.clone(), now + 1).await;
    assert!(!buffered.changed);
    assert!(buffered.buffered);

    let invited = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:invite-after-redelivered-candidate",
            "call:redelivered-buffered-candidate",
            1,
            now + 2,
        ),
        now + 5_000,
    )
    .await;
    assert!(invited.changed);
    assert_eq!(invited.applied_buffered_events, 1);

    let redelivered =
        apply_test_call_signal(&database_path, &bob, &alice, candidate, now + 5_001).await;

    assert!(!redelivered.changed);
    assert_eq!(
        redelivered.ignored_reason.as_deref(),
        Some("duplicate_event")
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_redelivered_buffered_offer_is_duplicate_after_invite() {
    let database_path = temp_database_path("call-redelivered-buffered-offer");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&database_path, &alice, now).await;

    let offer = call_offer_envelope(
        &alice,
        "call-event:redelivered-buffered-offer",
        "call:redelivered-buffered-offer",
        2,
        1,
        now + 1,
    );
    let buffered =
        apply_test_call_signal(&database_path, &bob, &alice, offer.clone(), now + 1).await;
    assert!(!buffered.changed);
    assert!(buffered.buffered);

    let invited = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:invite-after-redelivered-offer",
            "call:redelivered-buffered-offer",
            1,
            now + 2,
        ),
        now + 5_000,
    )
    .await;
    assert!(invited.changed);
    assert_eq!(invited.applied_buffered_events, 1);

    let redelivered =
        apply_test_call_signal(&database_path, &bob, &alice, offer, now + 5_001).await;

    assert!(!redelivered.changed);
    assert_eq!(
        redelivered.ignored_reason.as_deref(),
        Some("duplicate_event")
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_scopes_offer_revision_memory_by_local_recipient() {
    let bob_database_path = temp_database_path("call-revision-scope-bob");
    let dave_database_path = temp_database_path("call-revision-scope-dave");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let dave = LocalIdentity::generate("dave".to_owned(), Timestamp(1_002));
    let now = test_now_millis();

    save_contact(&bob_database_path, &alice, now).await;
    save_contact(&dave_database_path, &alice, now).await;

    let bob_invited = apply_test_call_signal(
        &bob_database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:bob-shared-revision",
            "call:shared",
            1,
            now,
        ),
        now,
    )
    .await;
    assert!(bob_invited.changed);
    let bob_offer = apply_test_call_signal(
        &bob_database_path,
        &bob,
        &alice,
        call_offer_envelope(
            &alice,
            "call-event:bob-offer-rev-2",
            "call:shared",
            2,
            2,
            now + 1,
        ),
        now + 1,
    )
    .await;
    assert!(bob_offer.changed);

    let dave_invited = apply_test_call_signal(
        &dave_database_path,
        &dave,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:dave-shared-revision",
            "call:shared",
            1,
            now,
        ),
        now,
    )
    .await;
    assert!(dave_invited.changed);
    let dave_offer = apply_test_call_signal(
        &dave_database_path,
        &dave,
        &alice,
        call_offer_envelope(
            &alice,
            "call-event:dave-offer-rev-1",
            "call:shared",
            2,
            1,
            now + 1,
        ),
        now + 1,
    )
    .await;

    assert_eq!(dave_offer.ignored_reason.as_deref(), None);
    assert!(dave_offer.changed);

    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_file(dave_database_path);
}

#[tokio::test]
async fn sdk_prunes_expired_buffered_event_ids_before_new_unknown_signal() {
    let database_path = temp_database_path("call-expired-buffer-prune");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&database_path, &alice, now).await;

    let expired_candidate = call_ice_candidate_envelope(
        &alice,
        "call-event:expired-buffered-candidate",
        "call:expired-buffered-candidate",
        2,
        1,
        now + 1,
    );
    let buffered = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        expired_candidate.clone(),
        now + 1,
    )
    .await;
    assert!(!buffered.changed);
    assert!(buffered.buffered);

    let trigger = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_ice_candidate_envelope(
            &alice,
            "call-event:cleanup-trigger-candidate",
            "call:cleanup-trigger-candidate",
            2,
            1,
            now + 6_002,
        ),
        now + 6_002,
    )
    .await;
    assert!(!trigger.changed);
    assert!(trigger.buffered);

    let replayed_after_prune =
        apply_test_call_signal(&database_path, &bob, &alice, expired_candidate, now + 6_003).await;

    assert_eq!(replayed_after_prune.ignored_reason.as_deref(), None);
    assert!(!replayed_after_prune.changed);
    assert!(replayed_after_prune.buffered);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_buffered_ice_candidate_survives_unrelated_local_user_cleanup() {
    let bob_database_path = temp_database_path("call-candidate-buffer-bob");
    let dave_database_path = temp_database_path("call-candidate-buffer-dave");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let carol = LocalIdentity::generate("carol".to_owned(), Timestamp(1_002));
    let dave = LocalIdentity::generate("dave".to_owned(), Timestamp(1_003));
    let now = test_now_millis();

    save_contact(&bob_database_path, &alice, now).await;
    save_contact(&dave_database_path, &carol, now).await;

    let candidated = apply_test_call_signal(
        &bob_database_path,
        &bob,
        &alice,
        call_ice_candidate_envelope(
            &alice,
            "call-event:bob-candidate-before-invite",
            "call:bob-candidate-before-invite",
            2,
            1,
            now + 1,
        ),
        now + 1,
    )
    .await;
    assert!(!candidated.changed);
    assert!(candidated.buffered);

    let unrelated = apply_test_call_signal(
        &dave_database_path,
        &dave,
        &carol,
        call_invite_envelope(
            &carol,
            "call-event:unrelated-late-invite",
            "call:unrelated-late-invite",
            1,
            now + 60_000,
        ),
        now + 60_000,
    )
    .await;
    assert!(unrelated.changed);

    let invited = apply_test_call_signal(
        &bob_database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:bob-invite-after-candidate",
            "call:bob-candidate-before-invite",
            1,
            now + 2,
        ),
        now + 5_000,
    )
    .await;

    assert_eq!(invited.ignored_reason.as_deref(), None);
    assert!(invited.changed);
    assert_eq!(invited.applied_buffered_events, 1);
    assert_eq!(
        invited.session.expect("incoming call").status,
        "incoming_ringing"
    );

    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_file(dave_database_path);
}

#[tokio::test]
async fn sdk_ignores_stale_offer_revision() {
    let database_path = temp_database_path("call-stale-offer");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&database_path, &alice, now).await;
    apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:stale-offer-invite",
            "call:stale-offer",
            1,
            now,
        ),
        now,
    )
    .await;
    let fresh = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_offer_envelope(
            &alice,
            "call-event:offer-rev-2",
            "call:stale-offer",
            2,
            2,
            now + 1,
        ),
        now + 1,
    )
    .await;
    assert!(fresh.changed);

    let stale = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_offer_envelope(
            &alice,
            "call-event:offer-rev-1",
            "call:stale-offer",
            3,
            1,
            now + 2,
        ),
        now + 2,
    )
    .await;

    assert!(!stale.changed);
    assert_eq!(stale.ignored_reason.as_deref(), Some("stale_revision"));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_ignores_duplicate_call_signal_event_id() {
    let database_path = temp_database_path("call-duplicate-event");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let envelope = call_invite_envelope(
        &alice,
        "call-event:duplicate",
        "call:duplicate-event",
        1,
        now,
    );

    save_contact(&database_path, &alice, now).await;
    let first =
        apply_test_call_signal(&database_path, &bob, &alice, envelope.clone(), now + 1).await;
    let duplicate = apply_test_call_signal(&database_path, &bob, &alice, envelope, now + 2).await;

    assert!(first.changed);
    assert!(!duplicate.changed);
    assert_eq!(duplicate.ignored_reason.as_deref(), Some("duplicate_event"));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_applies_lower_sequence_terminal_signal_from_same_sender_device() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-lower-sequence");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&database_path, &alice, now).await;
    apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(&alice, "call-event:seq-2", "call:sequence", 2, now),
        now,
    )
    .await;
    let lower = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_decline_envelope(
            &alice,
            "call-event:seq-1",
            "call:sequence",
            1,
            CallEndReason::Declined,
            now + 1,
        ),
        now + 1,
    )
    .await;

    assert!(lower.changed);
    assert_eq!(
        lower
            .session
            .as_ref()
            .and_then(|session| session.end_reason.as_deref()),
        Some("declined")
    );
    let history = sdk
        .list_call_history_for_identity(&database_path, &bob, alice.user_id.0, 10)
        .await
        .expect("list call history");
    assert_eq!(history[0].status, "ended");
    assert_eq!(history[0].end_reason.as_deref(), Some("declined"));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_terminal_call_state_is_final() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-terminal-final");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&database_path, &alice, now).await;
    apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:terminal-invite",
            "call:terminal",
            1,
            now,
        ),
        now,
    )
    .await;
    let ended = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_decline_envelope(
            &alice,
            "call-event:terminal-decline",
            "call:terminal",
            2,
            CallEndReason::Declined,
            now + 1,
        ),
        now + 1,
    )
    .await;
    assert_eq!(
        ended
            .session
            .as_ref()
            .and_then(|summary| summary.end_reason.as_deref()),
        Some("declined")
    );

    let stale = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_offer_envelope(
            &alice,
            "call-event:terminal-offer",
            "call:terminal",
            3,
            1,
            now + 2,
        ),
        now + 2,
    )
    .await;

    assert!(!stale.changed);
    assert_eq!(
        stale.ignored_reason.as_deref(),
        Some("terminal_state_final")
    );
    let history = sdk
        .list_call_history_for_identity(&database_path, &bob, alice.user_id.0, 10)
        .await
        .expect("list call history");
    assert_eq!(history[0].status, "ended");
    assert_eq!(history[0].end_reason.as_deref(), Some("declined"));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_resolves_glare_by_lexicographic_call_id() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-glare");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &alice, now).await;
    storage
        .save_call_session(stored_test_call_session(
            &bob,
            &alice.user_id,
            "call:z-local",
            StoredCallDirection::Outgoing,
            StoredCallStatus::OutgoingInviting,
            now,
        ))
        .await
        .expect("save outgoing call");

    let winner = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(&alice, "call-event:glare", "call:a-remote", 1, now + 1),
        now + 1,
    )
    .await;

    assert!(winner.changed);
    assert_eq!(
        winner.session.expect("remote winner").call_id,
        "call:a-remote"
    );
    let history = sdk
        .list_call_history_for_identity(&database_path, &bob, alice.user_id.0, 10)
        .await
        .expect("list call history");
    let local = history
        .iter()
        .find(|summary| summary.call_id == "call:z-local")
        .expect("local outgoing call");
    assert_eq!(local.status, "ended");
    assert_eq!(local.end_reason.as_deref(), Some("superseded"));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_declines_second_active_call_as_busy() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-second-busy");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&database_path, &alice, now).await;
    apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:first-active",
            "call:first-active",
            1,
            now,
        ),
        now,
    )
    .await;
    let busy = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:second-active",
            "call:second-active",
            2,
            now + 1,
        ),
        now + 1,
    )
    .await;

    let summary = busy.session.expect("busy summary");
    assert_eq!(summary.call_id, "call:second-active");
    assert_eq!(summary.status, "ended");
    assert_eq!(summary.end_reason.as_deref(), Some("busy"));

    let history = sdk
        .list_call_history_for_identity(&database_path, &bob, alice.user_id.0, 10)
        .await
        .expect("list call history");
    assert!(
        history
            .iter()
            .any(|summary| summary.call_id == "call:first-active"
                && summary.status == "incoming_ringing")
    );
    assert!(
        history
            .iter()
            .any(|summary| summary.call_id == "call:second-active"
                && summary.end_reason.as_deref() == Some("busy"))
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_accept_call_sends_ringing_signal() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-accept-sends-ringing");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (endpoint, rx) = serve_message_capture_once(true);
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    save_call_delivery_route(
        &storage,
        &bob,
        &endpoint,
        "endpoint:call-accept-ringing",
        now,
    )
    .await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:accept-ringing",
            StoredCallDirection::Incoming,
            StoredCallStatus::IncomingRinging,
            now,
        ))
        .await
        .expect("save incoming call");

    let summary = sdk
        .accept_call_for_identity(
            &database_path,
            &alice,
            "call:accept-ringing".to_owned(),
            now + 1,
        )
        .await
        .expect("accept call");

    assert_eq!(summary.status, "connecting");
    let envelope = recv_call_signal(&rx, &bob);
    assert_eq!(envelope.call_id.0, "call:accept-ringing");
    assert_eq!(envelope.sender_device_id, alice.devices[0].device_id);
    assert!(matches!(envelope.payload, CallSignalPayload::Ringing(_)));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_hang_up_after_accepting_incoming_call_uses_newer_sequence() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-accepted-incoming-hangup-sequence");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (endpoint, rx) = serve_message_capture(true, 2);
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    save_call_delivery_route(
        &storage,
        &bob,
        &endpoint,
        "endpoint:call-accepted-hangup-sequence",
        now,
    )
    .await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:accepted-incoming-hangup-sequence",
            StoredCallDirection::Incoming,
            StoredCallStatus::IncomingRinging,
            now,
        ))
        .await
        .expect("save incoming call");

    sdk.accept_call_for_identity(
        &database_path,
        &alice,
        "call:accepted-incoming-hangup-sequence".to_owned(),
        now + 1,
    )
    .await
    .expect("accept call");
    let ringing = recv_call_signal(&rx, &bob);
    assert!(matches!(ringing.payload, CallSignalPayload::Ringing(_)));

    sdk.hang_up_call_for_identity(
        &database_path,
        &alice,
        "call:accepted-incoming-hangup-sequence".to_owned(),
        now + 2,
    )
    .await
    .expect("hang up accepted incoming call");
    let hangup = recv_call_signal(&rx, &bob);

    assert_eq!(hangup.call_id.0, "call:accepted-incoming-hangup-sequence");
    assert!(hangup.sequence > ringing.sequence);
    assert!(hangup.sequence >= 2);
    assert!(matches!(hangup.payload, CallSignalPayload::Hangup(_)));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_sends_offer_answer_and_incrementing_ice_candidates() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-send-offer-answer-ice");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (endpoint, rx) = serve_message_capture(true, 4);
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    save_call_delivery_route(&storage, &bob, &endpoint, "endpoint:call-signals", now).await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:signals",
            StoredCallDirection::Outgoing,
            StoredCallStatus::Connecting,
            now,
        ))
        .await
        .expect("save call");

    sdk.send_call_offer_for_identity(
        &database_path,
        &alice,
        "call:signals".to_owned(),
        "v=0\r\ns=offer\r\n".to_owned(),
        7,
        now + 1,
    )
    .await
    .expect("send offer");
    sdk.send_call_answer_for_identity(
        &database_path,
        &alice,
        "call:signals".to_owned(),
        "v=0\r\ns=answer\r\n".to_owned(),
        8,
        now + 2,
    )
    .await
    .expect("send answer");
    sdk.send_call_ice_candidate_for_identity(
        &database_path,
        &alice,
        "call:signals".to_owned(),
        "candidate:1 1 UDP 2122260223 192.0.2.1 54400 typ host".to_owned(),
        Some("0".to_owned()),
        Some(0),
        9,
        now + 3,
    )
    .await
    .expect("send first candidate");
    sdk.send_call_ice_candidate_for_identity(
        &database_path,
        &alice,
        "call:signals".to_owned(),
        "candidate:2 1 UDP 2122260223 192.0.2.2 54401 typ host".to_owned(),
        Some("0".to_owned()),
        Some(0),
        10,
        now + 4,
    )
    .await
    .expect("send second candidate");

    let offer = recv_call_signal(&rx, &bob);
    let answer = recv_call_signal(&rx, &bob);
    let first_candidate = recv_call_signal(&rx, &bob);
    let second_candidate = recv_call_signal(&rx, &bob);

    match offer.payload {
        CallSignalPayload::Offer(CallOffer {
            sdp_offer,
            revision,
            created_at,
        }) => {
            assert_eq!(sdp_offer, "v=0\r\ns=offer\r\n");
            assert_eq!(revision, 7);
            assert_eq!(created_at, Timestamp(now + 1));
        }
        other => panic!("expected offer, got {other:?}"),
    }
    match answer.payload {
        CallSignalPayload::Answer(CallAnswer {
            sdp_answer,
            revision,
            answered_at,
        }) => {
            assert_eq!(sdp_answer, "v=0\r\ns=answer\r\n");
            assert_eq!(revision, 8);
            assert_eq!(answered_at, Timestamp(now + 2));
        }
        other => panic!("expected answer, got {other:?}"),
    }
    match (&first_candidate.payload, &second_candidate.payload) {
        (CallSignalPayload::IceCandidate(first), CallSignalPayload::IceCandidate(second)) => {
            assert_eq!(first.revision, 9);
            assert_eq!(second.revision, 10);
            assert_ne!(first.candidate, second.candidate);
        }
        other => panic!("expected two candidates, got {other:?}"),
    }
    assert_eq!(offer.sequence, 1);
    assert!(answer.sequence > offer.sequence);
    assert!(first_candidate.sequence > answer.sequence);
    assert!(second_candidate.sequence > first_candidate.sequence);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_concurrent_ice_candidates_allocate_unique_sequences() {
    let database_path = temp_database_path("call-concurrent-ice-sequences");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let candidate_count = 8_u64;
    let (endpoint, rx) = serve_message_capture(true, candidate_count as usize);
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    save_call_delivery_route(
        &storage,
        &bob,
        &endpoint,
        "endpoint:call-concurrent-ice",
        now,
    )
    .await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:concurrent-ice",
            StoredCallDirection::Outgoing,
            StoredCallStatus::Connecting,
            now,
        ))
        .await
        .expect("save call");

    let mut tasks = tokio::task::JoinSet::new();
    for index in 0..candidate_count {
        let database_path = database_path.clone();
        let alice = alice.clone();
        tasks.spawn(async move {
            HognetSdk::new()
                .send_call_ice_candidate_for_identity(
                    &database_path,
                    &alice,
                    "call:concurrent-ice".to_owned(),
                    format!("candidate:{index} 1 UDP 2122260223 192.0.2.{index} 54400 typ host"),
                    Some("0".to_owned()),
                    Some(0),
                    1,
                    now + i64::try_from(index).expect("candidate index fits i64"),
                )
                .await
                .expect("send candidate");
        });
    }
    while let Some(result) = tasks.join_next().await {
        result.expect("candidate task");
    }

    let mut envelopes = Vec::new();
    for _ in 0..candidate_count {
        envelopes.push(recv_call_signal(&rx, &bob));
    }
    envelopes.sort_by_key(|envelope| envelope.sequence);

    let sequences = envelopes
        .iter()
        .map(|envelope| envelope.sequence)
        .collect::<Vec<_>>();
    let event_ids = envelopes
        .iter()
        .map(|envelope| envelope.event_id.clone())
        .collect::<BTreeSet<_>>();

    assert_eq!(event_ids.len(), candidate_count as usize);
    assert_eq!(sequences, (1..=candidate_count).collect::<Vec<_>>());
    assert!(
        envelopes
            .iter()
            .all(|envelope| matches!(envelope.payload, CallSignalPayload::IceCandidate(_)))
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_rejects_oversized_outbound_offer_and_candidate() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-outbound-signal-bounds");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:outbound-bounds",
            StoredCallDirection::Outgoing,
            StoredCallStatus::Connecting,
            now,
        ))
        .await
        .expect("save call");

    let offer = sdk
        .send_call_offer_for_identity(
            &database_path,
            &alice,
            "call:outbound-bounds".to_owned(),
            "x".repeat(MAX_SDP_BYTES + 1),
            1,
            now + 1,
        )
        .await;
    let candidate = sdk
        .send_call_ice_candidate_for_identity(
            &database_path,
            &alice,
            "call:outbound-bounds".to_owned(),
            "x".repeat(MAX_ICE_CANDIDATE_BYTES + 1),
            Some("0".to_owned()),
            Some(0),
            1,
            now + 2,
        )
        .await;

    assert!(offer.is_err());
    assert!(candidate.is_err());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_decline_call_sends_decline_signal() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-decline-sends-signal");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (endpoint, rx) = serve_message_capture_once(true);
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    save_call_delivery_route(&storage, &bob, &endpoint, "endpoint:call-decline", now).await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:decline",
            StoredCallDirection::Incoming,
            StoredCallStatus::IncomingRinging,
            now,
        ))
        .await
        .expect("save incoming call");

    let summary = sdk
        .decline_call_for_identity(
            &database_path,
            &alice,
            "call:decline".to_owned(),
            None,
            now + 1,
        )
        .await
        .expect("decline call");

    assert_eq!(summary.status, "ended");
    assert_eq!(summary.end_reason.as_deref(), Some("declined"));
    let envelope = recv_call_signal(&rx, &bob);
    assert_eq!(envelope.call_id.0, "call:decline");
    match envelope.payload {
        CallSignalPayload::Decline(decline) => {
            assert_eq!(decline.reason, CallEndReason::Declined);
            assert_eq!(decline.declined_at, Timestamp(now + 1));
        }
        other => panic!("expected decline signal, got {other:?}"),
    }

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_decline_call_with_busy_reason_sends_and_persists_busy() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-decline-busy-reason");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (endpoint, rx) = serve_message_capture_once(true);
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    save_call_delivery_route(&storage, &bob, &endpoint, "endpoint:call-decline-busy", now).await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:decline-busy",
            StoredCallDirection::Incoming,
            StoredCallStatus::IncomingRinging,
            now,
        ))
        .await
        .expect("save incoming call");

    let summary = sdk
        .decline_call_for_identity(
            &database_path,
            &alice,
            "call:decline-busy".to_owned(),
            Some(CallEndReason::Busy),
            now + 1,
        )
        .await
        .expect("decline busy");

    assert_eq!(summary.status, "ended");
    assert_eq!(summary.end_reason.as_deref(), Some("busy"));
    let history = sdk
        .list_call_history_for_identity(&database_path, &alice, bob.user_id.0.clone(), 10)
        .await
        .expect("list call history");
    assert_eq!(history[0].end_reason.as_deref(), Some("busy"));

    let envelope = recv_call_signal(&rx, &bob);
    match envelope.payload {
        CallSignalPayload::Decline(decline) => {
            assert_eq!(decline.reason, CallEndReason::Busy);
            assert_eq!(decline.declined_at, Timestamp(now + 1));
        }
        other => panic!("expected busy decline signal, got {other:?}"),
    }

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_hang_up_call_sends_hangup_signal() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-hangup-sends-signal");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (endpoint, rx) = serve_message_capture_once(true);
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    save_call_delivery_route(&storage, &bob, &endpoint, "endpoint:call-hangup", now).await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:hangup",
            StoredCallDirection::Outgoing,
            StoredCallStatus::Connecting,
            now,
        ))
        .await
        .expect("save active call");

    let summary = sdk
        .hang_up_call_for_identity(&database_path, &alice, "call:hangup".to_owned(), now + 1)
        .await
        .expect("hang up call");

    assert_eq!(summary.status, "ended");
    assert_eq!(summary.end_reason.as_deref(), Some("completed"));
    let envelope = recv_call_signal(&rx, &bob);
    assert_eq!(envelope.call_id.0, "call:hangup");
    match envelope.payload {
        CallSignalPayload::Hangup(hangup) => {
            assert_eq!(hangup.reason, CallEndReason::Completed);
            assert_eq!(hangup.ended_at, Timestamp(now + 1));
        }
        other => panic!("expected hangup signal, got {other:?}"),
    }

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_busy_second_invite_sends_busy_decline_signal() {
    let database_path = temp_database_path("call-busy-sends-signal");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (endpoint, rx) = serve_message_capture_once(true);
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &alice, now).await;
    save_call_delivery_route(&storage, &alice, &endpoint, "endpoint:busy-decline", now).await;
    apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(&alice, "call-event:busy-first", "call:busy-first", 1, now),
        now,
    )
    .await;

    let busy = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:busy-second",
            "call:busy-second",
            2,
            now + 1,
        ),
        now + 1,
    )
    .await;

    assert_eq!(
        busy.session
            .as_ref()
            .and_then(|summary| summary.end_reason.as_deref()),
        Some("busy")
    );
    let envelope = recv_call_signal(&rx, &alice);
    assert_eq!(envelope.call_id.0, "call:busy-second");
    match envelope.payload {
        CallSignalPayload::Decline(decline) => {
            assert_eq!(decline.reason, CallEndReason::Busy);
            assert_eq!(decline.declined_at, Timestamp(now + 1));
        }
        other => panic!("expected busy decline signal, got {other:?}"),
    }

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_declines_incoming_invite_as_busy_when_active_call_is_buried_after_ended_history() {
    let database_path = temp_database_path("call-busy-active-buried");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &alice, now).await;
    storage
        .save_call_session(stored_test_call_session(
            &bob,
            &alice.user_id,
            "call:buried-active-incoming",
            StoredCallDirection::Incoming,
            StoredCallStatus::IncomingRinging,
            now,
        ))
        .await
        .expect("save buried active call");

    for index in 0..201 {
        let started_at = now + 1 + i64::from(index);
        storage
            .save_call_session(stored_test_call_session(
                &bob,
                &alice.user_id,
                &format!("call:buried-active-incoming-ended-{index}"),
                StoredCallDirection::Incoming,
                StoredCallStatus::Ended,
                started_at,
            ))
            .await
            .expect("save newer ended call");
    }

    let busy = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:buried-active-busy",
            "call:incoming-while-active-buried",
            1,
            now + 10_000,
        ),
        now + 10_000,
    )
    .await;

    let summary = busy.session.expect("busy summary");
    assert_eq!(summary.call_id, "call:incoming-while-active-buried");
    assert_eq!(summary.status, "ended");
    assert_eq!(summary.end_reason.as_deref(), Some("busy"));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_rejects_start_voice_call_when_local_device_has_active_call() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-start-active-rejected");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:already-active",
            StoredCallDirection::Outgoing,
            StoredCallStatus::OutgoingInviting,
            now,
        ))
        .await
        .expect("save active call");

    let result = sdk
        .start_voice_call_for_identity(&database_path, &alice, bob.user_id.0.clone(), now + 1)
        .await;

    assert!(result.is_err());
    let history = sdk
        .list_call_history_for_identity(&database_path, &alice, bob.user_id.0, 10)
        .await
        .expect("list call history");
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].call_id, "call:already-active");
    assert_eq!(history[0].status, "outgoing_inviting");

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_rejects_start_voice_call_when_active_call_is_buried_after_ended_history() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-start-active-buried");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:buried-active-outgoing",
            StoredCallDirection::Outgoing,
            StoredCallStatus::OutgoingInviting,
            now,
        ))
        .await
        .expect("save buried active call");

    for index in 0..201 {
        let started_at = now + 1 + i64::from(index);
        storage
            .save_call_session(stored_test_call_session(
                &alice,
                &bob.user_id,
                &format!("call:buried-active-outgoing-ended-{index}"),
                StoredCallDirection::Outgoing,
                StoredCallStatus::Ended,
                started_at,
            ))
            .await
            .expect("save newer ended call");
    }

    let result = sdk
        .start_voice_call_for_identity(&database_path, &alice, bob.user_id.0.clone(), now + 10_000)
        .await;

    assert!(result.is_err());
    let active_sessions = storage
        .list_active_call_sessions_for_device(&alice.devices[0].device_id)
        .await
        .expect("list active call sessions");
    assert_eq!(
        active_sessions
            .iter()
            .filter(|session| session.status != StoredCallStatus::Ended)
            .count(),
        1
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_start_voice_call_generates_opaque_random_call_id() {
    let sdk = HognetSdk::new();
    let first_database_path = temp_database_path("call-random-id-first");
    let second_database_path = temp_database_path("call-random-id-second");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&first_database_path, &bob, now).await;
    save_contact(&second_database_path, &bob, now).await;

    let first = sdk
        .start_voice_call_for_identity(&first_database_path, &alice, bob.user_id.0.clone(), now + 1)
        .await
        .expect("start first call");
    let second = sdk
        .start_voice_call_for_identity(
            &second_database_path,
            &alice,
            bob.user_id.0.clone(),
            now + 1,
        )
        .await
        .expect("start second call");

    assert_ne!(first.call_id, second.call_id);
    assert!(first.call_id.starts_with("call:"));
    assert!(second.call_id.starts_with("call:"));

    let _ = std::fs::remove_file(first_database_path);
    let _ = std::fs::remove_file(second_database_path);
}

#[tokio::test]
async fn sdk_blocks_call_relay_credentials_for_unknown_contact_before_http_request() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-credentials-unknown-contact");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (endpoint, rx) = serve_call_relay_credentials_once(sample_call_relay_credentials(
        "node:unknown-contact",
        vec!["turn:relay.example:3478?transport=udp".to_owned()],
        now,
    ));
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:unknown-contact",
            StoredCallDirection::Outgoing,
            StoredCallStatus::OutgoingInviting,
            now,
        ))
        .await
        .expect("save call session");
    save_call_media_relay_route(
        &storage,
        &bob,
        &endpoint,
        "endpoint:unknown-contact-credentials",
        now,
    )
    .await;

    let result = sdk
        .fetch_call_relay_credentials_for_identity(
            &database_path,
            &alice,
            "call:unknown-contact".to_owned(),
            now + 1,
        )
        .await;

    assert!(result.is_err());
    assert!(rx.try_recv().is_err());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_resolves_call_media_relay_routes_only() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-credentials-media-route");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (mailbox_endpoint, mailbox_rx) =
        serve_call_relay_credentials_once(sample_call_relay_credentials(
            "node:mailbox-should-not-be-used",
            vec!["turn:mailbox.example:3478?transport=udp".to_owned()],
            now,
        ));
    let (call_node, _call_endpoint, call_rx) = serve_call_relay_credentials_for_node_once(
        "endpoint:call-media-credentials",
        now,
        |node_id, now| {
            sample_call_relay_credentials(
                &node_id.0,
                vec!["turn:call.example:3478?transport=udp".to_owned()],
                now,
            )
        },
    );
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:media-route",
            StoredCallDirection::Outgoing,
            StoredCallStatus::OutgoingInviting,
            now,
        ))
        .await
        .expect("save call session");
    let (_mailbox_keypair, mailbox_node) = signed_node_descriptor_with(
        "endpoint:mailbox-not-call-media",
        &mailbox_endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    storage
        .save_node_descriptor(mailbox_node.clone(), now)
        .await
        .expect("save mailbox node");
    storage
        .save_node_descriptor(call_node.clone(), now)
        .await
        .expect("save call relay node");
    save_route_advertisement_with_candidates(
        &storage,
        &bob,
        vec![
            RouteCandidate {
                purpose: RoutePurpose::MessageDelivery,
                target: RouteCandidateTarget::Node {
                    node_id: mailbox_node.node_id.clone(),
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

    let summary = sdk
        .fetch_call_relay_credentials_for_identity(
            &database_path,
            &alice,
            "call:media-route".to_owned(),
            now + 1,
        )
        .await
        .expect("fetch call credentials");

    assert_eq!(summary.node_id, call_node.node_id.0);
    assert_eq!(
        summary.ice_servers[0].urls,
        vec!["turn:call.example:3478?transport=udp".to_owned()]
    );
    call_rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("call media credential endpoint should be used");
    assert!(mailbox_rx.try_recv().is_err());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_fetches_call_relay_credentials_with_signed_auth() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-credentials-signed-auth");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (call_node, _endpoint, rx) = serve_call_relay_credentials_for_node_once(
        "endpoint:signed-auth-credentials",
        now,
        |node_id, now| {
            sample_call_relay_credentials(
                &node_id.0,
                vec!["turn:signed.example:3478?transport=udp".to_owned()],
                now,
            )
        },
    );
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:signed-auth",
            StoredCallDirection::Outgoing,
            StoredCallStatus::OutgoingInviting,
            now,
        ))
        .await
        .expect("save call session");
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
            priority: 0,
            expires_at: Timestamp(now + 3_600_000),
        }],
        now,
    )
    .await;

    sdk.fetch_call_relay_credentials_for_identity(
        &database_path,
        &alice,
        "call:signed-auth".to_owned(),
        now + 1,
    )
    .await
    .expect("fetch call credentials");

    let captured = rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("credential request should be captured");
    assert_eq!(captured.path, "/v1/call-relay/credentials");
    assert_eq!(captured.auth.user_id, alice.user_id);
    assert_eq!(captured.auth.public_key, alice.public_key);
    let body_hash = hex::encode(Sha256::digest(&captured.body));
    assert_eq!(
        captured.auth.signature,
        alice.sign(
            &captured
                .auth
                .signing_bytes("POST", &captured.path, &body_hash)
        )
    );
    let request: Versioned<CallRelayCredentialRequest> =
        serde_json::from_slice(&captured.body).expect("decode credential request");
    assert_eq!(
        request.payload.call_id,
        CallId("call:signed-auth".to_owned())
    );
    assert_eq!(request.payload.media, CallMediaKind::Audio);
    assert_eq!(request.payload.requested_ttl_seconds, 600);
    assert_eq!(request.payload.requested_at, Timestamp(now + 1));
    let body_json: serde_json::Value =
        serde_json::from_slice(&captured.body).expect("decode credential request json");
    assert!(body_json["payload"].get("peer_user_id").is_none());

    let _ = std::fs::remove_file(database_path);
}

#[test]
fn sdk_redacts_turn_credentials_from_debug_summaries() {
    let summary = hognet_sdk::CallRelayCredentialsSummary {
        node_id: "node:redacted".to_owned(),
        ice_servers: vec![hognet_sdk::IceServerSummary {
            urls: vec!["turn:relay.example:3478?transport=udp".to_owned()],
            username: "turn-user-secret".to_owned(),
            credential: "turn-password-secret".to_owned(),
        }],
        realm: Some("relay.example".to_owned()),
        expires_at_millis: 1_700_000_600_000,
    };

    let debug = format!("{summary:?}");

    assert!(debug.contains("[redacted]"));
    assert!(!debug.contains("turn-user-secret"));
    assert!(!debug.contains("turn-password-secret"));
}

#[tokio::test]
async fn sdk_returns_webrtc_ready_ice_server_summary() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-credentials-webrtc-summary");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (call_node, _endpoint, _rx) = serve_call_relay_credentials_for_node_once(
        "endpoint:webrtc-summary-credentials",
        now,
        |node_id, now| {
            sample_call_relay_credentials(
                &node_id.0,
                vec![
                    "turn:relay.example:3478?transport=udp".to_owned(),
                    "turns:relay.example:5349?transport=tcp".to_owned(),
                ],
                now,
            )
        },
    );
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:webrtc-summary",
            StoredCallDirection::Outgoing,
            StoredCallStatus::OutgoingInviting,
            now,
        ))
        .await
        .expect("save call session");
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
            priority: 0,
            expires_at: Timestamp(now + 3_600_000),
        }],
        now,
    )
    .await;

    let summary = sdk
        .fetch_call_relay_credentials_for_identity(
            &database_path,
            &alice,
            "call:webrtc-summary".to_owned(),
            now + 1,
        )
        .await
        .expect("fetch call credentials");

    assert_eq!(summary.node_id, call_node.node_id.0);
    assert_eq!(summary.realm.as_deref(), Some("relay.example"));
    assert_eq!(summary.expires_at_millis, now + 600_000);
    assert_eq!(summary.ice_servers.len(), 1);
    assert_eq!(
        summary.ice_servers[0].urls,
        vec![
            "turn:relay.example:3478?transport=udp".to_owned(),
            "turns:relay.example:5349?transport=tcp".to_owned(),
        ]
    );
    assert_eq!(summary.ice_servers[0].username, "turn-user");
    assert_eq!(summary.ice_servers[0].credential, "turn-password");

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_uses_credential_response_urls_as_final_ice_urls() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-credentials-response-urls");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let response_urls = vec!["turn:issued.example:3478?transport=udp".to_owned()];
    let descriptor_urls = vec!["turn:descriptor.example:3478?transport=udp".to_owned()];
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind credential capture server");
    let address = listener.local_addr().expect("credential capture address");
    listener
        .set_nonblocking(true)
        .expect("set credential capture nonblocking");
    let endpoint = format!("http://{address}");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            "call:response-urls",
            StoredCallDirection::Outgoing,
            StoredCallStatus::OutgoingInviting,
            now,
        ))
        .await
        .expect("save call session");
    let call_node = signed_call_relay_node_descriptor_with_ice_urls(
        "endpoint:response-urls-credentials",
        &endpoint,
        descriptor_urls.clone(),
        now,
        now + 3_600_000,
    );
    let credentials =
        sample_call_relay_credentials(&call_node.node_id.0, response_urls.clone(), now);
    let _rx = serve_call_relay_credentials_on_listener_once(listener, credentials);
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
            priority: 0,
            expires_at: Timestamp(now + 3_600_000),
        }],
        now,
    )
    .await;

    let summary = sdk
        .fetch_call_relay_credentials_for_identity(
            &database_path,
            &alice,
            "call:response-urls".to_owned(),
            now + 1,
        )
        .await
        .expect("fetch call credentials");

    assert_eq!(summary.ice_servers[0].urls, response_urls);
    assert_ne!(summary.ice_servers[0].urls, descriptor_urls);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_rejects_call_relay_credentials_for_mismatched_node_id() {
    let result = fetch_test_call_relay_credentials("mismatched-node-id", |_, now| {
        sample_call_relay_credentials(
            "node:credential-response-mismatch",
            vec!["turn:mismatch.example:3478?transport=udp".to_owned()],
            now,
        )
    })
    .await;

    assert!(result.is_err());
}

#[tokio::test]
async fn sdk_rejects_expired_call_relay_credentials() {
    let result = fetch_test_call_relay_credentials("expired-credentials", |node_id, now| {
        let mut credentials = sample_call_relay_credentials(
            &node_id.0,
            vec!["turn:expired.example:3478?transport=udp".to_owned()],
            now,
        );
        credentials.expires_at = Timestamp(now);
        credentials
    })
    .await;

    assert!(result.is_err());
}

#[tokio::test]
async fn sdk_rejects_call_relay_credentials_without_turn_urls() {
    let result = fetch_test_call_relay_credentials("no-turn-urls", |node_id, now| {
        sample_call_relay_credentials(
            &node_id.0,
            vec![
                "stun:relay.example:3478".to_owned(),
                "stuns:relay.example:5349".to_owned(),
            ],
            now,
        )
    })
    .await;

    assert!(result.is_err());
}

#[tokio::test]
async fn sdk_rejects_call_relay_credentials_with_malformed_ice_urls() {
    let result = fetch_test_call_relay_credentials("malformed-ice-urls", |node_id, now| {
        sample_call_relay_credentials(
            &node_id.0,
            vec!["turn:/relay.example:3478?transport=udp".to_owned()],
            now,
        )
    })
    .await;

    assert!(result.is_err());
}

#[tokio::test]
async fn sdk_rejects_call_relay_credentials_with_empty_secret_material() {
    let result = fetch_test_call_relay_credentials("empty-secret-material", |node_id, now| {
        let mut credentials = sample_call_relay_credentials(
            &node_id.0,
            vec!["turn:empty-secret.example:3478?transport=udp".to_owned()],
            now,
        );
        credentials.username.clear();
        credentials.credential.clear();
        credentials
    })
    .await;

    assert!(result.is_err());
}

#[tokio::test]
async fn sdk_derives_missed_call_locally_on_invite_expiry() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-missed-expiry");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&database_path, &alice, now).await;
    let missed = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:missed-expired",
            "call:missed-expired",
            1,
            now - 46_000,
        ),
        now,
    )
    .await;

    let summary = missed.session.expect("missed call summary");
    assert_eq!(summary.status, "ended");
    assert_eq!(summary.end_reason.as_deref(), Some("timeout"));
    let history = sdk
        .list_call_history_for_identity(&database_path, &bob, alice.user_id.0, 10)
        .await
        .expect("list call history");
    assert_eq!(history, vec![summary]);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_treats_answered_elsewhere_as_same_user_sync_only() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("call-answered-elsewhere");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    save_contact(&database_path, &alice, now).await;
    apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        call_invite_envelope(
            &alice,
            "call-event:answered-elsewhere-invite",
            "call:answered-elsewhere",
            1,
            now,
        ),
        now,
    )
    .await;
    let ignored = apply_test_call_signal(
        &database_path,
        &bob,
        &alice,
        CallSignalEnvelope {
            event_id: CallEventId("call-event:answered-elsewhere".to_owned()),
            call_id: CallId("call:answered-elsewhere".to_owned()),
            sender_device_id: alice.devices[0].device_id.clone(),
            sequence: 2,
            sent_at: Timestamp(now + 1),
            payload: CallSignalPayload::AnsweredElsewhere(CallAnsweredElsewhere {
                answering_device_id: DeviceId("device:alice-tablet".to_owned()),
                answered_at: Timestamp(now + 1),
            }),
        },
        now + 1,
    )
    .await;

    assert!(!ignored.changed);
    assert_eq!(
        ignored.ignored_reason.as_deref(),
        Some("same_user_sync_only")
    );
    let history = sdk
        .list_call_history_for_identity(&database_path, &bob, alice.user_id.0, 10)
        .await
        .expect("list call history");
    assert_eq!(history[0].status, "incoming_ringing");

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sync_mailbox_still_fetches_from_legacy_relay_without_node_descriptor() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let bob_database_path = temp_database_path("sync-legacy-relay-mailbox-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();

    persist_relay(
        &bob_database_path,
        signed_descriptor_with_endpoints(
            "relay:legacy-mailbox-sync",
            now + 3_600_000,
            required_capabilities(),
            vec![relay_endpoint.clone()],
        ),
    )
    .await;

    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");
    assert!(
        bob_storage
            .list_node_descriptors()
            .await
            .expect("list node descriptors")
            .is_empty()
    );

    let message = encrypted_gossip_message(
        &alice,
        &bob,
        DirectMessagePayload::Text {
            text: "legacy mailbox".to_owned(),
            reply_to: None,
            forwarded_from: None,
        },
        now + 1,
    );
    post_direct_message_to_relay(&relay_endpoint, &alice, &message, now + 1)
        .await
        .expect("post direct message");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync legacy relay mailbox");
    assert_eq!(sync.received_messages, 1);
    assert_eq!(sync.acknowledged_messages, 1);

    let messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].text, "legacy mailbox");

    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn incoming_direct_metadata_updates_contact_presence_without_chat_message() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-presence-metadata");
    let bob_database_path = temp_database_path("bob-presence-metadata");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("bob storage");
    bob_storage
        .save_local_profile(StoredLocalProfile {
            local_user_id: bob.user_id.clone(),
            profile_version: 1,
            display_name: bob.display_name.clone(),
            avatar_hash: None,
            avatar_mime_type: None,
            avatar_bytes: None,
            avatar_width: None,
            avatar_height: None,
            updated_at: Timestamp(now),
        })
        .await
        .expect("save bob local profile");

    let bob_contact = Contact {
        user_id: bob.user_id.clone(),
        display_name: bob.display_name.clone(),
        public_key: bob.public_key.clone(),
        encryption_public_key: bob.encryption_public_key.clone(),
        trusted_at: Timestamp(now),
    };
    let activity_seen_at = Timestamp(now - 1234);
    let metadata_message = hognet_sdk::direct_message::encrypt_direct_message_with_metadata(
        &alice,
        &bob_contact,
        DirectMessageMetadata {
            sender_device_id: Some(DeviceId("device:alice-presence-metadata".to_owned())),
            sender_activity_seen_at: Some(activity_seen_at),
            route_advertisement: None,
        },
        DirectMessagePayload::ProfileUpdate(ProfileUpdate {
            profile_version: 1,
            display_name: alice.display_name.clone(),
            avatar_ref: None,
            updated_at: Timestamp(now - 1000),
        }),
        Timestamp(now + 1),
    )
    .expect("encrypt metadata message");
    post_direct_message_to_relay(&relay_endpoint, &alice, &metadata_message, now + 1)
        .await
        .expect("send metadata message");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync metadata message");
    assert_eq!(sync.received_messages, 0);
    assert_eq!(sync.acknowledged_messages, 1);

    let presence = bob_storage
        .contact_presence_summary(&alice.user_id, Timestamp(now + 2))
        .await
        .expect("presence summary")
        .expect("presence stored");
    assert_eq!(presence.last_seen_at, Some(activity_seen_at));
    assert_eq!(presence.online_until, None);

    let messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");
    assert!(messages.is_empty());
    let delivery = bob_storage
        .get_profile_update_delivery(&alice.user_id)
        .await
        .expect("get bob profile delivery")
        .expect("delivery exists");
    assert_eq!(delivery.profile_version, 1);
    assert_eq!(delivery.state, StoredProfileDeliveryState::Sent);
    assert_eq!(delivery.attempt_count, 1);
    assert_eq!(delivery.last_sent_at, Some(Timestamp(now + 2)));
    assert_eq!(
        delivery.next_retry_at,
        Some(Timestamp(now + 2 + 6 * 60 * 60 * 1000))
    );

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn incoming_direct_metadata_noops_when_incomplete() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-presence-metadata-noop");
    let bob_database_path = temp_database_path("bob-presence-metadata-noop");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let bob_contact = Contact {
        user_id: bob.user_id.clone(),
        display_name: bob.display_name.clone(),
        public_key: bob.public_key.clone(),
        encryption_public_key: bob.encryption_public_key.clone(),
        trusted_at: Timestamp(now),
    };
    let missing_device_message = hognet_sdk::direct_message::encrypt_direct_message_with_metadata(
        &alice,
        &bob_contact,
        DirectMessageMetadata {
            sender_device_id: None,
            sender_activity_seen_at: Some(Timestamp(now - 1000)),
            route_advertisement: None,
        },
        DirectMessagePayload::ProfileUpdate(ProfileUpdate {
            profile_version: 1,
            display_name: alice.display_name.clone(),
            avatar_ref: None,
            updated_at: Timestamp(now - 1000),
        }),
        Timestamp(now + 1),
    )
    .expect("encrypt missing device metadata");
    post_direct_message_to_relay(&relay_endpoint, &alice, &missing_device_message, now + 1)
        .await
        .expect("send missing device metadata");

    let missing_timestamp_message =
        hognet_sdk::direct_message::encrypt_direct_message_with_metadata(
            &alice,
            &bob_contact,
            DirectMessageMetadata {
                sender_device_id: Some(DeviceId("device:alice-missing-timestamp".to_owned())),
                sender_activity_seen_at: None,
                route_advertisement: None,
            },
            DirectMessagePayload::ProfileUpdate(ProfileUpdate {
                profile_version: 2,
                display_name: alice.display_name.clone(),
                avatar_ref: None,
                updated_at: Timestamp(now - 900),
            }),
            Timestamp(now + 2),
        )
        .expect("encrypt missing timestamp metadata");
    post_direct_message_to_relay(&relay_endpoint, &alice, &missing_timestamp_message, now + 2)
        .await
        .expect("send missing timestamp metadata");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync incomplete metadata");
    assert_eq!(sync.received_messages, 0);
    assert_eq!(sync.acknowledged_messages, 2);

    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("bob storage");
    assert_eq!(
        bob_storage
            .contact_presence_summary(&alice.user_id, Timestamp(now + 3))
            .await
            .expect("presence summary"),
        None
    );

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn outgoing_chat_message_piggybacks_activity_presence_metadata() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-chat-presence-metadata");
    let bob_database_path = temp_database_path("bob-chat-presence-metadata");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();
    let sent_at = now + 1;

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let alice_storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("connect alice storage");
    alice_storage
        .save_local_presence_settings(StoredLocalPresenceSettings {
            local_user_id: alice.user_id.clone(),
            presence_policy: StoredPresencePolicy::Coarse5Min,
            online_policy: StoredOnlinePolicy::ActiveChatOnly,
            updated_at: Timestamp(now),
        })
        .await
        .expect("save alice presence settings");

    sdk.send_chat_message_for_identity(
        &alice_database_path,
        &alice,
        bob.user_id.0.clone(),
        "presence piggyback".to_owned(),
        sent_at,
        None,
    )
    .await
    .expect("send chat message");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, sent_at + 1)
        .await
        .expect("sync chat message");
    assert_eq!(sync.received_messages, 1);

    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("bob storage");
    let presence = bob_storage
        .contact_presence_summary(&alice.user_id, Timestamp(sent_at + 1))
        .await
        .expect("presence summary")
        .expect("presence stored");
    assert_eq!(
        presence.last_seen_at,
        Some(Timestamp(sent_at.div_euclid(5 * 60 * 1000) * 5 * 60 * 1000))
    );
    assert_eq!(presence.online_until, None);

    let messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].text, "presence piggyback");

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn presence_update_stores_devices_and_bounds_online_until_without_chat_message() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-presence-update");
    let bob_database_path = temp_database_path("bob-presence-update");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let bob_contact = Contact {
        user_id: bob.user_id.clone(),
        display_name: bob.display_name.clone(),
        public_key: bob.public_key.clone(),
        encryption_public_key: bob.encryption_public_key.clone(),
        trusted_at: Timestamp(now),
    };
    let valid_online_until = Timestamp(now + 5 * 60 * 1000);
    let valid_presence_message = hognet_sdk::direct_message::encrypt_direct_message(
        &alice,
        &bob_contact,
        DirectMessagePayload::PresenceUpdate(PresenceUpdate {
            device_id: DeviceId("device:alice-valid-presence".to_owned()),
            presence_seq: 10,
            last_seen_at: Some(Timestamp(now - 2000)),
            online_until: Some(valid_online_until),
        }),
        Timestamp(now + 1),
    )
    .expect("encrypt valid presence update");
    post_direct_message_to_relay(&relay_endpoint, &alice, &valid_presence_message, now + 1)
        .await
        .expect("send valid presence update");

    let far_future_presence_message = hognet_sdk::direct_message::encrypt_direct_message(
        &alice,
        &bob_contact,
        DirectMessagePayload::PresenceUpdate(PresenceUpdate {
            device_id: DeviceId("device:alice-far-presence".to_owned()),
            presence_seq: 11,
            last_seen_at: Some(Timestamp(now - 1000)),
            online_until: Some(Timestamp(now + 5 * 60 * 1000 + 1)),
        }),
        Timestamp(now + 2),
    )
    .expect("encrypt far future presence update");
    post_direct_message_to_relay(
        &relay_endpoint,
        &alice,
        &far_future_presence_message,
        now + 2,
    )
    .await
    .expect("send far future presence update");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now)
        .await
        .expect("sync presence updates");
    assert_eq!(sync.received_messages, 0);
    assert_eq!(sync.acknowledged_messages, 2);

    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("bob storage");
    let presence = bob_storage
        .contact_presence_summary(&alice.user_id, Timestamp(now))
        .await
        .expect("presence summary")
        .expect("presence stored");
    assert_eq!(presence.last_seen_at, Some(Timestamp(now - 1000)));
    assert_eq!(presence.online_until, Some(valid_online_until));

    let messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");
    assert!(messages.is_empty());

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sdk_sends_explicit_presence_update_without_chat_message() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-send-presence-update");
    let bob_database_path = temp_database_path("bob-send-presence-update");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    sdk.send_presence_update_for_identity(
        &alice_database_path,
        &alice,
        bob.user_id.0.clone(),
        Some(now + 1),
        Some(now + 30_000),
        now + 2,
    )
    .await
    .expect("send presence update");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync presence update");
    assert_eq!(sync.received_messages, 0);
    assert_eq!(sync.acknowledged_messages, 1);

    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("bob storage");
    let presence = bob_storage
        .contact_presence_summary(&alice.user_id, Timestamp(now + 3))
        .await
        .expect("presence summary")
        .expect("presence stored");
    assert_eq!(presence.last_seen_at, Some(Timestamp(now + 1)));
    assert_eq!(presence.online_until, Some(Timestamp(now + 30_000)));

    let messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");
    assert!(messages.is_empty());

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn presence_update_stores_online_until_when_last_seen_matches_sequence() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-presence-same-seq");
    let bob_database_path = temp_database_path("bob-presence-same-seq");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    sdk.send_presence_update_for_identity(
        &alice_database_path,
        &alice,
        bob.user_id.0.clone(),
        Some(now),
        Some(now + 30_000),
        now,
    )
    .await
    .expect("send presence update");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 1)
        .await
        .expect("sync presence update");
    assert_eq!(sync.received_messages, 0);
    assert_eq!(sync.acknowledged_messages, 1);

    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("bob storage");
    let presence = bob_storage
        .contact_presence_summary(&alice.user_id, Timestamp(now + 1))
        .await
        .expect("presence summary")
        .expect("presence stored");
    assert_eq!(presence.last_seen_at, Some(Timestamp(now)));
    assert_eq!(presence.online_until, Some(Timestamp(now + 30_000)));

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn activity_metadata_preserves_existing_online_lease() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-presence-metadata-lease");
    let bob_database_path = temp_database_path("bob-presence-metadata-lease");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    sdk.send_presence_update_for_identity(
        &alice_database_path,
        &alice,
        bob.user_id.0.clone(),
        Some(now),
        Some(now + 30_000),
        now,
    )
    .await
    .expect("send presence update");
    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 1)
        .await
        .expect("sync presence update");

    sdk.send_chat_message_for_identity(
        &alice_database_path,
        &alice,
        bob.user_id.0.clone(),
        "metadata should not clear online".to_owned(),
        now + 2,
        None,
    )
    .await
    .expect("send chat message");
    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync chat message");
    assert_eq!(sync.received_messages, 1);

    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("bob storage");
    let presence = bob_storage
        .contact_presence_summary(&alice.user_id, Timestamp(now + 3))
        .await
        .expect("presence summary")
        .expect("presence stored");
    assert_eq!(presence.last_seen_at, Some(Timestamp(now + 2)));
    assert_eq!(presence.online_until, Some(Timestamp(now + 30_000)));

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn malformed_presence_updates_are_acked_and_do_not_block_later_text() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-malformed-presence");
    let bob_database_path = temp_database_path("bob-malformed-presence");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let bob_contact = Contact {
        user_id: bob.user_id.clone(),
        display_name: bob.display_name.clone(),
        public_key: bob.public_key.clone(),
        encryption_public_key: bob.encryption_public_key.clone(),
        trusted_at: Timestamp(now),
    };
    let too_large_seq_message = hognet_sdk::direct_message::encrypt_direct_message(
        &alice,
        &bob_contact,
        DirectMessagePayload::PresenceUpdate(PresenceUpdate {
            device_id: DeviceId("device:too-large-seq".to_owned()),
            presence_seq: u64::MAX,
            last_seen_at: Some(Timestamp(now)),
            online_until: None,
        }),
        Timestamp(now + 1),
    )
    .expect("encrypt too-large seq presence update");
    post_direct_message_to_relay(&relay_endpoint, &alice, &too_large_seq_message, now + 1)
        .await
        .expect("send too-large seq presence update");

    let empty_device_message = hognet_sdk::direct_message::encrypt_direct_message(
        &alice,
        &bob_contact,
        DirectMessagePayload::PresenceUpdate(PresenceUpdate {
            device_id: DeviceId(String::new()),
            presence_seq: 1,
            last_seen_at: Some(Timestamp(now + 1)),
            online_until: None,
        }),
        Timestamp(now + 2),
    )
    .expect("encrypt empty-device presence update");
    post_direct_message_to_relay(&relay_endpoint, &alice, &empty_device_message, now + 2)
        .await
        .expect("send empty-device presence update");

    sdk.send_chat_message_for_identity(
        &alice_database_path,
        &alice,
        bob.user_id.0.clone(),
        "presence errors should not block".to_owned(),
        now + 3,
        None,
    )
    .await
    .expect("send text after malformed presence");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 4)
        .await
        .expect("sync malformed presence and text");
    assert_eq!(sync.received_messages, 1);
    assert_eq!(sync.acknowledged_messages, 3);

    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("bob storage");
    let presence = bob_storage
        .contact_presence_summary(&alice.user_id, Timestamp(now + 4))
        .await
        .expect("presence summary")
        .expect("presence stored from later text");
    assert_eq!(presence.last_seen_at, Some(Timestamp(now + 3)));
    assert_eq!(presence.online_until, None);

    let messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].text, "presence errors should not block");

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sdk_sends_and_syncs_e2e_message_through_relay() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-e2e-send");
    let bob_database_path = temp_database_path("bob-e2e-send");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    persist_relay(
        &alice_database_path,
        signed_descriptor_with_endpoints(
            "relay:000-offline-blob",
            now + 3_600_000,
            blob_capabilities(),
            vec!["http://127.0.0.1:1".to_owned()],
        ),
    )
    .await;
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, 10).await;
    save_contact(&bob_database_path, &alice, 10).await;

    let sent = sdk
        .send_chat_message_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            "secret hello".to_owned(),
            now + 1,
            None,
        )
        .await
        .expect("send encrypted message");

    assert_eq!(sent.text, "secret hello");
    assert!(sent.is_outgoing);

    let synced = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bob mailbox");

    assert_eq!(synced.received_messages, 1);
    assert_eq!(synced.acknowledged_messages, 1);

    let bob_messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");

    assert_eq!(bob_messages.len(), 1);
    assert_eq!(bob_messages[0].text, "secret hello");
    assert_eq!(bob_messages[0].sender_user_id, alice.user_id.0);
    assert!(!bob_messages[0].is_outgoing);

    let second_sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync empty mailbox");
    assert_eq!(second_sync.received_messages, 0);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn invalid_profile_update_is_acked_and_does_not_block_later_text() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-bad-profile-before-text");
    let bob_database_path = temp_database_path("bob-bad-profile-before-text");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let bob_contact = Contact {
        user_id: bob.user_id.clone(),
        display_name: bob.display_name.clone(),
        public_key: bob.public_key.clone(),
        encryption_public_key: bob.encryption_public_key.clone(),
        trusted_at: Timestamp(now),
    };
    let bad_profile_message = hognet_sdk::direct_message::encrypt_direct_message(
        &alice,
        &bob_contact,
        DirectMessagePayload::ProfileUpdate(ProfileUpdate {
            profile_version: 1,
            display_name: alice.display_name.clone(),
            avatar_ref: Some(AvatarRef {
                transfer_id: FileTransferId("transfer:bad-profile-avatar".to_owned()),
                relay_targets: vec![BlobRelayTarget {
                    relay_id: RelayId("relay:bad-profile-avatar".to_owned()),
                    endpoints: Vec::new(),
                    session_id: BlobSessionId("blob-session:bad-profile-avatar".to_owned()),
                }],
                blob_id: BlobId("blob:bad-profile-avatar".to_owned()),
                hash: vec![1; 32],
                ciphertext_hash: vec![2; 32],
                mime_type: "image/png".to_owned(),
                size: 1,
                encrypted_size: 17,
                width: 1,
                height: 1,
                encrypted_key: vec![3; 32],
                nonce: vec![4; 24],
                expires_at: Timestamp(now + 60_000),
            }),
            updated_at: Timestamp(now),
        }),
        Timestamp(now + 1),
    )
    .expect("encrypt bad profile update");
    post_direct_message_to_relay(&relay_endpoint, &alice, &bad_profile_message, now + 1)
        .await
        .expect("send bad profile update");

    sdk.send_chat_message_for_identity(
        &alice_database_path,
        &alice,
        bob.user_id.0.clone(),
        "still delivered".to_owned(),
        now + 2,
        None,
    )
    .await
    .expect("send text after bad profile");

    let first_sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync bad profile and text");
    assert_eq!(first_sync.received_messages, 1);
    assert_eq!(first_sync.acknowledged_messages, 2);

    let messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].text, "still delivered");

    let second_sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 4)
        .await
        .expect("sync after bad profile dropped");
    assert_eq!(second_sync.received_messages, 0);
    assert_eq!(second_sync.acknowledged_messages, 0);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn same_version_conflicting_profile_does_not_overwrite_or_ack() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-conflicting-profile");
    let bob_database_path = temp_database_path("bob-conflicting-profile");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");
    let existing = StoredContactProfile {
        contact_user_id: alice.user_id.clone(),
        profile_version: 2,
        display_name: "alice stable".to_owned(),
        avatar_hash: None,
        avatar_mime_type: None,
        avatar_width: None,
        avatar_height: None,
        avatar_ref_json: None,
        avatar_cache_bytes: None,
        avatar_cached_at: None,
        updated_at: Timestamp(now),
        source_event_message_id: MessageId("message:existing-profile".to_owned()),
    };
    bob_storage
        .save_contact_profile(existing.clone())
        .await
        .expect("save existing profile");

    let bob_contact = Contact {
        user_id: bob.user_id.clone(),
        display_name: bob.display_name.clone(),
        public_key: bob.public_key.clone(),
        encryption_public_key: bob.encryption_public_key.clone(),
        trusted_at: Timestamp(now),
    };
    let conflicting_profile_message = hognet_sdk::direct_message::encrypt_direct_message(
        &alice,
        &bob_contact,
        DirectMessagePayload::ProfileUpdate(ProfileUpdate {
            profile_version: 2,
            display_name: "alice conflict".to_owned(),
            avatar_ref: None,
            updated_at: Timestamp(now),
        }),
        Timestamp(now + 1),
    )
    .expect("encrypt conflicting profile update");
    post_direct_message_to_relay(
        &relay_endpoint,
        &alice,
        &conflicting_profile_message,
        now + 1,
    )
    .await
    .expect("send conflicting profile update");

    let bob_sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync conflicting profile");
    assert_eq!(bob_sync.received_messages, 0);
    assert_eq!(bob_sync.acknowledged_messages, 1);

    let stored = bob_storage
        .get_contact_profile(&alice.user_id)
        .await
        .expect("get stored profile")
        .expect("stored profile");
    assert_eq!(stored, existing);

    let alice_sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 3)
        .await
        .expect("sync alice mailbox");
    assert_eq!(alice_sync.received_messages, 0);
    assert_eq!(alice_sync.acknowledged_messages, 0);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn same_version_identical_profile_with_missing_avatar_cache_downloads_and_acks() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-identical-profile-cache");
    let bob_database_path = temp_database_path("bob-identical-profile-cache");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();
    let avatar_bytes = tiny_png_bytes();
    let avatar_ref = upload_test_avatar_ref(
        &relay_endpoint,
        &alice,
        &bob,
        "same-version-identical",
        avatar_bytes.clone(),
        now,
    )
    .await;
    let avatar_ref_json = serde_json::to_string(&avatar_ref).expect("serialize avatar ref");

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");
    bob_storage
        .save_contact_profile(StoredContactProfile {
            contact_user_id: alice.user_id.clone(),
            profile_version: 3,
            display_name: alice.display_name.clone(),
            avatar_hash: Some(avatar_ref.hash.clone()),
            avatar_mime_type: Some(avatar_ref.mime_type.clone()),
            avatar_width: Some(avatar_ref.width),
            avatar_height: Some(avatar_ref.height),
            avatar_ref_json: Some(avatar_ref_json.clone()),
            avatar_cache_bytes: None,
            avatar_cached_at: None,
            updated_at: Timestamp(now + 1),
            source_event_message_id: MessageId("message:existing-profile-no-cache".to_owned()),
        })
        .await
        .expect("save existing profile");

    let bob_contact = Contact {
        user_id: bob.user_id.clone(),
        display_name: bob.display_name.clone(),
        public_key: bob.public_key.clone(),
        encryption_public_key: bob.encryption_public_key.clone(),
        trusted_at: Timestamp(now),
    };
    let profile_message = hognet_sdk::direct_message::encrypt_direct_message(
        &alice,
        &bob_contact,
        DirectMessagePayload::ProfileUpdate(ProfileUpdate {
            profile_version: 3,
            display_name: alice.display_name.clone(),
            avatar_ref: Some(avatar_ref),
            updated_at: Timestamp(now + 1),
        }),
        Timestamp(now + 2),
    )
    .expect("encrypt profile update");
    post_direct_message_to_relay(&relay_endpoint, &alice, &profile_message, now + 2)
        .await
        .expect("send profile update");

    let bob_sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync profile update");
    assert_eq!(bob_sync.received_messages, 0);
    assert_eq!(bob_sync.acknowledged_messages, 1);

    let cached = bob_storage
        .get_contact_profile(&alice.user_id)
        .await
        .expect("get stored profile")
        .expect("stored profile");
    assert_eq!(cached.avatar_cache_bytes, Some(avatar_bytes));
    assert_eq!(cached.avatar_cached_at, Some(Timestamp(now + 3)));

    let alice_sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 4)
        .await
        .expect("sync profile ack");
    assert_eq!(alice_sync.received_messages, 0);
    assert_eq!(alice_sync.acknowledged_messages, 1);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn newer_profile_with_failed_avatar_download_stores_metadata_without_ack() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-profile-avatar-download-fails");
    let bob_database_path = temp_database_path("bob-profile-avatar-download-fails");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();
    let avatar_ref = AvatarRef {
        transfer_id: FileTransferId("transfer:missing-avatar".to_owned()),
        relay_targets: vec![BlobRelayTarget {
            relay_id: RelayId("relay:missing-avatar".to_owned()),
            endpoints: vec!["http://127.0.0.1:9".to_owned()],
            session_id: BlobSessionId("blob-session:missing-avatar".to_owned()),
        }],
        blob_id: BlobId("blob:missing-avatar".to_owned()),
        hash: vec![1; 32],
        ciphertext_hash: vec![2; 32],
        mime_type: "image/png".to_owned(),
        size: 1,
        encrypted_size: 17,
        width: 1,
        height: 1,
        encrypted_key: vec![3; 32],
        nonce: vec![4; 24],
        expires_at: Timestamp(now + 60_000),
    };

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let bob_contact = Contact {
        user_id: bob.user_id.clone(),
        display_name: bob.display_name.clone(),
        public_key: bob.public_key.clone(),
        encryption_public_key: bob.encryption_public_key.clone(),
        trusted_at: Timestamp(now),
    };
    let profile_message = hognet_sdk::direct_message::encrypt_direct_message(
        &alice,
        &bob_contact,
        DirectMessagePayload::ProfileUpdate(ProfileUpdate {
            profile_version: 4,
            display_name: "alice avatar pending".to_owned(),
            avatar_ref: Some(avatar_ref.clone()),
            updated_at: Timestamp(now + 1),
        }),
        Timestamp(now + 2),
    )
    .expect("encrypt profile update");
    post_direct_message_to_relay(&relay_endpoint, &alice, &profile_message, now + 2)
        .await
        .expect("send profile update");

    let bob_sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync profile update");
    assert_eq!(bob_sync.received_messages, 0);
    assert_eq!(bob_sync.acknowledged_messages, 1);

    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");
    let stored = bob_storage
        .get_contact_profile(&alice.user_id)
        .await
        .expect("get stored profile")
        .expect("profile metadata stored");
    assert_eq!(stored.profile_version, 4);
    assert_eq!(stored.display_name, "alice avatar pending");
    assert_eq!(stored.avatar_hash, Some(avatar_ref.hash));
    assert_eq!(stored.avatar_cache_bytes, None);
    assert_eq!(stored.avatar_cached_at, None);

    let alice_sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 4)
        .await
        .expect("sync alice mailbox");
    assert_eq!(alice_sync.received_messages, 0);
    assert_eq!(alice_sync.acknowledged_messages, 0);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn delivery_receipt_updates_outgoing_summary_to_delivered() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-delivery-receipt");
    let bob_database_path = temp_database_path("bob-delivery-receipt");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    sdk.send_chat_message_for_identity(
        &alice_database_path,
        &alice,
        bob.user_id.0.clone(),
        "receipt hello".to_owned(),
        now + 1,
        None,
    )
    .await
    .expect("send message");

    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bob message");
    let alice_receipt_sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 3)
        .await
        .expect("sync alice delivery receipt");

    assert_eq!(alice_receipt_sync.received_messages, 0);
    assert_eq!(alice_receipt_sync.acknowledged_messages, 1);

    let alice_messages = sdk
        .list_chat_messages(
            &alice_database_path,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
        )
        .await
        .expect("list alice messages");

    assert_eq!(alice_messages.len(), 1);
    assert_eq!(alice_messages[0].delivery_status, "delivered");
    let alice_storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("alice storage");
    assert_eq!(
        alice_storage
            .contact_presence_summary(&bob.user_id, Timestamp(now + 3))
            .await
            .expect("bob presence"),
        None
    );

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn read_receipt_updates_outgoing_summary_to_read() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-read-receipt");
    let bob_database_path = temp_database_path("bob-read-receipt");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    sdk.send_chat_message_for_identity(
        &alice_database_path,
        &alice,
        bob.user_id.0.clone(),
        "read hello".to_owned(),
        now + 1,
        None,
    )
    .await
    .expect("send message");

    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bob message");
    sdk.mark_conversation_read_for_identity(
        &bob_database_path,
        &bob,
        alice.user_id.0.clone(),
        now + 3,
    )
    .await
    .expect("mark bob conversation read");
    let alice_receipt_sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 4)
        .await
        .expect("sync alice receipts");

    assert_eq!(alice_receipt_sync.received_messages, 0);
    assert_eq!(alice_receipt_sync.acknowledged_messages, 2);

    let alice_messages = sdk
        .list_chat_messages(
            &alice_database_path,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
        )
        .await
        .expect("list alice messages");

    assert_eq!(alice_messages.len(), 1);
    assert_eq!(alice_messages[0].delivery_status, "read");
    let alice_storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("alice storage");
    let bob_presence = alice_storage
        .contact_presence_summary(&bob.user_id, Timestamp(now + 4))
        .await
        .expect("bob presence")
        .expect("bob read presence");
    assert_eq!(bob_presence.last_seen_at, Some(Timestamp(now + 3)));
    assert_eq!(bob_presence.online_until, None);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn edit_text_sends_and_applies_edit_state() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-edit-text");
    let bob_database_path = temp_database_path("bob-edit-text");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let original = sdk
        .send_chat_message_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            "original".to_owned(),
            now + 1,
            None,
        )
        .await
        .expect("send original");
    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync original");

    let edited = sdk
        .edit_chat_message_text_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            original.message_id.clone(),
            "  edited text  ".to_owned(),
            now + 3,
        )
        .await
        .expect("edit text");

    assert_eq!(edited.text, "edited text");
    assert!(edited.is_edited);
    assert_eq!(edited.edited_at_millis, Some(now + 3));

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 4)
        .await
        .expect("sync edit");
    assert_eq!(sync.received_messages, 0);
    assert_eq!(sync.acknowledged_messages, 1);

    let bob_messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");
    assert_eq!(bob_messages[0].text, "edited text");
    assert!(bob_messages[0].is_edited);
    assert_eq!(bob_messages[0].edited_at_millis, Some(now + 3));

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn edit_caption_sends_and_applies_caption_state() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-edit-caption");
    let bob_database_path = temp_database_path("bob-edit-caption");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path = temp_file_path("edit-caption", "note.txt");
    let now = test_now_millis();
    std::fs::write(&source_path, b"hello").expect("write source file");

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let offer = sdk
        .create_file_offer_for_identity(
            &alice_database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "note.txt".to_owned(),
                    mime_type: "text/plain".to_owned(),
                    presentation: "file".to_owned(),
                    voice: None,
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: Some("original caption".to_owned()),
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create offer");
    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync offer");

    let edited = sdk
        .edit_file_offer_caption_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            offer.message_id.clone(),
            Some("  edited caption  ".to_owned()),
            now + 3,
        )
        .await
        .expect("edit caption");
    assert_eq!(
        edited
            .file_transfer
            .as_ref()
            .and_then(|transfer| transfer.caption.as_deref()),
        Some("edited caption")
    );
    assert!(edited.is_edited);

    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 4)
        .await
        .expect("sync caption edit");
    let bob_messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");
    assert_eq!(
        bob_messages[0]
            .file_transfer
            .as_ref()
            .and_then(|transfer| transfer.caption.as_deref()),
        Some("edited caption")
    );

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn delete_for_everyone_sets_pending_and_redacts_on_success() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("delete-everyone-success");
    let bob_database_path = temp_database_path("delete-everyone-success-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;
    let sent = sdk
        .send_chat_message_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            "remove me".to_owned(),
            now + 1,
            None,
        )
        .await
        .expect("send message");
    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync message");

    sdk.delete_chat_message_for_everyone_for_identity(
        &alice_database_path,
        &alice,
        bob.user_id.0.clone(),
        sent.message_id.clone(),
        now + 3,
    )
    .await
    .expect("delete for everyone");

    assert!(
        sdk.list_chat_messages(
            &alice_database_path,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
        )
        .await
        .expect("list alice messages")
        .is_empty()
    );

    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 4)
        .await
        .expect("sync delete");
    assert!(
        sdk.list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages")
        .is_empty()
    );

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn incoming_delete_redacts_locally_hidden_target() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("hidden-incoming-delete-alice");
    let bob_database_path = temp_database_path("hidden-incoming-delete-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;
    let sent = sdk
        .send_chat_message_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            "hide then delete".to_owned(),
            now + 1,
            None,
        )
        .await
        .expect("send message");
    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync message");
    sdk.hide_chat_message_for_identity(
        &bob_database_path,
        bob.user_id.0.clone(),
        alice.user_id.0.clone(),
        sent.message_id.clone(),
        now + 3,
    )
    .await
    .expect("hide message locally");

    assert!(
        sdk.list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list hidden messages")
        .is_empty()
    );

    sdk.delete_chat_message_for_everyone_for_identity(
        &alice_database_path,
        &alice,
        bob.user_id.0.clone(),
        sent.message_id.clone(),
        now + 4,
    )
    .await
    .expect("delete for everyone");
    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 5)
        .await
        .expect("sync delete");

    assert_eq!(sync.acknowledged_messages, 1);
    assert!(
        sdk.list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list after delete")
        .is_empty()
    );
    let stored = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage")
        .get_message(&MessageId(sent.message_id))
        .await
        .expect("get hidden message")
        .expect("hidden message exists");
    assert!(stored.is_deleted);
    assert_eq!(stored.ciphertext, Vec::<u8>::new());
    assert_eq!(stored.deleted_at, Some(Timestamp(now + 4)));

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn malformed_profile_ack_is_acked_and_does_not_block_later_text() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-bad-profile-ack-before-text");
    let bob_database_path = temp_database_path("bob-bad-profile-ack-before-text");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let alice_contact = Contact {
        user_id: alice.user_id.clone(),
        display_name: alice.display_name.clone(),
        public_key: alice.public_key.clone(),
        encryption_public_key: alice.encryption_public_key.clone(),
        trusted_at: Timestamp(now),
    };
    let bad_ack_message = hognet_sdk::direct_message::encrypt_direct_message(
        &bob,
        &alice_contact,
        DirectMessagePayload::ProfileUpdateAck(ProfileUpdateAck {
            profile_version: u64::MAX,
            avatar_hash: None,
            acknowledged_at: Timestamp(now),
        }),
        Timestamp(now + 1),
    )
    .expect("encrypt bad profile ack");
    post_direct_message_to_relay(&relay_endpoint, &bob, &bad_ack_message, now + 1)
        .await
        .expect("send bad profile ack");

    sdk.send_chat_message_for_identity(
        &bob_database_path,
        &bob,
        alice.user_id.0.clone(),
        "ack should not block".to_owned(),
        now + 2,
        None,
    )
    .await
    .expect("send text after bad ack");

    let first_sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 3)
        .await
        .expect("sync bad ack and text");
    assert_eq!(first_sync.received_messages, 1);
    assert_eq!(first_sync.acknowledged_messages, 2);

    let messages = sdk
        .list_chat_messages(
            &alice_database_path,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
        )
        .await
        .expect("list alice messages");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].text, "ack should not block");

    let second_sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 4)
        .await
        .expect("sync after bad ack dropped");
    assert_eq!(second_sync.received_messages, 0);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn incoming_delete_before_target_is_retained_and_redacts_matching_author_later() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("out-of-order-delete-alice");
    let bob_database_path = temp_database_path("out-of-order-delete-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();
    let message_id = MessageId("message:out-of-order-delete".to_owned());

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;
    SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage")
        .save_message(StoredMessage {
            message_id: message_id.clone(),
            sender: bob.user_id.clone(),
            recipient: alice.user_id.clone(),
            ciphertext: b"not delivered yet".to_vec(),
            created_at: Timestamp(now + 1),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save bob local target");

    sdk.delete_chat_message_for_everyone_for_identity(
        &bob_database_path,
        &bob,
        alice.user_id.0.clone(),
        message_id.0.clone(),
        now + 2,
    )
    .await
    .expect("send delete before target");
    let sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 3)
        .await
        .expect("sync delete before target");

    assert_eq!(sync.acknowledged_messages, 1);
    assert_eq!(
        SqliteStorage::connect(&alice_database_path)
            .await
            .expect("connect alice storage")
            .get_message(&message_id)
            .await
            .expect("get missing target"),
        None
    );

    let alice_storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("connect alice storage");
    alice_storage
        .save_message(StoredMessage {
            message_id: message_id.clone(),
            sender: bob.user_id.clone(),
            recipient: alice.user_id.clone(),
            ciphertext: b"late target".to_vec(),
            created_at: Timestamp(now + 1),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save late target");

    let stored = alice_storage
        .get_message(&message_id)
        .await
        .expect("get late target")
        .expect("late target exists");
    assert!(stored.is_deleted);
    assert_eq!(stored.ciphertext, Vec::<u8>::new());
    assert_eq!(stored.deleted_at, Some(Timestamp(now + 2)));

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn delete_for_everyone_restores_message_on_relay_failure() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("delete-everyone-failure");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    storage
        .save_message(StoredMessage {
            message_id: MessageId("message:sent-no-relay".to_owned()),
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
            ciphertext: b"keep me".to_vec(),
            created_at: Timestamp(now + 1),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save sent message");

    let error = sdk
        .delete_chat_message_for_everyone_for_identity(
            &database_path,
            &alice,
            bob.user_id.0.clone(),
            "message:sent-no-relay".to_owned(),
            now + 2,
        )
        .await
        .expect_err("delete should fail without relay");

    assert_eq!(error, HognetSdkError::InvalidRelayDescriptor);
    let messages = sdk
        .list_chat_messages(&database_path, alice.user_id.0.clone(), bob.user_id.0)
        .await
        .expect("list messages");
    assert_eq!(messages[0].text, "keep me");
    assert!(!messages[0].is_pending_delete);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn failed_text_message_rejects_edit_and_delete_lifecycle() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("failed-text-lifecycle");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    save_contact(&database_path, &bob, now).await;
    let failed = sdk
        .send_chat_message_for_identity(
            &database_path,
            &alice,
            bob.user_id.0.clone(),
            "failed original".to_owned(),
            now + 1,
            None,
        )
        .await
        .expect("save failed outgoing");
    assert_eq!(failed.delivery_status, "failed");

    let edit_error = sdk
        .edit_chat_message_text_for_identity(
            &database_path,
            &alice,
            bob.user_id.0.clone(),
            failed.message_id.clone(),
            "edited".to_owned(),
            now + 2,
        )
        .await
        .expect_err("failed message should not be editable");
    let delete_error = sdk
        .delete_chat_message_for_everyone_for_identity(
            &database_path,
            &alice,
            bob.user_id.0.clone(),
            failed.message_id.clone(),
            now + 3,
        )
        .await
        .expect_err("failed message should not be deletable for everyone");

    assert_eq!(edit_error, HognetSdkError::MessageNotEditable);
    assert_eq!(delete_error, HognetSdkError::MessageNotDeletable);
    let messages = sdk
        .list_chat_messages(&database_path, alice.user_id.0.clone(), bob.user_id.0)
        .await
        .expect("list messages");
    assert_eq!(messages[0].text, "failed original");
    assert!(!messages[0].is_edited);
    assert!(!messages[0].is_pending_delete);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn failed_file_offer_rejects_caption_edit_and_delete_lifecycle() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("failed-file-lifecycle");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    storage
        .save_message(StoredMessage {
            message_id: MessageId("message:failed-file".to_owned()),
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
            ciphertext: b"failed caption".to_vec(),
            created_at: Timestamp(now + 1),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save failed file message");
    storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: FileTransferId("transfer:failed-file".to_owned()),
            message_id: MessageId("message:failed-file".to_owned()),
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Failed,
            presentation: "file".to_owned(),
            caption: Some("failed caption".to_owned()),
            total_size: 1,
            created_at: Timestamp(now + 1),
            ready_at: None,
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save failed transfer");

    let edit_error = sdk
        .edit_file_offer_caption_for_identity(
            &database_path,
            &alice,
            bob.user_id.0.clone(),
            "message:failed-file".to_owned(),
            Some("edited caption".to_owned()),
            now + 2,
        )
        .await
        .expect_err("failed file offer should not be editable");
    let delete_error = sdk
        .delete_chat_message_for_everyone_for_identity(
            &database_path,
            &alice,
            bob.user_id.0.clone(),
            "message:failed-file".to_owned(),
            now + 3,
        )
        .await
        .expect_err("failed file offer should not be deletable");

    assert_eq!(edit_error, HognetSdkError::MessageNotEditable);
    assert_eq!(delete_error, HognetSdkError::MessageNotDeletable);
    let messages = sdk
        .list_chat_messages(&database_path, alice.user_id.0.clone(), bob.user_id.0)
        .await
        .expect("list messages");
    assert_eq!(
        messages[0]
            .file_transfer
            .as_ref()
            .and_then(|transfer| transfer.caption.as_deref()),
        Some("failed caption")
    );
    assert!(!messages[0].is_edited);
    assert!(!messages[0].is_pending_delete);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn pending_delete_target_rejects_edit_delete_and_hide_lifecycle() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("pending-delete-lifecycle");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    storage
        .save_message(StoredMessage {
            message_id: MessageId("message:pending-delete".to_owned()),
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
            ciphertext: b"pending".to_vec(),
            created_at: Timestamp(now + 1),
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
    storage
        .mark_message_pending_delete(&MessageId("message:pending-delete".to_owned()))
        .await
        .expect("mark pending delete");

    let edit_error = sdk
        .edit_chat_message_text_for_identity(
            &database_path,
            &alice,
            bob.user_id.0.clone(),
            "message:pending-delete".to_owned(),
            "edited".to_owned(),
            now + 2,
        )
        .await
        .expect_err("pending delete message should not be editable");
    let delete_error = sdk
        .delete_chat_message_for_everyone_for_identity(
            &database_path,
            &alice,
            bob.user_id.0.clone(),
            "message:pending-delete".to_owned(),
            now + 3,
        )
        .await
        .expect_err("pending delete message should not be deletable again");
    let hide_error = sdk
        .hide_chat_message_for_identity(
            &database_path,
            alice.user_id.0.clone(),
            bob.user_id.0,
            "message:pending-delete".to_owned(),
            now + 4,
        )
        .await
        .expect_err("pending delete message should not be hidden");

    assert_eq!(edit_error, HognetSdkError::MessageNotEditable);
    assert_eq!(delete_error, HognetSdkError::MessageNotDeletable);
    assert_eq!(hide_error, HognetSdkError::MessageNotDeletable);
    let stored = storage
        .get_message(&MessageId("message:pending-delete".to_owned()))
        .await
        .expect("load message")
        .expect("message");
    assert!(stored.pending_delete);
    assert!(!stored.is_deleted);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn locally_hidden_target_rejects_edit_delete_and_hide_lifecycle() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("hidden-lifecycle");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    storage
        .save_message(StoredMessage {
            message_id: MessageId("message:hidden".to_owned()),
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
            ciphertext: b"hidden".to_vec(),
            created_at: Timestamp(now + 1),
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
    storage
        .hide_message_locally(
            &MessageId("message:hidden".to_owned()),
            Timestamp(now + 2),
            "test",
        )
        .await
        .expect("hide message");

    let edit_error = sdk
        .edit_chat_message_text_for_identity(
            &database_path,
            &alice,
            bob.user_id.0.clone(),
            "message:hidden".to_owned(),
            "edited".to_owned(),
            now + 3,
        )
        .await
        .expect_err("hidden message should not be editable");
    let delete_error = sdk
        .delete_chat_message_for_everyone_for_identity(
            &database_path,
            &alice,
            bob.user_id.0.clone(),
            "message:hidden".to_owned(),
            now + 4,
        )
        .await
        .expect_err("hidden message should not be deletable");
    let hide_error = sdk
        .hide_chat_message_for_identity(
            &database_path,
            alice.user_id.0.clone(),
            bob.user_id.0,
            "message:hidden".to_owned(),
            now + 5,
        )
        .await
        .expect_err("hidden message should not be hidden again");

    assert_eq!(edit_error, HognetSdkError::MessageNotEditable);
    assert_eq!(delete_error, HognetSdkError::MessageNotDeletable);
    assert_eq!(hide_error, HognetSdkError::MessageNotDeletable);
    assert!(
        storage
            .is_message_locally_hidden(&MessageId("message:hidden".to_owned()))
            .await
            .expect("hidden state")
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn edit_relay_failure_does_not_materialize_locally() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("edit-relay-failure");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    save_contact(&database_path, &bob, now).await;
    persist_relay(
        &database_path,
        signed_descriptor_with_endpoints(
            "relay:offline-edit",
            now + 3_600_000,
            required_capabilities(),
            vec!["http://127.0.0.1:1".to_owned()],
        ),
    )
    .await;
    SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage")
        .save_message(StoredMessage {
            message_id: MessageId("message:edit-relay-failure".to_owned()),
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
            ciphertext: b"original".to_vec(),
            created_at: Timestamp(now + 1),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save sent message");

    let error = sdk
        .edit_chat_message_text_for_identity(
            &database_path,
            &alice,
            bob.user_id.0.clone(),
            "message:edit-relay-failure".to_owned(),
            "edited".to_owned(),
            now + 2,
        )
        .await
        .expect_err("edit should fail when relay send fails");

    assert_eq!(error, HognetSdkError::RelayDeliveryFailed);
    let messages = sdk
        .list_chat_messages(&database_path, alice.user_id.0.clone(), bob.user_id.0)
        .await
        .expect("list messages");
    assert_eq!(messages[0].text, "original");
    assert!(!messages[0].is_edited);
    assert_eq!(messages[0].edited_at_millis, None);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn incoming_valid_edit_updates_visible_summary() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-incoming-edit");
    let bob_database_path = temp_database_path("bob-incoming-edit");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;
    let original = sdk
        .send_chat_message_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            "before".to_owned(),
            now + 1,
            None,
        )
        .await
        .expect("send message");
    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync message");
    sdk.edit_chat_message_text_for_identity(
        &alice_database_path,
        &alice,
        bob.user_id.0.clone(),
        original.message_id,
        "after".to_owned(),
        now + 3,
    )
    .await
    .expect("edit message");

    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 4)
        .await
        .expect("sync edit");
    let messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list messages");
    assert_eq!(messages[0].text, "after");
    assert!(messages[0].is_edited);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn incoming_invalid_edit_delete_is_acked_and_not_applied() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-invalid-control");
    let bob_database_path = temp_database_path("bob-invalid-control");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;
    let original = sdk
        .send_chat_message_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            "alice text".to_owned(),
            now + 1,
            None,
        )
        .await
        .expect("send alice message");
    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync alice message");

    SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage")
        .save_message(StoredMessage {
            message_id: MessageId(original.message_id.clone()),
            sender: bob.user_id.clone(),
            recipient: alice.user_id.clone(),
            ciphertext: b"spoof".to_vec(),
            created_at: Timestamp(now + 1),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("spoof local target");

    sdk.edit_chat_message_text_for_identity(
        &bob_database_path,
        &bob,
        alice.user_id.0.clone(),
        original.message_id.clone(),
        "bad edit".to_owned(),
        now + 3,
    )
    .await
    .expect("send invalid edit");
    sdk.delete_chat_message_for_everyone_for_identity(
        &bob_database_path,
        &bob,
        alice.user_id.0.clone(),
        original.message_id.clone(),
        now + 4,
    )
    .await
    .expect("send invalid delete");

    let sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 5)
        .await
        .expect("sync invalid control events");
    assert_eq!(sync.received_messages, 0);
    assert_eq!(sync.acknowledged_messages, 3);
    let messages = sdk
        .list_chat_messages(
            &alice_database_path,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
        )
        .await
        .expect("list alice messages");
    assert_eq!(messages[0].text, "alice text");
    assert!(!messages[0].is_edited);

    let second_sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 6)
        .await
        .expect("sync empty mailbox");
    assert_eq!(second_sync.acknowledged_messages, 0);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn forward_text_message_preserves_original_author() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("forward-text");
    let local = LocalIdentity::generate("Me".to_owned(), Timestamp(1));
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(2));
    let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(3));

    save_contact(&database_path, &alice, 10).await;
    save_contact(&database_path, &bob, 11).await;
    SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage")
        .save_message(StoredMessage {
            message_id: MessageId("message:alice-original".to_owned()),
            sender: alice.user_id.clone(),
            recipient: local.user_id.clone(),
            ciphertext: b"hello".to_vec(),
            created_at: Timestamp(1_000),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save source message");

    let forwarded = sdk
        .forward_chat_message_for_identity(
            &database_path,
            &local,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
            "message:alice-original".to_owned(),
            2_000,
        )
        .await
        .unwrap();

    assert_eq!(forwarded.recipient_user_id, bob.user_id.0);
    assert_eq!(forwarded.text, "hello");
    let metadata = forwarded.forwarded.unwrap();
    assert_eq!(metadata.source_message_id, "message:alice-original");
    assert_eq!(metadata.source_author_user_id, alice.user_id.0);
    assert_eq!(metadata.source_author_name, "Alice");
    assert_eq!(metadata.original_sent_at_millis, 1_000);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn forwarding_outgoing_text_uses_local_identity_name_without_local_contact() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("forward-outgoing-text");
    let local = LocalIdentity::generate("Me".to_owned(), Timestamp(1));
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(2));
    let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(3));

    save_contact(&database_path, &alice, 10).await;
    save_contact(&database_path, &bob, 11).await;
    SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage")
        .save_message(StoredMessage {
            message_id: MessageId("message:local-original".to_owned()),
            sender: local.user_id.clone(),
            recipient: alice.user_id.clone(),
            ciphertext: b"hello from local".to_vec(),
            created_at: Timestamp(1_000),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save source message");

    let forwarded = sdk
        .forward_chat_message_for_identity(
            &database_path,
            &local,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
            "message:local-original".to_owned(),
            2_000,
        )
        .await
        .unwrap();

    let metadata = forwarded.forwarded.unwrap();
    assert_eq!(metadata.source_message_id, "message:local-original");
    assert_eq!(metadata.source_author_user_id, local.user_id.0);
    assert_eq!(metadata.source_author_name, "Me");

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn forwarding_forwarded_text_keeps_original_author() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("forward-forwarded-text");
    let local = LocalIdentity::generate("Me".to_owned(), Timestamp(1));
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(2));
    let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(3));
    let charlie = LocalIdentity::generate("Charlie".to_owned(), Timestamp(4));

    save_contact(&database_path, &alice, 10).await;
    save_contact(&database_path, &bob, 11).await;
    save_contact(&database_path, &charlie, 12).await;
    let original_forward = StoredMessageForward {
        source_message_id: MessageId("message:alice-original".to_owned()),
        source_author_user_id: alice.user_id.clone(),
        source_author_name: "Alice".to_owned(),
        original_sent_at: Timestamp(1_000),
    };
    SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage")
        .save_message(StoredMessage {
            message_id: MessageId("message:bob-forward".to_owned()),
            sender: bob.user_id.clone(),
            recipient: local.user_id.clone(),
            ciphertext: b"hello".to_vec(),
            created_at: Timestamp(2_000),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: None,
            forwarded: Some(original_forward),
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save forwarded source");

    let forwarded = sdk
        .forward_chat_message_for_identity(
            &database_path,
            &local,
            bob.user_id.0.clone(),
            charlie.user_id.0.clone(),
            "message:bob-forward".to_owned(),
            3_000,
        )
        .await
        .unwrap();

    let metadata = forwarded.forwarded.unwrap();
    assert_eq!(metadata.source_author_user_id, alice.user_id.0);
    assert_eq!(metadata.source_author_name, "Alice");
    assert_eq!(metadata.source_message_id, "message:alice-original");

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn forwarding_edited_text_uses_current_materialized_text() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let database_path = temp_database_path("forward-edited-text");
    let local = LocalIdentity::generate("Me".to_owned(), Timestamp(1));
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(2));
    let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(3));
    let now = test_now_millis();

    sdk.add_relay(&database_path, &relay_endpoint, now)
        .await
        .expect("add relay");
    save_contact(&database_path, &alice, now).await;
    save_contact(&database_path, &bob, now).await;

    let original = sdk
        .send_chat_message_for_identity(
            &database_path,
            &local,
            alice.user_id.0.clone(),
            "original text".to_owned(),
            now + 1,
            None,
        )
        .await
        .expect("send original");
    sdk.edit_chat_message_text_for_identity(
        &database_path,
        &local,
        alice.user_id.0.clone(),
        original.message_id.clone(),
        "edited text".to_owned(),
        now + 2,
    )
    .await
    .expect("edit original");

    let forwarded = sdk
        .forward_chat_message_for_identity(
            &database_path,
            &local,
            alice.user_id.0,
            bob.user_id.0,
            original.message_id,
            now + 3,
        )
        .await
        .expect("forward edited text");

    assert_eq!(forwarded.text, "edited text");

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn forwarding_edited_file_offer_uses_current_materialized_caption() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let database_path = temp_database_path("forward-edited-caption");
    let local = LocalIdentity::generate("Me".to_owned(), Timestamp(1));
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(2));
    let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(3));
    let source_path = temp_file_path("forward-edited-caption", "note.txt");
    let now = test_now_millis();
    std::fs::write(&source_path, b"hello from local").expect("write source file");

    sdk.add_relay(&database_path, &relay_endpoint, now)
        .await
        .expect("add relay");
    save_contact(&database_path, &alice, now).await;
    save_contact(&database_path, &bob, now).await;

    let source = sdk
        .create_file_offer_for_identity(
            &database_path,
            &local,
            CreateFileOfferRequest {
                recipient_user_id: alice.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "note.txt".to_owned(),
                    mime_type: "text/plain".to_owned(),
                    presentation: "file".to_owned(),
                    voice: None,
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: Some("original caption".to_owned()),
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create source file offer");
    sdk.edit_file_offer_caption_for_identity(
        &database_path,
        &local,
        alice.user_id.0.clone(),
        source.message_id.clone(),
        Some("edited caption".to_owned()),
        now + 2,
    )
    .await
    .expect("edit caption");

    let forwarded = sdk
        .forward_file_offer_for_identity(
            &database_path,
            &local,
            alice.user_id.0,
            bob.user_id.0,
            source.message_id,
            now + 3,
            now + 3_600_000,
        )
        .await
        .expect("forward edited file offer");

    assert_eq!(forwarded.caption.as_deref(), Some("edited caption"));

    let _ = std::fs::remove_file(database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_sends_and_syncs_text_reply_through_relay() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-text-reply");
    let bob_database_path = temp_database_path("bob-text-reply");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let original = sdk
        .send_chat_message_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            "original hello".to_owned(),
            now + 1,
            None,
        )
        .await
        .expect("send original");
    let reply = sdk
        .send_chat_message_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            "reply hello".to_owned(),
            now + 2,
            Some(original.message_id.clone()),
        )
        .await
        .expect("send reply");

    let local_reply = reply.reply.as_ref().expect("local reply summary");
    assert_eq!(local_reply.message_id, original.message_id);
    assert_eq!(local_reply.author_user_id, alice.user_id.0);
    assert_eq!(local_reply.preview_text, "original hello");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync bob mailbox");
    assert_eq!(sync.received_messages, 2);

    let bob_messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");
    let bob_reply = bob_messages
        .iter()
        .find(|message| message.message_id == reply.message_id)
        .expect("bob reply");
    let remote_reply = bob_reply.reply.as_ref().expect("remote reply summary");

    assert_eq!(remote_reply.message_id, original.message_id);
    assert_eq!(remote_reply.author_user_id, alice.user_id.0);
    assert_eq!(remote_reply.preview_text, "original hello");

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sdk_sends_replaces_clears_and_syncs_reactions() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-reactions");
    let bob_database_path = temp_database_path("bob-reactions");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let sent = sdk
        .send_chat_message_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            "react to me".to_owned(),
            now + 1,
            None,
        )
        .await
        .expect("send message");
    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bob message");

    let reacted = sdk
        .set_message_reaction_for_identity(
            &bob_database_path,
            &bob,
            alice.user_id.0.clone(),
            sent.message_id.clone(),
            "heart".to_owned(),
            now + 3,
        )
        .await
        .expect("set reaction");
    assert_eq!(reacted.reactions.len(), 1);
    assert_eq!(reacted.reactions[0].reaction_key, "heart");
    assert_eq!(reacted.reactions[0].emoji, "❤️");
    assert_eq!(reacted.reactions[0].count, 1);
    assert!(reacted.reactions[0].reacted_by_me);

    let alice_sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 4)
        .await
        .expect("sync alice reaction");
    assert_eq!(alice_sync.received_messages, 0);
    assert_eq!(alice_sync.acknowledged_messages, 2);
    let alice_messages = sdk
        .list_chat_messages(
            &alice_database_path,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
        )
        .await
        .expect("list alice messages");
    assert_eq!(alice_messages[0].reactions[0].reaction_key, "heart");
    assert!(!alice_messages[0].reactions[0].reacted_by_me);

    let replaced = sdk
        .set_message_reaction_for_identity(
            &bob_database_path,
            &bob,
            alice.user_id.0.clone(),
            sent.message_id.clone(),
            "angry".to_owned(),
            now + 5,
        )
        .await
        .expect("replace reaction");
    assert_eq!(replaced.reactions.len(), 1);
    assert_eq!(replaced.reactions[0].reaction_key, "angry");

    let cleared = sdk
        .clear_message_reaction_for_identity(
            &bob_database_path,
            &bob,
            alice.user_id.0.clone(),
            sent.message_id.clone(),
            now + 6,
        )
        .await
        .expect("clear reaction");
    assert!(cleared.reactions.is_empty());

    let alice_sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 7)
        .await
        .expect("sync alice replace and clear");
    assert_eq!(alice_sync.received_messages, 0);
    assert_eq!(alice_sync.acknowledged_messages, 2);

    let alice_messages = sdk
        .list_chat_messages(&alice_database_path, alice.user_id.0, bob.user_id.0)
        .await
        .expect("list alice messages after clear");
    assert!(alice_messages[0].reactions.is_empty());

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sdk_blob_client_uploads_completes_downloads_and_acks_session() {
    let relay_endpoint = serve_relay().await;
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let transfer_id = FileTransferId("transfer:sdk/blob-roundtrip?#".to_owned());
    let blob_id = BlobId("blob:sdk/blob-roundtrip-1?#".to_owned());
    let encrypted_chunk = vec![9, 8, 7, 6, 5];
    let now = test_now_millis();

    let created = blob_client::create_session(
        &relay_endpoint,
        &alice,
        &Versioned::current(BlobSessionCreate {
            transfer_id: transfer_id.clone(),
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
            total_encrypted_bytes: encrypted_chunk.len() as u64,
            chunks: vec![BlobChunkDeclaration {
                blob_id: blob_id.clone(),
                size: encrypted_chunk.len() as u32,
            }],
            requested_at: Timestamp(now),
        }),
        now,
    )
    .await
    .expect("create blob session");
    assert_eq!(created.payload.transfer_id, transfer_id);

    let uploading = blob_client::upload_chunk(
        &relay_endpoint,
        &alice,
        &transfer_id,
        &blob_id,
        encrypted_chunk.clone(),
        now + 1,
    )
    .await
    .expect("upload chunk");
    assert_eq!(uploading.payload.received_chunks, 1);

    let ready = blob_client::complete_session(
        &relay_endpoint,
        &alice,
        &Versioned::current(BlobSessionComplete {
            transfer_id: transfer_id.clone(),
        }),
        now + 2,
    )
    .await
    .expect("complete blob session");
    assert_eq!(ready.payload.status, BlobSessionStatus::Ready);

    let downloaded =
        blob_client::download_chunk(&relay_endpoint, &bob, &transfer_id, &blob_id, now + 3)
            .await
            .expect("download chunk");
    assert_eq!(downloaded, encrypted_chunk);

    let limited_downloaded = blob_client::download_chunk_limited(
        &relay_endpoint,
        &bob,
        &transfer_id,
        &blob_id,
        encrypted_chunk.len() as u64,
        now + 3,
    )
    .await
    .expect("download limited chunk");
    assert_eq!(limited_downloaded, encrypted_chunk);

    let oversized_download = blob_client::download_chunk_limited(
        &relay_endpoint,
        &bob,
        &transfer_id,
        &blob_id,
        encrypted_chunk.len() as u64 - 1,
        now + 3,
    )
    .await;
    assert!(matches!(
        oversized_download,
        Err(HognetSdkError::RelayDeliveryFailed)
    ));

    let accepted = blob_client::ack_session(
        &relay_endpoint,
        &bob,
        &Versioned::current(BlobSessionAck {
            transfer_id: transfer_id.clone(),
        }),
        now + 4,
    )
    .await
    .expect("ack blob session");
    assert_eq!(accepted.payload.status, BlobSessionStatus::Accepted);
}

#[tokio::test]
async fn sdk_blob_client_cancels_uploading_session() {
    let relay_endpoint = serve_relay().await;
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let transfer_id = FileTransferId("transfer:sdk/blob-cancel?#".to_owned());
    let now = test_now_millis();

    blob_client::create_session(
        &relay_endpoint,
        &alice,
        &Versioned::current(BlobSessionCreate {
            transfer_id: transfer_id.clone(),
            sender: alice.user_id.clone(),
            recipient: bob.user_id,
            total_encrypted_bytes: 1,
            chunks: vec![BlobChunkDeclaration {
                blob_id: BlobId("blob:sdk/blob-cancel-1?#".to_owned()),
                size: 1,
            }],
            requested_at: Timestamp(now),
        }),
        now,
    )
    .await
    .expect("create blob session");

    let cancelled = blob_client::cancel_session(
        &relay_endpoint,
        &alice,
        &Versioned::current(BlobSessionCancel {
            transfer_id: transfer_id.clone(),
        }),
        now + 1,
    )
    .await
    .expect("cancel blob session");

    assert_eq!(cancelled.payload.status, BlobSessionStatus::Cancelled);
}

#[tokio::test]
async fn sdk_rejects_empty_file_transfer_input() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("empty-file-transfer");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    save_contact(&database_path, &bob, now).await;

    let error = sdk
        .create_file_offer_for_identity(
            &database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0,
                files: Vec::new(),
                created_at_millis: now,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect_err("empty file offer should fail");

    assert_eq!(error, HognetSdkError::InvalidFileTransfer);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_validates_voice_file_inputs() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let database_path = temp_database_path("voice-input-validation");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path = temp_file_path("voice-input-validation", "voice-message.m4a");
    let oversized_path = temp_file_path("voice-input-validation", "oversized-voice.m4a");
    let now = test_now_millis();
    std::fs::write(&source_path, vec![1_u8; 4096]).expect("write voice file");
    std::fs::write(&oversized_path, vec![1_u8; 16 * 1024 * 1024 + 1])
        .expect("write oversized voice file");
    sdk.add_relay(&database_path, &relay_endpoint, now)
        .await
        .expect("add relay");
    save_contact(&database_path, &bob, now).await;

    let missing_metadata = sdk
        .create_file_offer_for_identity(
            &database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "voice-message.m4a".to_owned(),
                    mime_type: "audio/mp4".to_owned(),
                    presentation: "voice".to_owned(),
                    voice: None,
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect_err("voice without metadata should fail");
    assert_eq!(missing_metadata, HognetSdkError::InvalidFileTransfer);

    let invalid_duration = sdk
        .create_file_offer_for_identity(
            &database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "voice-message.m4a".to_owned(),
                    mime_type: "audio/mp4".to_owned(),
                    presentation: "voice".to_owned(),
                    voice: Some(VoiceMessageMetadata {
                        duration_millis: 100,
                        waveform: vec![128; 64],
                    }),
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect_err("too-short voice should fail");
    assert_eq!(invalid_duration, HognetSdkError::InvalidFileTransfer);

    let excessive_duration = sdk
        .create_file_offer_for_identity(
            &database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "voice-message.m4a".to_owned(),
                    mime_type: "audio/mp4".to_owned(),
                    presentation: "voice".to_owned(),
                    voice: Some(VoiceMessageMetadata {
                        duration_millis: 600_001,
                        waveform: vec![128; 64],
                    }),
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 2,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect_err("too-long voice should fail");
    assert_eq!(excessive_duration, HognetSdkError::InvalidFileTransfer);

    let non_voice_metadata = sdk
        .create_file_offer_for_identity(
            &database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "voice-message.m4a".to_owned(),
                    mime_type: "audio/mp4".to_owned(),
                    presentation: "file".to_owned(),
                    voice: Some(VoiceMessageMetadata {
                        duration_millis: 1_000,
                        waveform: vec![128; 64],
                    }),
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 3,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect_err("non-voice file with voice metadata should fail");
    assert_eq!(non_voice_metadata, HognetSdkError::InvalidFileTransfer);

    let invalid_mime = sdk
        .create_file_offer_for_identity(
            &database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "voice-message.m4a".to_owned(),
                    mime_type: "audio/mpeg".to_owned(),
                    presentation: "voice".to_owned(),
                    voice: Some(VoiceMessageMetadata {
                        duration_millis: 1_000,
                        waveform: vec![128; 64],
                    }),
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 4,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect_err("voice MIME must be audio/mp4");
    assert_eq!(invalid_mime, HognetSdkError::InvalidFileTransfer);

    let short_waveform = sdk
        .create_file_offer_for_identity(
            &database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "voice-message.m4a".to_owned(),
                    mime_type: "audio/mp4".to_owned(),
                    presentation: "voice".to_owned(),
                    voice: Some(VoiceMessageMetadata {
                        duration_millis: 1_000,
                        waveform: vec![128; 31],
                    }),
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 5,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect_err("too-short waveform should fail");
    assert_eq!(short_waveform, HognetSdkError::InvalidFileTransfer);

    let long_waveform = sdk
        .create_file_offer_for_identity(
            &database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "voice-message.m4a".to_owned(),
                    mime_type: "audio/mp4".to_owned(),
                    presentation: "voice".to_owned(),
                    voice: Some(VoiceMessageMetadata {
                        duration_millis: 1_000,
                        waveform: vec![128; 97],
                    }),
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 6,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect_err("too-long waveform should fail");
    assert_eq!(long_waveform, HognetSdkError::InvalidFileTransfer);

    let oversized_voice = sdk
        .create_file_offer_for_identity(
            &database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: oversized_path.clone(),
                    file_name: "oversized-voice.m4a".to_owned(),
                    mime_type: "audio/mp4".to_owned(),
                    presentation: "voice".to_owned(),
                    voice: Some(VoiceMessageMetadata {
                        duration_millis: 1_000,
                        waveform: vec![128; 64],
                    }),
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 7,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect_err("oversized voice should fail");
    assert_eq!(oversized_voice, HognetSdkError::InvalidFileTransfer);

    let valid_voice = sdk
        .create_file_offer_for_identity(
            &database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0,
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "voice-message.m4a".to_owned(),
                    mime_type: "audio/mp4".to_owned(),
                    presentation: "voice".to_owned(),
                    voice: Some(VoiceMessageMetadata {
                        duration_millis: 1_000,
                        waveform: vec![128; 64],
                    }),
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 8,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect("valid voice should create offer");
    assert_eq!(valid_voice.presentation, "voice");
    assert_eq!(valid_voice.files[0].presentation, "voice");
    assert_eq!(valid_voice.files[0].voice_duration_millis, Some(1_000));
    assert_eq!(valid_voice.files[0].voice_waveform, Some(vec![128; 64]));

    let _ = std::fs::remove_file(database_path);
    let _ = std::fs::remove_file(source_path);
    let _ = std::fs::remove_file(oversized_path);
}

#[tokio::test]
async fn sdk_validates_video_note_file_inputs() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let database_path = temp_database_path("video-note-input-validation");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path = write_video_note_source(
        "video-note-input-validation",
        "video-note.mp4",
        480,
        480,
        true,
        true,
    );
    let rectangular_track_path = write_video_note_source(
        "video-note-input-validation",
        "video-note-rectangular-track.mp4",
        1920,
        1080,
        true,
        true,
    );
    let no_audio_path = write_video_note_source(
        "video-note-input-validation",
        "video-note-no-audio.mp4",
        480,
        480,
        true,
        false,
    );
    let no_dimensions_path =
        write_video_note_source_without_dimensions("video-note-input-validation");
    let zero_dimensions_path = write_video_note_source(
        "video-note-input-validation",
        "video-note-zero-dimensions.mp4",
        0,
        0,
        true,
        true,
    );
    let now = test_now_millis();
    let metadata = video_note_metadata(5_000, 480, 480);
    let thumbnail = video_note_thumbnail("image/jpeg", 128, 128, vec![7; 256]);

    sdk.add_relay(&database_path, &relay_endpoint, now)
        .await
        .expect("add relay");
    save_contact(&database_path, &bob, now).await;

    macro_rules! offer_result {
        ($files:expr, $offset:expr) => {
            sdk.create_file_offer_for_identity(
                &database_path,
                &alice,
                CreateFileOfferRequest {
                    recipient_user_id: bob.user_id.0.clone(),
                    files: $files,
                    created_at_millis: now + $offset,
                    upload_expires_at_millis: now + 3_600_000,
                    caption: None,
                    reply_to_message_id: None,
                },
            )
            .await
        };
    }

    let missing_metadata = offer_result!(
        vec![video_note_input(
            &source_path,
            "video-note.mp4",
            "video/mp4",
            None,
            Some(thumbnail.clone()),
        )],
        1
    )
    .expect_err("video note without metadata should fail");
    assert_eq!(missing_metadata, HognetSdkError::InvalidFileTransfer);

    let missing_thumbnail = offer_result!(
        vec![video_note_input(
            &source_path,
            "video-note.mp4",
            "video/mp4",
            Some(metadata.clone()),
            None,
        )],
        2
    )
    .expect_err("video note without thumbnail should fail");
    assert_eq!(missing_thumbnail, HognetSdkError::InvalidFileTransfer);

    let metadata_on_non_video_note = offer_result!(
        vec![FileTransferInput {
            path: source_path.clone(),
            file_name: "video-note.mp4".to_owned(),
            mime_type: "video/mp4".to_owned(),
            presentation: "video".to_owned(),
            video_note_thumbnail: None,
            video_note: Some(metadata.clone()),
            voice: None,
        }],
        3
    )
    .expect_err("non-video-note metadata should fail");
    assert_eq!(
        metadata_on_non_video_note,
        HognetSdkError::InvalidFileTransfer
    );

    let thumbnail_on_non_video_note = offer_result!(
        vec![FileTransferInput {
            path: source_path.clone(),
            file_name: "video-note.mp4".to_owned(),
            mime_type: "video/mp4".to_owned(),
            presentation: "video".to_owned(),
            video_note_thumbnail: Some(thumbnail.clone()),
            video_note: None,
            voice: None,
        }],
        4
    )
    .expect_err("non-video-note thumbnail should fail");
    assert_eq!(
        thumbnail_on_non_video_note,
        HognetSdkError::InvalidFileTransfer
    );

    let quicktime = offer_result!(
        vec![video_note_input(
            &source_path,
            "video-note.mov",
            "video/quicktime",
            Some(metadata.clone()),
            Some(thumbnail.clone()),
        )],
        5
    )
    .expect_err("quicktime video note should fail");
    assert_eq!(quicktime, HognetSdkError::InvalidFileTransfer);

    let non_square = offer_result!(
        vec![video_note_input(
            &source_path,
            "video-note.mp4",
            "video/mp4",
            Some(video_note_metadata(5_000, 480, 320)),
            Some(thumbnail.clone()),
        )],
        6
    )
    .expect_err("non-square video note metadata should fail");
    assert_eq!(non_square, HognetSdkError::InvalidFileTransfer);

    let too_long = offer_result!(
        vec![video_note_input(
            &source_path,
            "video-note.mp4",
            "video/mp4",
            Some(video_note_metadata(60_001, 480, 480)),
            Some(thumbnail.clone()),
        )],
        7
    )
    .expect_err("too-long video note should fail");
    assert_eq!(too_long, HognetSdkError::InvalidFileTransfer);

    let oversized_thumbnail = offer_result!(
        vec![video_note_input(
            &source_path,
            "video-note.mp4",
            "video/mp4",
            Some(metadata.clone()),
            Some(video_note_thumbnail(
                "image/jpeg",
                128,
                128,
                vec![1; MAX_VIDEO_NOTE_THUMBNAIL_BYTES + 1],
            )),
        )],
        8
    )
    .expect_err("oversized video note thumbnail should fail");
    assert_eq!(oversized_thumbnail, HognetSdkError::InvalidFileTransfer);

    let png_thumbnail = offer_result!(
        vec![video_note_input(
            &source_path,
            "video-note.mp4",
            "video/mp4",
            Some(metadata.clone()),
            Some(video_note_thumbnail("image/png", 128, 128, vec![7; 256])),
        )],
        9
    )
    .expect_err("png video note thumbnail should fail");
    assert_eq!(png_thumbnail, HognetSdkError::InvalidFileTransfer);

    let bad_thumbnail_dimensions = offer_result!(
        vec![video_note_input(
            &source_path,
            "video-note.mp4",
            "video/mp4",
            Some(metadata.clone()),
            Some(video_note_thumbnail("image/jpeg", 96, 128, vec![7; 256])),
        )],
        10
    )
    .expect_err("bad video note thumbnail dimensions should fail");
    assert_eq!(
        bad_thumbnail_dimensions,
        HognetSdkError::InvalidFileTransfer
    );

    let no_audio = offer_result!(
        vec![video_note_input(
            &no_audio_path,
            "video-note-no-audio.mp4",
            "video/mp4",
            Some(metadata.clone()),
            Some(thumbnail.clone()),
        )],
        11
    )
    .expect_err("video note without audio should fail");
    assert_eq!(no_audio, HognetSdkError::InvalidFileTransfer);

    let no_dimensions = offer_result!(
        vec![video_note_input(
            &no_dimensions_path,
            "video-note-no-dimensions.mp4",
            "video/mp4",
            Some(metadata.clone()),
            Some(thumbnail.clone()),
        )],
        12
    )
    .expect_err("video note without parsed dimensions should fail");
    assert_eq!(no_dimensions, HognetSdkError::InvalidFileTransfer);

    let zero_dimensions = offer_result!(
        vec![video_note_input(
            &zero_dimensions_path,
            "video-note-zero-dimensions.mp4",
            "video/mp4",
            Some(video_note_metadata(5_000, 0, 0)),
            Some(thumbnail.clone()),
        )],
        13
    )
    .expect_err("video note with zero dimensions should fail");
    assert_eq!(zero_dimensions, HognetSdkError::InvalidFileTransfer);

    let valid = offer_result!(
        vec![video_note_input(
            &source_path,
            "video-note.mp4",
            "video/mp4",
            Some(metadata.clone()),
            Some(thumbnail.clone()),
        )],
        14
    )
    .expect("valid video note should create offer");
    assert_eq!(valid.presentation, "video_note");
    assert_eq!(valid.files[0].presentation, "video_note");
    assert_eq!(valid.files[0].video_note_duration_millis, Some(5_000));
    assert_eq!(valid.files[0].video_note_width, Some(480));
    assert_eq!(valid.files[0].video_note_height, Some(480));
    assert_eq!(
        valid.files[0].video_note_thumbnail_mime_type.as_deref(),
        Some("image/jpeg")
    );
    assert_eq!(valid.files[0].video_note_thumbnail_width, Some(128));
    assert_eq!(valid.files[0].video_note_thumbnail_height, Some(128));
    assert_eq!(
        valid.files[0].video_note_thumbnail_bytes.as_deref(),
        Some(thumbnail.bytes.as_slice())
    );
    assert_eq!(valid.files[0].voice_duration_millis, None);

    let rectangular_track = offer_result!(
        vec![video_note_input(
            &rectangular_track_path,
            "video-note-rectangular-track.mp4",
            "video/mp4",
            Some(metadata.clone()),
            Some(thumbnail.clone()),
        )],
        15
    )
    .expect("visually cropped video note with rectangular track metadata should create offer");
    assert_eq!(rectangular_track.files[0].video_note_width, Some(480));
    assert_eq!(rectangular_track.files[0].video_note_height, Some(480));

    let _ = std::fs::remove_file(database_path);
    let _ = std::fs::remove_file(source_path);
    let _ = std::fs::remove_file(rectangular_track_path);
    let _ = std::fs::remove_file(no_audio_path);
    let _ = std::fs::remove_file(no_dimensions_path);
    let _ = std::fs::remove_file(zero_dimensions_path);
}

#[tokio::test]
async fn sdk_exposes_stored_voice_metadata_in_file_summary() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("voice-summary");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let transfer_id = FileTransferId("transfer:voice-summary".to_owned());
    let file_id = FileId("file:voice-summary".to_owned());

    storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: transfer_id.clone(),
            message_id: MessageId("message:voice-summary".to_owned()),
            sender: UserId("user:alice".to_owned()),
            recipient: UserId("user:bob".to_owned()),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Offered,
            presentation: "voice".to_owned(),
            caption: None,
            total_size: 4096,
            created_at: Timestamp(1),
            ready_at: None,
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save voice transfer");
    storage
        .save_file_item(StoredFileItem {
            file_id: file_id.clone(),
            transfer_id: transfer_id.clone(),
            file_name: "voice-message.m4a".to_owned(),
            mime_type: "audio/mp4".to_owned(),
            presentation: "voice".to_owned(),
            size: 4096,
            file_hash: vec![1; 32],
            local_path: Some("/tmp/voice-message.m4a".to_owned()),
            status: FileItemStatus::Pending,
            file_key: None,
        })
        .await
        .expect("save voice item");
    storage
        .save_voice_message_metadata(StoredVoiceMessageMetadata {
            file_id,
            duration_millis: 42_000,
            waveform: vec![7; 64],
        })
        .await
        .expect("save voice metadata");

    let summary = sdk
        .get_file_transfer(&database_path, transfer_id.0)
        .await
        .expect("get voice summary");

    assert_eq!(summary.files[0].voice_duration_millis, Some(42_000));
    assert_eq!(summary.files[0].voice_waveform, Some(vec![7; 64]));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_syncs_file_offer_as_pending_transfer() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-file-offer");
    let bob_database_path = temp_database_path("bob-file-offer");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path = temp_file_path("file-offer", "note.txt");
    let now = test_now_millis();
    std::fs::write(&source_path, b"hello from alice").expect("write source file");

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let offered = sdk
        .create_file_offer_for_identity(
            &alice_database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "note.txt".to_owned(),
                    mime_type: "text/plain".to_owned(),
                    presentation: "file".to_owned(),
                    voice: None,
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: Some("Read this before opening".to_owned()),
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create file offer");
    assert_eq!(offered.caption.as_deref(), Some("Read this before opening"));

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bob mailbox");
    assert_eq!(sync.received_messages, 1);

    let bob_transfer = sdk
        .get_file_transfer(&bob_database_path, offered.transfer_id.clone())
        .await
        .expect("get bob transfer");
    assert_eq!(bob_transfer.status, "offered");
    assert_eq!(
        bob_transfer.caption.as_deref(),
        Some("Read this before opening")
    );
    assert_eq!(bob_transfer.files[0].file_name, "note.txt");
    assert_eq!(bob_transfer.files[0].status, "pending");

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_sends_and_syncs_voice_offer_with_metadata() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-voice-offer");
    let bob_database_path = temp_database_path("bob-voice-offer");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path = temp_file_path("voice-offer", "voice-message.m4a");
    let now = test_now_millis();
    std::fs::write(&source_path, vec![7_u8; 4096]).expect("write voice source");

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let offered = sdk
        .create_file_offer_for_identity(
            &alice_database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "voice-message.m4a".to_owned(),
                    mime_type: "audio/mp4".to_owned(),
                    presentation: "voice".to_owned(),
                    voice: Some(VoiceMessageMetadata {
                        duration_millis: 4_200,
                        waveform: vec![128; 64],
                    }),
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create voice offer");
    assert_eq!(offered.presentation, "voice");
    assert_eq!(offered.files[0].voice_duration_millis, Some(4_200));
    assert_eq!(
        offered.files[0].voice_waveform.as_deref(),
        Some(&vec![128; 64][..])
    );
    let alice_messages = sdk
        .list_chat_messages(
            &alice_database_path,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
        )
        .await
        .expect("list alice messages");
    assert_eq!(alice_messages[0].text, "Voice message (0:05)");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bob mailbox");
    assert_eq!(sync.received_messages, 1);

    let bob_transfer = sdk
        .get_file_transfer(&bob_database_path, offered.transfer_id)
        .await
        .expect("get bob transfer");
    assert_eq!(bob_transfer.presentation, "voice");
    assert_eq!(bob_transfer.files[0].voice_duration_millis, Some(4_200));
    assert_eq!(
        bob_transfer.files[0].voice_waveform.as_deref(),
        Some(&vec![128; 64][..])
    );
    let bob_messages = sdk
        .list_chat_messages(&bob_database_path, bob.user_id.0, alice.user_id.0)
        .await
        .expect("list bob messages");
    assert_eq!(bob_messages[0].text, "alice offered voice message (0:05)");

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_uploads_and_syncs_voice_ready_metadata() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-voice-ready");
    let bob_database_path = temp_database_path("bob-voice-ready");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path = temp_file_path("voice-ready", "voice-message.m4a");
    let now = test_now_millis();
    std::fs::write(&source_path, vec![9_u8; 4096]).expect("write voice source");

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let offered = sdk
        .create_file_offer_for_identity(
            &alice_database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "voice-message.m4a".to_owned(),
                    mime_type: "audio/mp4".to_owned(),
                    presentation: "voice".to_owned(),
                    voice: Some(VoiceMessageMetadata {
                        duration_millis: 59_001,
                        waveform: vec![64; 64],
                    }),
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create voice offer");
    let uploaded = sdk
        .upload_file_transfer_for_identity(
            &alice_database_path,
            &alice,
            offered.transfer_id.clone(),
            now + 2,
        )
        .await
        .expect("upload voice transfer");
    assert_eq!(uploaded.status, "ready");
    assert_eq!(uploaded.files[0].voice_duration_millis, Some(59_001));
    assert_eq!(
        uploaded.files[0].voice_waveform.as_deref(),
        Some(&vec![64; 64][..])
    );

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync bob mailbox");
    assert_eq!(sync.received_messages, 2);

    let ready = sdk
        .get_file_transfer(&bob_database_path, offered.transfer_id)
        .await
        .expect("get bob ready transfer");
    assert_eq!(ready.status, "ready");
    assert_eq!(ready.files[0].voice_duration_millis, Some(59_001));
    assert_eq!(
        ready.files[0].voice_waveform.as_deref(),
        Some(&vec![64; 64][..])
    );

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_sends_and_syncs_video_note_offer_with_metadata() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-video-note-offer");
    let bob_database_path = temp_database_path("bob-video-note-offer");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path =
        write_video_note_source("video-note-offer", "video-note.mp4", 480, 480, true, true);
    let thumbnail = video_note_thumbnail("image/webp", 128, 128, vec![3; 512]);
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let offered = sdk
        .create_file_offer_for_identity(
            &alice_database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![video_note_input(
                    &source_path,
                    "video-note.mp4",
                    "video/mp4",
                    Some(video_note_metadata(4_200, 480, 480)),
                    Some(thumbnail.clone()),
                )],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create video note offer");
    assert_eq!(offered.presentation, "video_note");
    assert_eq!(offered.files[0].video_note_duration_millis, Some(4_200));
    assert_eq!(
        offered.files[0].video_note_thumbnail_bytes.as_deref(),
        Some(thumbnail.bytes.as_slice())
    );

    let alice_messages = sdk
        .list_chat_messages(
            &alice_database_path,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
        )
        .await
        .expect("list alice messages");
    assert_eq!(alice_messages[0].text, "Video message (0:05)");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bob mailbox");
    assert_eq!(sync.received_messages, 1);

    let bob_transfer = sdk
        .get_file_transfer(&bob_database_path, offered.transfer_id)
        .await
        .expect("get bob transfer");
    assert_eq!(bob_transfer.presentation, "video_note");
    assert_eq!(bob_transfer.files[0].presentation, "video_note");
    assert_eq!(
        bob_transfer.files[0].video_note_duration_millis,
        Some(4_200)
    );
    assert_eq!(bob_transfer.files[0].video_note_width, Some(480));
    assert_eq!(bob_transfer.files[0].video_note_height, Some(480));
    assert_eq!(
        bob_transfer.files[0]
            .video_note_thumbnail_mime_type
            .as_deref(),
        Some("image/webp")
    );
    assert_eq!(
        bob_transfer.files[0].video_note_thumbnail_bytes.as_deref(),
        Some(thumbnail.bytes.as_slice())
    );
    assert_eq!(bob_transfer.files[0].voice_duration_millis, None);

    let bob_messages = sdk
        .list_chat_messages(&bob_database_path, bob.user_id.0, alice.user_id.0)
        .await
        .expect("list bob messages");
    assert_eq!(bob_messages[0].text, "alice offered video message (0:05)");

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_uploads_and_syncs_video_note_ready_metadata() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-video-note-ready");
    let bob_database_path = temp_database_path("bob-video-note-ready");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path =
        write_video_note_source("video-note-ready", "video-note.mp4", 512, 512, true, true);
    let thumbnail = video_note_thumbnail("image/jpeg", 128, 128, vec![9; 512]);
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let offered = sdk
        .create_file_offer_for_identity(
            &alice_database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![video_note_input(
                    &source_path,
                    "video-note.mp4",
                    "video/mp4",
                    Some(video_note_metadata(59_001, 512, 512)),
                    Some(thumbnail.clone()),
                )],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create video note offer");
    let uploaded = sdk
        .upload_file_transfer_for_identity(
            &alice_database_path,
            &alice,
            offered.transfer_id.clone(),
            now + 2,
        )
        .await
        .expect("upload video note transfer");
    assert_eq!(uploaded.status, "ready");
    assert_eq!(uploaded.files[0].video_note_duration_millis, Some(59_001));
    assert_eq!(
        uploaded.files[0].video_note_thumbnail_bytes.as_deref(),
        Some(thumbnail.bytes.as_slice())
    );
    assert_eq!(uploaded.files[0].voice_duration_millis, None);

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync bob mailbox");
    assert_eq!(sync.received_messages, 2);

    let ready = sdk
        .get_file_transfer(&bob_database_path, offered.transfer_id)
        .await
        .expect("get bob ready transfer");
    assert_eq!(ready.status, "ready");
    assert_eq!(ready.files[0].status, "ready");
    assert_eq!(ready.files[0].video_note_duration_millis, Some(59_001));
    assert_eq!(ready.files[0].video_note_width, Some(512));
    assert_eq!(ready.files[0].video_note_height, Some(512));
    assert_eq!(
        ready.files[0].video_note_thumbnail_bytes.as_deref(),
        Some(thumbnail.bytes.as_slice())
    );
    assert_eq!(ready.files[0].voice_duration_millis, None);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_acks_invalid_video_note_offer_without_storing_transfer() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let bob_database_path = temp_database_path("bob-invalid-video-note-offer");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();
    let transfer_id = FileTransferId("transfer:invalid-video-note-offer".to_owned());
    let bob_contact = Contact {
        user_id: bob.user_id.clone(),
        display_name: bob.display_name.clone(),
        public_key: bob.public_key.clone(),
        encryption_public_key: bob.encryption_public_key.clone(),
        trusted_at: Timestamp(now),
    };

    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&bob_database_path, &alice, now).await;

    let bad_offer = hognet_sdk::direct_message::encrypt_direct_message(
        &alice,
        &bob_contact,
        DirectMessagePayload::FileOffer(FileOffer {
            transfer_id: transfer_id.clone(),
            files: vec![FileOfferItem {
                file_id: FileId("file:invalid-video-note-offer".to_owned()),
                file_name: "video-note.mp4".to_owned(),
                mime_type: "video/mp4".to_owned(),
                presentation: FilePresentation::VideoNote,
                size: 4096,
                chunk_count: 1,
                voice: None,
                video_note: Some(hognet_protocol::VideoNoteMessageMetadata {
                    duration_millis: 5_000,
                    width: 480,
                    height: 480,
                }),
                video_note_thumbnail: None,
            }],
            presentation: FilePresentation::VideoNote,
            total_size: 4096,
            created_at: Timestamp(now + 1),
            upload_expires_at: Timestamp(now + 3_600_000),
            caption: None,
            reply_to: None,
            forwarded_from: None,
        }),
        Timestamp(now + 1),
    )
    .expect("encrypt bad video note offer");
    post_direct_message_to_relay(&relay_endpoint, &alice, &bad_offer, now + 1)
        .await
        .expect("post bad video note offer");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync invalid video note offer");
    assert_eq!(sync.received_messages, 0);
    assert_eq!(sync.acknowledged_messages, 1);

    let error = sdk
        .get_file_transfer(&bob_database_path, transfer_id.0)
        .await
        .expect_err("invalid video note transfer should not be stored");
    assert_eq!(error, HognetSdkError::InvalidFileTransfer);

    let messages = sdk
        .list_chat_messages(&bob_database_path, bob.user_id.0, alice.user_id.0)
        .await
        .expect("list bob messages");
    assert!(messages.is_empty());

    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sdk_acks_video_note_offer_with_bad_thumbnail_hash_without_storing_transfer() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let bob_database_path = temp_database_path("bob-bad-video-note-thumbnail-hash");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();
    let transfer_id = FileTransferId("transfer:bad-video-note-thumbnail-hash".to_owned());
    let bob_contact = Contact {
        user_id: bob.user_id.clone(),
        display_name: bob.display_name.clone(),
        public_key: bob.public_key.clone(),
        encryption_public_key: bob.encryption_public_key.clone(),
        trusted_at: Timestamp(now),
    };

    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&bob_database_path, &alice, now).await;

    let bad_hash_offer = hognet_sdk::direct_message::encrypt_direct_message(
        &alice,
        &bob_contact,
        DirectMessagePayload::FileOffer(FileOffer {
            transfer_id: transfer_id.clone(),
            files: vec![protocol_video_note_offer_item(
                "file:bad-video-note-thumbnail-hash",
                [9; 32],
            )],
            presentation: FilePresentation::VideoNote,
            total_size: 4096,
            created_at: Timestamp(now + 1),
            upload_expires_at: Timestamp(now + 3_600_000),
            caption: None,
            reply_to: None,
            forwarded_from: None,
        }),
        Timestamp(now + 1),
    )
    .expect("encrypt bad hash video note offer");
    post_direct_message_to_relay(&relay_endpoint, &alice, &bad_hash_offer, now + 1)
        .await
        .expect("post bad hash video note offer");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bad hash video note offer");
    assert_eq!(sync.received_messages, 0);
    assert_eq!(sync.acknowledged_messages, 1);

    let error = sdk
        .get_file_transfer(&bob_database_path, transfer_id.0)
        .await
        .expect_err("bad thumbnail hash transfer should not be stored");
    assert_eq!(error, HognetSdkError::InvalidFileTransfer);

    let messages = sdk
        .list_chat_messages(&bob_database_path, bob.user_id.0, alice.user_id.0)
        .await
        .expect("list bob messages");
    assert!(messages.is_empty());

    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sdk_acks_video_note_offer_with_mismatched_top_level_presentation_without_storing_transfer()
{
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let bob_database_path = temp_database_path("bob-video-note-presentation-mismatch");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();
    let top_video_note_transfer_id = FileTransferId("transfer:top-video-note-file-item".to_owned());
    let top_file_transfer_id = FileTransferId("transfer:top-file-video-note-item".to_owned());
    let bob_contact = Contact {
        user_id: bob.user_id.clone(),
        display_name: bob.display_name.clone(),
        public_key: bob.public_key.clone(),
        encryption_public_key: bob.encryption_public_key.clone(),
        trusted_at: Timestamp(now),
    };

    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&bob_database_path, &alice, now).await;

    let top_video_note_file_item = hognet_sdk::direct_message::encrypt_direct_message(
        &alice,
        &bob_contact,
        DirectMessagePayload::FileOffer(FileOffer {
            transfer_id: top_video_note_transfer_id.clone(),
            files: vec![FileOfferItem {
                file_id: FileId("file:top-video-note-file-item".to_owned()),
                file_name: "note.txt".to_owned(),
                mime_type: "text/plain".to_owned(),
                presentation: FilePresentation::File,
                size: 4096,
                chunk_count: 1,
                voice: None,
                video_note: None,
                video_note_thumbnail: None,
            }],
            presentation: FilePresentation::VideoNote,
            total_size: 4096,
            created_at: Timestamp(now + 1),
            upload_expires_at: Timestamp(now + 3_600_000),
            caption: None,
            reply_to: None,
            forwarded_from: None,
        }),
        Timestamp(now + 1),
    )
    .expect("encrypt top video note mismatched offer");
    post_direct_message_to_relay(&relay_endpoint, &alice, &top_video_note_file_item, now + 1)
        .await
        .expect("post top video note mismatched offer");

    let top_file_video_note_item = hognet_sdk::direct_message::encrypt_direct_message(
        &alice,
        &bob_contact,
        DirectMessagePayload::FileOffer(FileOffer {
            transfer_id: top_file_transfer_id.clone(),
            files: vec![protocol_video_note_offer_item(
                "file:top-file-video-note-item",
                protocol_video_note_thumbnail_hash(),
            )],
            presentation: FilePresentation::File,
            total_size: 4096,
            created_at: Timestamp(now + 2),
            upload_expires_at: Timestamp(now + 3_600_000),
            caption: None,
            reply_to: None,
            forwarded_from: None,
        }),
        Timestamp(now + 2),
    )
    .expect("encrypt top file mismatched offer");
    post_direct_message_to_relay(&relay_endpoint, &alice, &top_file_video_note_item, now + 2)
        .await
        .expect("post top file mismatched offer");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync mismatched presentation offers");
    assert_eq!(sync.received_messages, 0);
    assert_eq!(sync.acknowledged_messages, 2);

    for transfer_id in [top_video_note_transfer_id, top_file_transfer_id] {
        let error = sdk
            .get_file_transfer(&bob_database_path, transfer_id.0)
            .await
            .expect_err("mismatched presentation transfer should not be stored");
        assert_eq!(error, HognetSdkError::InvalidFileTransfer);
    }

    let messages = sdk
        .list_chat_messages(&bob_database_path, bob.user_id.0, alice.user_id.0)
        .await
        .expect("list bob messages");
    assert!(messages.is_empty());

    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sdk_rejects_video_note_ready_with_manifest_thumbnail() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-video-note-ready-thumbnail");
    let bob_database_path = temp_database_path("bob-video-note-ready-thumbnail");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path = write_video_note_source(
        "video-note-ready-thumbnail",
        "video-note.mp4",
        480,
        480,
        true,
        true,
    );
    let thumbnail = video_note_thumbnail("image/jpeg", 128, 128, vec![4; 256]);
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let offered = sdk
        .create_file_offer_for_identity(
            &alice_database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![video_note_input(
                    &source_path,
                    "video-note.mp4",
                    "video/mp4",
                    Some(video_note_metadata(5_000, 480, 480)),
                    Some(thumbnail),
                )],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create video note offer");
    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync video note offer");

    let offered_on_bob = sdk
        .get_file_transfer(&bob_database_path, offered.transfer_id.clone())
        .await
        .expect("get offered video note");
    let file = &offered_on_bob.files[0];
    let ready = FileReady {
        transfer_id: FileTransferId(offered.transfer_id.clone()),
        files: vec![FileManifest {
            file_id: FileId(file.file_id.clone()),
            file_name: file.file_name.clone(),
            mime_type: file.mime_type.clone(),
            presentation: FilePresentation::VideoNote,
            size: file.size,
            file_hash: [1; 32],
            file_key: [2; 32],
            chunks: vec![FileChunkManifest {
                index: 0,
                size: (file.size + 16) as u32,
                blob_id: BlobId("blob:bad-video-note-ready".to_owned()),
                plaintext_hash: [3; 32],
                ciphertext_hash: [4; 32],
                nonce: [5; 24],
            }],
            thumbnail: Some(EncryptedThumbnail {
                mime_type: "image/jpeg".to_owned(),
                nonce: [6; 24],
                ciphertext: vec![7; 32],
            }),
            voice: None,
            video_note: Some(hognet_protocol::VideoNoteMessageMetadata {
                duration_millis: 5_000,
                width: 480,
                height: 480,
            }),
        }],
        relay_targets: vec![BlobRelayTarget {
            relay_id: RelayId("relay:bad-video-note-ready".to_owned()),
            endpoints: vec![relay_endpoint.clone()],
            session_id: BlobSessionId("blob-session:bad-video-note-ready".to_owned()),
        }],
        ready_at: Timestamp(now + 3),
        expires_at: Timestamp(now + 3_600_000),
    };
    let bob_contact = Contact {
        user_id: bob.user_id.clone(),
        display_name: bob.display_name.clone(),
        public_key: bob.public_key.clone(),
        encryption_public_key: bob.encryption_public_key.clone(),
        trusted_at: Timestamp(now),
    };
    let ready_message = hognet_sdk::direct_message::encrypt_direct_message(
        &alice,
        &bob_contact,
        DirectMessagePayload::FileReady(ready),
        Timestamp(now + 3),
    )
    .expect("encrypt bad video note ready");
    post_direct_message_to_relay(&relay_endpoint, &alice, &ready_message, now + 3)
        .await
        .expect("post bad video note ready");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 4)
        .await
        .expect("sync bad video note ready");
    assert_eq!(sync.received_messages, 0);
    assert_eq!(sync.acknowledged_messages, 1);

    let unchanged = sdk
        .get_file_transfer(&bob_database_path, offered.transfer_id)
        .await
        .expect("get unchanged video note transfer");
    assert_eq!(unchanged.status, "offered");
    assert_eq!(unchanged.files[0].status, "pending");

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_acks_duplicate_file_id_offer_without_storing_transfer() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let bob_database_path = temp_database_path("bob-duplicate-file-id-offer");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();
    let transfer_id = FileTransferId("transfer:duplicate-file-id-offer".to_owned());
    let file_id = FileId("file:duplicate-offer".to_owned());
    let bob_contact = Contact {
        user_id: bob.user_id.clone(),
        display_name: bob.display_name.clone(),
        public_key: bob.public_key.clone(),
        encryption_public_key: bob.encryption_public_key.clone(),
        trusted_at: Timestamp(now),
    };

    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");

    let duplicate_offer = hognet_sdk::direct_message::encrypt_direct_message(
        &alice,
        &bob_contact,
        DirectMessagePayload::FileOffer(hognet_protocol::FileOffer {
            transfer_id: transfer_id.clone(),
            files: vec![
                hognet_protocol::FileOfferItem {
                    file_id: file_id.clone(),
                    file_name: "a.txt".to_owned(),
                    mime_type: "text/plain".to_owned(),
                    presentation: hognet_protocol::FilePresentation::File,
                    size: 4096,
                    chunk_count: 1,
                    voice: None,
                    video_note_thumbnail: None,
                    video_note: None,
                },
                hognet_protocol::FileOfferItem {
                    file_id,
                    file_name: "b.txt".to_owned(),
                    mime_type: "text/plain".to_owned(),
                    presentation: hognet_protocol::FilePresentation::File,
                    size: 4096,
                    chunk_count: 1,
                    voice: None,
                    video_note_thumbnail: None,
                    video_note: None,
                },
            ],
            presentation: hognet_protocol::FilePresentation::MediaGroup,
            total_size: 8192,
            created_at: Timestamp(now + 1),
            upload_expires_at: Timestamp(now + 3_600_000),
            caption: None,
            reply_to: None,
            forwarded_from: None,
        }),
        Timestamp(now + 1),
    )
    .expect("encrypt duplicate offer");
    post_direct_message_to_relay(&relay_endpoint, &alice, &duplicate_offer, now + 1)
        .await
        .expect("post duplicate offer");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync duplicate offer");
    assert_eq!(sync.received_messages, 0);
    assert_eq!(sync.acknowledged_messages, 1);

    let error = sdk
        .get_file_transfer(&bob_database_path, transfer_id.0)
        .await
        .expect_err("duplicate offer transfer should not be stored");
    assert_eq!(error, HognetSdkError::InvalidFileTransfer);

    let messages = sdk
        .list_chat_messages(&bob_database_path, bob.user_id.0, alice.user_id.0)
        .await
        .expect("list bob messages");
    assert!(messages.is_empty());

    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sdk_sends_and_syncs_file_offer_reply() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-file-offer-reply");
    let bob_database_path = temp_database_path("bob-file-offer-reply");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path = temp_file_path("file-offer-reply", "reply-note.txt");
    let now = test_now_millis();
    std::fs::write(&source_path, b"hello from alice").expect("write source file");

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let original = sdk
        .send_chat_message_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            "file context".to_owned(),
            now + 1,
            None,
        )
        .await
        .expect("send context");
    let offered = sdk
        .create_file_offer_for_identity(
            &alice_database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "reply-note.txt".to_owned(),
                    mime_type: "text/plain".to_owned(),
                    presentation: "file".to_owned(),
                    voice: None,
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 2,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: Some(original.message_id.clone()),
            },
        )
        .await
        .expect("create file offer reply");

    let alice_messages = sdk
        .list_chat_messages(
            &alice_database_path,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
        )
        .await
        .expect("list alice messages");
    let alice_offer_message = alice_messages
        .iter()
        .find(|message| message.message_id == offered.message_id)
        .expect("alice offer message");
    assert_eq!(
        alice_offer_message
            .reply
            .as_ref()
            .map(|reply| &reply.message_id),
        Some(&original.message_id)
    );

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync bob mailbox");
    assert_eq!(sync.received_messages, 2);

    let bob_messages = sdk
        .list_chat_messages(&bob_database_path, bob.user_id.0, alice.user_id.0)
        .await
        .expect("list bob messages");
    let bob_offer_message = bob_messages
        .iter()
        .find(|message| message.message_id == offered.message_id)
        .expect("bob offer message");
    let reply = bob_offer_message.reply.as_ref().expect("file offer reply");

    assert_eq!(reply.message_id, original.message_id);
    assert_eq!(reply.preview_text, "file context");

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_forwards_file_offer_with_original_author_metadata() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let database_path = temp_database_path("forward-file-offer");
    let local = LocalIdentity::generate("Me".to_owned(), Timestamp(1));
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(2));
    let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(3));
    let source_path = temp_file_path("forward-file-offer", "note.txt");
    let now = test_now_millis();
    std::fs::write(&source_path, b"hello from local").expect("write source file");

    sdk.add_relay(&database_path, &relay_endpoint, now)
        .await
        .expect("add relay");
    save_contact(&database_path, &alice, now).await;
    save_contact(&database_path, &bob, now).await;

    let source = sdk
        .create_file_offer_for_identity(
            &database_path,
            &local,
            CreateFileOfferRequest {
                recipient_user_id: alice.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "note.txt".to_owned(),
                    mime_type: "text/plain".to_owned(),
                    presentation: "file".to_owned(),
                    voice: None,
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: Some("Forward this note".to_owned()),
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create source file offer");

    let forwarded = sdk
        .forward_file_offer_for_identity(
            &database_path,
            &local,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
            source.message_id.clone(),
            now + 2,
            now + 3_600_000,
        )
        .await
        .expect("forward file offer");

    assert_eq!(forwarded.contact_user_id, bob.user_id.0);
    assert_eq!(forwarded.caption.as_deref(), Some("Forward this note"));
    assert_eq!(forwarded.files[0].file_name, "note.txt");
    assert_eq!(forwarded.files[0].local_path, Some(source_path.clone()));

    let messages = sdk
        .list_chat_messages(&database_path, local.user_id.0.clone(), bob.user_id.0)
        .await
        .expect("list bob messages");
    let forwarded_message = messages
        .iter()
        .find(|message| message.message_id == forwarded.message_id)
        .expect("forwarded message");
    let metadata = forwarded_message
        .forwarded
        .as_ref()
        .expect("forward metadata");
    assert_eq!(metadata.source_message_id, source.message_id);
    assert_eq!(metadata.source_author_user_id, local.user_id.0);
    assert_eq!(metadata.source_author_name, "Me");

    let _ = std::fs::remove_file(database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_forwards_voice_offer_with_metadata() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let database_path = temp_database_path("forward-voice-offer");
    let local = LocalIdentity::generate("Me".to_owned(), Timestamp(1));
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(2));
    let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(3));
    let source_path = temp_file_path("forward-voice-offer", "voice-message.m4a");
    let now = test_now_millis();
    std::fs::write(&source_path, vec![5_u8; 4096]).expect("write voice source");

    sdk.add_relay(&database_path, &relay_endpoint, now)
        .await
        .expect("add relay");
    save_contact(&database_path, &alice, now).await;
    save_contact(&database_path, &bob, now).await;

    let source = sdk
        .create_file_offer_for_identity(
            &database_path,
            &local,
            CreateFileOfferRequest {
                recipient_user_id: alice.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "voice-message.m4a".to_owned(),
                    mime_type: "audio/mp4".to_owned(),
                    presentation: "voice".to_owned(),
                    voice: Some(VoiceMessageMetadata {
                        duration_millis: 12_345,
                        waveform: vec![32; 64],
                    }),
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create source voice offer");

    let forwarded = sdk
        .forward_file_offer_for_identity(
            &database_path,
            &local,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
            source.message_id,
            now + 2,
            now + 3_600_000,
        )
        .await
        .expect("forward voice offer");

    assert_eq!(forwarded.contact_user_id, bob.user_id.0);
    assert_eq!(forwarded.presentation, "voice");
    assert_eq!(forwarded.files[0].voice_duration_millis, Some(12_345));
    assert_eq!(
        forwarded.files[0].voice_waveform.as_deref(),
        Some(&vec![32; 64][..])
    );

    let _ = std::fs::remove_file(database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_forwards_video_note_offer_with_metadata() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let database_path = temp_database_path("forward-video-note-offer");
    let local = LocalIdentity::generate("Me".to_owned(), Timestamp(1));
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(2));
    let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(3));
    let source_path = write_video_note_source(
        "forward-video-note-offer",
        "video-note.mp4",
        480,
        480,
        true,
        true,
    );
    let thumbnail = video_note_thumbnail("image/jpeg", 128, 128, vec![8; 512]);
    let now = test_now_millis();

    sdk.add_relay(&database_path, &relay_endpoint, now)
        .await
        .expect("add relay");
    save_contact(&database_path, &alice, now).await;
    save_contact(&database_path, &bob, now).await;

    let source = sdk
        .create_file_offer_for_identity(
            &database_path,
            &local,
            CreateFileOfferRequest {
                recipient_user_id: alice.user_id.0.clone(),
                files: vec![video_note_input(
                    &source_path,
                    "video-note.mp4",
                    "video/mp4",
                    Some(video_note_metadata(12_345, 480, 480)),
                    Some(thumbnail.clone()),
                )],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create source video note offer");

    let forwarded = sdk
        .forward_file_offer_for_identity(
            &database_path,
            &local,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
            source.message_id,
            now + 2,
            now + 3_600_000,
        )
        .await
        .expect("forward video note offer");

    assert_eq!(forwarded.contact_user_id, bob.user_id.0);
    assert_eq!(forwarded.presentation, "video_note");
    assert_eq!(forwarded.files[0].presentation, "video_note");
    assert_eq!(forwarded.files[0].video_note_duration_millis, Some(12_345));
    assert_eq!(forwarded.files[0].video_note_width, Some(480));
    assert_eq!(forwarded.files[0].video_note_height, Some(480));
    assert_eq!(
        forwarded.files[0].video_note_thumbnail_bytes.as_deref(),
        Some(thumbnail.bytes.as_slice())
    );
    assert_eq!(forwarded.files[0].voice_duration_millis, None);

    let _ = std::fs::remove_file(database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_explains_file_upload_relay_failure_after_offer_delivery() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-file-upload-failure");
    let bob_database_path = temp_database_path("bob-file-upload-failure");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path = temp_file_path("file-upload-failure", "note.txt");
    let now = test_now_millis();
    std::fs::write(&source_path, b"hello from alice").expect("write source file");

    persist_relay(
        &alice_database_path,
        signed_descriptor_with_endpoints(
            "relay:mailbox",
            now + 3_600_000,
            required_capabilities(),
            vec![relay_endpoint.clone()],
        ),
    )
    .await;
    persist_relay(
        &alice_database_path,
        signed_descriptor_with_endpoints(
            "relay:offline-blob",
            now + 3_600_000,
            blob_capabilities(),
            vec!["http://127.0.0.1:1".to_owned()],
        ),
    )
    .await;
    persist_relay(
        &bob_database_path,
        signed_descriptor_with_endpoints(
            "relay:mailbox",
            now + 3_600_000,
            required_capabilities(),
            vec![relay_endpoint],
        ),
    )
    .await;
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let offered = sdk
        .create_file_offer_for_identity(
            &alice_database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "note.txt".to_owned(),
                    mime_type: "text/plain".to_owned(),
                    presentation: "file".to_owned(),
                    voice: None,
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create file offer");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bob mailbox");
    assert_eq!(sync.received_messages, 1);

    let error = sdk
        .upload_file_transfer_for_identity(
            &alice_database_path,
            &alice,
            offered.transfer_id.clone(),
            now + 3,
        )
        .await
        .expect_err("upload should explain blob relay failure");

    let HognetSdkError::FileTransferFailed(message) = error else {
        panic!("expected file transfer failure with upload stage, got {error:?}");
    };
    assert!(message.contains("blob upload failed"));
    assert!(message.contains("create session"));

    let failed = sdk
        .get_file_transfer(&alice_database_path, offered.transfer_id)
        .await
        .expect("get failed transfer");
    assert_eq!(failed.status, "failed");

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_rejects_file_upload_when_source_changed_after_offer() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-file-mutated");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path = temp_file_path("file-mutated", "note.txt");
    let now = test_now_millis();
    std::fs::write(&source_path, b"original").expect("write source file");

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    save_contact(&alice_database_path, &bob, now).await;

    let offered = sdk
        .create_file_offer_for_identity(
            &alice_database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0,
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "note.txt".to_owned(),
                    mime_type: "text/plain".to_owned(),
                    presentation: "file".to_owned(),
                    voice: None,
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create file offer");

    std::fs::write(&source_path, b"changed!").expect("mutate source file");
    let error = sdk
        .upload_file_transfer_for_identity(
            &alice_database_path,
            &alice,
            offered.transfer_id.clone(),
            now + 2,
        )
        .await
        .expect_err("upload should reject mutated source");
    assert_eq!(error, HognetSdkError::InvalidFileTransfer);

    let failed = sdk
        .get_file_transfer(&alice_database_path, offered.transfer_id)
        .await
        .expect("get failed transfer");
    assert_eq!(failed.status, "failed");

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_rejects_upload_with_stale_voice_metadata_on_non_voice_item() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("stale-voice-upload");
    let source_path = temp_file_path("stale-voice-upload", "note.txt");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let transfer_id = FileTransferId("transfer:stale-voice-upload".to_owned());
    let file_id = FileId("file:stale-voice-upload".to_owned());
    let now = test_now_millis();
    let file_payload = b"plain text attachment".to_vec();
    std::fs::write(&source_path, &file_payload).expect("write source file");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: transfer_id.clone(),
            message_id: MessageId("message:stale-voice-upload".to_owned()),
            sender: alice.user_id.clone(),
            recipient: bob.user_id,
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Offered,
            presentation: "file".to_owned(),
            caption: None,
            total_size: file_payload.len() as u64,
            created_at: Timestamp(now),
            ready_at: None,
            expires_at: Some(Timestamp(now + 3_600_000)),
            relay_targets_json: None,
        })
        .await
        .expect("save transfer");
    storage
        .save_file_item(StoredFileItem {
            file_id: file_id.clone(),
            transfer_id: transfer_id.clone(),
            file_name: "note.txt".to_owned(),
            mime_type: "text/plain".to_owned(),
            presentation: "file".to_owned(),
            size: file_payload.len() as u64,
            file_hash: Sha256::digest(&file_payload).to_vec(),
            local_path: Some(source_path.clone()),
            status: FileItemStatus::Pending,
            file_key: None,
        })
        .await
        .expect("save file item");
    storage
        .save_voice_message_metadata(StoredVoiceMessageMetadata {
            file_id,
            duration_millis: 1_000,
            waveform: vec![128; 64],
        })
        .await
        .expect("save stale voice metadata");

    let error = sdk
        .upload_file_transfer_for_identity(&database_path, &alice, transfer_id.0.clone(), now + 1)
        .await
        .expect_err("upload should reject stale voice metadata");
    assert_eq!(error, HognetSdkError::InvalidFileTransfer);

    let failed = sdk
        .get_file_transfer(&database_path, transfer_id.0)
        .await
        .expect("get failed transfer");
    assert_eq!(failed.status, "failed");

    let _ = std::fs::remove_file(database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_uploads_syncs_downloads_and_acks_file_transfer() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-file-roundtrip");
    let bob_database_path = temp_database_path("bob-file-roundtrip");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path = temp_file_path("file-roundtrip", "hello.txt");
    let download_dir =
        std::env::temp_dir().join(format!("hognet-sdk-download-{}", test_now_millis()));
    let now = test_now_millis();
    let file_payload = vec![42_u8; 1024 * 1024];
    std::fs::write(&source_path, &file_payload).expect("write source file");

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let offered = sdk
        .create_file_offer_for_identity(
            &alice_database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "hello.txt".to_owned(),
                    mime_type: "text/plain".to_owned(),
                    presentation: "file".to_owned(),
                    voice: None,
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create file offer");
    let uploaded = sdk
        .upload_file_transfer_for_identity(
            &alice_database_path,
            &alice,
            offered.transfer_id.clone(),
            now + 2,
        )
        .await
        .expect("upload transfer");
    assert_eq!(uploaded.status, "ready");

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync bob mailbox");
    assert_eq!(sync.received_messages, 2);

    let ready = sdk
        .get_file_transfer(&bob_database_path, offered.transfer_id.clone())
        .await
        .expect("get ready transfer");
    assert_eq!(ready.status, "ready");
    assert_eq!(ready.files[0].status, "ready");

    let downloaded = sdk
        .download_file_transfer_for_identity(
            &bob_database_path,
            &bob,
            offered.transfer_id.clone(),
            download_dir.to_string_lossy().into_owned(),
            now + 4,
        )
        .await
        .expect("download transfer");
    assert_eq!(downloaded.status, "stored_local");
    assert_eq!(downloaded.files[0].status, "stored_local");
    let local_path = downloaded.files[0]
        .local_path
        .as_ref()
        .expect("local path after download");
    assert_eq!(
        std::fs::read(local_path).expect("read downloaded file"),
        file_payload
    );

    let alice_sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 5)
        .await
        .expect("sync alice ack");
    assert_eq!(alice_sync.received_messages, 1);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_file(source_path);
    let _ = std::fs::remove_dir_all(download_dir);
}

#[tokio::test]
async fn sdk_rejects_downloaded_video_note_without_audio() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let bob_database_path = temp_database_path("bob-video-note-download-no-audio");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let transfer_id = FileTransferId("transfer:video-note-download-no-audio".to_owned());
    let file_id = FileId("file:video-note-download-no-audio".to_owned());
    let download_dir = std::env::temp_dir().join(format!(
        "hognet-sdk-video-note-download-{}",
        test_now_millis()
    ));
    let now = test_now_millis();
    let file_payload = minimal_video_note_mp4(480, 480, true, false);
    let file_key = [13_u8; 32];
    let encrypted = encrypt_file_chunk(&file_key, &file_payload).expect("encrypt video note chunk");
    let created = blob_client::create_session(
        &relay_endpoint,
        &alice,
        &Versioned::current(BlobSessionCreate {
            transfer_id: transfer_id.clone(),
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
            total_encrypted_bytes: encrypted.ciphertext.len() as u64,
            chunks: vec![BlobChunkDeclaration {
                blob_id: BlobId("blob:video-note-download-no-audio".to_owned()),
                size: encrypted.ciphertext.len() as u32,
            }],
            requested_at: Timestamp(now),
        }),
        now,
    )
    .await
    .expect("create blob session");
    blob_client::upload_chunk(
        &relay_endpoint,
        &alice,
        &transfer_id,
        &BlobId("blob:video-note-download-no-audio".to_owned()),
        encrypted.ciphertext.clone(),
        now + 1,
    )
    .await
    .expect("upload blob chunk");
    blob_client::complete_session(
        &relay_endpoint,
        &alice,
        &Versioned::current(BlobSessionComplete {
            transfer_id: transfer_id.clone(),
        }),
        now + 2,
    )
    .await
    .expect("complete blob session");

    save_contact(&bob_database_path, &alice, now).await;
    let storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");
    storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: transfer_id.clone(),
            message_id: MessageId("message:video-note-download-no-audio".to_owned()),
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
            direction: FileTransferDirection::Incoming,
            status: FileTransferStatus::Ready,
            presentation: "video_note".to_owned(),
            caption: None,
            total_size: file_payload.len() as u64,
            created_at: Timestamp(now),
            ready_at: Some(Timestamp(now + 2)),
            expires_at: Some(Timestamp(now + 3_600_000)),
            relay_targets_json: Some(
                serde_json::to_string(&vec![BlobRelayTarget {
                    relay_id: RelayId("relay:video-note-download-no-audio".to_owned()),
                    endpoints: vec![relay_endpoint.clone()],
                    session_id: created.payload.session_id,
                }])
                .expect("serialize relay targets"),
            ),
        })
        .await
        .expect("save ready transfer");
    storage
        .save_file_item_with_media_metadata(
            StoredFileItem {
                file_id: file_id.clone(),
                transfer_id: transfer_id.clone(),
                file_name: "video-note.mp4".to_owned(),
                mime_type: "video/mp4".to_owned(),
                presentation: "video_note".to_owned(),
                size: file_payload.len() as u64,
                file_hash: Sha256::digest(&file_payload).to_vec(),
                local_path: None,
                status: FileItemStatus::Ready,
                file_key: Some(file_key.to_vec()),
            },
            None,
            Some(StoredVideoNoteMessageMetadata {
                file_id: file_id.clone(),
                duration_millis: 5_000,
                width: 480,
                height: 480,
                thumbnail_mime_type: "image/jpeg".to_owned(),
                thumbnail_width: 128,
                thumbnail_height: 128,
                thumbnail_bytes: vec![1; 256],
                thumbnail_hash: Sha256::digest(vec![1; 256]).to_vec(),
            }),
        )
        .await
        .expect("save ready file item");
    storage
        .save_file_chunk(StoredFileChunk {
            file_id: file_id.clone(),
            chunk_index: 0,
            blob_id: BlobId("blob:video-note-download-no-audio".to_owned()),
            relay_id: Some(RelayId("relay:video-note-download-no-audio".to_owned())),
            size: encrypted.ciphertext.len() as u32,
            plaintext_hash: Sha256::digest(&file_payload).to_vec(),
            ciphertext_hash: Sha256::digest(&encrypted.ciphertext).to_vec(),
            status: FileChunkStatus::Pending,
            nonce: Some(encrypted.nonce.to_vec()),
        })
        .await
        .expect("save file chunk");

    let error = sdk
        .download_file_transfer_for_identity(
            &bob_database_path,
            &bob,
            transfer_id.0.clone(),
            download_dir.to_string_lossy().into_owned(),
            now + 3,
        )
        .await
        .expect_err("downloaded video note without audio should fail");
    assert!(
        matches!(
            error,
            HognetSdkError::InvalidFileTransfer | HognetSdkError::FileTransferFailed(_)
        ),
        "unexpected error: {error:?}"
    );

    let ready = sdk
        .get_file_transfer(&bob_database_path, transfer_id.0)
        .await
        .expect("get transfer after failed video note download");
    assert_eq!(ready.status, "ready");
    assert_eq!(ready.files[0].status, "ready");
    assert_eq!(ready.files[0].local_path, None);
    assert!(!download_dir.join("video-note.mp4").exists());

    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_dir_all(download_dir);
}

#[tokio::test]
async fn sdk_reports_progress_and_cancels_file_download() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-file-cancel");
    let bob_database_path = temp_database_path("bob-file-cancel");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path = temp_file_path("file-cancel", "large.bin");
    let download_dir =
        std::env::temp_dir().join(format!("hognet-sdk-cancel-{}", test_now_millis()));
    let now = test_now_millis();
    let file_payload = vec![7_u8; 1024 * 1024];
    std::fs::write(&source_path, &file_payload).expect("write source file");

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let offered = sdk
        .create_file_offer_for_identity(
            &alice_database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0.clone(),
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "large.bin".to_owned(),
                    mime_type: "application/octet-stream".to_owned(),
                    presentation: "file".to_owned(),
                    voice: None,
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create file offer");
    sdk.upload_file_transfer_for_identity(
        &alice_database_path,
        &alice,
        offered.transfer_id.clone(),
        now + 2,
    )
    .await
    .expect("upload transfer");

    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync bob mailbox");

    let cancel_token = FileDownloadCancelToken::new();
    let progress_events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let progress_events_for_callback = progress_events.clone();
    let cancel_token_for_callback = cancel_token.clone();

    let error = sdk
        .download_file_transfer_for_identity_with_progress(
            &bob_database_path,
            &bob,
            offered.transfer_id.clone(),
            download_dir.to_string_lossy().into_owned(),
            now + 4,
            FileDownloadOptions::new(cancel_token, move |progress| {
                progress_events_for_callback
                    .lock()
                    .expect("progress mutex")
                    .push(progress);
                cancel_token_for_callback.cancel();
            }),
        )
        .await
        .expect_err("download should be canceled");

    assert_eq!(error, HognetSdkError::FileTransferCanceled);
    let first_progress = {
        let events = progress_events.lock().expect("progress mutex");
        assert!(!events.is_empty());
        events[0].clone()
    };
    assert_eq!(first_progress.transfer_id, offered.transfer_id);
    assert_eq!(first_progress.file_name, "large.bin");
    assert!(first_progress.downloaded_bytes > 0);
    assert!(first_progress.downloaded_bytes < first_progress.total_bytes);

    let ready = sdk
        .get_file_transfer(&bob_database_path, offered.transfer_id)
        .await
        .expect("get transfer after cancellation");
    assert_eq!(ready.status, "ready");
    assert_eq!(ready.files[0].status, "ready");
    assert_eq!(ready.files[0].local_path, None);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_file(source_path);
    let _ = std::fs::remove_dir_all(download_dir);
}

#[tokio::test]
async fn sdk_reports_upload_progress_and_cancels_file_transfer() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-upload-cancel");
    let bob_database_path = temp_database_path("bob-upload-cancel");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let source_path = temp_file_path("upload-cancel", "large.bin");
    let now = test_now_millis();
    let file_payload = vec![7_u8; 2 * 1024 * 1024];
    std::fs::write(&source_path, &file_payload).expect("write source file");

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;

    let offered = sdk
        .create_file_offer_for_identity(
            &alice_database_path,
            &alice,
            CreateFileOfferRequest {
                recipient_user_id: bob.user_id.0,
                files: vec![FileTransferInput {
                    path: source_path.clone(),
                    file_name: "large.bin".to_owned(),
                    mime_type: "application/octet-stream".to_owned(),
                    presentation: "file".to_owned(),
                    voice: None,
                    video_note_thumbnail: None,
                    video_note: None,
                }],
                created_at_millis: now + 1,
                upload_expires_at_millis: now + 3_600_000,
                caption: None,
                reply_to_message_id: None,
            },
        )
        .await
        .expect("create file offer");

    let cancel_token = FileUploadCancelToken::new();
    let progress_events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let progress_events_for_callback = progress_events.clone();
    let cancel_token_for_callback = cancel_token.clone();

    let error = sdk
        .upload_file_transfer_for_identity_with_progress(
            &alice_database_path,
            &alice,
            offered.transfer_id.clone(),
            now + 2,
            FileUploadOptions::new(cancel_token, move |progress| {
                progress_events_for_callback
                    .lock()
                    .expect("progress mutex")
                    .push(progress);
                cancel_token_for_callback.cancel();
            }),
        )
        .await
        .expect_err("upload should be canceled");

    assert_eq!(error, HognetSdkError::FileTransferCanceled);
    let first_progress = {
        let events = progress_events.lock().expect("progress mutex");
        assert!(!events.is_empty());
        events[0].clone()
    };
    assert_eq!(first_progress.transfer_id, offered.transfer_id);
    assert_eq!(first_progress.file_name, "large.bin");
    assert!(first_progress.uploaded_bytes > 0);
    assert!(first_progress.uploaded_bytes < first_progress.total_bytes);
    assert_eq!(first_progress.total_bytes, file_payload.len() as u64);

    let failed = sdk
        .get_file_transfer(&alice_database_path, offered.transfer_id)
        .await
        .expect("get transfer after cancellation");
    assert_eq!(failed.status, "failed");

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn sdk_persists_failed_outgoing_message_and_retries_it() {
    let sdk = HognetSdk::new();
    let alice_database_path = temp_database_path("alice-failed-send-retry");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    persist_relay(
        &alice_database_path,
        signed_descriptor(
            "relay:offline-send",
            now + 3_600_000,
            required_capabilities(),
        ),
    )
    .await;
    save_contact(&alice_database_path, &bob, 10).await;

    let failed = sdk
        .send_chat_message_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            "retry me".to_owned(),
            now + 1,
            None,
        )
        .await
        .expect("save failed outgoing");

    assert_eq!(failed.text, "retry me");
    assert_eq!(failed.delivery_status, "failed");

    let messages = sdk
        .list_chat_messages(
            &alice_database_path,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
        )
        .await
        .expect("list failed message");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].message_id, failed.message_id);
    assert_eq!(messages[0].delivery_status, "failed");

    let relay_endpoint = serve_relay().await;
    sdk.add_relay(&alice_database_path, &relay_endpoint, now + 2)
        .await
        .expect("add reachable relay");
    let retried = sdk
        .retry_chat_message_for_identity(&alice_database_path, &alice, failed.message_id, now + 3)
        .await
        .expect("retry message");

    assert_eq!(retried.text, "retry me");
    assert_eq!(retried.delivery_status, "sent");

    let messages = sdk
        .list_chat_messages(
            &alice_database_path,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
        )
        .await
        .expect("list retried message");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].delivery_status, "sent");

    let _ = std::fs::remove_file(alice_database_path);
}

#[tokio::test]
async fn sdk_retry_preserves_text_reply_metadata() {
    let sdk = HognetSdk::new();
    let alice_database_path = temp_database_path("alice-failed-reply-retry");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    persist_relay(
        &alice_database_path,
        signed_descriptor(
            "relay:offline-reply-send",
            now + 3_600_000,
            required_capabilities(),
        ),
    )
    .await;
    save_contact(&alice_database_path, &bob, 10).await;

    let original = sdk
        .save_local_chat_message(
            &alice_database_path,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
            "retry context".to_owned(),
            now,
            None,
        )
        .await
        .expect("save context");
    let failed = sdk
        .send_chat_message_for_identity(
            &alice_database_path,
            &alice,
            bob.user_id.0.clone(),
            "retry reply".to_owned(),
            now + 1,
            Some(original.message_id.clone()),
        )
        .await
        .expect("save failed outgoing");

    assert_eq!(failed.delivery_status, "failed");
    assert_eq!(
        failed.reply.as_ref().map(|reply| &reply.message_id),
        Some(&original.message_id)
    );

    let relay_endpoint = serve_relay().await;
    sdk.add_relay(&alice_database_path, &relay_endpoint, now + 2)
        .await
        .expect("add reachable relay");
    let retried = sdk
        .retry_chat_message_for_identity(&alice_database_path, &alice, failed.message_id, now + 3)
        .await
        .expect("retry message");

    assert_eq!(retried.delivery_status, "sent");
    assert_eq!(
        retried.reply.as_ref().map(|reply| &reply.message_id),
        Some(&original.message_id)
    );

    let _ = std::fs::remove_file(alice_database_path);
}

#[tokio::test]
async fn sdk_retry_preserves_text_forward_metadata() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-failed-forward-retry");
    let bob_database_path = temp_database_path("bob-forward-sync");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();
    let forwarded = StoredMessageForward {
        source_message_id: MessageId("message:source".to_owned()),
        source_author_user_id: UserId("user:source-author".to_owned()),
        source_author_name: "Source Author".to_owned(),
        original_sent_at: Timestamp(now - 10),
    };

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, 10).await;

    let storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("connect alice storage");
    storage
        .save_message(StoredMessage {
            message_id: MessageId("message:failed-forward".to_owned()),
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
            ciphertext: b"retry forward".to_vec(),
            created_at: Timestamp(now + 1),
            delivery_status: MessageDeliveryStatus::Failed,
            reply: None,
            forwarded: Some(forwarded.clone()),
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await
        .expect("save failed forward");

    let retried = sdk
        .retry_chat_message_for_identity(
            &alice_database_path,
            &alice,
            "message:failed-forward",
            now + 2,
        )
        .await
        .expect("retry message");

    assert_eq!(retried.delivery_status, "sent");
    assert_eq!(
        retried
            .forwarded
            .as_ref()
            .map(|forward| &forward.source_message_id),
        Some(&forwarded.source_message_id.0)
    );

    let sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync bob mailbox");
    assert_eq!(sync.received_messages, 1);

    let bob_messages = sdk
        .list_chat_messages(
            &bob_database_path,
            bob.user_id.0.clone(),
            alice.user_id.0.clone(),
        )
        .await
        .expect("list bob messages");
    assert_eq!(
        bob_messages[0]
            .forwarded
            .as_ref()
            .map(|forward| &forward.source_author_name),
        Some(&forwarded.source_author_name)
    );

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sdk_accept_invite_sends_join_ack_to_inviter() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-join-ack");
    let bob_database_path = temp_database_path("bob-join-ack");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    let invite_code = sdk
        .create_invite_for_identity(&alice_database_path, &alice, now + 1, now + 3_600_000)
        .await
        .expect("create invite");

    sdk.accept_invite_for_identity(&bob_database_path, &bob, invite_code, now + 2)
        .await
        .expect("accept invite and send join ack");

    let contacts_before_sync = sdk
        .list_contacts(&alice_database_path)
        .await
        .expect("list alice contacts before sync");
    assert!(contacts_before_sync.is_empty());

    let sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 3)
        .await
        .expect("sync alice mailbox");
    assert_eq!(sync.join_acks, 1);

    let contacts = sdk
        .list_contacts(&alice_database_path)
        .await
        .expect("list alice contacts");

    assert_eq!(contacts.len(), 1);
    assert_eq!(contacts[0].user_id, bob.user_id.0);
    assert_eq!(contacts[0].display_name, "bob");
    assert_eq!(contacts[0].public_key, bob.public_key);
    assert_eq!(contacts[0].encryption_public_key, bob.encryption_public_key);

    let messages = sdk
        .list_chat_messages(
            &alice_database_path,
            alice.user_id.0.clone(),
            bob.user_id.0.clone(),
        )
        .await
        .expect("list alice and bob messages");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].sender_user_id, bob.user_id.0);
    assert_eq!(messages[0].recipient_user_id, alice.user_id.0);
    assert_eq!(messages[0].text, "bob accepted your invite.");
    assert!(!messages[0].is_outgoing);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn invite_join_ack_drains_current_profile_to_new_contact() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("alice-join-ack-profile-drain");
    let bob_database_path = temp_database_path("bob-join-ack-profile-drain");
    let alice = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(2));
    let now = test_now_millis();
    let avatar_bytes = tiny_png_bytes();

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.update_avatar_for_identity(
        &alice_database_path,
        &alice,
        AvatarInput {
            mime_type: "image/png".to_owned(),
            bytes: avatar_bytes.clone(),
            width: 1,
            height: 1,
        },
        now + 1,
    )
    .await
    .expect("update alice avatar");

    let invite_code = sdk
        .create_invite_for_identity(&alice_database_path, &alice, now + 2, now + 3_600_000)
        .await
        .expect("create invite");

    sdk.accept_invite_for_identity(&bob_database_path, &bob, invite_code, now + 3)
        .await
        .expect("accept invite and send join ack");

    let alice_sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 4)
        .await
        .expect("sync alice mailbox");
    assert_eq!(alice_sync.join_acks, 1);

    let alice_storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("alice storage");
    let delivery = alice_storage
        .get_profile_update_delivery(&bob.user_id)
        .await
        .expect("get bob profile delivery")
        .expect("profile delivery exists");
    assert_eq!(delivery.state, StoredProfileDeliveryState::Sent);
    assert_eq!(delivery.last_sent_at, Some(Timestamp(now + 4)));

    let bob_sync = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 5)
        .await
        .expect("sync bob mailbox");
    assert_eq!(bob_sync.received_messages, 0);
    assert_eq!(bob_sync.acknowledged_messages, 1);

    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("bob storage");
    let alice_profile = bob_storage
        .get_contact_profile(&alice.user_id)
        .await
        .expect("get alice profile")
        .expect("alice profile cached");
    assert_eq!(alice_profile.avatar_cache_bytes, Some(avatar_bytes.clone()));

    let bob_contacts = sdk
        .list_contacts(&bob_database_path)
        .await
        .expect("list bob contacts");
    let alice_contact = bob_contacts
        .iter()
        .find(|contact| contact.user_id == alice.user_id.0)
        .expect("alice contact");
    assert_eq!(alice_contact.avatar_bytes, Some(avatar_bytes));

    let alice_ack_sync = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 6)
        .await
        .expect("sync profile ack");
    assert_eq!(alice_ack_sync.acknowledged_messages, 1);

    let delivery = alice_storage
        .get_profile_update_delivery(&bob.user_id)
        .await
        .expect("get acked profile delivery")
        .expect("profile delivery exists");
    assert_eq!(delivery.state, StoredProfileDeliveryState::Acked);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sdk_accept_invite_requires_join_ack_delivery() {
    let sdk = HognetSdk::new();
    let alice_database_path = temp_database_path("alice-join-ack-required");
    let bob_database_path = temp_database_path("bob-join-ack-required");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(2));
    let now = test_now_millis();
    let relay_endpoint = serve_descriptor_for_endpoint_once(move |endpoint| {
        Versioned::current(signed_descriptor_with_endpoints(
            "relay:descriptor-only",
            now + 3_600_000,
            required_capabilities(),
            vec![endpoint],
        ))
    });

    persist_relay(
        &alice_database_path,
        signed_descriptor_with_endpoints(
            "relay:descriptor-only",
            now + 3_600_000,
            required_capabilities(),
            vec![relay_endpoint],
        ),
    )
    .await;

    let invite_code = sdk
        .create_invite_for_identity(&alice_database_path, &alice, now + 1, now + 3_600_000)
        .await
        .expect("create invite");

    let error = sdk
        .accept_invite_for_identity(&bob_database_path, &bob, invite_code, now + 2)
        .await
        .expect_err("accept should fail when join ack cannot be delivered");

    assert_eq!(
        error,
        HognetSdkError::JoinAckDeliveryFailed("relay delivery failed".to_owned())
    );

    let bob_bootstrap = sdk
        .bootstrap_state(&bob_database_path)
        .await
        .expect("bob bootstrap state");
    assert_eq!(bob_bootstrap.contact_count, 0);
    assert_eq!(bob_bootstrap.relay_count, 0);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn sdk_add_relay_stores_relay_and_node_descriptors() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("add-relay");
    let descriptor = signed_descriptor("relay:added", 2_000, required_capabilities());
    let (_, node_descriptor) = signed_node_descriptor_with(
        "endpoint:added",
        "https://relay.example",
        BTreeSet::from([
            NodeCapability::Mailbox,
            NodeCapability::Rendezvous,
            NodeCapability::RelayForward,
        ]),
        1_000,
        2_000,
    );
    let endpoint = serve_node_and_descriptor_once(
        Versioned::current(node_descriptor.clone()),
        Versioned::current(descriptor.clone()),
    );

    let summary = sdk
        .add_relay(&database_path, endpoint, 1_000)
        .await
        .expect("add relay");

    assert_eq!(summary.relay_id, "relay:added");
    assert_eq!(summary.endpoint_count, 1);
    assert_eq!(
        summary.capabilities,
        vec!["relay-forward", "rendezvous", "mailbox"]
    );

    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    assert_eq!(
        storage.list_relay_descriptors().await.expect("list relays"),
        vec![descriptor]
    );
    assert_eq!(
        storage
            .list_node_descriptors()
            .await
            .expect("list node descriptors"),
        vec![node_descriptor]
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_add_relay_with_legacy_only_descriptor_does_not_store_unsigned_node_descriptor() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("add-relay-legacy-only");
    let descriptor = signed_descriptor("relay:legacy-only-added", 2_000, required_capabilities());
    let endpoint =
        serve_legacy_descriptor_after_missing_node_once(Versioned::current(descriptor.clone()));

    let summary = sdk
        .add_relay(&database_path, endpoint, 1_000)
        .await
        .expect("add relay");

    assert_eq!(summary.relay_id, "relay:legacy-only-added");

    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    assert_eq!(
        storage.list_relay_descriptors().await.expect("list relays"),
        vec![descriptor]
    );
    assert_eq!(
        storage
            .list_node_descriptors()
            .await
            .expect("list node descriptors"),
        Vec::<NodeDescriptor>::new()
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_refresh_relays_stores_relay_and_node_descriptors() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("refresh-relays");
    let now = test_now_millis();
    let refreshed_expires_at = now + 7_200_000;
    let endpoint = serve_node_and_descriptor_for_endpoint_once(move |endpoint| {
        let node_address = endpoint.clone();
        let relay = signed_descriptor_with_endpoints(
            "relay:refresh",
            refreshed_expires_at,
            required_capabilities(),
            vec![endpoint],
        );
        let (_, node) = signed_node_descriptor_with(
            "endpoint:refresh",
            &node_address,
            BTreeSet::from([
                NodeCapability::Mailbox,
                NodeCapability::Rendezvous,
                NodeCapability::RelayForward,
            ]),
            now,
            refreshed_expires_at,
        );

        (Versioned::current(node), Versioned::current(relay))
    });
    let initial = signed_descriptor_with_endpoints(
        "relay:refresh",
        now + 3_600_000,
        required_capabilities(),
        vec![endpoint.clone()],
    );

    persist_relay(&database_path, initial).await;

    let summary = sdk
        .refresh_relays(&database_path, now)
        .await
        .expect("refresh relays");

    assert_eq!(summary.refreshed_count, 1);
    assert_eq!(summary.failed_count, 0);

    let relays = sdk.list_relays(&database_path).await.expect("list relays");
    assert_eq!(relays.len(), 1);
    assert_eq!(relays[0].endpoints, vec![endpoint]);
    assert_eq!(relays[0].expires_at_millis, refreshed_expires_at);
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let stored_relays = storage.list_relay_descriptors().await.expect("list relays");
    assert_eq!(stored_relays.len(), 1);
    assert_eq!(stored_relays[0].relay_id.0, "relay:refresh");
    assert_eq!(
        storage
            .list_node_descriptors()
            .await
            .expect("list node descriptors")
            .len(),
        1
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_refresh_relays_with_legacy_only_descriptor_does_not_store_unsigned_node_descriptor() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("refresh-relays-legacy-only");
    let now = test_now_millis();
    let refreshed_expires_at = now + 7_200_000;
    let endpoint = serve_legacy_descriptor_after_missing_node_for_endpoint_once(move |endpoint| {
        Versioned::current(signed_descriptor_with_endpoints(
            "relay:legacy-only-refresh",
            refreshed_expires_at,
            required_capabilities(),
            vec![endpoint],
        ))
    });
    let initial = signed_descriptor_with_endpoints(
        "relay:legacy-only-refresh",
        now + 3_600_000,
        required_capabilities(),
        vec![endpoint],
    );

    persist_relay(&database_path, initial).await;

    let summary = sdk
        .refresh_relays(&database_path, now)
        .await
        .expect("refresh relays");

    assert_eq!(summary.refreshed_count, 1);
    assert_eq!(summary.failed_count, 0);

    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let stored_relays = storage.list_relay_descriptors().await.expect("list relays");
    assert_eq!(stored_relays.len(), 1);
    assert_eq!(stored_relays[0].expires_at, Timestamp(refreshed_expires_at));
    assert_eq!(
        storage
            .list_node_descriptors()
            .await
            .expect("list node descriptors"),
        Vec::<NodeDescriptor>::new()
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_refresh_does_not_replace_relay_with_different_relay_id() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("refresh-relay-id-mismatch");
    let now = test_now_millis();
    let endpoint = serve_descriptor_for_endpoint_once(move |endpoint| {
        Versioned::current(signed_descriptor_with_endpoints(
            "relay:different",
            now + 7_200_000,
            required_capabilities(),
            vec![endpoint],
        ))
    });
    let initial = signed_descriptor_with_endpoints(
        "relay:original",
        now + 3_600_000,
        required_capabilities(),
        vec![endpoint],
    );

    persist_relay(&database_path, initial.clone()).await;

    let summary = sdk
        .refresh_relays(&database_path, now)
        .await
        .expect("refresh relays");

    assert_eq!(summary.refreshed_count, 0);
    assert_eq!(summary.failed_count, 1);

    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    assert_eq!(
        storage.list_relay_descriptors().await.expect("list relays"),
        vec![initial]
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_check_relay_status_returns_online_for_valid_descriptor() {
    let sdk = HognetSdk::new();
    let descriptor = signed_descriptor("relay:status-online", 2_000, required_capabilities());
    let endpoint = serve_legacy_descriptor_after_missing_node_once(Versioned::current(descriptor));

    let status = sdk
        .check_relay_status(endpoint, 1_000)
        .await
        .expect("check relay status");

    assert_eq!(status.status, "online");
}

#[tokio::test]
async fn sdk_check_relay_status_returns_invalid_for_malformed_descriptor() {
    let sdk = HognetSdk::new();
    let endpoint = serve_body_once("not-json");

    let status = sdk
        .check_relay_status(endpoint, 1_000)
        .await
        .expect("check relay status");

    assert_eq!(status.status, "invalid");
}

#[tokio::test]
async fn sdk_accepts_invite_code_and_persists_contact_and_relays() {
    let sdk = HognetSdk::new();
    let inviter_database_path = temp_database_path("accept-invite-inviter");
    let database_path = temp_database_path("accept-invite");
    let inviter = LocalIdentity::generate("kit".to_owned(), Timestamp(1));
    let relay_endpoint = serve_relay().await;
    let now = test_now_millis();

    sdk.add_relay(&inviter_database_path, &relay_endpoint, now)
        .await
        .expect("add relay");
    let invite_code = sdk
        .create_invite_for_identity(&inviter_database_path, &inviter, now + 1, now + 3_600_000)
        .await
        .expect("create invite");

    let summary = sdk
        .accept_invite(&database_path, invite_code, now + 2)
        .await
        .expect("accept invite");

    assert_eq!(summary.inviter_user_id, inviter.user_id.0);
    assert_eq!(summary.relay_count, 1);

    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    assert_eq!(
        storage.list_contacts().await.expect("list contacts"),
        vec![Contact {
            user_id: UserId(summary.inviter_user_id),
            display_name: "kit".to_owned(),
            public_key: inviter.public_key.clone(),
            encryption_public_key: inviter.encryption_public_key.clone(),
            trusted_at: Timestamp(now + 2),
        }]
    );
    assert_eq!(
        storage
            .list_relay_descriptors()
            .await
            .expect("list relays")
            .len(),
        1
    );

    let _ = std::fs::remove_file(inviter_database_path);
    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_rejects_invite_code_with_invalid_bootstrap_relay() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("accept-invite-invalid-relay");
    let inviter = LocalIdentity::generate("kit".to_owned(), Timestamp(1));
    let invalid_relay = signed_descriptor(
        "relay:invalid-bootstrap",
        2_000,
        vec!["relay-forward", "rendezvous"],
    );
    let invite = HognetCore::new().create_invite_bundle(
        &inviter,
        InviteId("invite:invalid-bootstrap".to_owned()),
        vec![invalid_relay],
        Timestamp(10),
        Timestamp(2_000),
    );
    let invite_code = encode_invite_code(&invite).expect("encode invite");

    let error = sdk
        .accept_invite(&database_path, invite_code, 20)
        .await
        .expect_err("invalid bootstrap relay should fail");

    assert_eq!(error, HognetSdkError::InvalidRelayDescriptor);

    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    assert_eq!(
        storage.list_contacts().await.expect("list contacts"),
        vec![]
    );
    assert_eq!(
        storage.list_relay_descriptors().await.expect("list relays"),
        vec![]
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_creates_invite_code_from_persisted_relay_pool() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("create-invite");
    let relay = signed_descriptor("relay:bootstrap", 2_000, required_capabilities());

    let identity = sdk
        .create_identity(
            &database_path,
            "kit".to_owned(),
            "correct horse battery staple".to_owned(),
            1,
        )
        .await
        .expect("create identity");
    SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage")
        .save_relay_descriptor(relay.clone(), 2)
        .await
        .expect("save relay");

    let invite_code = sdk
        .create_invite(
            &database_path,
            "correct horse battery staple".to_owned(),
            10,
            2_000,
        )
        .await
        .expect("create invite");
    let invite = match decode_invite_code_any(&invite_code).expect("decode invite") {
        DecodedInviteCode::Compact(invite) => invite,
        DecodedInviteCode::Legacy(_) => panic!("SDK should generate compact v2 invite codes"),
    };

    assert!(invite_code.starts_with(INVITE_CODE_PREFIX_V2));
    assert_eq!(invite.payload.issuer.user_id.0, identity.user_id);
    assert_eq!(invite.payload.issuer.display_name, "kit");
    assert_eq!(
        invite.payload.relay_endpoints,
        vec!["https://relay.example"]
    );
    assert_eq!(invite.payload.created_at, Timestamp(10));
    assert_eq!(invite.payload.expires_at, Timestamp(2_000));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_creates_invite_code_from_unlocked_identity() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("create-invite-unlocked");
    let identity = LocalIdentity::generate("kit".to_owned(), Timestamp(1));
    let relays = (0..5)
        .map(|index| {
            signed_descriptor_with_endpoints(
                &format!("relay:bootstrap-{index}"),
                2_000,
                required_capabilities(),
                vec![format!("https://relay-{index}.example")],
            )
        })
        .collect::<Vec<_>>();

    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    for relay in &relays {
        storage
            .save_relay_descriptor(relay.clone(), 2)
            .await
            .expect("save relay");
    }

    let invite_code = sdk
        .create_invite_for_identity(&database_path, &identity, 10, 2_000)
        .await
        .expect("create invite");
    let legacy_invite = HognetCore::new().create_invite_bundle(
        &identity,
        InviteId("invite:legacy-size".to_owned()),
        relays.clone(),
        Timestamp(10),
        Timestamp(2_000),
    );
    let legacy_code = encode_invite_code(&legacy_invite).expect("encode legacy invite");
    let invite = match decode_invite_code_any(&invite_code).expect("decode invite") {
        DecodedInviteCode::Compact(invite) => invite,
        DecodedInviteCode::Legacy(_) => panic!("SDK should generate compact v2 invite codes"),
    };

    assert!(invite_code.starts_with(INVITE_CODE_PREFIX_V2));
    assert!(
        invite_code.len() < legacy_code.len() / 2,
        "compact invite should be much shorter: compact={}, legacy={}",
        invite_code.len(),
        legacy_code.len()
    );
    assert_eq!(invite.payload.issuer.user_id, identity.user_id);
    assert_eq!(invite.payload.issuer.display_name, "kit");
    assert_eq!(
        invite.payload.relay_endpoints,
        vec![
            "https://relay-0.example",
            "https://relay-1.example",
            "https://relay-2.example"
        ]
    );
    assert_eq!(invite.payload.created_at, Timestamp(10));
    assert_eq!(invite.payload.expires_at, Timestamp(2_000));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_create_invite_filters_invalid_persisted_relays() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("create-invite-filter-relays");
    let valid_relay = signed_descriptor("relay:valid", 2_000, required_capabilities());
    let expired_relay = signed_descriptor("relay:expired", 9, required_capabilities());
    let invalid_relay = signed_descriptor(
        "relay:missing-capability",
        2_000,
        vec!["relay-forward", "rendezvous"],
    );

    sdk.create_identity(
        &database_path,
        "kit".to_owned(),
        "correct horse battery staple".to_owned(),
        1,
    )
    .await
    .expect("create identity");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    storage
        .save_relay_descriptor(valid_relay.clone(), 2)
        .await
        .expect("save valid relay");
    storage
        .save_relay_descriptor(expired_relay, 2)
        .await
        .expect("save expired relay");
    storage
        .save_relay_descriptor(invalid_relay, 2)
        .await
        .expect("save invalid relay");

    let invite_code = sdk
        .create_invite(
            &database_path,
            "correct horse battery staple".to_owned(),
            10,
            2_000,
        )
        .await
        .expect("create invite");
    let invite = match decode_invite_code_any(&invite_code).expect("decode invite") {
        DecodedInviteCode::Compact(invite) => invite,
        DecodedInviteCode::Legacy(_) => panic!("SDK should generate compact v2 invite codes"),
    };

    assert_eq!(invite.payload.relay_endpoints, valid_relay.endpoints);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_rejects_create_invite_without_relays() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("create-invite-no-relays");

    sdk.create_identity(
        &database_path,
        "kit".to_owned(),
        "correct horse battery staple".to_owned(),
        1,
    )
    .await
    .expect("create identity");

    let error = sdk
        .create_invite(
            &database_path,
            "correct horse battery staple".to_owned(),
            10,
            2_000,
        )
        .await
        .expect_err("create invite should fail without relays");

    assert_eq!(error, HognetSdkError::InvalidRelayDescriptor);

    let _ = std::fs::remove_file(database_path);
}

#[test]
fn invite_code_encoding_uses_hognet_prefix() {
    let invite = sample_invite_bundle();

    let code = encode_invite_code(&invite).expect("encode invite code");

    assert!(code.starts_with(INVITE_CODE_PREFIX));
}

#[test]
fn invite_code_decodes_versioned_invite_bundle() {
    let invite = sample_invite_bundle();
    let code = encode_invite_code(&invite).expect("encode invite code");

    let decoded = decode_invite_code(&code).expect("decode invite code");

    assert_eq!(decoded, invite);
}

#[test]
fn invite_code_decode_rejects_wrong_prefix() {
    let invite = sample_invite_bundle();
    let code = encode_invite_code(&invite)
        .expect("encode invite code")
        .replacen(INVITE_CODE_PREFIX, "not-hognet:", 1);

    let error = decode_invite_code(&code).expect_err("wrong prefix should fail");

    assert_eq!(error, HognetSdkError::InvalidInviteCode);
}

#[tokio::test]
async fn relay_client_accepts_valid_descriptor_from_http_endpoint() {
    let descriptor = signed_descriptor("relay:test", 2_000, required_capabilities());
    let endpoint = serve_descriptor_once(Versioned::current(descriptor.clone()));

    let fetched = fetch_relay_descriptor(&endpoint, 1_000)
        .await
        .expect("fetch descriptor");

    assert_eq!(fetched, Versioned::current(descriptor));
}

#[tokio::test]
async fn relay_client_rejects_descriptor_missing_required_capability() {
    let descriptor = signed_descriptor("relay:test", 2_000, vec!["relay-forward", "rendezvous"]);
    let endpoint = serve_descriptor_once(Versioned::current(descriptor));

    let error = fetch_relay_descriptor(&endpoint, 1_000)
        .await
        .expect_err("descriptor should fail");

    assert_eq!(error, HognetSdkError::InvalidRelayDescriptor);
}

#[tokio::test]
async fn relay_client_rejects_expired_descriptor() {
    let descriptor = signed_descriptor("relay:test", 999, required_capabilities());
    let endpoint = serve_descriptor_once(Versioned::current(descriptor));

    let error = fetch_relay_descriptor(&endpoint, 1_000)
        .await
        .expect_err("descriptor should fail");

    assert_eq!(error, HognetSdkError::InvalidRelayDescriptor);
}

#[tokio::test]
async fn relay_client_rejects_invalid_descriptor_signature() {
    let mut descriptor = signed_descriptor("relay:test", 2_000, required_capabilities());
    descriptor
        .endpoints
        .push("https://tampered.example".to_owned());
    let endpoint = serve_descriptor_once(Versioned::current(descriptor));

    let error = fetch_relay_descriptor(&endpoint, 1_000)
        .await
        .expect_err("descriptor should fail");

    assert_eq!(error, HognetSdkError::InvalidRelayDescriptor);
}

#[tokio::test]
async fn node_client_fetches_native_node_descriptor_before_legacy_descriptor() {
    let (_, descriptor) = signed_node_descriptor(1_000, 2_000);
    let endpoint = serve_node_descriptor_once(Versioned::current(descriptor.clone()));

    let fetched = node_client::fetch_node_descriptor(&endpoint, 1_000)
        .await
        .expect("fetch node descriptor");

    assert_eq!(fetched, Versioned::current(descriptor));
}

#[tokio::test]
async fn node_client_falls_back_to_legacy_descriptor_when_native_is_unavailable() {
    let relay = signed_descriptor("relay:legacy-fallback", 2_000, blob_capabilities());
    let endpoint =
        serve_legacy_descriptor_after_missing_node_once(Versioned::current(relay.clone()));

    let fetched = node_client::fetch_node_descriptor(&endpoint, 1_000)
        .await
        .expect("fetch compatibility node descriptor");

    assert_eq!(fetched.version, CURRENT_PROTOCOL_VERSION);
    assert_eq!(fetched.payload.node_id, derive_node_id(&relay.public_key));
    assert_eq!(fetched.payload.public_key, relay.public_key);
    assert_eq!(fetched.payload.endpoints[0].address, relay.endpoints[0]);
    assert!(fetched.payload.signature.is_empty());
    assert!(fetched.payload.supports(NodeCapability::Mailbox));
    assert!(fetched.payload.supports(NodeCapability::Rendezvous));
    assert!(fetched.payload.supports(NodeCapability::RelayForward));
    assert!(fetched.payload.supports(NodeCapability::BlobStore));
}

#[tokio::test]
async fn node_client_rejects_invalid_native_descriptor_without_legacy_downgrade() {
    let relay = signed_descriptor("relay:valid-legacy-mask", 2_000, required_capabilities());
    let mut invalid_native = signed_node_descriptor(1_000, 2_000).1;
    invalid_native.node_id = NodeId("node:forged-native".to_owned());
    let endpoint = serve_node_and_descriptor_once(
        Versioned::current(invalid_native),
        Versioned::current(relay),
    );

    let error = node_client::fetch_node_descriptor(&endpoint, 1_000)
        .await
        .expect_err("invalid native descriptor should not fall back");

    assert_eq!(error, HognetSdkError::InvalidNodeDescriptor);
}

#[tokio::test]
async fn node_client_status_rejects_invalid_native_descriptor_without_legacy_downgrade() {
    let relay = signed_descriptor(
        "relay:valid-legacy-status-mask",
        2_000,
        required_capabilities(),
    );
    let mut invalid_native = signed_node_descriptor(1_000, 2_000).1;
    invalid_native.expires_at = Timestamp(999);
    let endpoint = serve_node_and_descriptor_once(
        Versioned::current(invalid_native),
        Versioned::current(relay),
    );

    let status = node_client::check_node_status(&endpoint, 1_000).await;

    assert_eq!(status.as_str(), "invalid");
}

#[tokio::test]
async fn node_client_falls_back_to_legacy_when_native_request_fails() {
    let relay = signed_descriptor(
        "relay:dropped-node-fallback",
        2_000,
        required_capabilities(),
    );
    let endpoint =
        serve_legacy_descriptor_after_dropped_node_once(Versioned::current(relay.clone()));

    let fetched = node_client::fetch_node_descriptor(&endpoint, 1_000)
        .await
        .expect("fetch compatibility node descriptor");

    assert_eq!(fetched.payload.node_id, derive_node_id(&relay.public_key));
    assert!(fetched.payload.signature.is_empty());
}

#[tokio::test]
async fn node_client_check_node_status_accepts_legacy_fallback_descriptor() {
    let relay = signed_descriptor("relay:legacy-status", 2_000, required_capabilities());
    let endpoint = serve_legacy_descriptor_after_missing_node_once(Versioned::current(relay));

    let status = node_client::check_node_status(&endpoint, 1_000).await;

    assert_eq!(status.as_str(), "online");
}

#[tokio::test]
async fn node_client_check_node_status_falls_back_when_native_request_times_out() {
    let relay = signed_descriptor("relay:timeout-status", 2_000, required_capabilities());
    let endpoint = serve_legacy_descriptor_after_hanging_node_once(Versioned::current(relay));

    let status = tokio::time::timeout(
        Duration::from_secs(4),
        node_client::check_node_status(&endpoint, 1_000),
    )
    .await
    .expect("status check should use bounded native fetch");

    assert_eq!(status.as_str(), "online");
}

#[test]
fn node_descriptor_signature_verifies_against_node_key() {
    let (_keypair, descriptor) = signed_node_descriptor(1_000, 2_000);

    node_descriptor::validate_node_descriptor(&descriptor, 1_000)
        .expect("node descriptor should verify");
}

#[test]
fn node_descriptor_signature_accepts_legacy_payload_without_services() {
    let (keypair, mut descriptor) = signed_node_descriptor(1_000, 2_000);
    descriptor.signature = sign(
        &keypair,
        &descriptor.legacy_signing_bytes_without_services(),
    )
    .0
    .to_vec();

    node_descriptor::validate_node_descriptor(&descriptor, 1_000)
        .expect("legacy node descriptor should verify");
}

#[test]
fn node_descriptor_rejects_wrong_node_id() {
    let (keypair, mut descriptor) = signed_node_descriptor(1_000, 2_000);
    descriptor.node_id = NodeId("node:not-derived-from-key".to_owned());
    sign_node_descriptor(&keypair, &mut descriptor);

    let error = node_descriptor::validate_node_descriptor(&descriptor, 1_000)
        .expect_err("node descriptor should reject mismatched node id");

    assert_eq!(error, HognetSdkError::InvalidNodeDescriptor);
}

#[test]
fn node_descriptor_rejects_expired_descriptor() {
    let (_keypair, descriptor) = signed_node_descriptor(1_000, 2_000);

    let error = node_descriptor::validate_node_descriptor(&descriptor, 2_000)
        .expect_err("node descriptor should reject expired descriptor");

    assert_eq!(error, HognetSdkError::InvalidNodeDescriptor);
}

#[test]
fn node_descriptor_rejects_issued_at_too_far_in_future() {
    let (_keypair, descriptor) = signed_node_descriptor(301_001, 600_000);

    let error = node_descriptor::validate_node_descriptor(&descriptor, 1_000)
        .expect_err("node descriptor should reject far-future issued_at");

    assert_eq!(error, HognetSdkError::InvalidNodeDescriptor);
}

#[test]
fn relay_descriptor_converts_to_mailbox_rendezvous_relay_forward_node() {
    let relay = signed_descriptor_with_endpoints(
        "relay:legacy",
        20_000,
        vec![
            "relay-forward",
            "rendezvous",
            "mailbox",
            "blob-store",
            "future-capability",
        ],
        vec![
            "https://relay.example".to_owned(),
            "https://relay.example/backup".to_owned(),
        ],
    );
    relay_client::validate_relay_descriptor_payload(&relay, 10_000)
        .expect("legacy relay descriptor should be valid");

    let node = node_descriptor::relay_descriptor_to_node_descriptor(&relay, Timestamp(12_345));

    assert_eq!(node.node_id, derive_node_id(&relay.public_key));
    assert_eq!(node.public_key, relay.public_key);
    assert_eq!(node.issued_at, Timestamp(12_345));
    assert_eq!(node.expires_at, relay.expires_at);
    assert!(node.signature.is_empty());
    assert_eq!(
        node.capabilities,
        BTreeSet::from([
            NodeCapability::Mailbox,
            NodeCapability::Rendezvous,
            NodeCapability::RelayForward,
            NodeCapability::BlobStore,
            NodeCapability::Unknown("future-capability".to_owned()),
        ])
    );
    assert_eq!(node.endpoints.len(), 2);
    assert_eq!(
        node.endpoints[0].endpoint_id,
        stable_endpoint_id("https://relay.example")
    );
    assert_eq!(node.endpoints[0].transport, NodeTransport::Https);
    assert_eq!(node.endpoints[0].address, "https://relay.example");
    assert_eq!(
        node.endpoints[1].endpoint_id,
        stable_endpoint_id("https://relay.example/backup")
    );
}

#[test]
fn route_advertisement_signature_verifies_against_user_key() {
    let (keypair, advertisement) = signed_route_advertisement(7, 1_000, 2_000);

    route_advertisement::validate_user_route_advertisement(
        &advertisement,
        &keypair.public_key().0,
        1_000,
    )
    .expect("route advertisement should verify");
}

#[test]
fn route_advertisement_rejects_wrong_user_id() {
    let (keypair, mut advertisement) = signed_route_advertisement(7, 1_000, 2_000);
    advertisement.user_id = UserId("user:not-derived-from-key".to_owned());
    sign_route_advertisement(&keypair, &mut advertisement);

    let error = route_advertisement::validate_user_route_advertisement(
        &advertisement,
        &keypair.public_key().0,
        1_000,
    )
    .expect_err("route advertisement should reject mismatched user id");

    assert_eq!(error, HognetSdkError::InvalidRouteAdvertisement);
}

#[test]
fn route_advertisement_rejects_sequence_outside_storage_domain() {
    let (keypair, mut advertisement) = signed_route_advertisement(7, 1_000, 2_000);
    advertisement.sequence = u64::MAX;
    sign_route_advertisement(&keypair, &mut advertisement);

    let error = route_advertisement::validate_user_route_advertisement(
        &advertisement,
        &keypair.public_key().0,
        1_000,
    )
    .expect_err("route advertisement should reject sequence outside storage domain");

    assert_eq!(error, HognetSdkError::InvalidRouteAdvertisement);
}

#[test]
fn route_advertisement_rejects_equal_sequence_with_different_content() {
    let (_stored_keypair, stored) = signed_route_advertisement(7, 1_000, 2_000);
    let (_incoming_keypair, mut incoming) = signed_route_advertisement(7, 1_000, 2_000);
    incoming.user_id = stored.user_id.clone();
    incoming.sequence = stored.sequence;
    incoming.candidates[0].priority += 1;

    assert!(route_advertisement::advertisements_conflict_at_equal_sequence(&stored, &incoming));
    assert!(!route_advertisement::advertisements_conflict_at_equal_sequence(&stored, &stored));
}

#[tokio::test]
async fn route_lookup_accepts_only_self_signed_advertisements_for_target_user() {
    let database_path = temp_database_path("route-lookup-self-signed");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let target = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let forwarder = LocalIdentity::generate("forwarder".to_owned(), Timestamp(1_000));
    let imposter = LocalIdentity::generate("imposter".to_owned(), Timestamp(1_000));
    let (_node_keypair, descriptor) = signed_node_descriptor(1_000, TEST_FUTURE_EXPIRES_AT);
    let valid = route_advertisement_for_identity(&target, &descriptor, 1_000);
    let mut invalid = route_advertisement_for_identity(&imposter, &descriptor, 1_000);
    invalid.user_id = target.user_id.clone();
    invalid.signature = imposter.sign(&invalid.signing_bytes());

    storage
        .save_contact(contact_for_identity(&target, 1_000))
        .await
        .expect("save target contact");
    storage
        .save_contact(contact_for_identity(&forwarder, 1_000))
        .await
        .expect("save forwarder contact");

    let rejected = hognet_sdk::route_discovery::handle_route_hint_response(
        &storage,
        RouteHintResponse {
            query_id: MessageId("message:bad-route-response".to_owned()),
            target_user_id: target.user_id.clone(),
            advertisement: invalid,
            node_descriptors: vec![descriptor.clone()],
            found_at: Timestamp(1_100),
        },
        &forwarder.user_id,
        1_100,
    )
    .await
    .expect("handle invalid response");

    assert!(!rejected.accepted);
    assert!(
        storage
            .get_user_route_advertisement(&target.user_id)
            .await
            .expect("get rejected advertisement")
            .is_none()
    );

    let accepted = hognet_sdk::route_discovery::handle_route_hint_response(
        &storage,
        RouteHintResponse {
            query_id: MessageId("message:good-route-response".to_owned()),
            target_user_id: target.user_id.clone(),
            advertisement: valid.clone(),
            node_descriptors: vec![descriptor.clone()],
            found_at: Timestamp(1_200),
        },
        &forwarder.user_id,
        1_200,
    )
    .await
    .expect("handle valid response");

    assert!(accepted.accepted);
    assert_eq!(
        storage
            .get_user_route_advertisement(&target.user_id)
            .await
            .expect("get accepted advertisement")
            .expect("advertisement saved")
            .advertisement,
        valid
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn route_lookup_deduplicates_query_ids() {
    let database_path = temp_database_path("route-lookup-dedupes");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let requester = LocalIdentity::generate("requester".to_owned(), Timestamp(1_000));
    let target = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let forward = LocalIdentity::generate("forward".to_owned(), Timestamp(1_000));

    storage
        .save_contact(contact_for_identity(&requester, 1_000))
        .await
        .expect("save requester");
    storage
        .save_contact(contact_for_identity(&forward, 1_000))
        .await
        .expect("save forward");

    let query = hognet_sdk::route_discovery::build_route_hint_query(
        &requester,
        target.user_id.clone(),
        vec![RoutePurpose::MessageDelivery],
        1_000,
    );

    let first = hognet_sdk::route_discovery::handle_route_hint_query(
        &storage,
        &query,
        &requester.user_id,
        1_001,
    )
    .await
    .expect("handle first query");
    let second = hognet_sdk::route_discovery::handle_route_hint_query(
        &storage,
        &query,
        &requester.user_id,
        1_002,
    )
    .await
    .expect("handle duplicate query");

    assert!(first.accepted);
    assert!(!first.duplicate);
    assert!(second.accepted);
    assert!(second.duplicate);
    assert!(second.response.is_none());
    assert!(second.forwarded_queries.is_empty());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn route_lookup_rejects_mutated_query_signature_without_side_effects() {
    let database_path = temp_database_path("route-lookup-mutated-query");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let requester = LocalIdentity::generate("requester".to_owned(), Timestamp(1_000));
    let target = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let forward = LocalIdentity::generate("forward".to_owned(), Timestamp(1_000));

    storage
        .save_contact(contact_for_identity(&requester, 1_000))
        .await
        .expect("save requester");
    storage
        .save_contact(contact_for_identity(&forward, 1_000))
        .await
        .expect("save forward");

    let mut query = hognet_sdk::route_discovery::build_route_hint_query(
        &requester,
        target.user_id,
        vec![RoutePurpose::MessageDelivery],
        1_000,
    );
    query.wanted_purposes = vec![RoutePurpose::Presence];

    let outcome = hognet_sdk::route_discovery::handle_route_hint_query(
        &storage,
        &query,
        &requester.user_id,
        1_001,
    )
    .await
    .expect("handle mutated query");

    assert!(!outcome.accepted);
    assert!(outcome.response.is_none());
    assert!(outcome.forwarded_queries.is_empty());
    assert!(
        !storage
            .has_seen_route_query(&query.query_id, 1_001)
            .await
            .expect("check seen row")
    );
    assert_eq!(
        storage
            .get_route_query_reverse_route(&query.query_id, 1_001)
            .await
            .expect("check reverse route"),
        None
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn route_lookup_respects_hard_hop_limit() {
    let database_path = temp_database_path("route-lookup-hard-hop");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let requester = LocalIdentity::generate("requester".to_owned(), Timestamp(1_000));
    let target = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));

    storage
        .save_contact(contact_for_identity(&requester, 1_000))
        .await
        .expect("save requester");

    let mut query = hognet_sdk::route_discovery::build_route_hint_query(
        &requester,
        target.user_id,
        vec![RoutePurpose::MessageDelivery],
        1_000,
    );
    query.remaining_hops = 7;

    let outcome = hognet_sdk::route_discovery::handle_route_hint_query(
        &storage,
        &query,
        &requester.user_id,
        1_001,
    )
    .await
    .expect("handle over-limit query");

    assert!(!outcome.accepted);
    assert!(outcome.response.is_none());
    assert!(outcome.forwarded_queries.is_empty());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn route_lookup_rejects_over_ttl_inbound_query_without_side_effects() {
    let database_path = temp_database_path("route-lookup-over-ttl");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let requester = LocalIdentity::generate("requester".to_owned(), Timestamp(1_000));
    let target = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let forward = LocalIdentity::generate("forward".to_owned(), Timestamp(1_000));

    storage
        .save_contact(contact_for_identity(&requester, 1_000))
        .await
        .expect("save requester");
    storage
        .save_contact(contact_for_identity(&forward, 1_000))
        .await
        .expect("save forward");

    let mut query = hognet_sdk::route_discovery::build_route_hint_query(
        &requester,
        target.user_id,
        vec![RoutePurpose::MessageDelivery],
        1_000,
    );
    query.query_id = MessageId("message:over-ttl-route-query".to_owned());
    query.expires_at = Timestamp(
        query
            .created_at
            .0
            .saturating_add(ROUTE_HINT_QUERY_TTL_MILLIS + 1),
    );
    query.signature = requester.sign(&query.signing_bytes());

    let outcome = hognet_sdk::route_discovery::handle_route_hint_query(
        &storage,
        &query,
        &requester.user_id,
        1_001,
    )
    .await
    .expect("handle over-ttl query");

    assert!(!outcome.accepted);
    assert!(outcome.response.is_none());
    assert!(outcome.forwarded_queries.is_empty());
    assert!(
        !storage
            .has_seen_route_query(&query.query_id, 1_001)
            .await
            .expect("check seen row")
    );
    assert_eq!(
        storage
            .get_route_query_reverse_route(&query.query_id, 1_001)
            .await
            .expect("check reverse route"),
        None
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn route_lookup_rejects_unknown_sender_query_without_side_effects() {
    let database_path = temp_database_path("route-lookup-unknown-query-sender");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let requester = LocalIdentity::generate("requester".to_owned(), Timestamp(1_000));
    let target = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let forward = LocalIdentity::generate("forward".to_owned(), Timestamp(1_000));

    storage
        .save_contact(contact_for_identity(&forward, 1_000))
        .await
        .expect("save forward");

    let query = hognet_sdk::route_discovery::build_route_hint_query(
        &requester,
        target.user_id,
        vec![RoutePurpose::MessageDelivery],
        1_000,
    );

    let outcome = hognet_sdk::route_discovery::handle_route_hint_query(
        &storage,
        &query,
        &requester.user_id,
        1_001,
    )
    .await
    .expect("handle unknown sender query");

    assert!(!outcome.accepted);
    assert!(outcome.response.is_none());
    assert!(outcome.forwarded_queries.is_empty());
    assert!(
        !storage
            .has_seen_route_query(&query.query_id, 1_001)
            .await
            .expect("check seen row")
    );
    assert_eq!(
        storage
            .get_route_query_reverse_route(&query.query_id, 1_001)
            .await
            .expect("check reverse route"),
        None
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn route_lookup_decrements_remaining_hops_before_forwarding() {
    let database_path = temp_database_path("route-lookup-decrement-hop");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let requester = LocalIdentity::generate("requester".to_owned(), Timestamp(1_000));
    let target = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let forward = LocalIdentity::generate("forward".to_owned(), Timestamp(1_000));

    for contact in [&requester, &forward] {
        storage
            .save_contact(contact_for_identity(contact, 1_000))
            .await
            .expect("save contact");
    }

    let mut query = hognet_sdk::route_discovery::build_route_hint_query(
        &requester,
        target.user_id,
        vec![RoutePurpose::MessageDelivery],
        1_000,
    );
    query.remaining_hops = 3;

    let outcome = hognet_sdk::route_discovery::handle_route_hint_query(
        &storage,
        &query,
        &requester.user_id,
        1_001,
    )
    .await
    .expect("handle query");

    assert_eq!(outcome.forwarded_queries.len(), 1);
    assert_eq!(
        outcome.forwarded_queries[0].recipient_user_id,
        forward.user_id
    );
    assert_eq!(outcome.forwarded_queries[0].query.remaining_hops, 2);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn route_lookup_response_includes_missing_node_descriptors() {
    let database_path = temp_database_path("route-lookup-descriptors");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let requester = LocalIdentity::generate("requester".to_owned(), Timestamp(1_000));
    let target = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let (_node_keypair, descriptor) = signed_node_descriptor(1_000, TEST_FUTURE_EXPIRES_AT);
    let advertisement = route_advertisement_for_identity(&target, &descriptor, 1_000);

    storage
        .save_contact(contact_for_identity(&requester, 1_000))
        .await
        .expect("save requester");
    storage
        .save_contact(contact_for_identity(&target, 1_000))
        .await
        .expect("save target");
    storage
        .save_user_route_advertisement(
            advertisement.clone(),
            1_050,
            Some(target.user_id.clone()),
            "test_cache".to_owned(),
        )
        .await
        .expect("save advertisement");
    storage
        .save_node_descriptor(descriptor.clone(), 1_050)
        .await
        .expect("save node descriptor");

    let query = hognet_sdk::route_discovery::build_route_hint_query(
        &requester,
        target.user_id.clone(),
        vec![RoutePurpose::MessageDelivery],
        1_100,
    );

    let outcome = hognet_sdk::route_discovery::handle_route_hint_query(
        &storage,
        &query,
        &requester.user_id,
        1_101,
    )
    .await
    .expect("handle query");

    let response = outcome.response.expect("response from local route cache");
    assert_eq!(response.advertisement, advertisement);
    assert_eq!(response.node_descriptors, vec![descriptor]);
    assert!(outcome.forwarded_queries.is_empty());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn route_lookup_response_rejects_unknown_sender_without_side_effects() {
    let database_path = temp_database_path("route-lookup-unknown-response-sender");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let target = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let unknown_sender = LocalIdentity::generate("unknown".to_owned(), Timestamp(1_000));
    let previous_hop = LocalIdentity::generate("previous".to_owned(), Timestamp(1_000));
    let (_node_keypair, descriptor) = signed_node_descriptor(1_000, TEST_FUTURE_EXPIRES_AT);
    let advertisement = route_advertisement_for_identity(&target, &descriptor, 1_000);
    let query_id = MessageId("message:unknown-response-sender".to_owned());

    storage
        .save_contact(contact_for_identity(&target, 1_000))
        .await
        .expect("save target contact");
    storage
        .save_contact(contact_for_identity(&previous_hop, 1_000))
        .await
        .expect("save previous hop contact");
    storage
        .record_route_query_seen(
            query_id.clone(),
            target.user_id.clone(),
            Some(previous_hop.user_id.clone()),
            1_000,
            2_000,
        )
        .await
        .expect("record seen query");
    storage
        .save_route_query_reverse_route(query_id.clone(), previous_hop.user_id.clone(), 2_000)
        .await
        .expect("save reverse route");

    let outcome = hognet_sdk::route_discovery::handle_route_hint_response(
        &storage,
        RouteHintResponse {
            query_id,
            target_user_id: target.user_id.clone(),
            advertisement,
            node_descriptors: vec![descriptor.clone()],
            found_at: Timestamp(1_100),
        },
        &unknown_sender.user_id,
        1_100,
    )
    .await
    .expect("handle response");

    assert!(!outcome.accepted);
    assert_eq!(outcome.forward_to, None);
    assert!(
        storage
            .get_user_route_advertisement(&target.user_id)
            .await
            .expect("get advertisement")
            .is_none()
    );
    assert_eq!(
        storage
            .get_node_descriptor(&descriptor.node_id)
            .await
            .expect("get descriptor"),
        None
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn route_lookup_response_does_not_forward_when_query_target_differs() {
    let database_path = temp_database_path("route-lookup-target-mismatch");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let target_a = LocalIdentity::generate("target-a".to_owned(), Timestamp(1_000));
    let target_b = LocalIdentity::generate("target-b".to_owned(), Timestamp(1_000));
    let forwarder = LocalIdentity::generate("forwarder".to_owned(), Timestamp(1_000));
    let previous_hop = LocalIdentity::generate("previous".to_owned(), Timestamp(1_000));
    let (_node_keypair, descriptor) = signed_node_descriptor(1_000, TEST_FUTURE_EXPIRES_AT);
    let advertisement = route_advertisement_for_identity(&target_b, &descriptor, 1_000);
    let query_id = MessageId("message:target-mismatch-query".to_owned());

    for contact in [&target_a, &target_b, &forwarder, &previous_hop] {
        storage
            .save_contact(contact_for_identity(contact, 1_000))
            .await
            .expect("save contact");
    }
    storage
        .record_route_query_seen(
            query_id.clone(),
            target_a.user_id.clone(),
            Some(previous_hop.user_id.clone()),
            1_000,
            2_000,
        )
        .await
        .expect("record seen query");
    storage
        .save_route_query_reverse_route(query_id.clone(), previous_hop.user_id.clone(), 2_000)
        .await
        .expect("save reverse route");

    let outcome = hognet_sdk::route_discovery::handle_route_hint_response(
        &storage,
        RouteHintResponse {
            query_id,
            target_user_id: target_b.user_id.clone(),
            advertisement,
            node_descriptors: vec![descriptor],
            found_at: Timestamp(1_100),
        },
        &forwarder.user_id,
        1_100,
    )
    .await
    .expect("handle response");

    assert!(outcome.accepted);
    assert_eq!(outcome.forward_to, None);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn route_lookup_response_rejects_missing_node_descriptor() {
    let database_path = temp_database_path("route-lookup-missing-response-descriptor");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let target = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let forwarder = LocalIdentity::generate("forwarder".to_owned(), Timestamp(1_000));
    let (_node_keypair, descriptor) = signed_node_descriptor(1_000, TEST_FUTURE_EXPIRES_AT);
    let advertisement = route_advertisement_for_identity(&target, &descriptor, 1_000);

    storage
        .save_contact(contact_for_identity(&target, 1_000))
        .await
        .expect("save target contact");
    storage
        .save_contact(contact_for_identity(&forwarder, 1_000))
        .await
        .expect("save forwarder contact");

    let outcome = hognet_sdk::route_discovery::handle_route_hint_response(
        &storage,
        RouteHintResponse {
            query_id: MessageId("message:missing-descriptor".to_owned()),
            target_user_id: target.user_id.clone(),
            advertisement,
            node_descriptors: Vec::new(),
            found_at: Timestamp(1_100),
        },
        &forwarder.user_id,
        1_100,
    )
    .await
    .expect("handle response");

    assert!(!outcome.accepted);
    assert!(
        storage
            .get_user_route_advertisement(&target.user_id)
            .await
            .expect("get advertisement")
            .is_none()
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn route_lookup_response_rejects_invalid_node_descriptor() {
    let database_path = temp_database_path("route-lookup-invalid-response-descriptor");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let target = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let forwarder = LocalIdentity::generate("forwarder".to_owned(), Timestamp(1_000));
    let (_node_keypair, mut descriptor) = signed_node_descriptor(1_000, TEST_FUTURE_EXPIRES_AT);
    let advertisement = route_advertisement_for_identity(&target, &descriptor, 1_000);
    descriptor.signature = vec![0; 64];

    storage
        .save_contact(contact_for_identity(&target, 1_000))
        .await
        .expect("save target contact");
    storage
        .save_contact(contact_for_identity(&forwarder, 1_000))
        .await
        .expect("save forwarder contact");

    let outcome = hognet_sdk::route_discovery::handle_route_hint_response(
        &storage,
        RouteHintResponse {
            query_id: MessageId("message:invalid-descriptor".to_owned()),
            target_user_id: target.user_id.clone(),
            advertisement,
            node_descriptors: vec![descriptor],
            found_at: Timestamp(1_100),
        },
        &forwarder.user_id,
        1_100,
    )
    .await
    .expect("handle response");

    assert!(!outcome.accepted);
    assert!(
        storage
            .get_user_route_advertisement(&target.user_id)
            .await
            .expect("get advertisement")
            .is_none()
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn route_lookup_response_accepts_direct_only_advertisement_without_node_descriptors() {
    let database_path = temp_database_path("route-lookup-direct-response");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let target = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let forwarder = LocalIdentity::generate("forwarder".to_owned(), Timestamp(1_000));
    let mut advertisement = UserRouteAdvertisement {
        user_id: target.user_id.clone(),
        sequence: 1,
        issued_at: Timestamp(1_000),
        expires_at: Timestamp(2_000),
        candidates: vec![RouteCandidate {
            purpose: RoutePurpose::MessageDelivery,
            target: RouteCandidateTarget::Direct {
                encrypted_hint: vec![1, 2, 3],
            },
            priority: 0,
            expires_at: Timestamp(2_000),
        }],
        signature: Vec::new(),
    };
    advertisement.signature = target.sign(&advertisement.signing_bytes());

    storage
        .save_contact(contact_for_identity(&target, 1_000))
        .await
        .expect("save target contact");
    storage
        .save_contact(contact_for_identity(&forwarder, 1_000))
        .await
        .expect("save forwarder contact");

    let outcome = hognet_sdk::route_discovery::handle_route_hint_response(
        &storage,
        RouteHintResponse {
            query_id: MessageId("message:direct-response".to_owned()),
            target_user_id: target.user_id.clone(),
            advertisement: advertisement.clone(),
            node_descriptors: Vec::new(),
            found_at: Timestamp(1_100),
        },
        &forwarder.user_id,
        1_100,
    )
    .await
    .expect("handle response");

    assert!(outcome.accepted);
    assert_eq!(
        storage
            .get_user_route_advertisement(&target.user_id)
            .await
            .expect("get advertisement")
            .expect("advertisement saved")
            .advertisement,
        advertisement
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn route_lookup_response_does_not_forward_to_unknown_reverse_route_hop() {
    let database_path = temp_database_path("route-lookup-unknown-reverse-hop");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let target = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let forwarder = LocalIdentity::generate("forwarder".to_owned(), Timestamp(1_000));
    let previous_hop = UserId("user:unknown-previous-hop".to_owned());
    let (_node_keypair, descriptor) = signed_node_descriptor(1_000, TEST_FUTURE_EXPIRES_AT);
    let advertisement = route_advertisement_for_identity(&target, &descriptor, 1_000);
    let query_id = MessageId("message:unknown-reverse-hop-query".to_owned());

    storage
        .save_contact(contact_for_identity(&target, 1_000))
        .await
        .expect("save target contact");
    storage
        .save_contact(contact_for_identity(&forwarder, 1_000))
        .await
        .expect("save forwarder contact");
    storage
        .save_route_query_reverse_route(query_id.clone(), previous_hop, 2_000)
        .await
        .expect("save reverse route");

    let outcome = hognet_sdk::route_discovery::handle_route_hint_response(
        &storage,
        RouteHintResponse {
            query_id,
            target_user_id: target.user_id.clone(),
            advertisement,
            node_descriptors: vec![descriptor],
            found_at: Timestamp(1_100),
        },
        &forwarder.user_id,
        1_100,
    )
    .await
    .expect("handle response");

    assert!(outcome.accepted);
    assert_eq!(outcome.forward_to, None);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn route_lookup_cached_response_requires_live_candidate_for_wanted_purpose() {
    let database_path = temp_database_path("route-lookup-purpose-mismatch");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let requester = LocalIdentity::generate("requester".to_owned(), Timestamp(1_000));
    let target = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let (_node_keypair, descriptor) = signed_node_descriptor(1_000, TEST_FUTURE_EXPIRES_AT);
    let mut advertisement = UserRouteAdvertisement {
        user_id: target.user_id.clone(),
        sequence: 1,
        issued_at: Timestamp(1_000),
        expires_at: Timestamp(2_000),
        candidates: vec![RouteCandidate {
            purpose: RoutePurpose::Presence,
            target: RouteCandidateTarget::Node {
                node_id: descriptor.node_id.clone(),
            },
            priority: 0,
            expires_at: Timestamp(2_000),
        }],
        signature: Vec::new(),
    };
    advertisement.signature = target.sign(&advertisement.signing_bytes());

    storage
        .save_contact(contact_for_identity(&requester, 1_000))
        .await
        .expect("save requester");
    storage
        .save_contact(contact_for_identity(&target, 1_000))
        .await
        .expect("save target");
    storage
        .save_user_route_advertisement(
            advertisement,
            1_050,
            Some(target.user_id.clone()),
            "test_cache".to_owned(),
        )
        .await
        .expect("save advertisement");
    storage
        .save_node_descriptor(descriptor, 1_050)
        .await
        .expect("save node descriptor");

    let query = hognet_sdk::route_discovery::build_route_hint_query(
        &requester,
        target.user_id,
        vec![RoutePurpose::MessageDelivery],
        1_100,
    );

    let outcome = hognet_sdk::route_discovery::handle_route_hint_query(
        &storage,
        &query,
        &requester.user_id,
        1_101,
    )
    .await
    .expect("handle query");

    assert!(outcome.accepted);
    assert!(outcome.response.is_none());
    assert!(outcome.forwarded_queries.is_empty());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_list_nodes_includes_capabilities_endpoints_sources_and_scores() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("list-nodes");
    let (_keypair, descriptor) = signed_node_descriptor_with(
        "endpoint:primary",
        "https://node.example",
        BTreeSet::from([NodeCapability::Mailbox, NodeCapability::Rendezvous]),
        1_000,
        TEST_FUTURE_EXPIRES_AT,
    );
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    storage
        .save_node_descriptor(descriptor.clone(), 1_100)
        .await
        .expect("save node descriptor");
    storage
        .record_node_descriptor_source(StoredNodeDescriptorSource {
            node_id: descriptor.node_id.clone(),
            descriptor_hash: descriptor.descriptor_hash().to_vec(),
            received_from_user_id: Some(UserId("user:trusted".to_owned())),
            received_at: Timestamp(1_100),
            source: "contact_gossip".to_owned(),
        })
        .await
        .expect("record source");
    storage
        .save_node_score(StoredNodeScore {
            node_id: descriptor.node_id.clone(),
            success_count: 3,
            failure_count: 1,
            last_success_at: Some(Timestamp(1_200)),
            last_failure_at: Some(Timestamp(1_300)),
            last_latency_millis: Some(75),
            last_checked_at: Some(Timestamp(1_300)),
        })
        .await
        .expect("save node score");
    storage
        .save_node_endpoint_score(StoredNodeEndpointScore {
            node_id: descriptor.node_id.clone(),
            endpoint_id: EndpointId("endpoint:primary".to_owned()),
            success_count: 2,
            failure_count: 0,
            last_success_at: Some(Timestamp(1_200)),
            last_failure_at: None,
            last_latency_millis: Some(50),
            last_effective_cost: Some(7),
            last_checked_at: Some(Timestamp(1_200)),
        })
        .await
        .expect("save endpoint score");

    let nodes = sdk
        .list_nodes(&database_path, 1_500)
        .await
        .expect("list nodes");

    assert_eq!(nodes.len(), 1);
    let node = &nodes[0];
    assert_eq!(node.node_id, descriptor.node_id.0);
    assert_eq!(node.capabilities, vec!["mailbox", "rendezvous"]);
    assert_eq!(node.sources, vec!["contact_gossip"]);
    assert_eq!(node.score.success_count, 3);
    assert_eq!(node.score.failure_count, 1);
    assert_eq!(node.endpoints.len(), 1);
    assert_eq!(node.endpoints[0].endpoint_id, "endpoint:primary");
    assert_eq!(node.endpoints[0].transport, "https");
    assert_eq!(node.endpoints[0].address, "https://node.example");
    assert_eq!(node.endpoints[0].score.success_count, 2);
    assert_eq!(node.endpoints[0].last_effective_cost, Some(7));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_list_relays_filters_relay_capable_nodes_for_compatibility() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("list-relays-from-nodes");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let (_mailbox_keypair, mailbox) = signed_node_descriptor_with(
        "endpoint:mailbox",
        "https://mailbox.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        1_000,
        TEST_FUTURE_EXPIRES_AT,
    );
    let (_blob_keypair, blob) = signed_node_descriptor_with(
        "endpoint:blob",
        "https://blob.example",
        BTreeSet::from([NodeCapability::BlobStore]),
        1_000,
        TEST_FUTURE_EXPIRES_AT,
    );
    storage
        .save_node_descriptor(mailbox.clone(), 1_100)
        .await
        .expect("save mailbox node");
    storage
        .save_node_descriptor(blob, 1_100)
        .await
        .expect("save blob node");

    let relays = sdk.list_relays(&database_path).await.expect("list relays");

    assert_eq!(relays.len(), 1);
    assert_eq!(relays[0].relay_id, mailbox.node_id.0);
    assert_eq!(relays[0].endpoint_count, 1);
    assert_eq!(relays[0].endpoints, vec!["https://mailbox.example"]);
    assert_eq!(relays[0].capabilities, vec!["mailbox"]);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_list_relays_falls_back_to_legacy_when_nodes_have_no_relay_summary() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("list-relays-fallback");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let (_blob_keypair, blob) = signed_node_descriptor_with(
        "endpoint:blob-only",
        "https://blob-only.example",
        BTreeSet::from([NodeCapability::BlobStore]),
        1_000,
        TEST_FUTURE_EXPIRES_AT,
    );
    let legacy = signed_descriptor(
        "relay:legacy-fallback",
        TEST_FUTURE_EXPIRES_AT,
        required_capabilities(),
    );

    storage
        .save_node_descriptor(blob, 1_100)
        .await
        .expect("save non-relay-capable node");
    storage
        .save_relay_descriptor(legacy.clone(), 1_100)
        .await
        .expect("save legacy relay descriptor");

    let relays = sdk.list_relays(&database_path).await.expect("list relays");

    assert_eq!(relays.len(), 1);
    assert_eq!(relays[0].relay_id, legacy.relay_id.0);
    assert_eq!(relays[0].endpoints, legacy.endpoints);
    assert_eq!(relays[0].capabilities, legacy.capabilities);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_remove_node_deletes_node_and_matching_compatibility_relay() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("remove-node");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let (_keypair, descriptor) = signed_node_descriptor_with(
        "endpoint:remove",
        "https://remove-node.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        1_000,
        TEST_FUTURE_EXPIRES_AT,
    );
    let compatibility = signed_descriptor_with_endpoints(
        descriptor.node_id.0.as_str(),
        TEST_FUTURE_EXPIRES_AT,
        required_capabilities(),
        vec!["https://remove-node.example".to_owned()],
    );

    storage
        .save_node_descriptor(descriptor.clone(), 1_100)
        .await
        .expect("save node descriptor");
    storage
        .save_relay_descriptor(compatibility, 1_100)
        .await
        .expect("save compatibility relay descriptor");

    sdk.remove_node(&database_path, descriptor.node_id.0.clone())
        .await
        .expect("remove node");

    assert!(
        sdk.list_nodes(&database_path, 1_200)
            .await
            .expect("list nodes after remove")
            .is_empty()
    );
    assert!(
        storage
            .list_relay_descriptors()
            .await
            .expect("list relays after remove")
            .is_empty()
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_remove_node_deletes_compatibility_relay_with_matching_public_key() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("remove-node-public-key-compat");
    let (keypair, node_descriptor) = signed_node_descriptor_with(
        "endpoint:remove-public-key",
        "https://remove-public-key.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        1_000,
        TEST_FUTURE_EXPIRES_AT,
    );
    let compatibility = signed_descriptor_with_keypair(
        &keypair,
        "relay:remove-public-key-compat",
        TEST_FUTURE_EXPIRES_AT,
        required_capabilities(),
        vec!["https://remove-public-key.example".to_owned()],
    );
    assert_ne!(compatibility.relay_id.0, node_descriptor.node_id.0);
    assert_eq!(compatibility.public_key, node_descriptor.public_key);
    let endpoint = serve_node_and_descriptor_once(
        Versioned::current(node_descriptor.clone()),
        Versioned::current(compatibility),
    );

    sdk.add_relay(&database_path, endpoint, 1_000)
        .await
        .expect("add relay");

    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    assert_eq!(
        storage
            .list_node_descriptors()
            .await
            .expect("list nodes before remove")
            .len(),
        1
    );
    assert_eq!(
        storage
            .list_relay_descriptors()
            .await
            .expect("list relays before remove")
            .len(),
        1
    );

    sdk.remove_node(&database_path, node_descriptor.node_id.0.clone())
        .await
        .expect("remove node");

    assert!(
        sdk.list_nodes(&database_path, 1_200)
            .await
            .expect("list nodes after remove")
            .is_empty()
    );
    assert!(
        sdk.list_relays(&database_path)
            .await
            .expect("list relays after remove")
            .is_empty()
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_remove_node_keeps_unrelated_relay_with_shared_endpoint() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("remove-node-shared-endpoint");
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let (_keypair, descriptor) = signed_node_descriptor_with(
        "endpoint:remove-shared",
        "https://shared-node.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        1_000,
        TEST_FUTURE_EXPIRES_AT,
    );
    let unrelated_relay = signed_descriptor_with_endpoints(
        "relay:shared-near-miss",
        TEST_FUTURE_EXPIRES_AT,
        required_capabilities(),
        vec!["https://shared-node.example".to_owned()],
    );
    assert_ne!(unrelated_relay.public_key, descriptor.public_key);

    storage
        .save_node_descriptor(descriptor.clone(), 1_100)
        .await
        .expect("save node descriptor");
    storage
        .save_relay_descriptor(unrelated_relay.clone(), 1_100)
        .await
        .expect("save unrelated relay descriptor");

    sdk.remove_node(&database_path, descriptor.node_id.0.clone())
        .await
        .expect("remove node");

    assert!(
        sdk.list_nodes(&database_path, 1_200)
            .await
            .expect("list nodes after remove")
            .is_empty()
    );
    let relays = storage
        .list_relay_descriptors()
        .await
        .expect("list relays after remove");
    assert_eq!(relays.len(), 1);
    assert_eq!(relays[0].relay_id, unrelated_relay.relay_id);
    assert_eq!(relays[0].public_key, unrelated_relay.public_key);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_set_preferred_route_policy_persists_policy() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("route-policy");
    let identity = LocalIdentity::generate("kit".to_owned(), Timestamp(1_000));
    let (_node_keypair, descriptor) = signed_node_descriptor_with(
        "endpoint:pinned",
        "https://pinned.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        1_000,
        TEST_FUTURE_EXPIRES_AT,
    );
    SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage")
        .save_node_descriptor(descriptor.clone(), 1_100)
        .await
        .expect("save node descriptor");

    let policy = sdk
        .set_preferred_route_policy(
            &database_path,
            &identity,
            PreferredRoutePolicySummary {
                policy: "pinned_strict".to_owned(),
                pinned_node_id: Some(descriptor.node_id.0.clone()),
            },
            1_200,
        )
        .await
        .expect("set policy");

    assert_eq!(policy.policy, "pinned_strict");
    assert_eq!(policy.pinned_node_id, Some(descriptor.node_id.0.clone()));

    let advertisement = sdk
        .current_route_advertisement(&database_path, &identity, 1_300)
        .await
        .expect("current advertisement");

    assert_eq!(
        advertisement.candidates[0].node_id,
        Some(descriptor.node_id.0)
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_current_route_advertisement_returns_signed_candidates() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("current-route-ad");
    let identity = LocalIdentity::generate("kit".to_owned(), Timestamp(1_000));
    let (_node_keypair, descriptor) = signed_node_descriptor_with(
        "endpoint:route",
        "https://route.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        1_000,
        TEST_FUTURE_EXPIRES_AT,
    );
    SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage")
        .save_node_descriptor(descriptor.clone(), 1_100)
        .await
        .expect("save node descriptor");

    let advertisement = sdk
        .current_route_advertisement(&database_path, &identity, 1_200)
        .await
        .expect("current advertisement");

    assert_eq!(advertisement.user_id, identity.user_id.0);
    assert_eq!(advertisement.sequence, 1);
    assert_eq!(advertisement.candidates.len(), 1);
    assert_eq!(advertisement.candidates[0].target_kind, "node");
    assert_eq!(
        advertisement.candidates[0].node_id,
        Some(descriptor.node_id.0)
    );
    assert_eq!(advertisement.candidates[0].direct_hint_len, None);
    assert_eq!(advertisement.candidates[0].direct_hint_sha256, None);
    assert_eq!(advertisement.signature.len(), 64);

    let stored = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage")
        .get_user_route_advertisement(&identity.user_id)
        .await
        .expect("get stored advertisement")
        .expect("stored advertisement");
    route_advertisement::validate_user_route_advertisement(
        &stored.advertisement,
        &identity.public_key,
        1_200,
    )
    .expect("stored advertisement signature should verify");

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_current_route_advertisement_summarizes_direct_hint_without_exposing_bytes() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("current-route-ad-direct");
    let identity = LocalIdentity::generate("kit".to_owned(), Timestamp(1_000));
    let encrypted_hint = vec![1, 2, 3, 4, 5];
    let mut advertisement = UserRouteAdvertisement {
        user_id: identity.user_id.clone(),
        sequence: 7,
        issued_at: Timestamp(1_100),
        expires_at: Timestamp(TEST_FUTURE_EXPIRES_AT),
        candidates: vec![RouteCandidate {
            purpose: RoutePurpose::MessageDelivery,
            target: RouteCandidateTarget::Direct {
                encrypted_hint: encrypted_hint.clone(),
            },
            priority: 3,
            expires_at: Timestamp(TEST_FUTURE_EXPIRES_AT),
        }],
        signature: Vec::new(),
    };
    advertisement.signature = identity.sign(&advertisement.signing_bytes());
    SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage")
        .save_user_route_advertisement(advertisement, 1_100, None, "local".to_owned())
        .await
        .expect("save direct advertisement");

    let summary = sdk
        .current_route_advertisement(&database_path, &identity, 1_200)
        .await
        .expect("current advertisement");

    assert_eq!(summary.candidates.len(), 1);
    assert_eq!(summary.candidates[0].target_kind, "direct");
    assert_eq!(summary.candidates[0].node_id, None);
    assert_eq!(
        summary.candidates[0].direct_hint_len,
        Some(encrypted_hint.len())
    );
    assert_eq!(
        summary.candidates[0].direct_hint_sha256,
        Some(Sha256::digest(&encrypted_hint).to_vec())
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_refresh_route_advertisement_respects_cooldown() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("refresh-route-ad");
    let identity = LocalIdentity::generate("kit".to_owned(), Timestamp(1_000));
    let (_node_keypair, descriptor) = signed_node_descriptor_with(
        "endpoint:cooldown",
        "https://cooldown.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        1_000,
        TEST_FUTURE_EXPIRES_AT,
    );
    SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage")
        .save_node_descriptor(descriptor, 1_100)
        .await
        .expect("save node descriptor");
    let published = sdk
        .publish_route_advertisement(&database_path, &identity, 1_200)
        .await
        .expect("publish advertisement");

    let refreshed = sdk
        .refresh_route_advertisement(&database_path, &identity, 1_200 + 60_000)
        .await
        .expect("refresh advertisement");

    assert_eq!(refreshed.sequence, published.sequence);
    assert_eq!(refreshed.issued_at_millis, published.issued_at_millis);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_manual_pin_change_bypasses_advertisement_cooldown() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("manual-pin-bypass");
    let identity = LocalIdentity::generate("kit".to_owned(), Timestamp(1_000));
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let (_first_keypair, first) = signed_node_descriptor_with(
        "endpoint:first",
        "https://first.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        1_000,
        TEST_FUTURE_EXPIRES_AT,
    );
    let (_second_keypair, second) = signed_node_descriptor_with(
        "endpoint:second",
        "https://second.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        1_000,
        TEST_FUTURE_EXPIRES_AT,
    );
    storage
        .save_node_descriptor(first.clone(), 1_100)
        .await
        .expect("save first node");
    storage
        .save_node_descriptor(second.clone(), 1_100)
        .await
        .expect("save second node");
    let published = sdk
        .publish_route_advertisement(&database_path, &identity, 1_200)
        .await
        .expect("publish advertisement");

    sdk.set_preferred_route_policy(
        &database_path,
        &identity,
        PreferredRoutePolicySummary {
            policy: "pinned_strict".to_owned(),
            pinned_node_id: Some(second.node_id.0.clone()),
        },
        1_200 + 60_000,
    )
    .await
    .expect("set pinned policy");
    let current = sdk
        .current_route_advertisement(&database_path, &identity, 1_200 + 60_001)
        .await
        .expect("current advertisement");

    assert_eq!(current.sequence, published.sequence + 1);
    assert_eq!(current.candidates.len(), 1);
    assert_eq!(current.candidates[0].node_id, Some(second.node_id.0));

    sdk.set_preferred_route_policy(
        &database_path,
        &identity,
        PreferredRoutePolicySummary {
            policy: "pinned_strict".to_owned(),
            pinned_node_id: Some("node:missing".to_owned()),
        },
        1_200 + 120_000,
    )
    .await
    .expect("set invalid pinned policy");
    let invalid_pin = sdk
        .current_route_advertisement(&database_path, &identity, 1_200 + 120_001)
        .await
        .expect("current advertisement with invalid pin");

    assert_eq!(invalid_pin.sequence, current.sequence + 1);
    assert!(invalid_pin.candidates.is_empty());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_resolve_routes_uses_stored_advertisement_and_node_pool() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("resolve-routes");
    let local_identity = LocalIdentity::generate("local".to_owned(), Timestamp(1_000));
    let target_identity = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let (_advertised_keypair, advertised) = signed_node_descriptor_with(
        "endpoint:advertised",
        "https://advertised.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        1_000,
        20_000,
    );
    let (_local_keypair, local) = signed_node_descriptor_with(
        "endpoint:local",
        "https://local.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        1_000,
        20_000,
    );
    storage
        .save_node_descriptor(advertised.clone(), 1_100)
        .await
        .expect("save advertised node");
    storage
        .save_node_descriptor(local.clone(), 1_100)
        .await
        .expect("save local node");
    let mut advertisement = UserRouteAdvertisement {
        user_id: target_identity.user_id.clone(),
        sequence: 4,
        issued_at: Timestamp(1_100),
        expires_at: Timestamp(20_000),
        candidates: vec![RouteCandidate {
            purpose: RoutePurpose::MessageDelivery,
            target: RouteCandidateTarget::Node {
                node_id: advertised.node_id.clone(),
            },
            priority: 0,
            expires_at: Timestamp(20_000),
        }],
        signature: Vec::new(),
    };
    advertisement.signature = target_identity.sign(&advertisement.signing_bytes());
    storage
        .save_user_route_advertisement(
            advertisement,
            1_100,
            None,
            "contact_advertisement".to_owned(),
        )
        .await
        .expect("save advertisement");

    let routes = sdk
        .resolve_routes(
            &database_path,
            &local_identity,
            target_identity.user_id.0.clone(),
            "message_delivery".to_owned(),
            1_200,
        )
        .await
        .expect("resolve routes");

    assert!(
        routes
            .iter()
            .any(|route| route.source == "advertisement_preferred"
                && route.node_id == Some(advertised.node_id.0.clone()))
    );
    assert!(
        routes.iter().any(|route| route.source == "local_node_pool"
            && route.node_id == Some(local.node_id.0.clone()))
    );
    let advertised_route = routes
        .iter()
        .find(|route| route.node_id == Some(advertised.node_id.0.clone()))
        .expect("advertised route");
    assert_eq!(advertised_route.endpoints.len(), 1);
    assert_eq!(advertised_route.endpoints[0].effective_cost, Some(20));
    assert_eq!(advertised_route.endpoints[0].score, 40);
    assert_eq!(advertised_route.endpoints[0].reachability, None);

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn sdk_resolve_routes_uses_local_pinned_strict_policy() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("resolve-routes-policy");
    let local_identity = LocalIdentity::generate("local".to_owned(), Timestamp(1_000));
    let target_identity = LocalIdentity::generate("target".to_owned(), Timestamp(1_000));
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let (_pinned_keypair, pinned) = signed_node_descriptor_with(
        "endpoint:pinned-resolve",
        "https://pinned-resolve.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        1_000,
        TEST_FUTURE_EXPIRES_AT,
    );
    let (_other_keypair, other) = signed_node_descriptor_with(
        "endpoint:other-resolve",
        "https://other-resolve.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        1_000,
        TEST_FUTURE_EXPIRES_AT,
    );
    storage
        .save_node_descriptor(pinned.clone(), 1_100)
        .await
        .expect("save pinned node");
    storage
        .save_node_descriptor(other.clone(), 1_100)
        .await
        .expect("save other node");
    sdk.set_preferred_route_policy(
        &database_path,
        &local_identity,
        PreferredRoutePolicySummary {
            policy: "pinned_strict".to_owned(),
            pinned_node_id: Some(pinned.node_id.0.clone()),
        },
        1_200,
    )
    .await
    .expect("set pinned strict policy");

    let routes = sdk
        .resolve_routes(
            &database_path,
            &local_identity,
            target_identity.user_id.0,
            "message_delivery".to_owned(),
            1_300,
        )
        .await
        .expect("resolve routes");

    assert!(routes.iter().any(|route| route.source == "local_node_pool"
        && route.node_id == Some(pinned.node_id.0.clone())));
    assert!(
        !routes.iter().any(|route| route.source == "local_node_pool"
            && route.node_id == Some(other.node_id.0.clone()))
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn send_direct_message_uses_route_resolver_before_storage_order() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("send-route-before-storage");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (legacy_endpoint, legacy_rx) = serve_message_capture_once(true);
    let (route_endpoint, route_rx) = serve_message_capture_once(true);

    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    storage
        .save_relay_descriptor(
            signed_descriptor_with_endpoints(
                "relay:000-legacy",
                now + 3_600_000,
                required_capabilities(),
                vec![legacy_endpoint],
            ),
            now,
        )
        .await
        .expect("save legacy relay");
    let (_route_keypair, route_node) = signed_node_descriptor_with(
        "endpoint:routed-message",
        &route_endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    storage
        .save_node_descriptor(route_node.clone(), now)
        .await
        .expect("save route node");
    save_route_advertisement(&storage, &bob, &route_node, now).await;

    sdk.send_chat_message_for_identity(
        &database_path,
        &alice,
        bob.user_id.0.clone(),
        "route me".to_owned(),
        now + 1,
        None,
    )
    .await
    .expect("send chat message");

    let routed = route_rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("message should use resolved route endpoint");
    assert_eq!(routed.payload.recipient, bob.user_id);
    assert!(legacy_rx.try_recv().is_err());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn send_direct_message_fills_legacy_relay_hint_only_at_transport_adapter() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("send-route-legacy-hint");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (endpoint, rx) = serve_message_capture_once(true);
    let relay = signed_descriptor_with_endpoints(
        "relay:compat",
        now + 3_600_000,
        required_capabilities(),
        vec![endpoint],
    );
    let node = node_descriptor::relay_descriptor_to_node_descriptor(&relay, Timestamp(now));

    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    storage
        .save_relay_descriptor(relay.clone(), now)
        .await
        .expect("save relay descriptor");
    storage
        .save_node_descriptor(node.clone(), now)
        .await
        .expect("save converted node descriptor");
    save_route_advertisement(&storage, &bob, &node, now).await;

    sdk.send_chat_message_for_identity(
        &database_path,
        &alice,
        bob.user_id.0.clone(),
        "legacy hint".to_owned(),
        now + 1,
        None,
    )
    .await
    .expect("send chat message");

    let sent = rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("message should reach compat relay endpoint");
    assert_eq!(sent.payload.relay_hint, Some(relay.relay_id));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn send_direct_message_updates_endpoint_score_on_success() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("send-route-score-success");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (endpoint, rx) = serve_message_capture_once(true);

    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    storage
        .save_relay_descriptor(
            signed_descriptor_with_endpoints(
                "relay:score-success",
                now + 3_600_000,
                required_capabilities(),
                vec![endpoint.clone()],
            ),
            now,
        )
        .await
        .expect("save relay descriptor");
    let (_route_keypair, route_node) = signed_node_descriptor_with(
        "endpoint:score-success",
        &endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    storage
        .save_node_descriptor(route_node.clone(), now)
        .await
        .expect("save route node");
    save_route_advertisement(&storage, &bob, &route_node, now).await;

    sdk.send_chat_message_for_identity(
        &database_path,
        &alice,
        bob.user_id.0.clone(),
        "score success".to_owned(),
        now + 1,
        None,
    )
    .await
    .expect("send chat message");
    rx.recv_timeout(std::time::Duration::from_secs(2))
        .expect("message should be delivered");

    let score = storage
        .get_node_endpoint_score(
            &route_node.node_id,
            &EndpointId("endpoint:score-success".into()),
        )
        .await
        .expect("get endpoint score")
        .expect("endpoint score should be recorded");
    assert_eq!(score.success_count, 1);
    assert_eq!(score.failure_count, 0);
    assert_eq!(score.last_success_at, Some(Timestamp(now + 1)));
    assert!(score.last_latency_millis.is_some());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn send_direct_message_updates_endpoint_score_on_failure() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("send-route-score-failure");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (endpoint, rx) = serve_message_capture_once(false);

    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    storage
        .save_relay_descriptor(
            signed_descriptor_with_endpoints(
                "relay:score-failure",
                now + 3_600_000,
                required_capabilities(),
                vec![endpoint.clone()],
            ),
            now,
        )
        .await
        .expect("save relay descriptor");
    let (_route_keypair, route_node) = signed_node_descriptor_with(
        "endpoint:score-failure",
        &endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    storage
        .save_node_descriptor(route_node.clone(), now)
        .await
        .expect("save route node");
    save_route_advertisement(&storage, &bob, &route_node, now).await;

    let sent = sdk
        .send_chat_message_for_identity(
            &database_path,
            &alice,
            bob.user_id.0.clone(),
            "score failure".to_owned(),
            now + 1,
            None,
        )
        .await
        .expect("send should store failed message");
    assert_eq!(sent.delivery_status, "failed");
    rx.recv_timeout(std::time::Duration::from_secs(2))
        .expect("route endpoint should be attempted");

    let score = storage
        .get_node_endpoint_score(
            &route_node.node_id,
            &EndpointId("endpoint:score-failure".into()),
        )
        .await
        .expect("get endpoint score")
        .expect("endpoint score should be recorded");
    assert_eq!(score.success_count, 0);
    assert_eq!(score.failure_count, 1);
    assert_eq!(score.last_failure_at, Some(Timestamp(now + 1)));

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn send_direct_message_falls_back_to_local_node_pool_when_no_advertisement_exists() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("send-route-local-pool");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (legacy_endpoint, legacy_rx) = serve_message_capture_once(true);
    let (local_endpoint, local_rx) = serve_message_capture_once(true);

    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    storage
        .save_relay_descriptor(
            signed_descriptor_with_endpoints(
                "relay:000-local-pool-legacy",
                now + 3_600_000,
                required_capabilities(),
                vec![legacy_endpoint],
            ),
            now,
        )
        .await
        .expect("save legacy relay");
    let (_local_keypair, local_node) = signed_node_descriptor_with(
        "endpoint:local-pool",
        &local_endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    storage
        .save_node_descriptor(local_node, now)
        .await
        .expect("save local pool node");

    sdk.send_chat_message_for_identity(
        &database_path,
        &alice,
        bob.user_id.0.clone(),
        "local pool".to_owned(),
        now + 1,
        None,
    )
    .await
    .expect("send chat message");

    let routed = local_rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("message should use local node pool endpoint");
    assert_eq!(routed.payload.recipient, bob.user_id);
    assert!(legacy_rx.try_recv().is_err());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn send_direct_message_skips_rendezvous_route_and_uses_mailbox_route() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("send-route-skip-rendezvous");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (rendezvous_endpoint, rendezvous_rx) = serve_message_capture_once(false);
    let (mailbox_endpoint, mailbox_rx) = serve_message_capture_once(true);

    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let (_rendezvous_keypair, rendezvous_node) = signed_node_descriptor_with(
        "endpoint:rendezvous-route",
        &rendezvous_endpoint,
        BTreeSet::from([NodeCapability::Mailbox, NodeCapability::Rendezvous]),
        now,
        now + 3_600_000,
    );
    let (_mailbox_keypair, mailbox_node) = signed_node_descriptor_with(
        "endpoint:mailbox-after-rendezvous",
        &mailbox_endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    storage
        .save_node_descriptor(rendezvous_node.clone(), now)
        .await
        .expect("save rendezvous node");
    storage
        .save_node_descriptor(mailbox_node.clone(), now)
        .await
        .expect("save mailbox node");
    save_route_advertisement_with_candidates(
        &storage,
        &bob,
        vec![
            RouteCandidate {
                purpose: RoutePurpose::Rendezvous,
                target: RouteCandidateTarget::Node {
                    node_id: rendezvous_node.node_id.clone(),
                },
                priority: 0,
                expires_at: Timestamp(now + 3_600_000),
            },
            RouteCandidate {
                purpose: RoutePurpose::MessageDelivery,
                target: RouteCandidateTarget::Node {
                    node_id: mailbox_node.node_id.clone(),
                },
                priority: 1,
                expires_at: Timestamp(now + 3_600_000),
            },
        ],
        now,
    )
    .await;

    sdk.send_chat_message_for_identity(
        &database_path,
        &alice,
        bob.user_id.0.clone(),
        "skip rendezvous".to_owned(),
        now + 1,
        None,
    )
    .await
    .expect("send chat message");

    mailbox_rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("mailbox endpoint should receive message");
    assert!(rendezvous_rx.try_recv().is_err());
    assert!(
        storage
            .get_node_endpoint_score(
                &rendezvous_node.node_id,
                &EndpointId("endpoint:rendezvous-route".into()),
            )
            .await
            .expect("get rendezvous endpoint score")
            .is_none()
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn send_direct_message_skips_relay_forward_only_node_for_mailbox_adapter() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("send-route-skip-relay-forward");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (relay_forward_endpoint, relay_forward_rx) = serve_message_capture_once(false);
    let (mailbox_endpoint, mailbox_rx) = serve_message_capture_once(true);

    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let (_relay_forward_keypair, relay_forward_node) = signed_node_descriptor_with(
        "endpoint:relay-forward-only",
        &relay_forward_endpoint,
        BTreeSet::from([NodeCapability::RelayForward]),
        now,
        now + 3_600_000,
    );
    let (_mailbox_keypair, mailbox_node) = signed_node_descriptor_with(
        "endpoint:mailbox-after-relay-forward",
        &mailbox_endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    storage
        .save_node_descriptor(relay_forward_node.clone(), now)
        .await
        .expect("save relay-forward node");
    storage
        .save_node_descriptor(mailbox_node.clone(), now)
        .await
        .expect("save mailbox node");
    save_route_advertisement_with_candidates(
        &storage,
        &bob,
        vec![
            RouteCandidate {
                purpose: RoutePurpose::MessageDelivery,
                target: RouteCandidateTarget::Node {
                    node_id: relay_forward_node.node_id.clone(),
                },
                priority: 0,
                expires_at: Timestamp(now + 3_600_000),
            },
            RouteCandidate {
                purpose: RoutePurpose::MessageDelivery,
                target: RouteCandidateTarget::Node {
                    node_id: mailbox_node.node_id.clone(),
                },
                priority: 1,
                expires_at: Timestamp(now + 3_600_000),
            },
        ],
        now,
    )
    .await;

    sdk.send_chat_message_for_identity(
        &database_path,
        &alice,
        bob.user_id.0.clone(),
        "skip relay forward".to_owned(),
        now + 1,
        None,
    )
    .await
    .expect("send chat message");

    mailbox_rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("mailbox endpoint should receive message");
    assert!(relay_forward_rx.try_recv().is_err());
    assert!(
        storage
            .get_node_endpoint_score(
                &relay_forward_node.node_id,
                &EndpointId("endpoint:relay-forward-only".into()),
            )
            .await
            .expect("get relay-forward endpoint score")
            .is_none()
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn profile_update_delivery_uses_route_resolver() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("profile-update-route-delivery");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (legacy_endpoint, legacy_rx) = serve_message_capture_once(true);
    let (route_endpoint, route_rx) = serve_message_capture_once(true);

    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    storage
        .save_relay_descriptor(
            signed_descriptor_with_endpoints(
                "relay:profile-legacy",
                now + 3_600_000,
                required_capabilities(),
                vec![legacy_endpoint],
            ),
            now,
        )
        .await
        .expect("save legacy relay");
    let (_route_keypair, route_node) = signed_node_descriptor_with(
        "endpoint:profile-route",
        &route_endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    storage
        .save_node_descriptor(route_node.clone(), now)
        .await
        .expect("save route node");
    save_route_advertisement(&storage, &bob, &route_node, now).await;
    storage
        .save_local_profile_and_enqueue_deliveries(StoredLocalProfile {
            local_user_id: alice.user_id.clone(),
            profile_version: 0,
            display_name: "alice updated".to_owned(),
            avatar_hash: None,
            avatar_mime_type: None,
            avatar_bytes: None,
            avatar_width: None,
            avatar_height: None,
            updated_at: Timestamp(now + 1),
        })
        .await
        .expect("save profile and enqueue delivery");

    sdk.drain_profile_updates_for_identity(&database_path, &alice, now + 2)
        .await
        .expect("drain profile updates");

    let routed = route_rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("profile update should use resolved route endpoint");
    let decrypted =
        hognet_sdk::direct_message::decrypt_direct_message(&bob, &routed).expect("decrypt");
    assert!(matches!(
        decrypted.payload,
        DirectMessagePayload::ProfileUpdate(_)
    ));
    assert!(legacy_rx.try_recv().is_err());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn file_ready_delivery_uses_route_resolver() {
    let sdk = HognetSdk::new();
    let blob_relay_endpoint = serve_relay().await;
    let database_path = temp_database_path("file-ready-route-delivery");
    let source_path = temp_file_path("file-ready-route-delivery", "hello.txt");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let payload = b"route ready payload".to_vec();
    let transfer_id = FileTransferId("transfer:file-ready-route-delivery".to_owned());
    let file_id = FileId("file:file-ready-route-delivery".to_owned());
    let (route_endpoint, route_rx) = serve_message_capture_once(true);

    std::fs::write(&source_path, &payload).expect("write source file");
    sdk.add_relay(&database_path, &blob_relay_endpoint, now)
        .await
        .expect("add blob relay");
    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let (_route_keypair, route_node) = signed_node_descriptor_with(
        "endpoint:file-ready-route",
        &route_endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    storage
        .save_node_descriptor(route_node.clone(), now)
        .await
        .expect("save route node");
    save_route_advertisement(&storage, &bob, &route_node, now).await;
    storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: transfer_id.clone(),
            message_id: MessageId("message:file-ready-route-delivery".to_owned()),
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Offered,
            presentation: "file".to_owned(),
            caption: None,
            total_size: payload.len() as u64,
            created_at: Timestamp(now),
            ready_at: None,
            expires_at: Some(Timestamp(now + 3_600_000)),
            relay_targets_json: None,
        })
        .await
        .expect("save transfer");
    storage
        .save_file_item(StoredFileItem {
            file_id,
            transfer_id: transfer_id.clone(),
            file_name: "hello.txt".to_owned(),
            mime_type: "text/plain".to_owned(),
            presentation: "file".to_owned(),
            size: payload.len() as u64,
            file_hash: Sha256::digest(&payload).to_vec(),
            local_path: Some(source_path.clone()),
            status: FileItemStatus::Pending,
            file_key: None,
        })
        .await
        .expect("save file item");

    sdk.upload_file_transfer_for_identity(&database_path, &alice, transfer_id.0.clone(), now + 1)
        .await
        .expect("upload file transfer");

    let routed = route_rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("file ready should use resolved route endpoint");
    let decrypted =
        hognet_sdk::direct_message::decrypt_direct_message(&bob, &routed).expect("decrypt");
    assert!(matches!(
        decrypted.payload,
        DirectMessagePayload::FileReady(_)
    ));

    let _ = std::fs::remove_file(database_path);
    let _ = std::fs::remove_file(source_path);
}

#[tokio::test]
async fn outgoing_direct_message_attaches_current_route_advertisement() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("outgoing-route-advertisement");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (endpoint, rx) = serve_message_capture_once(true);

    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let (_node_keypair, node) = signed_node_descriptor_with(
        "endpoint:outgoing-route-advertisement",
        &endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    storage
        .save_node_descriptor(node, now)
        .await
        .expect("save local node descriptor");

    sdk.send_chat_message_for_identity(
        &database_path,
        &alice,
        bob.user_id.0.clone(),
        "route metadata".to_owned(),
        now + 1,
        None,
    )
    .await
    .expect("send chat message");

    let routed = rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("message should be delivered");
    let decrypted =
        hognet_sdk::direct_message::decrypt_direct_message(&bob, &routed).expect("decrypt");
    let advertisement = decrypted
        .metadata
        .route_advertisement
        .expect("route advertisement");

    assert_eq!(advertisement.user_id, alice.user_id);
    assert!(!advertisement.candidates.is_empty());

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn presence_update_attaches_current_route_advertisement() {
    let sdk = HognetSdk::new();
    let database_path = temp_database_path("presence-route-advertisement");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (endpoint, rx) = serve_message_capture_once(true);

    save_contact(&database_path, &bob, now).await;
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");
    let (_node_keypair, node) = signed_node_descriptor_with(
        "endpoint:presence-route-advertisement",
        &endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    storage
        .save_node_descriptor(node, now)
        .await
        .expect("save local node descriptor");

    sdk.send_presence_update_for_identity(
        &database_path,
        &alice,
        bob.user_id.0.clone(),
        Some(now + 1),
        Some(now + 30_000),
        now + 2,
    )
    .await
    .expect("send presence update");

    let routed = rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("presence update should be delivered");
    let decrypted =
        hognet_sdk::direct_message::decrypt_direct_message(&bob, &routed).expect("decrypt");

    assert!(matches!(
        decrypted.payload,
        DirectMessagePayload::PresenceUpdate(_)
    ));
    assert_eq!(
        decrypted
            .metadata
            .route_advertisement
            .expect("route advertisement")
            .user_id,
        alice.user_id
    );

    let _ = std::fs::remove_file(database_path);
}

#[tokio::test]
async fn delivery_receipt_attaches_current_route_advertisement() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let bob_database_path = temp_database_path("delivery-receipt-route-advertisement");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (receipt_endpoint, receipt_rx) = serve_message_capture_once(true);

    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");
    let (_receipt_keypair, receipt_node) = signed_node_descriptor_with(
        "endpoint:delivery-receipt-route-advertisement",
        &receipt_endpoint,
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    bob_storage
        .save_node_descriptor(receipt_node.clone(), now)
        .await
        .expect("save receipt node descriptor");
    save_route_advertisement(&bob_storage, &alice, &receipt_node, now).await;

    let message = encrypted_gossip_message(
        &alice,
        &bob,
        DirectMessagePayload::Text {
            text: "please ack".to_owned(),
            reply_to: None,
            forwarded_from: None,
        },
        now + 1,
    );
    post_direct_message_to_relay(&relay_endpoint, &alice, &message, now + 1)
        .await
        .expect("post message");

    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bob mailbox");

    let receipt = receipt_rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("delivery receipt should be sent");
    let decrypted =
        hognet_sdk::direct_message::decrypt_direct_message(&alice, &receipt).expect("decrypt");

    assert!(matches!(
        decrypted.payload,
        DirectMessagePayload::MessageReceipt(MessageReceiptEvent::Delivered { .. })
    ));
    assert_eq!(
        decrypted
            .metadata
            .route_advertisement
            .expect("route advertisement")
            .user_id,
        bob.user_id
    );

    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn incoming_direct_message_stores_valid_self_signed_route_advertisement() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("incoming-valid-route-alice");
    let bob_database_path = temp_database_path("incoming-valid-route-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (_node_keypair, route_node) = signed_node_descriptor(now, now + 3_600_000);
    let advertisement = route_advertisement_for_identity(&alice, &route_node, now);
    let contact = contact_for_identity(&bob, now);
    let message = hognet_sdk::direct_message::encrypt_direct_message_with_metadata(
        &alice,
        &contact,
        DirectMessageMetadata {
            sender_device_id: None,
            sender_activity_seen_at: None,
            route_advertisement: Some(advertisement.clone()),
        },
        DirectMessagePayload::Text {
            text: "valid route".to_owned(),
            reply_to: None,
            forwarded_from: None,
        },
        Timestamp(now + 1),
    )
    .expect("encrypt direct message");

    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add relay");
    post_direct_message_to_relay(&relay_endpoint, &alice, &message, now + 1)
        .await
        .expect("post direct message");

    let summary = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync mailbox");
    let storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");
    let stored = storage
        .get_user_route_advertisement(&alice.user_id)
        .await
        .expect("get route advertisement")
        .expect("route advertisement should be stored");

    assert_eq!(summary.received_messages, 1);
    assert_eq!(summary.acknowledged_messages, 1);
    assert_eq!(stored.advertisement, advertisement);
    assert_eq!(stored.received_from_user_id, Some(alice.user_id.clone()));

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn incoming_direct_message_drops_invalid_route_advertisement_but_acks_carrier() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let bob_database_path = temp_database_path("incoming-invalid-route-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (_node_keypair, route_node) = signed_node_descriptor(now, now + 3_600_000);
    let mut advertisement = route_advertisement_for_identity(&alice, &route_node, now);
    advertisement.signature[0] ^= 0xff;
    let contact = contact_for_identity(&bob, now);
    let message = hognet_sdk::direct_message::encrypt_direct_message_with_metadata(
        &alice,
        &contact,
        DirectMessageMetadata {
            sender_device_id: None,
            sender_activity_seen_at: None,
            route_advertisement: Some(advertisement),
        },
        DirectMessagePayload::Text {
            text: "invalid route still lands".to_owned(),
            reply_to: None,
            forwarded_from: None,
        },
        Timestamp(now + 1),
    )
    .expect("encrypt direct message");

    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add relay");
    post_direct_message_to_relay(&relay_endpoint, &alice, &message, now + 1)
        .await
        .expect("post direct message");

    let summary = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync mailbox");
    let storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");

    assert_eq!(summary.received_messages, 1);
    assert_eq!(summary.acknowledged_messages, 1);
    assert!(
        storage
            .get_user_route_advertisement(&alice.user_id)
            .await
            .expect("get route advertisement")
            .is_none()
    );

    let empty = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 3)
        .await
        .expect("sync mailbox again");
    assert_eq!(empty.received_messages, 0);

    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn incoming_direct_message_drops_route_sequence_conflict_but_acks_carrier() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let bob_database_path = temp_database_path("incoming-conflicting-route-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (_stored_keypair, stored_node) = signed_node_descriptor_with(
        "endpoint:stored-route-conflict",
        "https://stored-route-conflict.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    let (_incoming_keypair, incoming_node) = signed_node_descriptor_with(
        "endpoint:incoming-route-conflict",
        "https://incoming-route-conflict.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    let contact = contact_for_identity(&bob, now);
    let incoming_advertisement = route_advertisement_for_identity(&alice, &incoming_node, now);
    let message = hognet_sdk::direct_message::encrypt_direct_message_with_metadata(
        &alice,
        &contact,
        DirectMessageMetadata {
            sender_device_id: None,
            sender_activity_seen_at: None,
            route_advertisement: Some(incoming_advertisement),
        },
        DirectMessagePayload::Text {
            text: "conflicting route still lands".to_owned(),
            reply_to: None,
            forwarded_from: None,
        },
        Timestamp(now + 1),
    )
    .expect("encrypt direct message");

    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add relay");
    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");
    save_route_advertisement(&bob_storage, &alice, &stored_node, now).await;
    post_direct_message_to_relay(&relay_endpoint, &alice, &message, now + 1)
        .await
        .expect("post direct message");

    let summary = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync mailbox");
    let stored = bob_storage
        .get_user_route_advertisement(&alice.user_id)
        .await
        .expect("get route advertisement")
        .expect("stored advertisement");
    let messages = bob_storage
        .list_messages_for_conversation(&bob.user_id, &alice.user_id)
        .await
        .expect("list messages");

    assert_eq!(summary.received_messages, 1);
    assert_eq!(summary.acknowledged_messages, 1);
    assert_eq!(
        stored.advertisement.candidates[0].target,
        RouteCandidateTarget::Node {
            node_id: stored_node.node_id
        }
    );
    assert_eq!(
        String::from_utf8_lossy(&messages[0].ciphertext),
        "conflicting route still lands"
    );

    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn node_descriptor_gossip_accepts_valid_descriptors() {
    let storage = SqliteStorage::connect(&temp_database_path("gossip-accepts"))
        .await
        .expect("connect storage");
    let contact = LocalIdentity::generate("contact".to_owned(), Timestamp(1_000));
    let now = test_now_millis();
    let (_keypair, descriptor) = signed_node_descriptor(now, now + 3_600_000);

    storage
        .save_contact(contact_for_identity(&contact, now))
        .await
        .expect("save contact");
    let stored = node_gossip::handle_node_descriptor_bundle(
        &storage,
        NodeDescriptorBundle {
            bundle_id: MessageId("message:gossip-valid".to_owned()),
            descriptors: vec![descriptor.clone()],
            generated_at: Timestamp(now),
            remaining_hops: 4,
        },
        &contact.user_id,
        now,
    )
    .await
    .expect("handle bundle");

    assert_eq!(stored, 1);
    assert_eq!(
        storage
            .get_node_descriptor(&descriptor.node_id)
            .await
            .expect("get descriptor"),
        Some(descriptor)
    );
}

#[tokio::test]
async fn node_descriptor_gossip_rejects_invalid_descriptors() {
    let storage = SqliteStorage::connect(&temp_database_path("gossip-rejects"))
        .await
        .expect("connect storage");
    let contact = LocalIdentity::generate("contact".to_owned(), Timestamp(1_000));
    let now = test_now_millis();
    let (_keypair, mut descriptor) = signed_node_descriptor(now, now + 3_600_000);
    let original_node_id = descriptor.node_id.clone();
    descriptor.node_id = NodeId("node:forged".to_owned());

    storage
        .save_contact(contact_for_identity(&contact, now))
        .await
        .expect("save contact");
    let stored = node_gossip::handle_node_descriptor_bundle(
        &storage,
        NodeDescriptorBundle {
            bundle_id: MessageId("message:gossip-invalid".to_owned()),
            descriptors: vec![descriptor],
            generated_at: Timestamp(now),
            remaining_hops: 4,
        },
        &contact.user_id,
        now,
    )
    .await
    .expect("handle bundle");

    assert_eq!(stored, 0);
    assert!(
        storage
            .get_node_descriptor(&original_node_id)
            .await
            .expect("get descriptor")
            .is_none()
    );
}

#[tokio::test]
async fn node_descriptor_gossip_deduplicates_bundle_ids() {
    let storage = SqliteStorage::connect(&temp_database_path("gossip-dedup-bundle"))
        .await
        .expect("connect storage");
    let contact = LocalIdentity::generate("contact".to_owned(), Timestamp(1_000));
    let now = test_now_millis();
    let (_first_keypair, first) = signed_node_descriptor_with(
        "endpoint:first-bundle",
        "https://first.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    let (_second_keypair, second) = signed_node_descriptor_with(
        "endpoint:second-bundle",
        "https://second.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );

    storage
        .save_contact(contact_for_identity(&contact, now))
        .await
        .expect("save contact");
    let first_count = node_gossip::handle_node_descriptor_bundle(
        &storage,
        NodeDescriptorBundle {
            bundle_id: MessageId("message:gossip-bundle".to_owned()),
            descriptors: vec![first.clone()],
            generated_at: Timestamp(now),
            remaining_hops: 4,
        },
        &contact.user_id,
        now,
    )
    .await
    .expect("handle first bundle");
    let second_count = node_gossip::handle_node_descriptor_bundle(
        &storage,
        NodeDescriptorBundle {
            bundle_id: MessageId("message:gossip-bundle".to_owned()),
            descriptors: vec![second.clone()],
            generated_at: Timestamp(now + 1),
            remaining_hops: 4,
        },
        &contact.user_id,
        now + 1,
    )
    .await
    .expect("handle duplicate bundle");

    assert_eq!(first_count, 1);
    assert_eq!(second_count, 1);
    assert_eq!(
        storage
            .get_node_descriptor(&second.node_id)
            .await
            .expect("get second"),
        Some(second)
    );
}

#[tokio::test]
async fn node_descriptor_gossip_same_bundle_id_from_different_sender_records_source() {
    let storage = SqliteStorage::connect(&temp_database_path("gossip-dedup-source"))
        .await
        .expect("connect storage");
    let first_contact = LocalIdentity::generate("first".to_owned(), Timestamp(1_000));
    let second_contact = LocalIdentity::generate("second".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (_keypair, descriptor) = signed_node_descriptor(now, now + 3_600_000);

    storage
        .save_contact(contact_for_identity(&first_contact, now))
        .await
        .expect("save first contact");
    storage
        .save_contact(contact_for_identity(&second_contact, now))
        .await
        .expect("save second contact");

    let first_count = node_gossip::handle_node_descriptor_bundle(
        &storage,
        NodeDescriptorBundle {
            bundle_id: MessageId("message:shared-bundle-id".to_owned()),
            descriptors: vec![descriptor.clone()],
            generated_at: Timestamp(now),
            remaining_hops: 4,
        },
        &first_contact.user_id,
        now,
    )
    .await
    .expect("handle first bundle");
    let second_count = node_gossip::handle_node_descriptor_bundle(
        &storage,
        NodeDescriptorBundle {
            bundle_id: MessageId("message:shared-bundle-id".to_owned()),
            descriptors: vec![descriptor.clone()],
            generated_at: Timestamp(now + 1),
            remaining_hops: 4,
        },
        &second_contact.user_id,
        now + 1,
    )
    .await
    .expect("handle second bundle");
    let sources = storage
        .list_node_descriptor_sources(&descriptor.node_id)
        .await
        .expect("list sources");

    assert_eq!(first_count, 1);
    assert_eq!(second_count, 0);
    assert_eq!(sources.len(), 2);
    assert!(
        sources
            .iter()
            .any(|source| source.received_from_user_id == Some(first_contact.user_id.clone()))
    );
    assert!(
        sources
            .iter()
            .any(|source| source.received_from_user_id == Some(second_contact.user_id.clone()))
    );
}

#[tokio::test]
async fn node_descriptor_gossip_respects_hop_limits() {
    let storage = SqliteStorage::connect(&temp_database_path("gossip-hop-limits"))
        .await
        .expect("connect storage");
    let now = test_now_millis();
    let (_keypair, descriptor) = signed_node_descriptor(now, now + 3_600_000);

    storage
        .save_node_descriptor(descriptor.clone(), now)
        .await
        .expect("save descriptor");

    let default_digest = node_gossip::build_node_descriptor_digest(&storage, now, 0)
        .await
        .expect("build default digest");
    let capped_digest = node_gossip::build_node_descriptor_digest(&storage, now, 99)
        .await
        .expect("build capped digest");
    let capped_bundle = node_gossip::build_node_descriptor_bundle(
        &storage,
        vec![descriptor.descriptor_hash()],
        now,
        99,
    )
    .await
    .expect("build capped bundle");

    assert_eq!(default_digest.remaining_hops, 4);
    assert_eq!(capped_digest.remaining_hops, 6);
    assert_eq!(capped_bundle.remaining_hops, 6);
}

#[tokio::test]
async fn node_descriptor_gossip_rejects_over_limit_digest_hops() {
    let storage = SqliteStorage::connect(&temp_database_path("gossip-digest-hop-limit"))
        .await
        .expect("connect storage");
    let contact = LocalIdentity::generate("contact".to_owned(), Timestamp(1_000));
    let now = test_now_millis();
    let (_missing_keypair, missing) = signed_node_descriptor_with(
        "endpoint:over-limit-digest",
        "https://over-limit.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );

    storage
        .save_contact(contact_for_identity(&contact, now))
        .await
        .expect("save contact");
    let over_limit_digest = NodeDescriptorDigest {
        digest_id: MessageId("message:gossip-over-limit-digest".to_owned()),
        entries: vec![NodeDescriptorDigestEntry {
            node_id: missing.node_id.clone(),
            descriptor_hash: missing.descriptor_hash(),
            expires_at: Timestamp(now + 3_600_000),
        }],
        generated_at: Timestamp(now),
        remaining_hops: 7,
    };

    let over_limit_request = node_gossip::handle_node_descriptor_digest(
        &storage,
        over_limit_digest,
        &contact.user_id,
        now,
    )
    .await
    .expect("handle over-limit digest");

    assert!(over_limit_request.is_none());

    let valid_digest = NodeDescriptorDigest {
        digest_id: MessageId("message:gossip-over-limit-digest".to_owned()),
        entries: vec![NodeDescriptorDigestEntry {
            node_id: missing.node_id.clone(),
            descriptor_hash: missing.descriptor_hash(),
            expires_at: Timestamp(now + 3_600_000),
        }],
        generated_at: Timestamp(now + 1),
        remaining_hops: 6,
    };
    let valid_request = node_gossip::handle_node_descriptor_digest(
        &storage,
        valid_digest,
        &contact.user_id,
        now + 1,
    )
    .await
    .expect("handle valid digest");

    assert_eq!(
        valid_request.expect("request").descriptor_hashes,
        vec![missing.descriptor_hash()]
    );
}

#[tokio::test]
async fn node_descriptor_digest_requests_only_missing_descriptors() {
    let storage = SqliteStorage::connect(&temp_database_path("gossip-digest-missing"))
        .await
        .expect("connect storage");
    let contact = LocalIdentity::generate("contact".to_owned(), Timestamp(1_000));
    let now = test_now_millis();
    let (_known_keypair, known) = signed_node_descriptor_with(
        "endpoint:known-digest",
        "https://known.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    let (_missing_keypair, missing) = signed_node_descriptor_with(
        "endpoint:missing-digest",
        "https://missing.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );

    storage
        .save_contact(contact_for_identity(&contact, now))
        .await
        .expect("save contact");
    storage
        .save_node_descriptor(known.clone(), now)
        .await
        .expect("save known descriptor");
    let request = node_gossip::handle_node_descriptor_digest(
        &storage,
        NodeDescriptorDigest {
            digest_id: MessageId("message:gossip-digest".to_owned()),
            entries: vec![
                NodeDescriptorDigestEntry {
                    node_id: known.node_id.clone(),
                    descriptor_hash: known.descriptor_hash(),
                    expires_at: Timestamp(now + 3_600_000),
                },
                NodeDescriptorDigestEntry {
                    node_id: missing.node_id.clone(),
                    descriptor_hash: missing.descriptor_hash(),
                    expires_at: Timestamp(now + 3_600_000),
                },
            ],
            generated_at: Timestamp(now),
            remaining_hops: 4,
        },
        &contact.user_id,
        now,
    )
    .await
    .expect("handle digest")
    .expect("missing descriptor request");

    assert_eq!(request.descriptor_hashes, vec![missing.descriptor_hash()]);
}

#[tokio::test]
async fn node_descriptor_digest_treats_legacy_descriptor_hash_as_known() {
    let storage = SqliteStorage::connect(&temp_database_path("gossip-digest-legacy-known"))
        .await
        .expect("connect storage");
    let contact = LocalIdentity::generate("contact".to_owned(), Timestamp(1_000));
    let now = test_now_millis();
    let (keypair, mut known) = signed_node_descriptor_with(
        "endpoint:legacy-known-digest",
        "https://legacy-known.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    known.signature = sign(&keypair, &known.legacy_signing_bytes_without_services())
        .0
        .to_vec();
    let legacy_hash = known.legacy_descriptor_hash_without_services();

    storage
        .save_contact(contact_for_identity(&contact, now))
        .await
        .expect("save contact");
    storage
        .save_node_descriptor(known.clone(), now)
        .await
        .expect("save known descriptor");
    let request = node_gossip::handle_node_descriptor_digest(
        &storage,
        NodeDescriptorDigest {
            digest_id: MessageId("message:gossip-legacy-known-digest".to_owned()),
            entries: vec![NodeDescriptorDigestEntry {
                node_id: known.node_id.clone(),
                descriptor_hash: legacy_hash,
                expires_at: Timestamp(now + 3_600_000),
            }],
            generated_at: Timestamp(now),
            remaining_hops: 4,
        },
        &contact.user_id,
        now,
    )
    .await
    .expect("handle digest");

    assert!(request.is_none());
}

#[tokio::test]
async fn node_descriptor_gossip_same_digest_id_with_different_contents_is_processed() {
    let storage = SqliteStorage::connect(&temp_database_path("gossip-digest-content-dedup"))
        .await
        .expect("connect storage");
    let contact = LocalIdentity::generate("contact".to_owned(), Timestamp(1_000));
    let now = test_now_millis();
    let (_first_keypair, first_missing) = signed_node_descriptor_with(
        "endpoint:first-missing-digest",
        "https://first-missing-digest.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );
    let (_second_keypair, second_missing) = signed_node_descriptor_with(
        "endpoint:second-missing-digest",
        "https://second-missing-digest.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );

    storage
        .save_contact(contact_for_identity(&contact, now))
        .await
        .expect("save contact");
    let first = node_gossip::handle_node_descriptor_digest(
        &storage,
        NodeDescriptorDigest {
            digest_id: MessageId("message:shared-digest-id".to_owned()),
            entries: vec![NodeDescriptorDigestEntry {
                node_id: first_missing.node_id.clone(),
                descriptor_hash: first_missing.descriptor_hash(),
                expires_at: Timestamp(now + 3_600_000),
            }],
            generated_at: Timestamp(now),
            remaining_hops: 4,
        },
        &contact.user_id,
        now,
    )
    .await
    .expect("handle first digest")
    .expect("first request");
    let second = node_gossip::handle_node_descriptor_digest(
        &storage,
        NodeDescriptorDigest {
            digest_id: MessageId("message:shared-digest-id".to_owned()),
            entries: vec![NodeDescriptorDigestEntry {
                node_id: second_missing.node_id.clone(),
                descriptor_hash: second_missing.descriptor_hash(),
                expires_at: Timestamp(now + 3_600_000),
            }],
            generated_at: Timestamp(now + 1),
            remaining_hops: 4,
        },
        &contact.user_id,
        now + 1,
    )
    .await
    .expect("handle second digest")
    .expect("second request");

    assert_eq!(
        first.descriptor_hashes,
        vec![first_missing.descriptor_hash()]
    );
    assert_eq!(
        second.descriptor_hashes,
        vec![second_missing.descriptor_hash()]
    );
}

#[tokio::test]
async fn node_descriptor_gossip_request_ignores_expired_requests() {
    let storage = SqliteStorage::connect(&temp_database_path("gossip-expired-request"))
        .await
        .expect("connect storage");
    let contact = LocalIdentity::generate("contact".to_owned(), Timestamp(1_000));
    let now = test_now_millis();
    let (_keypair, descriptor) = signed_node_descriptor(now, now + 3_600_000);

    storage
        .save_contact(contact_for_identity(&contact, now))
        .await
        .expect("save contact");
    storage
        .save_node_descriptor(descriptor.clone(), now)
        .await
        .expect("save descriptor");

    let bundle = node_gossip::handle_node_descriptor_request(
        &storage,
        NodeDescriptorRequest {
            request_id: MessageId("message:expired-request".to_owned()),
            descriptor_hashes: vec![descriptor.descriptor_hash()],
            requested_at: Timestamp(now - 10_000),
            expires_at: Timestamp(now),
        },
        &contact.user_id,
        now,
    )
    .await
    .expect("handle request");

    assert!(bundle.is_none());
}

#[tokio::test]
async fn node_descriptor_gossip_request_matches_legacy_descriptor_hash() {
    let storage = SqliteStorage::connect(&temp_database_path("gossip-legacy-request"))
        .await
        .expect("connect storage");
    let contact = LocalIdentity::generate("contact".to_owned(), Timestamp(1_000));
    let now = test_now_millis();
    let (keypair, mut descriptor) = signed_node_descriptor(now, now + 3_600_000);
    descriptor.signature = sign(
        &keypair,
        &descriptor.legacy_signing_bytes_without_services(),
    )
    .0
    .to_vec();
    let legacy_hash = descriptor.legacy_descriptor_hash_without_services();

    storage
        .save_contact(contact_for_identity(&contact, now))
        .await
        .expect("save contact");
    storage
        .save_node_descriptor(descriptor.clone(), now)
        .await
        .expect("save descriptor");

    let bundle = node_gossip::handle_node_descriptor_request(
        &storage,
        NodeDescriptorRequest {
            request_id: MessageId("message:legacy-request".to_owned()),
            descriptor_hashes: vec![legacy_hash],
            requested_at: Timestamp(now),
            expires_at: Timestamp(now + 60_000),
        },
        &contact.user_id,
        now,
    )
    .await
    .expect("handle request")
    .expect("bundle");

    assert_eq!(bundle.descriptors, vec![descriptor]);
}

#[tokio::test]
async fn node_descriptor_gossip_request_deduplicates_request_ids() {
    let storage = SqliteStorage::connect(&temp_database_path("gossip-request-dedup"))
        .await
        .expect("connect storage");
    let contact = LocalIdentity::generate("contact".to_owned(), Timestamp(1_000));
    let now = test_now_millis();
    let (_keypair, descriptor) = signed_node_descriptor(now, now + 3_600_000);

    storage
        .save_contact(contact_for_identity(&contact, now))
        .await
        .expect("save contact");
    storage
        .save_node_descriptor(descriptor.clone(), now)
        .await
        .expect("save descriptor");

    let first = node_gossip::handle_node_descriptor_request(
        &storage,
        NodeDescriptorRequest {
            request_id: MessageId("message:dedup-request".to_owned()),
            descriptor_hashes: vec![descriptor.descriptor_hash()],
            requested_at: Timestamp(now),
            expires_at: Timestamp(now + 60_000),
        },
        &contact.user_id,
        now,
    )
    .await
    .expect("handle first request");
    let second = node_gossip::handle_node_descriptor_request(
        &storage,
        NodeDescriptorRequest {
            request_id: MessageId("message:dedup-request".to_owned()),
            descriptor_hashes: vec![descriptor.descriptor_hash()],
            requested_at: Timestamp(now + 1),
            expires_at: Timestamp(now + 60_000),
        },
        &contact.user_id,
        now + 1,
    )
    .await
    .expect("handle duplicate request");

    assert_eq!(first.expect("bundle").descriptors.len(), 1);
    assert!(second.is_none());
}

#[tokio::test]
async fn node_descriptor_gossip_request_caps_requested_hashes() {
    let storage = SqliteStorage::connect(&temp_database_path("gossip-request-cap"))
        .await
        .expect("connect storage");
    let contact = LocalIdentity::generate("contact".to_owned(), Timestamp(1_000));
    let now = test_now_millis();
    let mut requested_hashes = Vec::new();

    storage
        .save_contact(contact_for_identity(&contact, now))
        .await
        .expect("save contact");
    for index in 0..25 {
        let (_keypair, descriptor) = signed_node_descriptor_with(
            &format!("endpoint:request-cap-{index}"),
            &format!("https://request-cap-{index}.example"),
            BTreeSet::from([NodeCapability::Mailbox]),
            now,
            now + 3_600_000,
        );
        requested_hashes.push(descriptor.descriptor_hash());
        storage
            .save_node_descriptor(descriptor, now)
            .await
            .expect("save descriptor");
    }

    let bundle = node_gossip::handle_node_descriptor_request(
        &storage,
        NodeDescriptorRequest {
            request_id: MessageId("message:capped-request".to_owned()),
            descriptor_hashes: requested_hashes,
            requested_at: Timestamp(now),
            expires_at: Timestamp(now + 60_000),
        },
        &contact.user_id,
        now,
    )
    .await
    .expect("handle request")
    .expect("bundle");

    assert_eq!(
        bundle.descriptors.len(),
        node_gossip::MAX_NODE_DESCRIPTOR_BUNDLE_DESCRIPTORS
    );
}

#[tokio::test]
async fn node_descriptor_gossip_mailbox_ignores_unknown_sender_bundle() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let bob_database_path = temp_database_path("mailbox-unknown-bundle-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (_descriptor_keypair, descriptor) = signed_node_descriptor(now, now + 3_600_000);

    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    let message = encrypted_gossip_message(
        &alice,
        &bob,
        DirectMessagePayload::NodeDescriptorBundle(NodeDescriptorBundle {
            bundle_id: MessageId("message:unknown-bundle".to_owned()),
            descriptors: vec![descriptor.clone()],
            generated_at: Timestamp(now),
            remaining_hops: 4,
        }),
        now + 1,
    );
    post_direct_message_to_relay(&relay_endpoint, &alice, &message, now + 1)
        .await
        .expect("post bundle");

    let summary = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bob mailbox");
    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");

    assert_eq!(summary.acknowledged_messages, 1);
    assert!(
        bob_storage
            .get_node_descriptor(&descriptor.node_id)
            .await
            .expect("get descriptor")
            .is_none()
    );

    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn node_descriptor_gossip_mailbox_does_not_request_from_unknown_sender_digest() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("mailbox-unknown-digest-alice");
    let bob_database_path = temp_database_path("mailbox-unknown-digest-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (_missing_keypair, missing) = signed_node_descriptor(now, now + 3_600_000);

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    let message = encrypted_gossip_message(
        &alice,
        &bob,
        DirectMessagePayload::NodeDescriptorDigest(NodeDescriptorDigest {
            digest_id: MessageId("message:unknown-digest".to_owned()),
            entries: vec![NodeDescriptorDigestEntry {
                node_id: missing.node_id.clone(),
                descriptor_hash: missing.descriptor_hash(),
                expires_at: Timestamp(now + 3_600_000),
            }],
            generated_at: Timestamp(now),
            remaining_hops: 4,
        }),
        now + 1,
    );
    post_direct_message_to_relay(&relay_endpoint, &alice, &message, now + 1)
        .await
        .expect("post digest");

    let bob_summary = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bob mailbox");
    let alice_summary = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 3)
        .await
        .expect("sync alice mailbox");

    assert_eq!(bob_summary.acknowledged_messages, 1);
    assert_eq!(alice_summary.acknowledged_messages, 0);

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn node_descriptor_gossip_mailbox_does_not_respond_to_unknown_sender_request() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("mailbox-unknown-request-alice");
    let bob_database_path = temp_database_path("mailbox-unknown-request-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (_descriptor_keypair, descriptor) = signed_node_descriptor(now, now + 3_600_000);

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");
    bob_storage
        .save_node_descriptor(descriptor.clone(), now)
        .await
        .expect("save bob descriptor");
    let message = encrypted_gossip_message(
        &alice,
        &bob,
        DirectMessagePayload::NodeDescriptorRequest(NodeDescriptorRequest {
            request_id: MessageId("message:unknown-request".to_owned()),
            descriptor_hashes: vec![descriptor.descriptor_hash()],
            requested_at: Timestamp(now),
            expires_at: Timestamp(now + 60_000),
        }),
        now + 1,
    );
    post_direct_message_to_relay(&relay_endpoint, &alice, &message, now + 1)
        .await
        .expect("post request");

    let bob_summary = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bob mailbox");
    let alice_summary = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 3)
        .await
        .expect("sync alice mailbox");
    let alice_storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("connect alice storage");

    assert_eq!(bob_summary.acknowledged_messages, 1);
    assert_eq!(alice_summary.acknowledged_messages, 0);
    assert!(
        alice_storage
            .get_node_descriptor(&descriptor.node_id)
            .await
            .expect("get descriptor")
            .is_none()
    );

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn node_descriptor_gossip_mailbox_responds_to_trusted_sender_request() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("mailbox-trusted-request-alice");
    let bob_database_path = temp_database_path("mailbox-trusted-request-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (_descriptor_keypair, descriptor) = signed_node_descriptor(now, now + 3_600_000);

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;
    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");
    bob_storage
        .save_node_descriptor(descriptor.clone(), now)
        .await
        .expect("save bob descriptor");
    let message = encrypted_gossip_message(
        &alice,
        &bob,
        DirectMessagePayload::NodeDescriptorRequest(NodeDescriptorRequest {
            request_id: MessageId("message:trusted-request".to_owned()),
            descriptor_hashes: vec![descriptor.descriptor_hash()],
            requested_at: Timestamp(now),
            expires_at: Timestamp(now + 60_000),
        }),
        now + 1,
    );
    post_direct_message_to_relay(&relay_endpoint, &alice, &message, now + 1)
        .await
        .expect("post request");

    let bob_summary = sdk
        .sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bob mailbox");
    let alice_summary = sdk
        .sync_mailbox_for_identity(&alice_database_path, &alice, now + 3)
        .await
        .expect("sync alice mailbox");
    let alice_storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("connect alice storage");

    assert_eq!(bob_summary.acknowledged_messages, 1);
    assert_eq!(alice_summary.acknowledged_messages, 1);
    assert_eq!(
        alice_storage
            .get_node_descriptor(&descriptor.node_id)
            .await
            .expect("get descriptor"),
        Some(descriptor)
    );

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

#[tokio::test]
async fn node_descriptor_gossip_mailbox_sync_publishes_known_descriptors_to_trusted_contacts() {
    let sdk = HognetSdk::new();
    let relay_endpoint = serve_relay().await;
    let alice_database_path = temp_database_path("mailbox-auto-gossip-alice");
    let bob_database_path = temp_database_path("mailbox-auto-gossip-bob");
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (_descriptor_keypair, descriptor) = signed_node_descriptor_with(
        "endpoint:auto-gossip",
        "https://auto-gossip.example",
        BTreeSet::from([NodeCapability::Mailbox]),
        now,
        now + 3_600_000,
    );

    sdk.add_relay(&alice_database_path, &relay_endpoint, now)
        .await
        .expect("add alice relay");
    sdk.add_relay(&bob_database_path, &relay_endpoint, now)
        .await
        .expect("add bob relay");
    save_contact(&alice_database_path, &bob, now).await;
    save_contact(&bob_database_path, &alice, now).await;
    let alice_storage = SqliteStorage::connect(&alice_database_path)
        .await
        .expect("connect alice storage");
    alice_storage
        .save_node_descriptor(descriptor.clone(), now)
        .await
        .expect("save alice descriptor");

    sdk.sync_mailbox_for_identity(&alice_database_path, &alice, now + 1)
        .await
        .expect("sync alice mailbox");
    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 2)
        .await
        .expect("sync bob digest");
    sdk.sync_mailbox_for_identity(&alice_database_path, &alice, now + 3)
        .await
        .expect("sync alice request");
    sdk.sync_mailbox_for_identity(&bob_database_path, &bob, now + 4)
        .await
        .expect("sync bob bundle");

    let bob_storage = SqliteStorage::connect(&bob_database_path)
        .await
        .expect("connect bob storage");
    assert_eq!(
        bob_storage
            .get_node_descriptor(&descriptor.node_id)
            .await
            .expect("get descriptor"),
        Some(descriptor)
    );

    let _ = std::fs::remove_file(alice_database_path);
    let _ = std::fs::remove_file(bob_database_path);
}

fn temp_database_path(label: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();

    std::env::temp_dir()
        .join(format!("hognet-sdk-{label}-{nanos}.sqlite3"))
        .to_string_lossy()
        .into_owned()
}

struct BackupMediaFixture {
    source_database_path: String,
    source_media_dir: String,
    passphrase: String,
    backup_bytes: Vec<u8>,
    transfer_id: FileTransferId,
    file_ids: Vec<FileId>,
}

async fn export_backup_with_stored_media(
    label: &str,
    items: Vec<(&str, &str, &str, Vec<u8>)>,
) -> BackupMediaFixture {
    let sdk = HognetSdk::new();
    let source_database_path = temp_database_path(&format!("{label}-source"));
    let source_media_dir = temp_file_path(&format!("{label}-source-dir"), "media");
    std::fs::create_dir_all(&source_media_dir).expect("create source media dir");
    let passphrase = "correct horse battery staple".to_owned();
    let now = test_now_millis();

    sdk.create_identity(
        &source_database_path,
        "alice".to_owned(),
        passphrase.clone(),
        now,
    )
    .await
    .expect("create identity");
    let alice = sdk
        .load_identity(&source_database_path, passphrase.clone())
        .await
        .expect("load identity");
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(now + 1));
    let message_id = MessageId(format!("message:{label}"));
    let transfer_id = FileTransferId(format!("transfer:{label}"));
    let total_size = items
        .iter()
        .map(|(_, _, _, bytes)| bytes.len() as u64)
        .sum();

    let source_storage = SqliteStorage::connect(&source_database_path)
        .await
        .expect("connect source");
    source_storage
        .save_contact(contact_for_identity(&bob, now + 2))
        .await
        .expect("save contact");
    source_storage
        .save_message(backup_test_message(
            &message_id,
            &alice.user_id,
            &bob.user_id,
            b"media".to_vec(),
            now + 3,
        ))
        .await
        .expect("save message");
    source_storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: transfer_id.clone(),
            message_id,
            sender: alice.user_id.clone(),
            recipient: bob.user_id.clone(),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::StoredLocal,
            presentation: "file".to_owned(),
            caption: None,
            total_size,
            created_at: Timestamp(now + 4),
            ready_at: Some(Timestamp(now + 5)),
            expires_at: None,
            relay_targets_json: None,
        })
        .await
        .expect("save transfer");

    let mut file_ids = Vec::new();
    for (index, (file_name, mime_type, presentation, bytes)) in items.into_iter().enumerate() {
        let file_id = FileId(format!("file:{label}:{index}"));
        let source_file_path = std::path::Path::new(&source_media_dir)
            .join(format!("{index}-{file_name}"))
            .to_string_lossy()
            .into_owned();
        std::fs::write(&source_file_path, &bytes).expect("write source media");
        source_storage
            .save_file_item(StoredFileItem {
                file_id: file_id.clone(),
                transfer_id: transfer_id.clone(),
                file_name: file_name.to_owned(),
                mime_type: mime_type.to_owned(),
                presentation: presentation.to_owned(),
                size: bytes.len() as u64,
                file_hash: Sha256::digest(&bytes).to_vec(),
                local_path: Some(source_file_path),
                status: FileItemStatus::StoredLocal,
                file_key: None,
            })
            .await
            .expect("save item");
        file_ids.push(file_id);
    }

    let backup = sdk
        .export_backup(
            &source_database_path,
            passphrase.clone(),
            BackupExportOptions {
                include_messages: true,
                include_media: true,
                media_base_directory: None,
            },
            now + 6,
        )
        .await
        .expect("export backup");

    BackupMediaFixture {
        source_database_path,
        source_media_dir,
        passphrase,
        backup_bytes: backup.bytes,
        transfer_id,
        file_ids,
    }
}

fn temp_file_path(label: &str, file_name: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();

    let path = std::env::temp_dir()
        .join(format!("hognet-sdk-{label}-{nanos}"))
        .join(file_name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create temp file parent");
    }

    path.to_string_lossy().into_owned()
}

fn tiny_png_bytes() -> Vec<u8> {
    base64::engine::general_purpose::STANDARD
        .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/p9sAAAAASUVORK5CYII=")
        .expect("decode tiny png")
}

fn minimal_video_note_mp4(
    width: u16,
    height: u16,
    include_video: bool,
    include_audio: bool,
) -> Vec<u8> {
    let mut bytes = mp4_box(b"ftyp", b"isom\0\0\0\0isom");
    let mut moov_payload = Vec::new();
    if include_video {
        moov_payload.extend_from_slice(&mp4_trak(b"vide", Some((width, height))));
    }
    if include_audio {
        moov_payload.extend_from_slice(&mp4_trak(b"soun", None));
    }
    bytes.extend_from_slice(&mp4_box(b"moov", &moov_payload));
    bytes
}

fn write_video_note_source(
    label: &str,
    file_name: &str,
    width: u16,
    height: u16,
    include_video: bool,
    include_audio: bool,
) -> String {
    let path = temp_file_path(label, file_name);
    std::fs::write(
        &path,
        minimal_video_note_mp4(width, height, include_video, include_audio),
    )
    .expect("write video note source");
    path
}

fn write_video_note_source_without_dimensions(label: &str) -> String {
    let path = temp_file_path(label, "video-note-no-dimensions.mp4");
    let mut bytes = mp4_box(b"ftyp", b"isom\0\0\0\0isom");
    let mut moov_payload = Vec::new();
    moov_payload.extend_from_slice(&mp4_trak(b"vide", None));
    moov_payload.extend_from_slice(&mp4_trak(b"soun", None));
    bytes.extend_from_slice(&mp4_box(b"moov", &moov_payload));
    std::fs::write(&path, bytes).expect("write video note without dimensions");
    path
}

fn video_note_metadata(duration_millis: u32, width: u16, height: u16) -> VideoNoteMessageMetadata {
    VideoNoteMessageMetadata {
        duration_millis,
        width,
        height,
    }
}

fn video_note_thumbnail(
    mime_type: &str,
    width: u16,
    height: u16,
    bytes: Vec<u8>,
) -> FileTransferThumbnailInput {
    FileTransferThumbnailInput {
        mime_type: mime_type.to_owned(),
        width,
        height,
        bytes,
    }
}

fn video_note_input(
    path: &str,
    file_name: &str,
    mime_type: &str,
    video_note: Option<VideoNoteMessageMetadata>,
    video_note_thumbnail: Option<FileTransferThumbnailInput>,
) -> FileTransferInput {
    FileTransferInput {
        path: path.to_owned(),
        file_name: file_name.to_owned(),
        mime_type: mime_type.to_owned(),
        presentation: "video_note".to_owned(),
        video_note_thumbnail,
        video_note,
        voice: None,
    }
}

fn protocol_video_note_offer_item(file_id: &str, thumbnail_hash: [u8; 32]) -> FileOfferItem {
    FileOfferItem {
        file_id: FileId(file_id.to_owned()),
        file_name: "video-note.mp4".to_owned(),
        mime_type: "video/mp4".to_owned(),
        presentation: FilePresentation::VideoNote,
        size: 4096,
        chunk_count: 1,
        voice: None,
        video_note: Some(hognet_protocol::VideoNoteMessageMetadata {
            duration_millis: 5_000,
            width: 480,
            height: 480,
        }),
        video_note_thumbnail: Some(hognet_protocol::VideoNoteThumbnail {
            mime_type: "image/jpeg".to_owned(),
            width: 128,
            height: 128,
            bytes: protocol_video_note_thumbnail_bytes(),
            thumbnail_hash,
        }),
    }
}

fn protocol_video_note_thumbnail_bytes() -> Vec<u8> {
    vec![7; 256]
}

fn protocol_video_note_thumbnail_hash() -> [u8; 32] {
    Sha256::digest(protocol_video_note_thumbnail_bytes()).into()
}

fn mp4_trak(handler_type: &[u8; 4], dimensions: Option<(u16, u16)>) -> Vec<u8> {
    let mut payload = Vec::new();
    if let Some((width, height)) = dimensions {
        payload.extend_from_slice(&mp4_tkhd(width, height));
    }
    payload.extend_from_slice(&mp4_box(b"mdia", &mp4_hdlr(handler_type)));
    mp4_box(b"trak", &payload)
}

fn mp4_tkhd(width: u16, height: u16) -> Vec<u8> {
    let mut payload = vec![0; 84];
    payload.extend_from_slice(&((u32::from(width)) << 16).to_be_bytes());
    payload.extend_from_slice(&((u32::from(height)) << 16).to_be_bytes());
    mp4_box(b"tkhd", &payload)
}

fn mp4_hdlr(handler_type: &[u8; 4]) -> Vec<u8> {
    let mut payload = vec![0; 8];
    payload.extend_from_slice(handler_type);
    payload.extend_from_slice(&[0; 12]);
    mp4_box(b"hdlr", &payload)
}

fn mp4_box(name: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let size = u32::try_from(payload.len() + 8).expect("mp4 fixture box size");
    let mut bytes = size.to_be_bytes().to_vec();
    bytes.extend_from_slice(name);
    bytes.extend_from_slice(payload);
    bytes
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

async fn apply_test_call_signal(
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
    save_route_advertisement(storage, target, &node, now_millis).await;
}

async fn save_call_media_relay_route(
    storage: &SqliteStorage,
    target: &LocalIdentity,
    endpoint: &str,
    endpoint_id: &str,
    now_millis: i64,
) {
    let node = signed_call_relay_node_descriptor(
        endpoint_id,
        endpoint,
        now_millis,
        now_millis + 3_600_000,
    );
    storage
        .save_node_descriptor(node.clone(), now_millis)
        .await
        .expect("save call relay node");
    save_route_advertisement_with_candidates(
        storage,
        target,
        vec![RouteCandidate {
            purpose: RoutePurpose::CallMediaRelay,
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
        .recv_timeout(std::time::Duration::from_millis(500))
        .expect("call signal should be delivered");
    let decrypted = hognet_sdk::direct_message::decrypt_direct_message(recipient, &sent)
        .expect("decrypt call signal");

    match decrypted.payload {
        DirectMessagePayload::CallSignal(envelope) => envelope,
        other => panic!("expected call signal, got {other:?}"),
    }
}

fn call_invite_envelope(
    sender: &LocalIdentity,
    event_id: &str,
    call_id: &str,
    sequence: u64,
    created_at_millis: i64,
) -> CallSignalEnvelope {
    CallSignalEnvelope {
        event_id: CallEventId(event_id.to_owned()),
        call_id: CallId(call_id.to_owned()),
        sender_device_id: sender.devices[0].device_id.clone(),
        sequence,
        sent_at: Timestamp(created_at_millis),
        payload: CallSignalPayload::Invite(CallInvite {
            media: CallMediaKind::Audio,
            created_at: Timestamp(created_at_millis),
            expires_at: Timestamp(created_at_millis + 45_000),
        }),
    }
}

fn call_offer_envelope(
    sender: &LocalIdentity,
    event_id: &str,
    call_id: &str,
    sequence: u64,
    revision: u64,
    sent_at_millis: i64,
) -> CallSignalEnvelope {
    CallSignalEnvelope {
        event_id: CallEventId(event_id.to_owned()),
        call_id: CallId(call_id.to_owned()),
        sender_device_id: sender.devices[0].device_id.clone(),
        sequence,
        sent_at: Timestamp(sent_at_millis),
        payload: CallSignalPayload::Offer(CallOffer {
            sdp_offer: "v=0\r\ns=hognet-test\r\n".to_owned(),
            revision,
            created_at: Timestamp(sent_at_millis),
        }),
    }
}

fn call_ice_candidate_envelope(
    sender: &LocalIdentity,
    event_id: &str,
    call_id: &str,
    sequence: u64,
    revision: u64,
    sent_at_millis: i64,
) -> CallSignalEnvelope {
    CallSignalEnvelope {
        event_id: CallEventId(event_id.to_owned()),
        call_id: CallId(call_id.to_owned()),
        sender_device_id: sender.devices[0].device_id.clone(),
        sequence,
        sent_at: Timestamp(sent_at_millis),
        payload: CallSignalPayload::IceCandidate(CallIceCandidate {
            candidate: "candidate:1 1 UDP 2122260223 192.0.2.1 54400 typ host".to_owned(),
            sdp_mid: Some("0".to_owned()),
            sdp_mline_index: Some(0),
            revision,
            gathered_at: Timestamp(sent_at_millis),
        }),
    }
}

fn call_decline_envelope(
    sender: &LocalIdentity,
    event_id: &str,
    call_id: &str,
    sequence: u64,
    reason: CallEndReason,
    declined_at_millis: i64,
) -> CallSignalEnvelope {
    CallSignalEnvelope {
        event_id: CallEventId(event_id.to_owned()),
        call_id: CallId(call_id.to_owned()),
        sender_device_id: sender.devices[0].device_id.clone(),
        sequence,
        sent_at: Timestamp(declined_at_millis),
        payload: CallSignalPayload::Decline(CallDecline {
            reason,
            declined_at: Timestamp(declined_at_millis),
        }),
    }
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

fn backup_test_message(
    message_id: &MessageId,
    sender: &UserId,
    recipient: &UserId,
    ciphertext: Vec<u8>,
    created_at_millis: i64,
) -> StoredMessage {
    StoredMessage {
        message_id: message_id.clone(),
        sender: sender.clone(),
        recipient: recipient.clone(),
        ciphertext,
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

fn route_advertisement_for_identity(
    identity: &LocalIdentity,
    node: &NodeDescriptor,
    now_millis: i64,
) -> UserRouteAdvertisement {
    let mut advertisement = UserRouteAdvertisement {
        user_id: identity.user_id.clone(),
        sequence: 1,
        issued_at: Timestamp(now_millis),
        expires_at: Timestamp(now_millis + 3_600_000),
        candidates: vec![RouteCandidate {
            purpose: RoutePurpose::MessageDelivery,
            target: RouteCandidateTarget::Node {
                node_id: node.node_id.clone(),
            },
            priority: 0,
            expires_at: Timestamp(now_millis + 3_600_000),
        }],
        signature: Vec::new(),
    };
    advertisement.signature = identity.sign(&advertisement.signing_bytes());
    advertisement
}

fn encrypted_gossip_message(
    sender: &LocalIdentity,
    recipient: &LocalIdentity,
    payload: DirectMessagePayload,
    created_at_millis: i64,
) -> Versioned<MessageSend> {
    hognet_sdk::direct_message::encrypt_direct_message_with_metadata(
        sender,
        &contact_for_identity(recipient, created_at_millis),
        DirectMessageMetadata {
            sender_device_id: None,
            sender_activity_seen_at: None,
            route_advertisement: None,
        },
        payload,
        Timestamp(created_at_millis),
    )
    .expect("encrypt gossip message")
}

async fn persist_relay(database_path: &str, descriptor: RelayDescriptor) {
    SqliteStorage::connect(database_path)
        .await
        .expect("connect storage")
        .save_relay_descriptor(descriptor, test_now_millis())
        .await
        .expect("save relay");
}

async fn save_route_advertisement(
    storage: &SqliteStorage,
    target: &LocalIdentity,
    node: &NodeDescriptor,
    now_millis: i64,
) {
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
            "route_delivery_test".to_owned(),
        )
        .await
        .expect("save route advertisement");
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
                write_json_response(&mut stream, StatusCodeLine::NotFound, "");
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
                write_json_response(&mut stream, StatusCodeLine::Ok, &body);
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
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                stream
                    .write_all(response.as_bytes())
                    .expect("write message ack");
            } else {
                let body = "delivery failed";
                let response = format!(
                    "HTTP/1.1 503 Service Unavailable\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                stream
                    .write_all(response.as_bytes())
                    .expect("write failure response");
            }
            if captured_messages == expected_messages {
                return;
            }
        }

        panic!("message capture server did not receive POST /v1/messages");
    });

    (format!("http://{address}"), rx)
}

struct CredentialRequestCapture {
    path: String,
    auth: RelayAuth,
    body: Vec<u8>,
}

fn serve_call_relay_credentials_once(
    credentials: CallRelayCredentials,
) -> (String, mpsc::Receiver<CredentialRequestCapture>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind credential capture server");
    let address = listener.local_addr().expect("credential capture address");
    listener
        .set_nonblocking(true)
        .expect("set credential capture nonblocking");
    let rx = serve_call_relay_credentials_on_listener_once(listener, credentials);

    (format!("http://{address}"), rx)
}

fn serve_call_relay_credentials_on_listener_once(
    listener: TcpListener,
    credentials: CallRelayCredentials,
) -> mpsc::Receiver<CredentialRequestCapture> {
    let (tx, rx) = mpsc::channel();
    let body =
        serde_json::to_string(&Versioned::current(credentials)).expect("serialize credentials");
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let (mut stream, _) = loop {
            match listener.accept() {
                Ok(accepted) => break accepted,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    if started.elapsed() > std::time::Duration::from_millis(750) {
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(error) => panic!("accept credential request: {error}"),
            }
        };
        let request_bytes = read_http_request(&mut stream);
        let request = String::from_utf8_lossy(&request_bytes);
        let request_line = request.lines().next().unwrap_or_default();
        assert!(
            request_line.starts_with("POST /v1/call-relay/credentials HTTP/1.1"),
            "unexpected credential request line: {request_line}"
        );

        let path = request_line
            .split_whitespace()
            .nth(1)
            .expect("request path")
            .to_owned();
        let auth = relay_auth_from_http_request(&request);
        let request_body = http_body(&request_bytes).to_vec();
        tx.send(CredentialRequestCapture {
            path,
            auth,
            body: request_body,
        })
        .expect("send credential capture");
        write_json_response(&mut stream, StatusCodeLine::Ok, &body);
    });

    rx
}

fn serve_call_relay_credentials_for_node_once<F>(
    endpoint_id: &str,
    now_millis: i64,
    build_credentials: F,
) -> (
    NodeDescriptor,
    String,
    mpsc::Receiver<CredentialRequestCapture>,
)
where
    F: FnOnce(&NodeId, i64) -> CallRelayCredentials + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind credential capture server");
    let address = listener.local_addr().expect("credential capture address");
    listener
        .set_nonblocking(true)
        .expect("set credential capture nonblocking");
    let endpoint = format!("http://{address}");
    let node = signed_call_relay_node_descriptor(
        endpoint_id,
        &endpoint,
        now_millis,
        now_millis + 3_600_000,
    );
    let credentials = build_credentials(&node.node_id, now_millis);
    let rx = serve_call_relay_credentials_on_listener_once(listener, credentials);

    (node, endpoint, rx)
}

async fn fetch_test_call_relay_credentials<F>(
    label: &str,
    build_credentials: F,
) -> Result<hognet_sdk::CallRelayCredentialsSummary, HognetSdkError>
where
    F: FnOnce(&NodeId, i64) -> CallRelayCredentials + Send + 'static,
{
    let sdk = HognetSdk::new();
    let database_path = temp_database_path(&format!("call-credentials-{label}"));
    let alice = LocalIdentity::generate("alice".to_owned(), Timestamp(1_000));
    let bob = LocalIdentity::generate("bob".to_owned(), Timestamp(1_001));
    let now = test_now_millis();
    let (node, _endpoint, _rx) = serve_call_relay_credentials_for_node_once(
        &format!("endpoint:{label}-credentials"),
        now,
        build_credentials,
    );
    let storage = SqliteStorage::connect(&database_path)
        .await
        .expect("connect storage");

    save_contact(&database_path, &bob, now).await;
    storage
        .save_call_session(stored_test_call_session(
            &alice,
            &bob.user_id,
            &format!("call:{label}"),
            StoredCallDirection::Outgoing,
            StoredCallStatus::OutgoingInviting,
            now,
        ))
        .await
        .expect("save call session");
    storage
        .save_node_descriptor(node.clone(), now)
        .await
        .expect("save call relay node");
    save_route_advertisement_with_candidates(
        &storage,
        &bob,
        vec![RouteCandidate {
            purpose: RoutePurpose::CallMediaRelay,
            target: RouteCandidateTarget::Node {
                node_id: node.node_id.clone(),
            },
            priority: 0,
            expires_at: Timestamp(now + 3_600_000),
        }],
        now,
    )
    .await;

    let result = sdk
        .fetch_call_relay_credentials_for_identity(
            &database_path,
            &alice,
            format!("call:{label}"),
            now + 1,
        )
        .await;

    let _ = std::fs::remove_file(database_path);

    result
}

fn sample_call_relay_credentials(
    node_id: &str,
    urls: Vec<String>,
    requested_at_millis: i64,
) -> CallRelayCredentials {
    CallRelayCredentials {
        node_id: NodeId(node_id.to_owned()),
        urls,
        username: "turn-user".to_owned(),
        credential: "turn-password".to_owned(),
        realm: "relay.example".to_owned(),
        expires_at: Timestamp(requested_at_millis + 600_000),
    }
}

fn relay_auth_from_http_request(request: &str) -> RelayAuth {
    let user_id = http_header(request, "x-hognet-user-id").expect("auth user id");
    let public_key = http_header(request, "x-hognet-public-key").expect("auth public key");
    let created_at = http_header(request, "x-hognet-created-at").expect("auth created at");
    let expires_at = http_header(request, "x-hognet-expires-at").expect("auth expires at");
    let nonce = http_header(request, "x-hognet-nonce").expect("auth nonce");
    let signature = http_header(request, "x-hognet-signature").expect("auth signature");

    RelayAuth {
        user_id: UserId(user_id),
        public_key: STANDARD.decode(public_key).expect("decode public key"),
        created_at: Timestamp(created_at.parse().expect("parse created at")),
        expires_at: Timestamp(expires_at.parse().expect("parse expires at")),
        nonce,
        signature: STANDARD.decode(signature).expect("decode signature"),
    }
}

fn http_header(request: &str, name: &str) -> Option<String> {
    request.lines().find_map(|line| {
        let (header_name, value) = line.split_once(':')?;
        header_name
            .eq_ignore_ascii_case(name)
            .then(|| value.trim().to_owned())
    })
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

async fn upload_test_avatar_ref(
    relay_endpoint: &str,
    sender: &LocalIdentity,
    recipient: &LocalIdentity,
    suffix: &str,
    avatar_bytes: Vec<u8>,
    now_millis: i64,
) -> AvatarRef {
    let avatar_key = [42_u8; 32];
    let encrypted =
        encrypt_file_chunk(&avatar_key, &avatar_bytes).expect("encrypt avatar test chunk");
    let transfer_id = FileTransferId(format!("transfer:test-avatar-{suffix}"));
    let blob_id = BlobId(format!("blob:test-avatar-{suffix}"));
    let encrypted_size = encrypted.ciphertext.len() as u64;
    let created = blob_client::create_session(
        relay_endpoint,
        sender,
        &Versioned::current(BlobSessionCreate {
            transfer_id: transfer_id.clone(),
            sender: sender.user_id.clone(),
            recipient: recipient.user_id.clone(),
            total_encrypted_bytes: encrypted_size,
            chunks: vec![BlobChunkDeclaration {
                blob_id: blob_id.clone(),
                size: encrypted.ciphertext.len() as u32,
            }],
            requested_at: Timestamp(now_millis),
        }),
        now_millis,
    )
    .await
    .expect("create avatar blob session");
    blob_client::upload_chunk(
        relay_endpoint,
        sender,
        &transfer_id,
        &blob_id,
        encrypted.ciphertext.clone(),
        now_millis + 1,
    )
    .await
    .expect("upload avatar blob");
    blob_client::complete_session(
        relay_endpoint,
        sender,
        &Versioned::current(BlobSessionComplete {
            transfer_id: transfer_id.clone(),
        }),
        now_millis + 2,
    )
    .await
    .expect("complete avatar blob session");

    AvatarRef {
        transfer_id,
        relay_targets: vec![BlobRelayTarget {
            relay_id: RelayId(format!("relay:test-avatar-{suffix}")),
            endpoints: vec![relay_endpoint.to_owned()],
            session_id: created.payload.session_id,
        }],
        blob_id,
        hash: Sha256::digest(&avatar_bytes).to_vec(),
        ciphertext_hash: Sha256::digest(&encrypted.ciphertext).to_vec(),
        mime_type: "image/png".to_owned(),
        size: avatar_bytes.len() as u64,
        encrypted_size,
        width: 1,
        height: 1,
        encrypted_key: avatar_key.to_vec(),
        nonce: encrypted.nonce.to_vec(),
        expires_at: created.payload.blob_expires_at,
    }
}

async fn post_direct_message_to_relay(
    relay_endpoint: &str,
    identity: &LocalIdentity,
    message: &Versioned<MessageSend>,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let endpoint = relay_endpoint.trim_end_matches('/');
    let path = "/v1/messages";
    let body = serde_json::to_vec(message).map_err(|_| HognetSdkError::RelayDeliveryFailed)?;
    let body_hash = hex::encode(Sha256::digest(&body));
    let mut auth = RelayAuth {
        user_id: identity.user_id.clone(),
        public_key: identity.public_key.clone(),
        created_at: Timestamp(now_millis),
        expires_at: Timestamp(now_millis + 60_000),
        nonce: STANDARD.encode(Sha256::digest(
            [body.as_slice(), &now_millis.to_be_bytes()].concat(),
        )),
        signature: Vec::new(),
    };
    auth.signature = identity.sign(&auth.signing_bytes("POST", path, &body_hash));

    reqwest::Client::builder()
        .no_proxy()
        .build()
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .post(format!("{endpoint}{path}"))
        .header("x-hognet-user-id", auth.user_id.0)
        .header("x-hognet-public-key", STANDARD.encode(auth.public_key))
        .header("x-hognet-created-at", auth.created_at.0.to_string())
        .header("x-hognet-expires-at", auth.expires_at.0.to_string())
        .header("x-hognet-nonce", auth.nonce)
        .header("x-hognet-signature", STANDARD.encode(auth.signature))
        .body(body)
        .send()
        .await
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?
        .error_for_status()
        .map_err(|_| HognetSdkError::RelayDeliveryFailed)?;

    Ok(())
}

async fn serve_relay() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind relay");
    let address = listener.local_addr().expect("relay address");
    let endpoint = format!("http://{address}");
    let node = hognet_relay::RelayNode::development(
        vec![endpoint.clone()],
        Timestamp(test_now_millis() + 3_600_000),
    );
    let app = hognet_relay::app_with_node(node);

    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve relay");
    });

    endpoint
}

fn test_now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_millis()
        .try_into()
        .expect("millis fit i64")
}

fn sample_invite_bundle() -> Versioned<InviteBundle> {
    Versioned::current(InviteBundle {
        invite_id: InviteId("invite:test".to_owned()),
        issuer: InviteIssuer {
            user_id: UserId("user:issuer".to_owned()),
            display_name: "kit".to_owned(),
            public_key: vec![7; 32],
            encryption_public_key: vec![8; 32],
        },
        bootstrap_relays: Vec::new(),
        created_at: Timestamp(1),
        expires_at: Timestamp(2),
        signature: vec![9; 64],
    })
}

fn signed_descriptor(
    relay_id: &str,
    expires_at_millis: i64,
    capabilities: Vec<&str>,
) -> RelayDescriptor {
    signed_descriptor_with_endpoints(
        relay_id,
        expires_at_millis,
        capabilities,
        vec!["https://relay.example".to_owned()],
    )
}

fn signed_descriptor_with_endpoints(
    relay_id: &str,
    expires_at_millis: i64,
    capabilities: Vec<&str>,
    endpoints: Vec<String>,
) -> RelayDescriptor {
    let keypair = generate_signing_keypair();
    signed_descriptor_with_keypair(
        &keypair,
        relay_id,
        expires_at_millis,
        capabilities,
        endpoints,
    )
}

fn signed_descriptor_with_keypair(
    keypair: &SigningKeypair,
    relay_id: &str,
    expires_at_millis: i64,
    capabilities: Vec<&str>,
    endpoints: Vec<String>,
) -> RelayDescriptor {
    let public_key = keypair.public_key().0.to_vec();
    let mut descriptor = RelayDescriptor {
        relay_id: RelayId(relay_id.to_owned()),
        public_key,
        endpoints,
        capabilities: capabilities.into_iter().map(str::to_owned).collect(),
        expires_at: Timestamp(expires_at_millis),
        signature: Vec::new(),
    };
    descriptor.signature = sign(keypair, &descriptor.signing_bytes()).0.to_vec();
    descriptor
}

fn signed_node_descriptor(
    issued_at_millis: i64,
    expires_at_millis: i64,
) -> (SigningKeypair, NodeDescriptor) {
    signed_node_descriptor_with(
        "endpoint:test",
        "https://node.example",
        BTreeSet::from([
            NodeCapability::Mailbox,
            NodeCapability::Rendezvous,
            NodeCapability::RelayForward,
        ]),
        issued_at_millis,
        expires_at_millis,
    )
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
    signed_call_relay_node_descriptor_with_ice_urls(
        endpoint_id,
        address,
        vec!["turn:descriptor.example:3478?transport=udp".to_owned()],
        issued_at_millis,
        expires_at_millis,
    )
}

fn signed_call_relay_node_descriptor_with_ice_urls(
    endpoint_id: &str,
    address: &str,
    ice_urls: Vec<String>,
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
                urls: ice_urls,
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

fn signed_route_advertisement(
    sequence: u64,
    issued_at_millis: i64,
    expires_at_millis: i64,
) -> (SigningKeypair, UserRouteAdvertisement) {
    let keypair = generate_signing_keypair();
    let public_key = keypair.public_key().0.to_vec();
    let mut advertisement = UserRouteAdvertisement {
        user_id: derive_user_id(&public_key),
        sequence,
        issued_at: Timestamp(issued_at_millis),
        expires_at: Timestamp(expires_at_millis),
        candidates: vec![RouteCandidate {
            purpose: RoutePurpose::MessageDelivery,
            target: RouteCandidateTarget::Node {
                node_id: NodeId("node:route".to_owned()),
            },
            priority: 10,
            expires_at: Timestamp(expires_at_millis),
        }],
        signature: Vec::new(),
    };
    sign_route_advertisement(&keypair, &mut advertisement);

    (keypair, advertisement)
}

fn sign_route_advertisement(keypair: &SigningKeypair, advertisement: &mut UserRouteAdvertisement) {
    advertisement.signature = sign(keypair, &advertisement.signing_bytes()).0.to_vec();
}

fn stable_endpoint_id(endpoint: &str) -> EndpointId {
    let digest = Sha256::digest(endpoint.as_bytes());
    EndpointId(format!("endpoint:relay:{}", &hex::encode(digest)[..16]))
}

fn required_capabilities() -> Vec<&'static str> {
    vec!["relay-forward", "rendezvous", "mailbox"]
}

fn blob_capabilities() -> Vec<&'static str> {
    vec!["relay-forward", "rendezvous", "mailbox", "blob-store"]
}

fn serve_descriptor_once(descriptor: Versioned<RelayDescriptor>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    let address = listener.local_addr().expect("test server address");
    let body = serde_json::to_string(&descriptor).expect("serialize descriptor");

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept descriptor request");
        let mut request = [0_u8; 1024];
        let read = stream.read(&mut request).expect("read request");
        let request = String::from_utf8_lossy(&request[..read]);

        assert!(
            request.starts_with("GET /node-descriptor HTTP/1.1")
                || request.starts_with("GET /descriptor HTTP/1.1")
        );

        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream
            .write_all(response.as_bytes())
            .expect("write descriptor response");
    });

    format!("http://{address}/")
}

fn serve_descriptor_for_endpoint_once<F>(build_descriptor: F) -> String
where
    F: FnOnce(String) -> Versioned<RelayDescriptor> + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    let address = listener.local_addr().expect("test server address");
    let endpoint = format!("http://{address}/");
    let body =
        serde_json::to_string(&build_descriptor(endpoint.clone())).expect("serialize descriptor");

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept descriptor request");
        let mut request = [0_u8; 1024];
        let read = stream.read(&mut request).expect("read request");
        let request = String::from_utf8_lossy(&request[..read]);

        assert!(
            request.starts_with("GET /node-descriptor HTTP/1.1")
                || request.starts_with("GET /descriptor HTTP/1.1")
        );

        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream
            .write_all(response.as_bytes())
            .expect("write descriptor response");
    });

    endpoint
}

fn serve_node_descriptor_once(descriptor: Versioned<NodeDescriptor>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    let address = listener.local_addr().expect("test server address");
    let body = serde_json::to_string(&descriptor).expect("serialize node descriptor");

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept node descriptor request");
        let request = read_http_request(&mut stream);

        assert!(request.starts_with(b"GET /node-descriptor HTTP/1.1"));

        write_json_response(&mut stream, StatusCodeLine::Ok, &body);
    });

    format!("http://{address}/")
}

fn serve_node_and_descriptor_once(
    node_descriptor: Versioned<NodeDescriptor>,
    relay_descriptor: Versioned<RelayDescriptor>,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    let address = listener.local_addr().expect("test server address");
    let node_body = serde_json::to_string(&node_descriptor).expect("serialize node descriptor");
    let relay_body = serde_json::to_string(&relay_descriptor).expect("serialize relay descriptor");

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept node descriptor request");
        let request = read_http_request(&mut stream);
        assert!(request.starts_with(b"GET /node-descriptor HTTP/1.1"));
        write_json_response(&mut stream, StatusCodeLine::Ok, &node_body);

        let (mut stream, _) = listener.accept().expect("accept relay descriptor request");
        let request = read_http_request(&mut stream);
        assert!(request.starts_with(b"GET /descriptor HTTP/1.1"));
        write_json_response(&mut stream, StatusCodeLine::Ok, &relay_body);
    });

    format!("http://{address}/")
}

fn serve_node_and_descriptor_for_endpoint_once<F>(build_descriptors: F) -> String
where
    F: FnOnce(String) -> (Versioned<NodeDescriptor>, Versioned<RelayDescriptor>) + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    let address = listener.local_addr().expect("test server address");
    let endpoint = format!("http://{address}/");
    let (node_descriptor, relay_descriptor) = build_descriptors(endpoint.clone());
    let node_body = serde_json::to_string(&node_descriptor).expect("serialize node descriptor");
    let relay_body = serde_json::to_string(&relay_descriptor).expect("serialize relay descriptor");

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept node descriptor request");
        let request = read_http_request(&mut stream);
        assert!(request.starts_with(b"GET /node-descriptor HTTP/1.1"));
        write_json_response(&mut stream, StatusCodeLine::Ok, &node_body);

        let (mut stream, _) = listener.accept().expect("accept relay descriptor request");
        let request = read_http_request(&mut stream);
        assert!(request.starts_with(b"GET /descriptor HTTP/1.1"));
        write_json_response(&mut stream, StatusCodeLine::Ok, &relay_body);
    });

    endpoint
}

fn serve_legacy_descriptor_after_missing_node_once(
    descriptor: Versioned<RelayDescriptor>,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    let address = listener.local_addr().expect("test server address");
    let relay_body = serde_json::to_string(&descriptor).expect("serialize relay descriptor");

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept node descriptor request");
        let request = read_http_request(&mut stream);
        assert!(request.starts_with(b"GET /node-descriptor HTTP/1.1"));
        write_json_response(&mut stream, StatusCodeLine::NotFound, "");

        let (mut stream, _) = listener.accept().expect("accept relay descriptor request");
        let request = read_http_request(&mut stream);
        assert!(request.starts_with(b"GET /descriptor HTTP/1.1"));
        write_json_response(&mut stream, StatusCodeLine::Ok, &relay_body);
    });

    format!("http://{address}/")
}

fn serve_legacy_descriptor_after_missing_node_for_endpoint_once<F>(build_descriptor: F) -> String
where
    F: FnOnce(String) -> Versioned<RelayDescriptor> + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    let address = listener.local_addr().expect("test server address");
    let endpoint = format!("http://{address}/");
    let relay_body =
        serde_json::to_string(&build_descriptor(endpoint.clone())).expect("serialize descriptor");

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept node descriptor request");
        let request = read_http_request(&mut stream);
        assert!(request.starts_with(b"GET /node-descriptor HTTP/1.1"));
        write_json_response(&mut stream, StatusCodeLine::NotFound, "");

        let (mut stream, _) = listener.accept().expect("accept relay descriptor request");
        let request = read_http_request(&mut stream);
        assert!(request.starts_with(b"GET /descriptor HTTP/1.1"));
        write_json_response(&mut stream, StatusCodeLine::Ok, &relay_body);
    });

    endpoint
}

fn serve_legacy_descriptor_after_dropped_node_once(
    descriptor: Versioned<RelayDescriptor>,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    let address = listener.local_addr().expect("test server address");
    let relay_body = serde_json::to_string(&descriptor).expect("serialize relay descriptor");

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept node descriptor request");
        let request = read_http_request(&mut stream);
        assert!(request.starts_with(b"GET /node-descriptor HTTP/1.1"));
        drop(stream);

        let (mut stream, _) = listener.accept().expect("accept relay descriptor request");
        let request = read_http_request(&mut stream);
        assert!(request.starts_with(b"GET /descriptor HTTP/1.1"));
        write_json_response(&mut stream, StatusCodeLine::Ok, &relay_body);
    });

    format!("http://{address}/")
}

fn serve_legacy_descriptor_after_hanging_node_once(
    descriptor: Versioned<RelayDescriptor>,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    let address = listener.local_addr().expect("test server address");
    let relay_body = serde_json::to_string(&descriptor).expect("serialize relay descriptor");

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept node descriptor request");
        let request = read_http_request(&mut stream);
        assert!(request.starts_with(b"GET /node-descriptor HTTP/1.1"));
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(30));
            drop(stream);
        });

        let (mut stream, _) = listener.accept().expect("accept relay descriptor request");
        let request = read_http_request(&mut stream);
        assert!(request.starts_with(b"GET /descriptor HTTP/1.1"));
        write_json_response(&mut stream, StatusCodeLine::Ok, &relay_body);
    });

    format!("http://{address}/")
}

fn serve_body_once(body: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    let address = listener.local_addr().expect("test server address");

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept descriptor request");
        let mut request = [0_u8; 1024];
        let read = stream.read(&mut request).expect("read request");
        let request = String::from_utf8_lossy(&request[..read]);

        assert!(
            request.starts_with("GET /node-descriptor HTTP/1.1")
                || request.starts_with("GET /descriptor HTTP/1.1")
        );

        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream
            .write_all(response.as_bytes())
            .expect("write descriptor response");
    });

    format!("http://{address}/")
}

enum StatusCodeLine {
    Ok,
    NotFound,
}

impl StatusCodeLine {
    fn as_http_line(&self) -> &'static str {
        match self {
            Self::Ok => "200 OK",
            Self::NotFound => "404 Not Found",
        }
    }
}

fn write_json_response(stream: &mut std::net::TcpStream, status: StatusCodeLine, body: &str) {
    let response = format!(
        "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status.as_http_line(),
        body.len(),
        body
    );
    stream
        .write_all(response.as_bytes())
        .expect("write response");
}
