use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hognet_core::{HognetCore, InviteImportError};
use hognet_identity::{
    IdentityVaultError, LocalIdentity, derive_user_id, verify_identity_signature,
};
use hognet_protocol::{
    CURRENT_PROTOCOL_VERSION, ContactShareBundle, ContactShareProfile, DirectMessageMetadata,
    DirectMessagePayload, InviteBundle, MailboxAcknowledge, MessageDeleteEvent, MessageEditContent,
    MessageEditEvent, MessageForwardRef, MessageReactionEvent, MessageReceiptEvent,
    MessageReplyRef, NodeCapability, NodeDescriptor, NodeTransport, PresenceUpdate, ReactionKind,
    RelayDescriptor, Versioned,
};
use hognet_storage::{
    Contact, ContactConversationSummary, FileTransferStatus, MessageCursor as StorageMessageCursor,
    MessageDeliveryStatus, MessageSearchCursor as StorageMessageSearchCursor,
    MessageSearchResult as StorageMessageSearchResult, SqliteStorage, StorageError, StoredMessage,
    StoredMessageDeleteEvent, StoredMessageEdit, StoredMessageEditEvent, StoredMessageEditKind,
    StoredMessageForward, StoredMessageReceiptEvent, StoredMessageReceiptKind, StoredMessageReply,
    StoredOnlinePolicy, StoredReactionEvent, StoredReactionSummary,
};
use hognet_types::{CallId, InviteId, MessageId, NodeId, RelayId, Timestamp, UserId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use thiserror::Error;

use crate::compact_code::{CompactContactShareBundle, CompactInviteBundle, CompactProfile};

pub mod backup;
pub mod blob_client;
pub mod calls;
pub mod compact_code;
pub mod contact_code;
pub mod direct_message;
mod file_transfer;
pub mod invite_codec;
mod mailbox_client;
pub mod mailbox_stream;
pub mod node_client;
#[allow(dead_code)]
mod node_descriptor;
mod node_gossip;
mod presence;
pub mod profile;
pub mod relay_client;
#[allow(dead_code)]
mod route_advertisement;
mod route_blob;
mod route_delivery;
pub mod route_discovery;
mod route_policy;
mod routing;

pub use backup::{BackupExportOptions, BackupExportSummary, BackupImportSummary, BackupSummary};
pub use calls::{
    CallDirection, CallRelayCredentialsSummary, CallSessionSummary, CallStatus, IceServerSummary,
    signaling::{AppliedCallSignalSummary, CallSignalApplySummary},
};
pub use file_transfer::{
    FileDownloadCancelToken, FileDownloadOptions, FileDownloadProgress, FileItemSummary,
    FileTransferInput, FileTransferSummary, FileTransferThumbnailInput, FileUploadCancelToken,
    FileUploadOptions, FileUploadProgress, MAX_VIDEO_NOTE_DURATION_MILLIS,
    MAX_VIDEO_NOTE_THUMBNAIL_BYTES, MAX_VIDEO_NOTE_TRANSFER_BYTES, MAX_VOICE_DURATION_MILLIS,
    MAX_VOICE_TRANSFER_BYTES, MAX_VOICE_WAVEFORM_SAMPLES, MIN_VIDEO_NOTE_DURATION_MILLIS,
    MIN_VOICE_DURATION_MILLIS, MIN_VOICE_WAVEFORM_SAMPLES, VIDEO_NOTE_THUMBNAIL_DIMENSION,
    VideoNoteMessageMetadata, VoiceMessageMetadata,
};
pub use mailbox_stream::{MailboxStreamCancelToken, MailboxStreamUpdate};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateFileOfferRequest {
    pub recipient_user_id: String,
    pub files: Vec<FileTransferInput>,
    pub created_at_millis: i64,
    pub upload_expires_at_millis: i64,
    pub caption: Option<String>,
    pub reply_to_message_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientScreen {
    pub route: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentitySummary {
    pub user_id: String,
    pub display_name: String,
    pub public_key: Vec<u8>,
    pub device_count: usize,
    pub avatar_hash: Option<Vec<u8>>,
    pub avatar_mime_type: Option<String>,
    pub avatar_bytes: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientStartupState {
    pub has_identity_vault: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootstrapState {
    pub relay_count: usize,
    pub contact_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelaySummary {
    pub relay_id: String,
    pub endpoint_count: usize,
    pub endpoints: Vec<String>,
    pub capabilities: Vec<String>,
    pub expires_at_millis: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeSummary {
    pub node_id: String,
    pub endpoint_count: usize,
    pub endpoints: Vec<NodeEndpointSummary>,
    pub capabilities: Vec<String>,
    pub issued_at_millis: i64,
    pub expires_at_millis: i64,
    pub sources: Vec<String>,
    pub score: NodeScoreSummary,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeEndpointSummary {
    pub endpoint_id: String,
    pub transport: String,
    pub address: String,
    pub priority: u16,
    pub declared_cost: u16,
    pub score: NodeScoreSummary,
    pub last_effective_cost: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeScoreSummary {
    pub reachability: String,
    pub score: u32,
    pub success_count: u64,
    pub failure_count: u64,
    pub last_success_at_millis: Option<i64>,
    pub last_failure_at_millis: Option<i64>,
    pub last_latency_millis: Option<u64>,
    pub last_checked_at_millis: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreferredRoutePolicySummary {
    pub policy: String,
    pub pinned_node_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteAdvertisementSummary {
    pub user_id: String,
    pub sequence: u64,
    pub issued_at_millis: i64,
    pub expires_at_millis: i64,
    pub candidates: Vec<RouteCandidateSummary>,
    pub signature: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteCandidateSummary {
    pub purpose: String,
    pub target_kind: String,
    pub node_id: Option<String>,
    pub direct_hint_len: Option<usize>,
    pub direct_hint_sha256: Option<Vec<u8>>,
    pub priority: u16,
    pub expires_at_millis: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedEndpointSummary {
    pub endpoint_id: String,
    pub transport: String,
    pub address: String,
    pub effective_cost: Option<u32>,
    pub score: u32,
    pub reachability: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedRouteSummary {
    pub purpose: String,
    pub source: String,
    pub target_kind: String,
    pub node_id: Option<String>,
    pub direct_hint_len: Option<usize>,
    pub direct_hint_sha256: Option<Vec<u8>>,
    pub endpoints: Vec<ResolvedEndpointSummary>,
    pub priority: u16,
    pub expires_at_millis: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayStatusSummary {
    pub status: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayRefreshSummary {
    pub refreshed_count: usize,
    pub failed_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactSummary {
    pub user_id: String,
    pub display_name: String,
    pub public_key: Vec<u8>,
    pub encryption_public_key: Vec<u8>,
    pub avatar_hash: Option<Vec<u8>>,
    pub avatar_mime_type: Option<String>,
    pub avatar_bytes: Option<Vec<u8>>,
    pub last_seen_at_millis: Option<i64>,
    pub online_until_millis: Option<i64>,
    pub unread_count: usize,
    pub last_message_text: Option<String>,
    pub last_message_at_millis: Option<i64>,
    pub last_message_id: Option<String>,
    pub last_message_is_outgoing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteSummary {
    pub inviter_user_id: String,
    pub relay_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactCodePreview {
    pub code_kind: String,
    pub user_id: String,
    pub display_name: String,
    pub introducer_display_name: Option<String>,
    pub relay_count: usize,
    pub already_contact: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessageSummary {
    pub message_id: String,
    pub sender_user_id: String,
    pub recipient_user_id: String,
    pub text: String,
    pub created_at_millis: i64,
    pub edited_at_millis: Option<i64>,
    pub is_edited: bool,
    pub is_pending_delete: bool,
    pub is_outgoing: bool,
    pub delivery_status: String,
    pub file_transfer: Option<FileTransferSummary>,
    pub reply: Option<ChatReplySummary>,
    pub forwarded: Option<ChatForwardSummary>,
    pub reactions: Vec<ChatReactionSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatReplySummary {
    pub message_id: String,
    pub author_user_id: String,
    pub preview_text: String,
    pub file_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatForwardSummary {
    pub source_message_id: String,
    pub source_author_user_id: String,
    pub source_author_name: String,
    pub original_sent_at_millis: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatReactionSummary {
    pub reaction_key: String,
    pub emoji: String,
    pub count: usize,
    pub reacted_by_me: bool,
    pub user_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessageCursor {
    pub created_at_millis: i64,
    pub message_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessageSearchCursor {
    pub created_at_millis: i64,
    pub contact_user_id: String,
    pub message_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessageSearchResult {
    pub message_id: String,
    pub contact_user_id: String,
    pub sender_user_id: String,
    pub recipient_user_id: String,
    pub created_at_millis: i64,
    pub preview_text: String,
    pub matched_file_name: Option<String>,
    pub file_transfer_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailboxSyncSummary {
    pub received_messages: usize,
    pub join_acks: usize,
    pub acknowledged_messages: usize,
    pub call_signal_applications: Vec<CallSignalApplySummary>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeGossipDrainSummary {
    pub sent_count: usize,
    pub skipped_count: usize,
    pub failed_count: usize,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum HognetSdkError {
    #[error("identity vault already exists")]
    IdentityAlreadyExists,
    #[error("identity vault does not exist")]
    IdentityMissing,
    #[error("invalid passphrase")]
    InvalidPassphrase,
    #[error("invalid identity bundle")]
    InvalidIdentityBundle,
    #[error("invalid backup")]
    InvalidBackup,
    #[error("invalid invite code")]
    InvalidInviteCode,
    #[error("invalid contact code")]
    InvalidContactCode,
    #[error("invalid relay endpoint")]
    InvalidRelayEndpoint,
    #[error("invalid relay descriptor")]
    InvalidRelayDescriptor,
    #[error("invalid node descriptor")]
    InvalidNodeDescriptor,
    #[error("invalid route advertisement")]
    InvalidRouteAdvertisement,
    #[error("display name cannot be empty")]
    InvalidDisplayName,
    #[error("invalid avatar input")]
    InvalidAvatarInput,
    #[error("message text cannot be empty")]
    InvalidMessageText,
    #[error("invalid message reference")]
    InvalidMessageReference,
    #[error("message is not editable")]
    MessageNotEditable,
    #[error("message is not deletable")]
    MessageNotDeletable,
    #[error("invalid message edit")]
    InvalidMessageEdit,
    #[error("invalid message delete")]
    InvalidMessageDelete,
    #[error("invalid reaction")]
    InvalidReaction,
    #[error("invalid file transfer")]
    InvalidFileTransfer,
    #[error("file transfer canceled")]
    FileTransferCanceled,
    #[error("file transfer failed: {0}")]
    FileTransferFailed(String),
    #[error("contact profile is invalid")]
    InvalidContactProfile,
    #[error("message encryption failed")]
    MessageEncryptionFailed,
    #[error("message decryption failed")]
    MessageDecryptionFailed,
    #[error("relay delivery failed")]
    RelayDeliveryFailed,
    #[error("join ack delivery failed: {0}")]
    JoinAckDeliveryFailed(String),
    #[error("no relay from this invite is reachable")]
    NoReachableRelay,
    #[error("storage error: {0}")]
    Storage(String),
}

#[derive(Clone, Debug, Default)]
pub struct HognetSdk {
    core: HognetCore,
}

impl HognetSdk {
    pub fn new() -> Self {
        Self {
            core: HognetCore::new(),
        }
    }

    pub fn sdk_version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    pub fn available_screens(&self) -> Vec<ClientScreen> {
        vec![
            ClientScreen {
                route: "/splash".to_owned(),
                label: "Splash".to_owned(),
            },
            ClientScreen {
                route: "/onboarding".to_owned(),
                label: "Onboarding".to_owned(),
            },
            ClientScreen {
                route: "/invite-import".to_owned(),
                label: "Invite Import".to_owned(),
            },
            ClientScreen {
                route: "/chats".to_owned(),
                label: "Chats".to_owned(),
            },
            ClientScreen {
                route: "/settings".to_owned(),
                label: "Settings".to_owned(),
            },
        ]
    }

    pub fn core(&self) -> &HognetCore {
        &self.core
    }

    pub fn generate_identity(
        &self,
        display_name: String,
        created_at_millis: i64,
    ) -> IdentitySummary {
        let identity = LocalIdentity::generate(display_name, Timestamp(created_at_millis));

        identity_summary(identity)
    }

    pub async fn startup_state(
        &self,
        database_path: impl AsRef<str>,
    ) -> Result<ClientStartupState, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        Ok(ClientStartupState {
            has_identity_vault: storage.load_identity_vault().await?.is_some(),
        })
    }

    pub async fn bootstrap_state(
        &self,
        database_path: impl AsRef<str>,
    ) -> Result<BootstrapState, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let contacts = storage.list_contacts().await?;
        let relays = storage.list_relay_descriptors().await?;

        Ok(BootstrapState {
            relay_count: relays.len(),
            contact_count: contacts.len(),
        })
    }

    pub async fn list_contacts(
        &self,
        database_path: impl AsRef<str>,
    ) -> Result<Vec<ContactSummary>, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let contacts = storage.list_contacts().await?;
        let mut summaries = Vec::with_capacity(contacts.len());

        for contact in contacts {
            let mut summary = contact_summary(contact);
            if let Some(profile) = storage
                .get_contact_profile(&UserId(summary.user_id.clone()))
                .await?
            {
                summary.display_name = profile.display_name;
                summary.avatar_hash = profile.avatar_hash;
                summary.avatar_mime_type = profile.avatar_mime_type;
                summary.avatar_bytes = profile.avatar_cache_bytes;
            }
            summaries.push(summary);
        }

        Ok(summaries)
    }

    pub async fn list_contacts_for_identity(
        &self,
        database_path: impl AsRef<str>,
        local_user_id: String,
    ) -> Result<Vec<ContactSummary>, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let local_user_id = UserId(local_user_id);
        let summaries = storage
            .list_contact_conversation_summaries(&local_user_id, Timestamp(current_time_millis()))
            .await?;
        let mut contacts = Vec::with_capacity(summaries.len());

        for summary in summaries {
            contacts
                .push(contact_summary_from_conversation(&storage, &local_user_id, summary).await?);
        }

        Ok(contacts)
    }

    pub async fn mark_conversation_read(
        &self,
        database_path: impl AsRef<str>,
        contact_user_id: String,
        read_at_millis: i64,
    ) -> Result<(), HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        storage
            .mark_conversation_read(&UserId(contact_user_id), Timestamp(read_at_millis))
            .await?;

        Ok(())
    }

    pub async fn mark_conversation_read_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        contact_user_id: String,
        read_at_millis: i64,
    ) -> Result<(), HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let contact_user_id = UserId(contact_user_id);
        let read_at = Timestamp(read_at_millis);

        storage
            .mark_conversation_read(&contact_user_id, read_at)
            .await?;

        if let Some(read_up_to) = storage
            .latest_visible_message_from_sender_before(&contact_user_id, &identity.user_id, read_at)
            .await?
        {
            let _ = send_read_receipt_for_contact(
                &storage,
                identity,
                &contact_user_id,
                read_up_to,
                read_at_millis,
            )
            .await;
        }

        Ok(())
    }

    pub async fn list_relays(
        &self,
        database_path: impl AsRef<str>,
    ) -> Result<Vec<RelaySummary>, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let node_relays = routing::list_relays_compat(&storage, current_time_millis()).await?;
        if !node_relays.is_empty() {
            return Ok(node_relays);
        }

        Ok(storage
            .list_relay_descriptors()
            .await?
            .into_iter()
            .map(|relay| relay_summary(&relay))
            .collect())
    }

    pub async fn list_nodes(
        &self,
        database_path: impl AsRef<str>,
        now_millis: i64,
    ) -> Result<Vec<NodeSummary>, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        routing::list_nodes(&storage, now_millis).await
    }

    pub async fn remove_node(
        &self,
        database_path: impl AsRef<str>,
        node_id: String,
    ) -> Result<(), HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let node_id = NodeId(node_id);
        let removed_node_public_key = storage
            .get_node_descriptor(&node_id)
            .await?
            .map(|descriptor| descriptor.public_key);

        storage.delete_node_descriptor(&node_id).await?;

        for relay in storage.list_relay_descriptors().await? {
            let matches_removed_public_key = removed_node_public_key
                .as_ref()
                .is_some_and(|public_key| relay.public_key == *public_key);
            if relay.relay_id.0 == node_id.0.as_str() || matches_removed_public_key {
                storage.delete_relay_descriptor(&relay.relay_id).await?;
            }
        }

        storage
            .delete_relay_descriptor(&RelayId(node_id.0.clone()))
            .await?;

        Ok(())
    }

    pub async fn set_preferred_route_policy(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        policy: PreferredRoutePolicySummary,
        now_millis: i64,
    ) -> Result<PreferredRoutePolicySummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        route_policy::set_preferred_route_policy(&storage, identity, policy, now_millis).await
    }

    pub async fn current_route_advertisement(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        now_millis: i64,
    ) -> Result<RouteAdvertisementSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        route_policy::current_route_advertisement(&storage, identity, now_millis).await
    }

    pub async fn publish_route_advertisement(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        now_millis: i64,
    ) -> Result<RouteAdvertisementSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        route_policy::publish_route_advertisement(&storage, identity, now_millis).await
    }

    pub async fn refresh_route_advertisement(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        now_millis: i64,
    ) -> Result<RouteAdvertisementSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        route_policy::refresh_route_advertisement(&storage, identity, now_millis).await
    }

    pub async fn resolve_routes(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        target_user_id: String,
        purpose: String,
        now_millis: i64,
    ) -> Result<Vec<ResolvedRouteSummary>, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        routing::resolve_routes(&storage, identity, target_user_id, purpose, now_millis).await
    }

    pub async fn start_voice_call_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        contact_user_id: String,
        now_millis: i64,
    ) -> Result<CallSessionSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        calls::session::start_call_for_identity(
            &storage,
            identity,
            UserId(contact_user_id),
            hognet_protocol::CallMediaKind::Audio,
            now_millis,
        )
        .await
    }

    #[doc(hidden)]
    pub async fn start_audio_video_call_for_identity_for_test(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        contact_user_id: String,
        now_millis: i64,
    ) -> Result<CallSessionSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        calls::session::start_call_for_identity(
            &storage,
            identity,
            UserId(contact_user_id),
            hognet_protocol::CallMediaKind::AudioVideo,
            now_millis,
        )
        .await
    }

    pub async fn accept_call_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        call_id: String,
        now_millis: i64,
    ) -> Result<CallSessionSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        calls::session::accept_call_for_identity(&storage, identity, CallId(call_id), now_millis)
            .await
    }

    pub async fn decline_call_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        call_id: String,
        reason: Option<hognet_protocol::CallEndReason>,
        now_millis: i64,
    ) -> Result<CallSessionSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        calls::session::decline_call_for_identity(
            &storage,
            identity,
            CallId(call_id),
            reason,
            now_millis,
        )
        .await
    }

    pub async fn hang_up_call_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        call_id: String,
        now_millis: i64,
    ) -> Result<CallSessionSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        calls::session::hang_up_call_for_identity(&storage, identity, CallId(call_id), now_millis)
            .await
    }

    pub async fn send_call_offer_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        call_id: String,
        sdp: String,
        revision: u64,
        now_millis: i64,
    ) -> Result<(), HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        calls::session::send_call_offer_for_identity(
            &storage,
            identity,
            CallId(call_id),
            sdp,
            revision,
            now_millis,
        )
        .await
    }

    pub async fn send_call_answer_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        call_id: String,
        sdp: String,
        revision: u64,
        now_millis: i64,
    ) -> Result<(), HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        calls::session::send_call_answer_for_identity(
            &storage,
            identity,
            CallId(call_id),
            sdp,
            revision,
            now_millis,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn send_call_ice_candidate_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        call_id: String,
        candidate: String,
        sdp_mid: Option<String>,
        sdp_mline_index: Option<u16>,
        revision: u64,
        now_millis: i64,
    ) -> Result<(), HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        calls::session::send_call_ice_candidate_for_identity(
            &storage,
            identity,
            CallId(call_id),
            candidate,
            sdp_mid,
            sdp_mline_index,
            revision,
            now_millis,
        )
        .await
    }

    pub async fn list_call_history_for_identity(
        &self,
        database_path: impl AsRef<str>,
        _identity: &LocalIdentity,
        contact_user_id: String,
        limit: u32,
    ) -> Result<Vec<CallSessionSummary>, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        calls::history::list_call_history(&storage, UserId(contact_user_id), limit).await
    }

    pub async fn fetch_call_relay_credentials_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        call_id: String,
        now_millis: i64,
    ) -> Result<CallRelayCredentialsSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        calls::credentials::fetch_call_relay_credentials_for_identity(
            &storage,
            identity,
            CallId(call_id),
            now_millis,
        )
        .await
    }

    pub async fn apply_call_signal_message_for_identity(
        &self,
        _database_path: impl AsRef<str>,
        _identity: &LocalIdentity,
        _message_id: String,
        _now_millis: i64,
    ) -> Result<CallSignalApplySummary, HognetSdkError> {
        Ok(CallSignalApplySummary {
            changed: false,
            buffered: false,
            applied_buffered_events: 0,
            ignored_reason: Some("call_signals_applied_during_mailbox_sync".to_owned()),
            session: None,
            signals: Vec::new(),
        })
    }

    pub async fn list_chat_messages(
        &self,
        database_path: impl AsRef<str>,
        local_user_id: String,
        contact_user_id: String,
    ) -> Result<Vec<ChatMessageSummary>, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let local_user_id = UserId(local_user_id);
        let contact_user_id = UserId(contact_user_id);

        let messages = storage
            .list_messages_for_conversation(&local_user_id, &contact_user_id)
            .await?;

        chat_message_summaries(&storage, messages, &local_user_id).await
    }

    pub async fn list_chat_messages_by_ids(
        &self,
        database_path: impl AsRef<str>,
        local_user_id: String,
        contact_user_id: String,
        message_ids: Vec<String>,
    ) -> Result<Vec<ChatMessageSummary>, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let local_user_id = UserId(local_user_id);
        let contact_user_id = UserId(contact_user_id);
        let mut seen = HashSet::new();
        let mut messages = Vec::new();

        for message_id in message_ids {
            if !seen.insert(message_id.clone()) {
                continue;
            }

            let message_id = MessageId(message_id);
            if let Some(message) = get_visible_message_in_conversation(
                &storage,
                &message_id,
                &local_user_id,
                &contact_user_id,
            )
            .await?
            {
                messages.push(message);
            }
        }

        chat_message_summaries(&storage, messages, &local_user_id).await
    }

    pub async fn list_chat_message_page(
        &self,
        database_path: impl AsRef<str>,
        local_user_id: String,
        contact_user_id: String,
        before: Option<ChatMessageCursor>,
        after: Option<ChatMessageCursor>,
        limit: u32,
    ) -> Result<Vec<ChatMessageSummary>, HognetSdkError> {
        if before.is_some() && after.is_some() {
            return Err(HognetSdkError::Storage(
                "before and after cannot both be set".to_owned(),
            ));
        }

        let storage = open_storage(database_path.as_ref()).await?;
        let local_user_id = UserId(local_user_id);
        let contact_user_id = UserId(contact_user_id);
        let limit = clamp_page_limit(limit);

        let messages = match (before, after) {
            (Some(cursor), None) => {
                storage
                    .list_messages_before_cursor(
                        &local_user_id,
                        &contact_user_id,
                        &storage_cursor(cursor),
                        limit,
                    )
                    .await?
            }
            (None, Some(cursor)) => {
                storage
                    .list_messages_after_cursor(
                        &local_user_id,
                        &contact_user_id,
                        &storage_cursor(cursor),
                        limit,
                    )
                    .await?
            }
            (None, None) => {
                storage
                    .list_latest_messages_for_conversation(&local_user_id, &contact_user_id, limit)
                    .await?
            }
            (Some(_), Some(_)) => unreachable!("checked above"),
        };

        chat_message_summaries(&storage, messages, &local_user_id).await
    }

    pub async fn list_chat_message_window(
        &self,
        database_path: impl AsRef<str>,
        local_user_id: String,
        contact_user_id: String,
        around: ChatMessageCursor,
        before_limit: u32,
        after_limit: u32,
    ) -> Result<Vec<ChatMessageSummary>, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let local_user_id = UserId(local_user_id);
        let contact_user_id = UserId(contact_user_id);
        let around_message_id = MessageId(around.message_id);
        let anchor = match get_visible_message_in_conversation(
            &storage,
            &around_message_id,
            &local_user_id,
            &contact_user_id,
        )
        .await?
        {
            Some(message) => message,
            _ => return Ok(Vec::new()),
        };
        let around = StorageMessageCursor {
            created_at: anchor.created_at,
            message_id: anchor.message_id.clone(),
        };
        let before_limit = clamp_page_limit(before_limit);
        let after_limit = clamp_page_limit(after_limit);
        let mut messages = storage
            .list_messages_before_cursor(&local_user_id, &contact_user_id, &around, before_limit)
            .await?;

        messages.push(anchor);

        messages.extend(
            storage
                .list_messages_after_cursor(&local_user_id, &contact_user_id, &around, after_limit)
                .await?,
        );
        sort_and_dedupe_messages(&mut messages);

        chat_message_summaries(&storage, messages, &local_user_id).await
    }

    pub async fn list_chat_message_window_by_id(
        &self,
        database_path: impl AsRef<str>,
        local_user_id: String,
        contact_user_id: String,
        message_id: String,
        before_limit: u32,
        after_limit: u32,
    ) -> Result<Vec<ChatMessageSummary>, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let local_user_id = UserId(local_user_id);
        let contact_user_id = UserId(contact_user_id);
        let message_id = MessageId(message_id);
        let anchor = match get_visible_message_in_conversation(
            &storage,
            &message_id,
            &local_user_id,
            &contact_user_id,
        )
        .await?
        {
            Some(message) => message,
            _ => {
                return Err(HognetSdkError::Storage("message not found".to_owned()));
            }
        };
        let around = StorageMessageCursor {
            created_at: anchor.created_at,
            message_id: anchor.message_id.clone(),
        };
        let before_limit = clamp_page_limit(before_limit);
        let after_limit = clamp_page_limit(after_limit);
        let mut messages = storage
            .list_messages_before_cursor(&local_user_id, &contact_user_id, &around, before_limit)
            .await?;

        messages.push(anchor);

        messages.extend(
            storage
                .list_messages_after_cursor(&local_user_id, &contact_user_id, &around, after_limit)
                .await?,
        );
        sort_and_dedupe_messages(&mut messages);

        chat_message_summaries(&storage, messages, &local_user_id).await
    }

    pub async fn search_messages_in_conversation(
        &self,
        database_path: impl AsRef<str>,
        local_user_id: String,
        contact_user_id: String,
        query: String,
        before: Option<ChatMessageCursor>,
        limit: u32,
    ) -> Result<Vec<ChatMessageSearchResult>, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let local_user_id = UserId(local_user_id);
        let contact_user_id = UserId(contact_user_id);
        let before = before.map(storage_cursor);
        let results = storage
            .search_messages_in_conversation(
                &local_user_id,
                &contact_user_id,
                &query,
                before.as_ref(),
                clamp_page_limit(limit),
            )
            .await?;

        Ok(results
            .into_iter()
            .map(chat_message_search_result)
            .collect())
    }

    pub async fn search_messages_across_conversations(
        &self,
        database_path: impl AsRef<str>,
        local_user_id: String,
        query: String,
        before: Option<ChatMessageSearchCursor>,
        limit: u32,
    ) -> Result<Vec<ChatMessageSearchResult>, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let local_user_id = UserId(local_user_id);
        let before = before.map(storage_search_cursor);
        let results = storage
            .search_messages_across_conversations(
                &local_user_id,
                &query,
                before.as_ref(),
                clamp_page_limit(limit),
            )
            .await?;

        Ok(results
            .into_iter()
            .map(chat_message_search_result)
            .collect())
    }

    pub async fn save_local_chat_message(
        &self,
        database_path: impl AsRef<str>,
        sender_user_id: String,
        recipient_user_id: String,
        text: String,
        created_at_millis: i64,
        reply_to_message_id: Option<String>,
    ) -> Result<ChatMessageSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let text = text.trim();

        if text.is_empty() {
            return Err(HognetSdkError::InvalidMessageText);
        }

        let sender = UserId(sender_user_id);
        let recipient = UserId(recipient_user_id);
        let reply_to = build_reply_ref(&storage, &sender, &recipient, reply_to_message_id).await?;
        let message = StoredMessage {
            message_id: local_message_id(&sender, &recipient, text, created_at_millis),
            sender: sender.clone(),
            recipient,
            ciphertext: text.as_bytes().to_vec(),
            created_at: Timestamp(created_at_millis),
            delivery_status: MessageDeliveryStatus::Sent,
            reply: reply_to.map(stored_reply_from_protocol),
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        };

        storage.save_message(message.clone()).await?;

        chat_message_summary_for_list(&storage, message, &sender).await
    }

    pub async fn create_file_offer_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        request: CreateFileOfferRequest,
    ) -> Result<FileTransferSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let recipient = UserId(request.recipient_user_id.clone());
        let reply_to = build_reply_ref(
            &storage,
            &identity.user_id,
            &recipient,
            request.reply_to_message_id,
        )
        .await?;

        file_transfer::create_file_offer(
            &storage,
            identity,
            request.recipient_user_id,
            request.files,
            request.created_at_millis,
            request.upload_expires_at_millis,
            request.caption,
            reply_to,
            None,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn forward_file_offer_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        source_contact_user_id: String,
        target_contact_user_id: String,
        source_message_id: String,
        created_at_millis: i64,
        upload_expires_at_millis: i64,
    ) -> Result<FileTransferSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let source_contact_user_id = UserId(source_contact_user_id);
        let source_message_id = MessageId(source_message_id);
        let source = storage
            .get_message(&source_message_id)
            .await?
            .ok_or(HognetSdkError::InvalidMessageReference)?;

        if !message_belongs_to_conversation(&source, &identity.user_id, &source_contact_user_id) {
            return Err(HognetSdkError::InvalidMessageReference);
        }

        let forwarded_from = build_forward_ref(&storage, identity, &source).await?;
        let (files, caption) =
            file_inputs_and_caption_for_forward(&storage, &source.message_id).await?;

        file_transfer::create_file_offer(
            &storage,
            identity,
            target_contact_user_id,
            files,
            created_at_millis,
            upload_expires_at_millis,
            caption,
            None,
            Some(forwarded_from),
        )
        .await
    }

    pub async fn upload_file_transfer_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        transfer_id: String,
        now_millis: i64,
    ) -> Result<FileTransferSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        file_transfer::upload_file_transfer(&storage, identity, transfer_id, now_millis).await
    }

    pub async fn upload_file_transfer_for_identity_with_progress(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        transfer_id: String,
        now_millis: i64,
        options: FileUploadOptions<impl Fn(FileUploadProgress) + Send + Sync>,
    ) -> Result<FileTransferSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        file_transfer::upload_file_transfer_with_progress(
            &storage,
            identity,
            transfer_id,
            now_millis,
            options,
        )
        .await
    }

    pub async fn download_file_transfer_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        transfer_id: String,
        output_dir: String,
        now_millis: i64,
    ) -> Result<FileTransferSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        file_transfer::download_file_transfer(
            &storage,
            identity,
            transfer_id,
            output_dir,
            now_millis,
        )
        .await
    }

    pub async fn download_file_transfer_for_identity_with_progress(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        transfer_id: String,
        output_dir: String,
        now_millis: i64,
        options: FileDownloadOptions<impl Fn(FileDownloadProgress) + Send + Sync>,
    ) -> Result<FileTransferSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        file_transfer::download_file_transfer_with_progress(
            &storage,
            identity,
            transfer_id,
            output_dir,
            now_millis,
            options,
        )
        .await
    }

    pub async fn get_file_transfer(
        &self,
        database_path: impl AsRef<str>,
        transfer_id: String,
    ) -> Result<FileTransferSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        file_transfer::get_file_transfer_summary(&storage, transfer_id).await
    }

    pub async fn list_auto_download_file_transfers(
        &self,
        database_path: impl AsRef<str>,
        local_user_id: String,
        max_total_size: u64,
        voice_max_total_size: u64,
        video_note_max_total_size: u64,
        limit: u32,
    ) -> Result<Vec<FileTransferSummary>, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let local_user_id = UserId(local_user_id);
        let transfers = storage
            .list_ready_incoming_file_transfers_for_auto_download(
                &local_user_id,
                max_total_size,
                voice_max_total_size,
                video_note_max_total_size,
                clamp_page_limit(limit),
            )
            .await?;
        let mut summaries = Vec::with_capacity(transfers.len());

        for transfer in transfers {
            summaries.push(
                file_transfer::file_transfer_summary_from_transfer(&storage, transfer).await?,
            );
        }

        Ok(summaries)
    }

    pub async fn send_chat_message_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        recipient_user_id: String,
        text: String,
        created_at_millis: i64,
        reply_to_message_id: Option<String>,
    ) -> Result<ChatMessageSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let text = text.trim();

        if text.is_empty() {
            return Err(HognetSdkError::InvalidMessageText);
        }

        let contact = find_contact(&storage, &UserId(recipient_user_id)).await?;
        let reply_to = build_reply_ref(
            &storage,
            &identity.user_id,
            &contact.user_id,
            reply_to_message_id,
        )
        .await?;
        let mut message = encrypt_direct_message_for_identity(
            &storage,
            identity,
            &contact,
            DirectMessagePayload::Text {
                text: text.to_owned(),
                reply_to: reply_to.clone(),
                forwarded_from: None,
            },
            Timestamp(created_at_millis),
        )
        .await?;
        let message_id = message.payload.message_id.clone();
        let delivery_status = match send_direct_message_via_any_relay(
            &storage,
            identity,
            &message,
            created_at_millis,
        )
        .await
        {
            Ok(()) => MessageDeliveryStatus::Sent,
            Err(HognetSdkError::RelayDeliveryFailed | HognetSdkError::InvalidRelayDescriptor) => {
                MessageDeliveryStatus::Failed
            }
            Err(error) => return Err(error),
        };

        message.payload.message_id = message_id.clone();

        let stored = StoredMessage {
            message_id,
            sender: identity.user_id.clone(),
            recipient: contact.user_id,
            ciphertext: text.as_bytes().to_vec(),
            created_at: Timestamp(created_at_millis),
            delivery_status,
            reply: reply_to.map(stored_reply_from_protocol),
            forwarded: None,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        };
        storage.save_message(stored.clone()).await?;

        chat_message_summary_for_list(&storage, stored, &identity.user_id).await
    }

    pub async fn forward_chat_message_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        source_contact_user_id: String,
        target_contact_user_id: String,
        source_message_id: String,
        created_at_millis: i64,
    ) -> Result<ChatMessageSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let source_contact_user_id = UserId(source_contact_user_id);
        let target_contact = find_contact(&storage, &UserId(target_contact_user_id)).await?;
        let source_message_id = MessageId(source_message_id);
        let source = storage
            .get_message(&source_message_id)
            .await?
            .ok_or(HognetSdkError::InvalidMessageReference)?;

        if !message_belongs_to_conversation(&source, &identity.user_id, &source_contact_user_id) {
            return Err(HognetSdkError::InvalidMessageReference);
        }

        if storage
            .get_file_transfer_for_message(&source.message_id)
            .await?
            .is_some()
        {
            return Err(HognetSdkError::InvalidMessageReference);
        }

        let text = materialized_message_text(&storage, &source).await?;
        let forwarded_from = build_forward_ref(&storage, identity, &source).await?;
        let mut message = encrypt_direct_message_for_identity(
            &storage,
            identity,
            &target_contact,
            DirectMessagePayload::Text {
                text: text.clone(),
                reply_to: None,
                forwarded_from: Some(forwarded_from.clone()),
            },
            Timestamp(created_at_millis),
        )
        .await?;
        let message_id = message.payload.message_id.clone();
        let delivery_status = match send_direct_message_via_any_relay(
            &storage,
            identity,
            &message,
            created_at_millis,
        )
        .await
        {
            Ok(()) => MessageDeliveryStatus::Sent,
            Err(HognetSdkError::RelayDeliveryFailed | HognetSdkError::InvalidRelayDescriptor) => {
                MessageDeliveryStatus::Failed
            }
            Err(error) => return Err(error),
        };

        message.payload.message_id = message_id.clone();

        let stored = StoredMessage {
            message_id,
            sender: identity.user_id.clone(),
            recipient: target_contact.user_id,
            ciphertext: text.into_bytes(),
            created_at: Timestamp(created_at_millis),
            delivery_status,
            reply: None,
            forwarded: Some(stored_forward_from_protocol(forwarded_from)),
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        };
        storage.save_message(stored.clone()).await?;

        chat_message_summary_for_list(&storage, stored, &identity.user_id).await
    }

    pub async fn set_message_reaction_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        contact_user_id: String,
        target_message_id: String,
        reaction_key: String,
        reacted_at_millis: i64,
    ) -> Result<ChatMessageSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let contact_user_id = UserId(contact_user_id);
        let target_message_id = MessageId(target_message_id);
        let reaction =
            ReactionKind::from_key(&reaction_key).ok_or(HognetSdkError::InvalidReaction)?;
        let target = validate_reaction_target(
            &storage,
            &identity.user_id,
            &contact_user_id,
            &target_message_id,
        )
        .await?;
        let contact = find_contact(&storage, &contact_user_id).await?;
        let message = encrypt_direct_message_for_identity(
            &storage,
            identity,
            &contact,
            DirectMessagePayload::Reaction(MessageReactionEvent {
                target_message_id: target_message_id.clone(),
                reaction_key: Some(reaction.key().to_owned()),
                reacted_at: Timestamp(reacted_at_millis),
            }),
            Timestamp(reacted_at_millis),
        )
        .await?;

        send_direct_message_via_any_relay(&storage, identity, &message, reacted_at_millis).await?;
        storage
            .save_message_reaction_event(StoredReactionEvent {
                event_message_id: message.payload.message_id,
                target_message_id,
                reactor_user_id: identity.user_id.clone(),
                reaction_key: Some(reaction.key().to_owned()),
                reacted_at: Timestamp(reacted_at_millis),
                sender: identity.user_id.clone(),
                recipient: contact.user_id,
            })
            .await?;

        chat_message_summary_for_list(&storage, target, &identity.user_id).await
    }

    pub async fn clear_message_reaction_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        contact_user_id: String,
        target_message_id: String,
        reacted_at_millis: i64,
    ) -> Result<ChatMessageSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let contact_user_id = UserId(contact_user_id);
        let target_message_id = MessageId(target_message_id);
        let target = validate_reaction_target(
            &storage,
            &identity.user_id,
            &contact_user_id,
            &target_message_id,
        )
        .await?;
        let contact = find_contact(&storage, &contact_user_id).await?;
        let message = encrypt_direct_message_for_identity(
            &storage,
            identity,
            &contact,
            DirectMessagePayload::Reaction(MessageReactionEvent {
                target_message_id: target_message_id.clone(),
                reaction_key: None,
                reacted_at: Timestamp(reacted_at_millis),
            }),
            Timestamp(reacted_at_millis),
        )
        .await?;

        send_direct_message_via_any_relay(&storage, identity, &message, reacted_at_millis).await?;
        storage
            .save_message_reaction_event(StoredReactionEvent {
                event_message_id: message.payload.message_id,
                target_message_id,
                reactor_user_id: identity.user_id.clone(),
                reaction_key: None,
                reacted_at: Timestamp(reacted_at_millis),
                sender: identity.user_id.clone(),
                recipient: contact.user_id,
            })
            .await?;

        chat_message_summary_for_list(&storage, target, &identity.user_id).await
    }

    pub async fn edit_chat_message_text_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        contact_user_id: String,
        target_message_id: String,
        text: String,
        edited_at_millis: i64,
    ) -> Result<ChatMessageSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let contact_user_id = UserId(contact_user_id);
        let target_message_id = MessageId(target_message_id);
        let text = text.trim().to_owned();

        if text.is_empty() {
            return Err(HognetSdkError::InvalidMessageEdit);
        }

        validate_edit_target(
            &storage,
            &identity.user_id,
            &contact_user_id,
            &target_message_id,
            StoredMessageEditKind::Text,
        )
        .await?;
        let contact = find_contact(&storage, &contact_user_id).await?;
        let event = MessageEditEvent {
            target_message_id: target_message_id.clone(),
            content: MessageEditContent::Text { text },
            edited_at: Timestamp(edited_at_millis),
        };
        let message = encrypt_direct_message_for_identity(
            &storage,
            identity,
            &contact,
            DirectMessagePayload::MessageEdit(event.clone()),
            Timestamp(edited_at_millis),
        )
        .await?;

        send_direct_message_via_any_relay(&storage, identity, &message, edited_at_millis).await?;
        apply_message_edit_event(
            &storage,
            message.payload.message_id,
            message.payload.sender,
            message.payload.recipient,
            identity.user_id.clone(),
            event,
        )
        .await?;

        let target = get_visible_message_in_conversation(
            &storage,
            &target_message_id,
            &identity.user_id,
            &contact_user_id,
        )
        .await?
        .ok_or(HognetSdkError::MessageNotEditable)?;

        chat_message_summary_for_list(&storage, target, &identity.user_id).await
    }

    pub async fn edit_file_offer_caption_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        contact_user_id: String,
        target_message_id: String,
        caption: Option<String>,
        edited_at_millis: i64,
    ) -> Result<ChatMessageSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let contact_user_id = UserId(contact_user_id);
        let target_message_id = MessageId(target_message_id);
        let caption = caption
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());

        validate_edit_target(
            &storage,
            &identity.user_id,
            &contact_user_id,
            &target_message_id,
            StoredMessageEditKind::FileCaption,
        )
        .await?;
        let contact = find_contact(&storage, &contact_user_id).await?;
        let event = MessageEditEvent {
            target_message_id: target_message_id.clone(),
            content: MessageEditContent::FileCaption { caption },
            edited_at: Timestamp(edited_at_millis),
        };
        let message = encrypt_direct_message_for_identity(
            &storage,
            identity,
            &contact,
            DirectMessagePayload::MessageEdit(event.clone()),
            Timestamp(edited_at_millis),
        )
        .await?;

        send_direct_message_via_any_relay(&storage, identity, &message, edited_at_millis).await?;
        apply_message_edit_event(
            &storage,
            message.payload.message_id,
            message.payload.sender,
            message.payload.recipient,
            identity.user_id.clone(),
            event,
        )
        .await?;

        let target = get_visible_message_in_conversation(
            &storage,
            &target_message_id,
            &identity.user_id,
            &contact_user_id,
        )
        .await?
        .ok_or(HognetSdkError::MessageNotEditable)?;

        chat_message_summary_for_list(&storage, target, &identity.user_id).await
    }

    pub async fn hide_chat_message_for_identity(
        &self,
        database_path: impl AsRef<str>,
        local_user_id: String,
        contact_user_id: String,
        target_message_id: String,
        hidden_at_millis: i64,
    ) -> Result<(), HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let local_user_id = UserId(local_user_id);
        let contact_user_id = UserId(contact_user_id);
        let target_message_id = MessageId(target_message_id);

        validate_hide_target(
            &storage,
            &local_user_id,
            &contact_user_id,
            &target_message_id,
        )
        .await?;
        storage
            .hide_message_locally(
                &target_message_id,
                Timestamp(hidden_at_millis),
                "delete_for_me",
            )
            .await?;

        Ok(())
    }

    pub async fn delete_chat_message_for_everyone_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        contact_user_id: String,
        target_message_id: String,
        deleted_at_millis: i64,
    ) -> Result<(), HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let contact_user_id = UserId(contact_user_id);
        let target_message_id = MessageId(target_message_id);

        validate_delete_for_everyone_target(
            &storage,
            &identity.user_id,
            &contact_user_id,
            &target_message_id,
        )
        .await?;
        let contact = find_contact(&storage, &contact_user_id).await?;
        let event = MessageDeleteEvent {
            target_message_id: target_message_id.clone(),
            deleted_at: Timestamp(deleted_at_millis),
        };
        let message = encrypt_direct_message_for_identity(
            &storage,
            identity,
            &contact,
            DirectMessagePayload::MessageDelete(event.clone()),
            Timestamp(deleted_at_millis),
        )
        .await?;

        storage
            .mark_message_pending_delete(&target_message_id)
            .await?;
        if let Err(error) =
            send_direct_message_via_any_relay(&storage, identity, &message, deleted_at_millis).await
        {
            storage
                .clear_message_pending_delete(&target_message_id)
                .await?;
            return Err(error);
        }

        apply_message_delete_event(
            &storage,
            message.payload.message_id,
            message.payload.sender,
            message.payload.recipient,
            identity.user_id.clone(),
            event,
        )
        .await?;

        Ok(())
    }

    pub async fn find_last_editable_sent_message_for_identity(
        &self,
        database_path: impl AsRef<str>,
        local_user_id: String,
        contact_user_id: String,
    ) -> Result<Option<ChatMessageSummary>, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let local_user_id = UserId(local_user_id);
        let contact_user_id = UserId(contact_user_id);
        let mut messages = storage
            .list_messages_for_conversation(&local_user_id, &contact_user_id)
            .await?;
        messages.retain(|message| {
            message.sender == local_user_id
                && message.recipient == contact_user_id
                && message.delivery_status == MessageDeliveryStatus::Sent
        });
        messages.sort_by(|left, right| {
            right
                .created_at
                .0
                .cmp(&left.created_at.0)
                .then_with(|| right.message_id.0.cmp(&left.message_id.0))
        });

        for summary in chat_message_summaries(&storage, messages, &local_user_id).await? {
            if is_last_editable_sent_message_candidate(&summary) {
                return Ok(Some(summary));
            }
        }

        Ok(None)
    }

    pub async fn retry_chat_message_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        message_id: impl AsRef<str>,
        now_millis: i64,
    ) -> Result<ChatMessageSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let message_id = MessageId(message_id.as_ref().to_owned());
        let stored = storage
            .get_message(&message_id)
            .await?
            .ok_or(HognetSdkError::Storage("message not found".to_owned()))?;

        if stored.sender != identity.user_id {
            return Err(HognetSdkError::Storage(
                "cannot retry a message from another identity".to_owned(),
            ));
        }

        let text = String::from_utf8(stored.ciphertext.clone())
            .map_err(|_| HognetSdkError::Storage("message text is not valid UTF-8".to_owned()))?;
        let contact = find_contact(&storage, &stored.recipient).await?;
        let reply_to = stored.reply.as_ref().map(message_reply_ref_from_stored);
        let forwarded_from = stored
            .forwarded
            .as_ref()
            .map(message_forward_ref_from_stored);
        let mut outbound = encrypt_direct_message_for_identity(
            &storage,
            identity,
            &contact,
            DirectMessagePayload::Text {
                text,
                reply_to,
                forwarded_from,
            },
            stored.created_at,
        )
        .await?;
        outbound.payload.message_id = stored.message_id.clone();

        let delivery_status = match send_direct_message_via_any_relay(
            &storage, identity, &outbound, now_millis,
        )
        .await
        {
            Ok(()) => MessageDeliveryStatus::Sent,
            Err(HognetSdkError::RelayDeliveryFailed | HognetSdkError::InvalidRelayDescriptor) => {
                MessageDeliveryStatus::Failed
            }
            Err(error) => return Err(error),
        };

        storage
            .update_message_delivery_status(&stored.message_id, delivery_status)
            .await?;

        let mut updated = stored;
        updated.delivery_status = delivery_status;

        chat_message_summary_for_list(&storage, updated, &identity.user_id).await
    }

    pub async fn watch_mailbox_stream_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        cancel_token: MailboxStreamCancelToken,
        on_update: impl Fn(MailboxStreamUpdate) + Send + Sync + 'static,
    ) -> Result<(), HognetSdkError> {
        mailbox_stream::watch_mailbox_stream_for_identity(
            database_path.as_ref(),
            identity,
            cancel_token,
            on_update,
        )
        .await
    }

    pub async fn sync_mailbox_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        now_millis: i64,
    ) -> Result<MailboxSyncSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let endpoints = mailbox_sync_endpoints(&storage, now_millis).await?;
        let mut summary = MailboxSyncSummary {
            received_messages: 0,
            join_acks: 0,
            acknowledged_messages: 0,
            call_signal_applications: Vec::new(),
        };
        let mut saw_mailbox_message = false;

        for endpoint in endpoints {
            let mailbox =
                match mailbox_client::fetch_mailbox(&endpoint, identity, current_time_millis())
                    .await
                {
                    Ok(mailbox) => mailbox,
                    Err(_) => continue,
                };
            let mailbox_messages = mailbox.payload.messages;
            if !mailbox_messages.is_empty() {
                saw_mailbox_message = true;
            }
            let mut ack_message_ids = Vec::new();
            let mut delivery_receipts_by_contact: HashMap<UserId, Vec<MessageId>> = HashMap::new();

            for message in mailbox_messages {
                let decrypted = match direct_message::decrypt_direct_message(identity, &message) {
                    Ok(decrypted) => decrypted,
                    Err(_) => continue,
                };
                let sender_was_trusted =
                    contact_is_trusted(&storage, &message.payload.sender).await?;
                store_direct_route_advertisement(
                    &storage,
                    &decrypted.sender_profile,
                    &message.payload.sender,
                    decrypted.metadata.route_advertisement.clone(),
                    now_millis,
                )
                .await?;
                presence::apply_direct_metadata(
                    &storage,
                    &message.payload.sender,
                    decrypted.metadata.clone(),
                    &message.payload.message_id,
                    now_millis,
                )
                .await?;
                save_verified_contact_and_enqueue_current_profile(
                    &storage,
                    identity,
                    &decrypted.sender_profile,
                    now_millis,
                )
                .await?;

                match decrypted.payload {
                    DirectMessagePayload::Text {
                        text,
                        reply_to,
                        forwarded_from,
                    } => {
                        storage
                            .save_contact(direct_message::contact_from_profile(
                                &decrypted.sender_profile,
                                Timestamp(now_millis),
                            ))
                            .await?;
                        storage
                            .save_message(StoredMessage {
                                message_id: message.payload.message_id.clone(),
                                sender: message.payload.sender.clone(),
                                recipient: message.payload.recipient.clone(),
                                ciphertext: text.as_bytes().to_vec(),
                                created_at: message.payload.created_at,
                                delivery_status: MessageDeliveryStatus::Sent,
                                reply: reply_to.map(stored_reply_from_protocol),
                                forwarded: forwarded_from.map(stored_forward_from_protocol),
                                is_deleted: false,
                                pending_delete: false,
                                deleted_at: None,
                                delete_event_message_id: None,
                            })
                            .await?;
                        summary.received_messages += 1;
                        delivery_receipts_by_contact
                            .entry(message.payload.sender.clone())
                            .or_default()
                            .push(message.payload.message_id.clone());
                        ack_message_ids.push(message.payload.message_id);
                    }
                    DirectMessagePayload::JoinAck { .. } => {
                        let text = join_ack_chat_text(&decrypted.sender_profile.display_name);
                        storage
                            .save_contact(direct_message::contact_from_profile(
                                &decrypted.sender_profile,
                                Timestamp(now_millis),
                            ))
                            .await?;
                        storage
                            .save_message(StoredMessage {
                                message_id: message.payload.message_id.clone(),
                                sender: message.payload.sender.clone(),
                                recipient: message.payload.recipient.clone(),
                                ciphertext: text.as_bytes().to_vec(),
                                created_at: message.payload.created_at,
                                delivery_status: MessageDeliveryStatus::Sent,
                                reply: None,
                                forwarded: None,
                                is_deleted: false,
                                pending_delete: false,
                                deleted_at: None,
                                delete_event_message_id: None,
                            })
                            .await?;
                        summary.join_acks += 1;
                        ack_message_ids.push(message.payload.message_id);
                    }
                    DirectMessagePayload::FileOffer(offer) => {
                        storage
                            .save_contact(direct_message::contact_from_profile(
                                &decrypted.sender_profile,
                                Timestamp(now_millis),
                            ))
                            .await?;
                        let action = file_transfer::handle_incoming_offer(
                            &storage,
                            &message.payload,
                            &decrypted.sender_profile,
                            offer,
                            now_millis,
                        )
                        .await?;
                        let applied = action == file_transfer::FileTransferMessageAction::Applied;

                        apply_file_transfer_message_action(
                            action,
                            &message.payload.message_id,
                            &mut ack_message_ids,
                            &mut summary,
                        );

                        if applied {
                            delivery_receipts_by_contact
                                .entry(message.payload.sender.clone())
                                .or_default()
                                .push(message.payload.message_id.clone());
                        }
                    }
                    DirectMessagePayload::FileReady(ready) => {
                        apply_file_transfer_message_action(
                            file_transfer::handle_incoming_ready(
                                &storage,
                                &message.payload,
                                &decrypted.sender_profile,
                                ready,
                                now_millis,
                            )
                            .await?,
                            &message.payload.message_id,
                            &mut ack_message_ids,
                            &mut summary,
                        );
                    }
                    DirectMessagePayload::FileCancel(cancel) => {
                        apply_file_transfer_message_action(
                            file_transfer::handle_incoming_cancel(
                                &storage,
                                &message.payload,
                                cancel,
                            )
                            .await?,
                            &message.payload.message_id,
                            &mut ack_message_ids,
                            &mut summary,
                        );
                    }
                    DirectMessagePayload::FileReceivedAck(ack) => {
                        apply_file_transfer_message_action(
                            file_transfer::handle_received_ack(&storage, &message.payload, ack)
                                .await?,
                            &message.payload.message_id,
                            &mut ack_message_ids,
                            &mut summary,
                        );
                    }
                    DirectMessagePayload::Reaction(event) => {
                        storage
                            .save_contact(direct_message::contact_from_profile(
                                &decrypted.sender_profile,
                                Timestamp(now_millis),
                            ))
                            .await?;

                        let supported = event
                            .reaction_key
                            .as_deref()
                            .map(ReactionKind::from_key)
                            .unwrap_or(Some(ReactionKind::ThumbsUp))
                            .is_some();

                        if supported
                            && incoming_reaction_target_is_valid(
                                &storage,
                                &message.payload.sender,
                                &message.payload.recipient,
                                &event.target_message_id,
                            )
                            .await?
                        {
                            storage
                                .save_message_reaction_event(StoredReactionEvent {
                                    event_message_id: message.payload.message_id.clone(),
                                    target_message_id: event.target_message_id,
                                    reactor_user_id: message.payload.sender.clone(),
                                    reaction_key: event.reaction_key,
                                    reacted_at: event.reacted_at,
                                    sender: message.payload.sender.clone(),
                                    recipient: message.payload.recipient.clone(),
                                })
                                .await?;
                        }

                        ack_message_ids.push(message.payload.message_id);
                    }
                    DirectMessagePayload::MessageEdit(event) => {
                        storage
                            .save_contact(direct_message::contact_from_profile(
                                &decrypted.sender_profile,
                                Timestamp(now_millis),
                            ))
                            .await?;

                        if incoming_edit_target_is_valid(
                            &storage,
                            &message.payload.sender,
                            &message.payload.recipient,
                            &event.target_message_id,
                            &event.content,
                        )
                        .await?
                        {
                            apply_message_edit_event(
                                &storage,
                                message.payload.message_id.clone(),
                                message.payload.sender.clone(),
                                message.payload.recipient.clone(),
                                message.payload.sender.clone(),
                                event,
                            )
                            .await?;
                        }

                        ack_message_ids.push(message.payload.message_id);
                    }
                    DirectMessagePayload::MessageDelete(event) => {
                        storage
                            .save_contact(direct_message::contact_from_profile(
                                &decrypted.sender_profile,
                                Timestamp(now_millis),
                            ))
                            .await?;

                        if incoming_delete_target_is_valid(
                            &storage,
                            &message.payload.sender,
                            &message.payload.recipient,
                            &event.target_message_id,
                        )
                        .await?
                        {
                            let target_message_id = event.target_message_id.clone();
                            apply_message_delete_event(
                                &storage,
                                message.payload.message_id.clone(),
                                message.payload.sender.clone(),
                                message.payload.recipient.clone(),
                                message.payload.sender.clone(),
                                event,
                            )
                            .await?;
                            storage
                                .clear_message_pending_delete(&target_message_id)
                                .await?;
                        }

                        ack_message_ids.push(message.payload.message_id);
                    }
                    DirectMessagePayload::MessageReceipt(event) => {
                        storage
                            .save_contact(direct_message::contact_from_profile(
                                &decrypted.sender_profile,
                                Timestamp(now_millis),
                            ))
                            .await?;

                        apply_message_receipt_event(
                            &storage,
                            message.payload.message_id.clone(),
                            message.payload.sender.clone(),
                            message.payload.recipient.clone(),
                            event,
                        )
                        .await?;

                        ack_message_ids.push(message.payload.message_id);
                    }
                    DirectMessagePayload::ProfileUpdate(update) => {
                        storage
                            .save_contact(direct_message::contact_from_profile(
                                &decrypted.sender_profile,
                                Timestamp(now_millis),
                            ))
                            .await?;
                        match profile::handle_incoming_profile_update(
                            &storage,
                            identity,
                            &message.payload,
                            &decrypted.sender_profile,
                            update,
                            now_millis,
                        )
                        .await
                        {
                            Ok(()) => ack_message_ids.push(message.payload.message_id),
                            Err(error) if is_droppable_control_error(&error) => {
                                ack_message_ids.push(message.payload.message_id);
                            }
                            Err(error) => return Err(error),
                        }
                    }
                    DirectMessagePayload::ProfileUpdateAck(ack) => {
                        match profile::handle_incoming_profile_update_ack(
                            &storage,
                            &message.payload.sender,
                            ack,
                            now_millis,
                        )
                        .await
                        {
                            Ok(()) => ack_message_ids.push(message.payload.message_id),
                            Err(error) if is_droppable_control_error(&error) => {
                                ack_message_ids.push(message.payload.message_id);
                            }
                            Err(error) => return Err(error),
                        }
                    }
                    DirectMessagePayload::PresenceUpdate(update) => {
                        match presence::apply_presence_update(
                            &storage,
                            &message.payload.sender,
                            &message.payload.message_id,
                            update,
                            now_millis,
                        )
                        .await
                        {
                            Ok(()) => ack_message_ids.push(message.payload.message_id),
                            Err(error) if is_droppable_control_error(&error) => {
                                ack_message_ids.push(message.payload.message_id);
                            }
                            Err(error) => return Err(error),
                        }
                    }
                    DirectMessagePayload::CallSignal(envelope) => {
                        let application = calls::signaling::apply_call_signal_with_trust_policy(
                            &storage,
                            identity,
                            message.payload.sender.clone(),
                            envelope,
                            Timestamp(now_millis),
                            sender_was_trusted,
                        )
                        .await?;
                        summary.call_signal_applications.push(application);
                        ack_message_ids.push(message.payload.message_id);
                    }
                    DirectMessagePayload::NodeDescriptorDigest(digest) => {
                        if sender_was_trusted {
                            match node_gossip::handle_node_descriptor_digest(
                                &storage,
                                digest,
                                &message.payload.sender,
                                now_millis,
                            )
                            .await
                            {
                                Ok(Some(request)) => {
                                    let _ = send_node_gossip_payload(
                                        &storage,
                                        identity,
                                        &message.payload.sender,
                                        DirectMessagePayload::NodeDescriptorRequest(request),
                                        now_millis,
                                    )
                                    .await;
                                    ack_message_ids.push(message.payload.message_id);
                                }
                                Ok(None) => ack_message_ids.push(message.payload.message_id),
                                Err(error) if is_droppable_control_error(&error) => {
                                    ack_message_ids.push(message.payload.message_id);
                                }
                                Err(error) => return Err(error),
                            }
                        } else {
                            ack_message_ids.push(message.payload.message_id);
                        }
                    }
                    DirectMessagePayload::NodeDescriptorRequest(request) => {
                        if sender_was_trusted {
                            match node_gossip::handle_node_descriptor_request(
                                &storage,
                                request,
                                &message.payload.sender,
                                now_millis,
                            )
                            .await
                            {
                                Ok(Some(bundle)) => {
                                    if !bundle.descriptors.is_empty() {
                                        let _ = send_node_gossip_payload(
                                            &storage,
                                            identity,
                                            &message.payload.sender,
                                            DirectMessagePayload::NodeDescriptorBundle(bundle),
                                            now_millis,
                                        )
                                        .await;
                                    }
                                    ack_message_ids.push(message.payload.message_id);
                                }
                                Ok(None) => ack_message_ids.push(message.payload.message_id),
                                Err(error) if is_droppable_control_error(&error) => {
                                    ack_message_ids.push(message.payload.message_id);
                                }
                                Err(error) => return Err(error),
                            }
                        } else {
                            ack_message_ids.push(message.payload.message_id);
                        }
                    }
                    DirectMessagePayload::NodeDescriptorBundle(bundle) => {
                        if sender_was_trusted {
                            match node_gossip::handle_node_descriptor_bundle(
                                &storage,
                                bundle,
                                &message.payload.sender,
                                now_millis,
                            )
                            .await
                            {
                                Ok(_) => ack_message_ids.push(message.payload.message_id),
                                Err(error) if is_droppable_control_error(&error) => {
                                    ack_message_ids.push(message.payload.message_id);
                                }
                                Err(error) => return Err(error),
                            }
                        } else {
                            ack_message_ids.push(message.payload.message_id);
                        }
                    }
                }
            }

            for (contact_user_id, message_ids) in delivery_receipts_by_contact {
                let _ = send_delivery_receipt_for_contact(
                    &storage,
                    identity,
                    &contact_user_id,
                    message_ids,
                    now_millis,
                )
                .await;
            }

            if !ack_message_ids.is_empty() {
                let ack_count = ack_message_ids.len();
                let ack = Versioned::current(MailboxAcknowledge {
                    message_ids: ack_message_ids,
                });

                mailbox_client::acknowledge_mailbox(
                    &endpoint,
                    identity,
                    ack,
                    current_time_millis(),
                )
                .await?;
                summary.acknowledged_messages += ack_count;
            }
        }

        let _ = profile::drain_profile_updates(&storage, identity, now_millis, 10).await;
        if !saw_mailbox_message {
            let _ = drain_node_descriptor_gossip_for_contacts(&storage, identity, now_millis).await;
        }

        Ok(summary)
    }

    pub async fn drain_node_descriptor_gossip(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        now_millis: i64,
    ) -> Result<NodeGossipDrainSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        drain_node_descriptor_gossip_for_contacts(&storage, identity, now_millis).await
    }

    pub async fn add_relay(
        &self,
        database_path: impl AsRef<str>,
        endpoint: impl AsRef<str>,
        now_millis: i64,
    ) -> Result<RelaySummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let fetched_node =
            node_client::fetch_node_descriptor_with_source(endpoint.as_ref(), now_millis).await?;
        let descriptor = match fetched_node.source {
            node_client::NodeDescriptorFetchSource::Native => {
                let descriptor =
                    relay_client::fetch_relay_descriptor(endpoint.as_ref(), now_millis)
                        .await?
                        .payload;
                storage
                    .save_node_descriptor(fetched_node.descriptor.payload, now_millis)
                    .await?;
                descriptor
            }
            node_client::NodeDescriptorFetchSource::LegacyCompatibility { relay_descriptor } => {
                relay_descriptor.payload
            }
        };

        storage
            .save_relay_descriptor(descriptor.clone(), now_millis)
            .await?;

        Ok(relay_summary(&descriptor))
    }

    pub async fn check_relay_status(
        &self,
        endpoint: impl AsRef<str>,
        now_millis: i64,
    ) -> Result<RelayStatusSummary, HognetSdkError> {
        let status = node_client::check_node_status(endpoint.as_ref(), now_millis).await;

        Ok(RelayStatusSummary {
            status: status.as_str().to_owned(),
        })
    }

    pub async fn refresh_relays(
        &self,
        database_path: impl AsRef<str>,
        now_millis: i64,
    ) -> Result<RelayRefreshSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let relays = storage.list_relay_descriptors().await?;
        let mut summary = RelayRefreshSummary {
            refreshed_count: 0,
            failed_count: 0,
        };

        for relay in relays {
            let mut refreshed = false;

            for endpoint in &relay.endpoints {
                let fetched_node = match node_client::fetch_node_descriptor_with_source(
                    endpoint, now_millis,
                )
                .await
                {
                    Ok(descriptor) => descriptor,
                    Err(_) => continue,
                };
                let mut native_node_descriptor = None;
                let descriptor = match fetched_node.source {
                    node_client::NodeDescriptorFetchSource::Native => {
                        match relay_client::fetch_relay_descriptor(endpoint, now_millis).await {
                            Ok(descriptor) => {
                                native_node_descriptor = Some(fetched_node.descriptor.payload);
                                descriptor.payload
                            }
                            Err(_) => continue,
                        }
                    }
                    node_client::NodeDescriptorFetchSource::LegacyCompatibility {
                        relay_descriptor,
                    } => relay_descriptor.payload,
                };

                if descriptor.relay_id != relay.relay_id {
                    continue;
                }

                if let Some(node_descriptor) = native_node_descriptor {
                    storage
                        .save_node_descriptor(node_descriptor, now_millis)
                        .await?;
                }
                storage
                    .save_relay_descriptor(descriptor, now_millis)
                    .await?;
                summary.refreshed_count += 1;
                refreshed = true;
                break;
            }

            if !refreshed {
                summary.failed_count += 1;
            }
        }

        Ok(summary)
    }

    pub async fn create_identity(
        &self,
        database_path: impl AsRef<str>,
        display_name: String,
        passphrase: String,
        created_at_millis: i64,
    ) -> Result<IdentitySummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        if storage.load_identity_vault().await?.is_some() {
            return Err(HognetSdkError::IdentityAlreadyExists);
        }

        let identity = LocalIdentity::generate(display_name, Timestamp(created_at_millis));
        let vault_json = identity.export_encrypted(&passphrase)?;

        storage
            .save_identity_vault(vault_json, created_at_millis)
            .await?;

        identity_summary_with_local_profile(&storage, identity).await
    }

    pub async fn unlock_identity(
        &self,
        database_path: impl AsRef<str>,
        passphrase: String,
    ) -> Result<IdentitySummary, HognetSdkError> {
        let database_path = database_path.as_ref().to_owned();
        let identity = self.load_identity(&database_path, passphrase).await?;
        let storage = open_storage(&database_path).await?;

        identity_summary_with_local_profile(&storage, identity).await
    }

    pub async fn load_identity(
        &self,
        database_path: impl AsRef<str>,
        passphrase: String,
    ) -> Result<LocalIdentity, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let vault_json = storage
            .load_identity_vault()
            .await?
            .ok_or(HognetSdkError::IdentityMissing)?;
        let identity = LocalIdentity::import_encrypted(&vault_json, &passphrase)?;
        let migrated_vault_json = identity.export_encrypted(&passphrase)?;

        storage
            .save_identity_vault(migrated_vault_json, current_time_millis())
            .await?;

        Ok(identity)
    }

    pub async fn export_identity(
        &self,
        database_path: impl AsRef<str>,
        passphrase: String,
    ) -> Result<String, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let vault_json = storage
            .load_identity_vault()
            .await?
            .ok_or(HognetSdkError::IdentityMissing)?;

        LocalIdentity::import_encrypted(&vault_json, &passphrase)?;

        Ok(vault_json)
    }

    pub async fn export_backup(
        &self,
        database_path: impl AsRef<str>,
        passphrase: String,
        options: backup::BackupExportOptions,
        created_at_millis: i64,
    ) -> Result<backup::BackupExportSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let identity_vault_json = storage
            .load_identity_vault()
            .await?
            .ok_or(HognetSdkError::IdentityMissing)?;
        let identity = LocalIdentity::import_encrypted(&identity_vault_json, &passphrase)?;
        let includes_media = options.include_media && options.include_messages;
        let mut media = Vec::new();
        let messages = if options.include_messages {
            let messages = backup::collect_messages(&storage, includes_media).await?;
            if includes_media {
                media = backup::collect_media_files(&messages)?;
            }
            Some(messages)
        } else {
            None
        };
        let payload = backup::BackupPayloadV1 {
            manifest: backup::BackupManifestV1 {
                version: backup::BACKUP_VERSION,
                created_at_millis,
                includes_messages: options.include_messages,
                includes_media,
                user_id: identity.user_id.clone(),
                display_name: identity.display_name.clone(),
            },
            identity_vault_json,
            core: backup::collect_core(&storage, &identity.user_id).await?,
            messages,
            media,
        };
        let bytes = backup::encrypt_payload(&payload, &passphrase)?;

        Ok(backup::BackupExportSummary {
            size_bytes: bytes.len() as u64,
            bytes,
            includes_messages: options.include_messages,
            includes_media,
        })
    }

    pub async fn inspect_backup(
        &self,
        backup_bytes: Vec<u8>,
        passphrase: String,
    ) -> Result<backup::BackupSummary, HognetSdkError> {
        let payload = backup::decrypt_payload(&backup_bytes, &passphrase)?;

        Ok(backup::summary(&payload))
    }

    pub async fn import_backup(
        &self,
        database_path: impl AsRef<str>,
        backup_bytes: Vec<u8>,
        passphrase: String,
        imported_at_millis: i64,
        media_restore_directory: Option<String>,
    ) -> Result<backup::BackupImportSummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        if !storage.backup_restore_target_is_empty().await? {
            return Err(HognetSdkError::IdentityAlreadyExists);
        }

        let payload = backup::decrypt_payload(&backup_bytes, &passphrase)?;
        let identity = LocalIdentity::import_encrypted(&payload.identity_vault_json, &passphrase)?;
        if identity.user_id != payload.manifest.user_id {
            return Err(HognetSdkError::InvalidBackup);
        }
        backup::validate_core(&payload.core, &identity)?;

        let restored_media_paths = if payload.manifest.includes_media {
            let messages = payload
                .messages
                .as_ref()
                .ok_or(HognetSdkError::InvalidBackup)?;
            backup::validate_media_files(messages, &payload.media)?;
            let restore_directory = media_restore_directory.ok_or(HognetSdkError::InvalidBackup)?;
            backup::restore_media_files(payload.media, &restore_directory)?
        } else {
            HashMap::new()
        };
        let media_files_count = restored_media_paths.len();

        let messages_count = payload
            .messages
            .as_ref()
            .map(|messages| messages.messages.len())
            .unwrap_or(0);
        let messages_snapshot = if let Some(mut messages) = payload.messages {
            backup::remap_media_paths(&mut messages, &restored_media_paths);
            Some(backup::messages_restore_snapshot(messages))
        } else {
            None
        };

        if let Err(err) = storage
            .restore_full_backup_snapshot(
                backup::core_restore_snapshot(payload.identity_vault_json, payload.core.clone()),
                messages_snapshot,
                imported_at_millis,
            )
            .await
        {
            backup::remove_restored_media_files(&restored_media_paths);
            return Err(err.into());
        }

        Ok(backup::BackupImportSummary {
            user_id: identity.user_id.0,
            display_name: identity.display_name,
            contacts_count: payload.core.contacts.len(),
            relays_count: payload.core.relay_descriptors.len(),
            nodes_count: payload.core.node_descriptors.len(),
            messages_count,
            media_files_count,
        })
    }

    pub async fn import_identity(
        &self,
        database_path: impl AsRef<str>,
        bundle_json: String,
        passphrase: String,
        imported_at_millis: i64,
    ) -> Result<IdentitySummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let identity = LocalIdentity::import_encrypted(&bundle_json, &passphrase)?;

        storage
            .save_identity_vault(bundle_json, imported_at_millis)
            .await?;

        identity_summary_with_local_profile(&storage, identity).await
    }

    pub async fn rename_identity(
        &self,
        database_path: impl AsRef<str>,
        passphrase: String,
        display_name: String,
        updated_at_millis: i64,
    ) -> Result<IdentitySummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let vault_json = storage
            .load_identity_vault()
            .await?
            .ok_or(HognetSdkError::IdentityMissing)?;
        let mut identity = LocalIdentity::import_encrypted(&vault_json, &passphrase)?;
        let display_name = display_name.trim();

        if display_name.is_empty() {
            return Err(HognetSdkError::InvalidDisplayName);
        }

        identity.display_name = display_name.to_owned();
        let updated_vault_json = identity.export_encrypted(&passphrase)?;

        storage
            .save_identity_vault(updated_vault_json, updated_at_millis)
            .await?;

        identity_summary_with_local_profile(&storage, identity).await
    }

    pub async fn update_avatar_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        avatar: profile::AvatarInput,
        now_millis: i64,
    ) -> Result<IdentitySummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        profile::update_avatar(&storage, identity, avatar, now_millis).await?;
        profile::drain_profile_updates(&storage, identity, now_millis, 10).await?;
        identity_summary_with_local_profile(&storage, identity.clone()).await
    }

    pub async fn remove_avatar_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        now_millis: i64,
    ) -> Result<IdentitySummary, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        profile::remove_avatar(&storage, identity, now_millis).await?;
        profile::drain_profile_updates(&storage, identity, now_millis, 10).await?;
        identity_summary_with_local_profile(&storage, identity.clone()).await
    }

    pub async fn drain_profile_updates_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        now_millis: i64,
    ) -> Result<(), HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        profile::drain_profile_updates(&storage, identity, now_millis, 10).await
    }

    pub async fn send_presence_update_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        contact_user_id: String,
        last_seen_at_millis: Option<i64>,
        online_until_millis: Option<i64>,
        now_millis: i64,
    ) -> Result<(), HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let Some(device) = identity.devices.first() else {
            return Ok(());
        };
        let contact = find_contact(&storage, &UserId(contact_user_id)).await?;
        let settings = storage
            .get_local_presence_settings(&identity.user_id)
            .await?;
        let presence_policy = settings
            .as_ref()
            .map(|settings| settings.presence_policy)
            .unwrap_or(hognet_storage::StoredPresencePolicy::Exact);
        let online_policy = settings
            .as_ref()
            .map(|settings| settings.online_policy)
            .unwrap_or(StoredOnlinePolicy::ActiveChatOnly);
        let last_seen_at = last_seen_at_millis
            .map(Timestamp)
            .and_then(|last_seen_at| presence::shape_last_seen(last_seen_at, presence_policy));
        let online_until = if online_policy == StoredOnlinePolicy::Disabled {
            None
        } else {
            online_until_millis.map(Timestamp)
        };

        if last_seen_at.is_none() && online_until.is_none() {
            return Ok(());
        }

        let message = encrypt_direct_message_for_identity_with_metadata(
            &storage,
            identity,
            &contact,
            DirectMessageMetadata::default(),
            DirectMessagePayload::PresenceUpdate(PresenceUpdate {
                device_id: device.device_id.clone(),
                presence_seq: now_millis.max(0) as u64,
                last_seen_at,
                online_until,
            }),
            Timestamp(now_millis),
        )
        .await?;

        send_direct_message_via_any_relay(&storage, identity, &message, now_millis).await
    }

    pub async fn reset_identity(
        &self,
        database_path: impl AsRef<str>,
    ) -> Result<(), HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;

        storage.delete_network_state().await?;
        storage.delete_identity_vault().await?;
        storage.delete_network_state().await?;

        Ok(())
    }

    pub async fn accept_invite(
        &self,
        database_path: impl AsRef<str>,
        invite_code: impl AsRef<str>,
        imported_at_millis: i64,
    ) -> Result<InviteSummary, HognetSdkError> {
        let acceptance =
            prepare_invite_acceptance(invite_code.as_ref(), imported_at_millis).await?;
        let storage = open_storage(database_path.as_ref()).await?;

        save_invite_acceptance(&storage, None, &acceptance, imported_at_millis).await?;

        Ok(invite_acceptance_summary(&acceptance))
    }

    pub async fn preview_contact_code(
        &self,
        database_path: impl AsRef<str>,
        code: impl AsRef<str>,
        now_millis: i64,
    ) -> Result<ContactCodePreview, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let contacts = storage.list_contacts().await?;

        match contact_code::decode_contact_code(code.as_ref())? {
            contact_code::DecodedContactCode::Invite(invite) => {
                validate_invite(&invite, now_millis)?;
                let already_contact = contacts
                    .iter()
                    .any(|contact| contact.user_id == invite.payload.issuer.user_id);

                Ok(ContactCodePreview {
                    code_kind: "invite".to_owned(),
                    user_id: invite.payload.issuer.user_id.0,
                    display_name: invite.payload.issuer.display_name,
                    introducer_display_name: None,
                    relay_count: invite.payload.bootstrap_relays.len(),
                    already_contact,
                })
            }
            contact_code::DecodedContactCode::CompactInvite(invite) => {
                validate_compact_invite(&invite, now_millis)?;
                let already_contact = contacts
                    .iter()
                    .any(|contact| contact.user_id == invite.payload.issuer.user_id);

                Ok(ContactCodePreview {
                    code_kind: "invite".to_owned(),
                    user_id: invite.payload.issuer.user_id.0,
                    display_name: invite.payload.issuer.display_name,
                    introducer_display_name: None,
                    relay_count: invite.payload.relay_endpoints.len(),
                    already_contact,
                })
            }
            contact_code::DecodedContactCode::ContactShare(share) => {
                validate_contact_share(&share, now_millis)?;
                let already_contact = contacts
                    .iter()
                    .any(|contact| contact.user_id == share.payload.shared.user_id);

                Ok(ContactCodePreview {
                    code_kind: "contact".to_owned(),
                    user_id: share.payload.shared.user_id.0,
                    display_name: share.payload.shared.display_name,
                    introducer_display_name: Some(share.payload.introducer.display_name),
                    relay_count: share.payload.relays.len(),
                    already_contact,
                })
            }
            contact_code::DecodedContactCode::CompactContactShare(share) => {
                validate_compact_contact_share(&share, now_millis)?;
                let already_contact = contacts
                    .iter()
                    .any(|contact| contact.user_id == share.payload.shared.user_id);

                Ok(ContactCodePreview {
                    code_kind: "contact".to_owned(),
                    user_id: share.payload.shared.user_id.0,
                    display_name: share.payload.shared.display_name,
                    introducer_display_name: Some(share.payload.introducer.display_name),
                    relay_count: share.payload.relay_endpoints.len(),
                    already_contact,
                })
            }
        }
    }

    pub async fn add_contact_code_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        code: impl AsRef<str>,
        imported_at_millis: i64,
    ) -> Result<ContactSummary, HognetSdkError> {
        match contact_code::decode_contact_code(code.as_ref())? {
            contact_code::DecodedContactCode::Invite(_)
            | contact_code::DecodedContactCode::CompactInvite(_) => {
                let summary = self
                    .accept_invite_for_identity(
                        database_path.as_ref(),
                        identity,
                        code.as_ref(),
                        imported_at_millis,
                    )
                    .await?;
                let storage = open_storage(database_path.as_ref()).await?;
                let contact = find_contact(&storage, &UserId(summary.inviter_user_id)).await?;

                Ok(contact_summary(contact))
            }
            contact_code::DecodedContactCode::ContactShare(share) => {
                validate_contact_share(&share, imported_at_millis)?;
                let storage = open_storage(database_path.as_ref()).await?;
                let contact = contact_from_share_profile(&share.payload.shared, imported_at_millis);

                save_contact_and_enqueue_current_profile(
                    &storage,
                    identity,
                    contact.clone(),
                    imported_at_millis,
                )
                .await?;
                for relay in share.payload.relays {
                    storage
                        .save_relay_descriptor(relay, imported_at_millis)
                        .await?;
                }

                Ok(contact_summary(contact))
            }
            contact_code::DecodedContactCode::CompactContactShare(share) => {
                validate_compact_contact_share(&share, imported_at_millis)?;
                let storage = open_storage(database_path.as_ref()).await?;
                let relays = fetch_relay_descriptors_from_endpoints(
                    &share.payload.relay_endpoints,
                    imported_at_millis,
                )
                .await?;
                let contact = share.payload.shared.to_contact(imported_at_millis);

                save_contact_and_enqueue_current_profile(
                    &storage,
                    identity,
                    contact.clone(),
                    imported_at_millis,
                )
                .await?;
                for relay in relays {
                    storage
                        .save_relay_descriptor(relay, imported_at_millis)
                        .await?;
                }

                Ok(contact_summary(contact))
            }
        }
    }

    pub async fn accept_invite_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        invite_code: impl AsRef<str>,
        imported_at_millis: i64,
    ) -> Result<InviteSummary, HognetSdkError> {
        let database_path = database_path.as_ref();
        let acceptance =
            prepare_invite_acceptance(invite_code.as_ref(), imported_at_millis).await?;
        let storage = open_storage(database_path).await?;

        send_join_ack_to_contact(
            &storage,
            identity,
            &acceptance.contact,
            &acceptance.relays,
            acceptance.invite_id.clone(),
            imported_at_millis,
        )
        .await
        .map_err(join_ack_delivery_failed)?;

        save_invite_acceptance(&storage, Some(identity), &acceptance, imported_at_millis).await?;

        Ok(invite_acceptance_summary(&acceptance))
    }

    pub async fn create_invite(
        &self,
        database_path: impl AsRef<str>,
        passphrase: impl AsRef<str>,
        created_at_millis: i64,
        expires_at_millis: i64,
    ) -> Result<String, HognetSdkError> {
        let identity = self
            .load_identity(database_path.as_ref(), passphrase.as_ref().to_owned())
            .await?;

        self.create_invite_for_identity(
            database_path,
            &identity,
            created_at_millis,
            expires_at_millis,
        )
        .await
    }

    pub async fn create_invite_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        created_at_millis: i64,
        expires_at_millis: i64,
    ) -> Result<String, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let relays = storage
            .list_relay_descriptors()
            .await?
            .into_iter()
            .filter(|relay| {
                relay_client::validate_relay_descriptor_payload(relay, created_at_millis).is_ok()
            })
            .collect::<Vec<_>>();

        if relays.is_empty() {
            return Err(HognetSdkError::InvalidRelayDescriptor);
        }

        let relay_endpoints = relay_endpoint_hints(&relays);
        if relay_endpoints.is_empty() {
            return Err(HognetSdkError::InvalidRelayDescriptor);
        }

        let invite_id = InviteId(format!(
            "invite:{}:{}",
            identity.user_id.0, created_at_millis
        ));
        let mut invite = CompactInviteBundle {
            invite_id,
            issuer: CompactProfile::from_identity(identity),
            relay_endpoints,
            created_at: Timestamp(created_at_millis),
            expires_at: Timestamp(expires_at_millis),
            signature: Vec::new(),
        };
        invite.signature = identity.sign(&invite.signing_bytes());

        invite_codec::encode_compact_invite_code(&Versioned::current(invite))
    }

    pub async fn create_contact_share_for_identity(
        &self,
        database_path: impl AsRef<str>,
        identity: &LocalIdentity,
        contact_user_id: String,
        created_at_millis: i64,
        expires_at_millis: i64,
    ) -> Result<String, HognetSdkError> {
        let storage = open_storage(database_path.as_ref()).await?;
        let contact = find_contact(&storage, &UserId(contact_user_id)).await?;
        let relays = storage
            .list_relay_descriptors()
            .await?
            .into_iter()
            .filter(|relay| {
                relay_client::validate_relay_descriptor_payload(relay, created_at_millis).is_ok()
            })
            .collect::<Vec<_>>();

        if relays.is_empty() {
            return Err(HognetSdkError::InvalidRelayDescriptor);
        }

        let relay_endpoints = relay_endpoint_hints(&relays);
        if relay_endpoints.is_empty() {
            return Err(HognetSdkError::InvalidRelayDescriptor);
        }

        let mut share = CompactContactShareBundle {
            share_id: format!(
                "contact-share:{}:{}:{}",
                identity.user_id.0, contact.user_id.0, created_at_millis
            ),
            shared: CompactProfile::from_contact(&contact),
            introducer: CompactProfile::from_identity(identity),
            relay_endpoints,
            created_at: Timestamp(created_at_millis),
            expires_at: Timestamp(expires_at_millis),
            signature: Vec::new(),
        };
        share.signature = identity.sign(&share.signing_bytes());

        contact_code::encode_compact_contact_share_code(&Versioned::current(share))
    }
}

struct InviteAcceptance {
    invite_id: InviteId,
    contact: Contact,
    relays: Vec<RelayDescriptor>,
}

async fn prepare_invite_acceptance(
    invite_code: &str,
    imported_at_millis: i64,
) -> Result<InviteAcceptance, HognetSdkError> {
    match invite_codec::decode_invite_code_any(invite_code)? {
        invite_codec::DecodedInviteCode::Legacy(invite) => {
            validate_invite(&invite, imported_at_millis)?;
            ensure_invite_has_reachable_relay(&invite, imported_at_millis).await?;

            Ok(InviteAcceptance {
                invite_id: invite.payload.invite_id,
                contact: Contact {
                    user_id: invite.payload.issuer.user_id,
                    display_name: invite.payload.issuer.display_name,
                    public_key: invite.payload.issuer.public_key,
                    encryption_public_key: invite.payload.issuer.encryption_public_key,
                    trusted_at: Timestamp(imported_at_millis),
                },
                relays: invite.payload.bootstrap_relays,
            })
        }
        invite_codec::DecodedInviteCode::Compact(invite) => {
            validate_compact_invite(&invite, imported_at_millis)?;
            let relays = fetch_relay_descriptors_from_endpoints(
                &invite.payload.relay_endpoints,
                imported_at_millis,
            )
            .await?;

            Ok(InviteAcceptance {
                invite_id: invite.payload.invite_id,
                contact: invite.payload.issuer.to_contact(imported_at_millis),
                relays,
            })
        }
    }
}

async fn save_invite_acceptance(
    storage: &SqliteStorage,
    identity: Option<&LocalIdentity>,
    acceptance: &InviteAcceptance,
    imported_at_millis: i64,
) -> Result<(), HognetSdkError> {
    if let Some(identity) = identity {
        save_contact_and_enqueue_current_profile(
            storage,
            identity,
            acceptance.contact.clone(),
            imported_at_millis,
        )
        .await?;
    } else {
        storage.save_contact(acceptance.contact.clone()).await?;
    }
    for relay in &acceptance.relays {
        storage
            .save_relay_descriptor(relay.clone(), imported_at_millis)
            .await?;
    }

    Ok(())
}

fn invite_acceptance_summary(acceptance: &InviteAcceptance) -> InviteSummary {
    InviteSummary {
        inviter_user_id: acceptance.contact.user_id.0.clone(),
        relay_count: acceptance.relays.len(),
    }
}

async fn send_join_ack_to_contact(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact: &Contact,
    relays: &[RelayDescriptor],
    invite_id: InviteId,
    created_at_millis: i64,
) -> Result<(), HognetSdkError> {
    let message = encrypt_direct_message_for_identity(
        storage,
        identity,
        contact,
        DirectMessagePayload::JoinAck { invite_id },
        Timestamp(created_at_millis),
    )
    .await?;

    route_delivery::send_direct_message_via_routes_with_extra_relays(
        storage,
        identity,
        &message,
        created_at_millis,
        relays,
    )
    .await
}

fn join_ack_delivery_failed(error: HognetSdkError) -> HognetSdkError {
    HognetSdkError::JoinAckDeliveryFailed(error.to_string())
}

fn apply_file_transfer_message_action(
    action: file_transfer::FileTransferMessageAction,
    message_id: &MessageId,
    ack_message_ids: &mut Vec<MessageId>,
    summary: &mut MailboxSyncSummary,
) {
    match action {
        file_transfer::FileTransferMessageAction::Applied => {
            summary.received_messages += 1;
            ack_message_ids.push(message_id.clone());
        }
        file_transfer::FileTransferMessageAction::AckOnly => {
            ack_message_ids.push(message_id.clone());
        }
        file_transfer::FileTransferMessageAction::RetryLater => {}
    }
}

fn is_droppable_control_error(error: &HognetSdkError) -> bool {
    matches!(error, HognetSdkError::InvalidContactProfile)
}

fn identity_summary(identity: LocalIdentity) -> IdentitySummary {
    IdentitySummary {
        user_id: identity.user_id.0,
        display_name: identity.display_name,
        public_key: identity.public_key,
        device_count: identity.devices.len(),
        avatar_hash: None,
        avatar_mime_type: None,
        avatar_bytes: None,
    }
}

async fn identity_summary_with_local_profile(
    storage: &SqliteStorage,
    identity: LocalIdentity,
) -> Result<IdentitySummary, HognetSdkError> {
    let profile = storage.get_local_profile(&identity.user_id).await?;
    let mut summary = identity_summary(identity);

    if let Some(profile) = profile {
        summary.avatar_hash = profile.avatar_hash;
        summary.avatar_mime_type = profile.avatar_mime_type;
        summary.avatar_bytes = profile.avatar_bytes;
    }

    Ok(summary)
}

fn contact_summary(contact: Contact) -> ContactSummary {
    ContactSummary {
        user_id: contact.user_id.0,
        display_name: contact.display_name,
        public_key: contact.public_key,
        encryption_public_key: contact.encryption_public_key,
        avatar_hash: None,
        avatar_mime_type: None,
        avatar_bytes: None,
        last_seen_at_millis: None,
        online_until_millis: None,
        unread_count: 0,
        last_message_text: None,
        last_message_at_millis: None,
        last_message_id: None,
        last_message_is_outgoing: false,
    }
}

async fn contact_summary_from_conversation(
    storage: &SqliteStorage,
    local_user_id: &UserId,
    summary: ContactConversationSummary,
) -> Result<ContactSummary, HognetSdkError> {
    let last_message_text =
        materialized_contact_last_message_text(storage, local_user_id, &summary)
            .await?
            .or(summary.last_message_text);

    Ok(ContactSummary {
        user_id: summary.contact.user_id.0,
        display_name: summary.contact.display_name,
        public_key: summary.contact.public_key,
        encryption_public_key: summary.contact.encryption_public_key,
        avatar_hash: summary.avatar_hash,
        avatar_mime_type: summary.avatar_mime_type,
        avatar_bytes: summary.avatar_bytes,
        last_seen_at_millis: summary.last_seen_at.map(|timestamp| timestamp.0),
        online_until_millis: summary.online_until.map(|timestamp| timestamp.0),
        unread_count: summary.unread_count,
        last_message_text,
        last_message_at_millis: summary.last_message_at.map(|timestamp| timestamp.0),
        last_message_id: summary.last_message_id.map(|message_id| message_id.0),
        last_message_is_outgoing: summary.last_message_is_outgoing,
    })
}

async fn materialized_contact_last_message_text(
    storage: &SqliteStorage,
    local_user_id: &UserId,
    summary: &ContactConversationSummary,
) -> Result<Option<String>, HognetSdkError> {
    let Some(message_id) = summary.last_message_id.as_ref() else {
        return Ok(None);
    };
    let Some(edit) = storage.get_message_edit(message_id).await? else {
        return Ok(None);
    };
    let Some(message) = storage.get_message(message_id).await? else {
        return Ok(None);
    };

    match edit.edit_kind {
        StoredMessageEditKind::Text => Ok(edit.edited_text),
        StoredMessageEditKind::FileCaption => match edit.edited_caption {
            Some(caption) => Ok(Some(caption)),
            None => {
                contact_file_offer_fallback_text(storage, local_user_id, &summary.contact, &message)
                    .await
            }
        },
    }
}

async fn contact_file_offer_fallback_text(
    storage: &SqliteStorage,
    local_user_id: &UserId,
    contact: &Contact,
    message: &StoredMessage,
) -> Result<Option<String>, HognetSdkError> {
    let Some(transfer) = storage
        .get_file_transfer_for_message(&message.message_id)
        .await?
    else {
        return Ok(Some(String::new()));
    };
    let files = storage.list_file_items(&transfer.transfer_id).await?;
    let is_outgoing = message.sender == *local_user_id;

    Ok(Some(match files.as_slice() {
        [file] if is_outgoing => format!("File: {}", file.file_name),
        [file] => format!("{} offered file: {}", contact.display_name, file.file_name),
        files if is_outgoing => format!("Files: {}", files.len()),
        files => format!("{} offered {} files", contact.display_name, files.len()),
    }))
}

fn relay_summary(descriptor: &RelayDescriptor) -> RelaySummary {
    RelaySummary {
        relay_id: descriptor.relay_id.0.clone(),
        endpoint_count: descriptor.endpoints.len(),
        endpoints: descriptor.endpoints.clone(),
        capabilities: descriptor.capabilities.clone(),
        expires_at_millis: descriptor.expires_at.0,
    }
}

fn validate_invite(
    invite: &Versioned<InviteBundle>,
    imported_at_millis: i64,
) -> Result<(), HognetSdkError> {
    for relay in &invite.payload.bootstrap_relays {
        relay_client::validate_relay_descriptor_payload(relay, imported_at_millis)?;
    }

    HognetCore::new().import_invite_bundle(invite.clone(), Timestamp(imported_at_millis))?;

    Ok(())
}

fn validate_compact_invite(
    invite: &Versioned<CompactInviteBundle>,
    imported_at_millis: i64,
) -> Result<(), HognetSdkError> {
    if !compact_code::is_current_version(invite) {
        return Err(HognetSdkError::InvalidInviteCode);
    }

    if imported_at_millis > invite.payload.expires_at.0 {
        return Err(HognetSdkError::InvalidInviteCode);
    }

    if invite.payload.relay_endpoints.is_empty() || !invite.payload.issuer.validate() {
        return Err(HognetSdkError::InvalidInviteCode);
    }

    verify_identity_signature(
        &invite.payload.issuer.public_key,
        &invite.payload.signing_bytes(),
        &invite.payload.signature,
    )
    .map_err(|_| HognetSdkError::InvalidInviteCode)
}

fn validate_contact_share(
    share: &Versioned<ContactShareBundle>,
    imported_at_millis: i64,
) -> Result<(), HognetSdkError> {
    if share.version != CURRENT_PROTOCOL_VERSION {
        return Err(HognetSdkError::InvalidContactCode);
    }

    if imported_at_millis > share.payload.expires_at.0 {
        return Err(HognetSdkError::InvalidContactCode);
    }

    validate_share_profile(&share.payload.shared)?;
    validate_share_profile(&share.payload.introducer)?;

    verify_identity_signature(
        &share.payload.introducer.public_key,
        &share.payload.signing_bytes(),
        &share.payload.signature,
    )
    .map_err(|_| HognetSdkError::InvalidContactCode)?;

    for relay in &share.payload.relays {
        relay_client::validate_relay_descriptor_payload(relay, imported_at_millis)?;
    }

    Ok(())
}

fn validate_compact_contact_share(
    share: &Versioned<CompactContactShareBundle>,
    imported_at_millis: i64,
) -> Result<(), HognetSdkError> {
    if !compact_code::is_current_version(share) {
        return Err(HognetSdkError::InvalidContactCode);
    }

    if imported_at_millis > share.payload.expires_at.0 {
        return Err(HognetSdkError::InvalidContactCode);
    }

    if share.payload.relay_endpoints.is_empty()
        || !share.payload.shared.validate()
        || !share.payload.introducer.validate()
    {
        return Err(HognetSdkError::InvalidContactCode);
    }

    verify_identity_signature(
        &share.payload.introducer.public_key,
        &share.payload.signing_bytes(),
        &share.payload.signature,
    )
    .map_err(|_| HognetSdkError::InvalidContactCode)
}

fn validate_share_profile(profile: &ContactShareProfile) -> Result<(), HognetSdkError> {
    if derive_user_id(&profile.public_key) != profile.user_id {
        return Err(HognetSdkError::InvalidContactCode);
    }

    if profile.encryption_public_key.len() != 32 {
        return Err(HognetSdkError::InvalidContactCode);
    }

    Ok(())
}

fn relay_endpoint_hints(relays: &[RelayDescriptor]) -> Vec<String> {
    let mut endpoints = Vec::new();

    for relay in relays {
        let Some(endpoint) = relay.endpoints.first() else {
            continue;
        };
        if endpoints.iter().any(|existing| existing == endpoint) {
            continue;
        }

        endpoints.push(endpoint.clone());
        if endpoints.len() == 3 {
            break;
        }
    }

    endpoints
}

fn contact_from_share_profile(profile: &ContactShareProfile, trusted_at_millis: i64) -> Contact {
    Contact {
        user_id: profile.user_id.clone(),
        display_name: profile.display_name.clone(),
        public_key: profile.public_key.clone(),
        encryption_public_key: profile.encryption_public_key.clone(),
        trusted_at: Timestamp(trusted_at_millis),
    }
}

async fn build_reply_ref(
    storage: &SqliteStorage,
    local_user_id: &UserId,
    contact_user_id: &UserId,
    reply_to_message_id: Option<String>,
) -> Result<Option<MessageReplyRef>, HognetSdkError> {
    let Some(reply_to_message_id) = reply_to_message_id else {
        return Ok(None);
    };
    let reply_to_message_id = MessageId(reply_to_message_id);
    let target = storage
        .get_message(&reply_to_message_id)
        .await?
        .ok_or(HognetSdkError::InvalidMessageReference)?;

    if !message_belongs_to_conversation(&target, local_user_id, contact_user_id) {
        return Err(HognetSdkError::InvalidMessageReference);
    }

    let text = String::from_utf8(target.ciphertext.clone())
        .map_err(|_| HognetSdkError::Storage("message text is not valid UTF-8".to_owned()))?;
    let file_name = match storage
        .get_file_transfer_for_message(&target.message_id)
        .await?
    {
        Some(transfer) => storage
            .list_file_items(&transfer.transfer_id)
            .await?
            .into_iter()
            .next()
            .map(|item| item.file_name),
        None => None,
    };

    Ok(Some(MessageReplyRef {
        message_id: target.message_id,
        author_user_id: target.sender,
        preview_text: reply_preview_text(&text),
        file_name,
    }))
}

fn message_reply_ref_from_stored(reply: &StoredMessageReply) -> MessageReplyRef {
    MessageReplyRef {
        message_id: reply.reply_to_message_id.clone(),
        author_user_id: reply.reply_author_user_id.clone(),
        preview_text: reply.reply_preview_text.clone(),
        file_name: reply.reply_file_name.clone(),
    }
}

pub(crate) fn stored_reply_from_protocol(reply: MessageReplyRef) -> StoredMessageReply {
    StoredMessageReply {
        reply_to_message_id: reply.message_id,
        reply_author_user_id: reply.author_user_id,
        reply_preview_text: reply.preview_text,
        reply_file_name: reply.file_name,
    }
}

async fn build_forward_ref(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    source: &StoredMessage,
) -> Result<MessageForwardRef, HognetSdkError> {
    if let Some(existing) = &source.forwarded {
        return Ok(message_forward_ref_from_stored(existing));
    }

    let author_name = if source.sender == identity.user_id {
        let display_name = identity.display_name.trim();
        if display_name.is_empty() {
            short_user_label(&source.sender.0)
        } else {
            display_name.to_owned()
        }
    } else {
        storage
            .list_contacts()
            .await?
            .into_iter()
            .find(|contact| contact.user_id == source.sender)
            .map(|contact| contact.display_name)
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| short_user_label(&source.sender.0))
    };

    Ok(MessageForwardRef {
        source_message_id: source.message_id.clone(),
        source_author_user_id: source.sender.clone(),
        source_author_name: author_name,
        original_sent_at: source.created_at,
    })
}

fn short_user_label(user_id: &str) -> String {
    const PREFIX: usize = 12;
    if user_id.chars().count() <= PREFIX {
        return user_id.to_owned();
    }
    format!("{}...", user_id.chars().take(PREFIX).collect::<String>())
}

fn message_forward_ref_from_stored(forwarded: &StoredMessageForward) -> MessageForwardRef {
    MessageForwardRef {
        source_message_id: forwarded.source_message_id.clone(),
        source_author_user_id: forwarded.source_author_user_id.clone(),
        source_author_name: forwarded.source_author_name.clone(),
        original_sent_at: forwarded.original_sent_at,
    }
}

pub(crate) fn stored_forward_from_protocol(forwarded: MessageForwardRef) -> StoredMessageForward {
    StoredMessageForward {
        source_message_id: forwarded.source_message_id,
        source_author_user_id: forwarded.source_author_user_id,
        source_author_name: forwarded.source_author_name,
        original_sent_at: forwarded.original_sent_at,
    }
}

fn chat_reply_summary(reply: StoredMessageReply) -> ChatReplySummary {
    ChatReplySummary {
        message_id: reply.reply_to_message_id.0,
        author_user_id: reply.reply_author_user_id.0,
        preview_text: reply.reply_preview_text,
        file_name: reply.reply_file_name,
    }
}

fn chat_forward_summary(forwarded: StoredMessageForward) -> ChatForwardSummary {
    ChatForwardSummary {
        source_message_id: forwarded.source_message_id.0,
        source_author_user_id: forwarded.source_author_user_id.0,
        source_author_name: forwarded.source_author_name,
        original_sent_at_millis: forwarded.original_sent_at.0,
    }
}

fn reply_preview_text(text: &str) -> String {
    const MAX_PREVIEW_CHARS: usize = 120;

    let single_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if single_line.chars().count() <= MAX_PREVIEW_CHARS {
        return single_line;
    }

    let mut preview = single_line
        .chars()
        .take(MAX_PREVIEW_CHARS.saturating_sub(3))
        .collect::<String>();
    preview.push_str("...");
    preview
}

fn is_last_editable_sent_message_candidate(summary: &ChatMessageSummary) -> bool {
    if let Some(transfer) = summary.file_transfer.as_ref() {
        return transfer.status != FileTransferStatus::Failed.as_str();
    }

    let text = summary.text.trim();
    !text.is_empty()
        && !text.starts_with(contact_code::CONTACT_CODE_PREFIX)
        && !text.starts_with(contact_code::CONTACT_CODE_PREFIX_V2)
}

async fn chat_message_summary_for_list(
    storage: &SqliteStorage,
    message: StoredMessage,
    local_user_id: &UserId,
) -> Result<ChatMessageSummary, HognetSdkError> {
    let reactions = chat_reactions_by_message(
        storage,
        std::slice::from_ref(&message.message_id),
        local_user_id,
    )
    .await?
    .remove(&message.message_id.0)
    .unwrap_or_default();
    let edit = storage.get_message_edit(&message.message_id).await?;
    let file_transfer = storage
        .get_file_transfer_for_message(&message.message_id)
        .await?
        .map(|transfer| file_transfer::file_transfer_summary_from_transfer(storage, transfer));
    let mut file_transfer = match file_transfer {
        Some(summary) => Some(summary.await?),
        None => None,
    };
    if let (Some(file_transfer), Some(edit)) = (&mut file_transfer, edit.as_ref())
        && edit.edit_kind == StoredMessageEditKind::FileCaption
    {
        file_transfer.caption = edit.edited_caption.clone();
    }

    let delivery_status = storage
        .display_delivery_status_for_message(&message)
        .await?
        .as_str()
        .to_owned();

    chat_message_summary(
        message,
        local_user_id,
        file_transfer,
        reactions,
        edit,
        delivery_status,
    )
}

async fn chat_message_summaries(
    storage: &SqliteStorage,
    messages: Vec<StoredMessage>,
    local_user_id: &UserId,
) -> Result<Vec<ChatMessageSummary>, HognetSdkError> {
    let mut summaries = Vec::with_capacity(messages.len());
    let message_ids = messages
        .iter()
        .map(|message| message.message_id.clone())
        .collect::<Vec<_>>();
    let mut reactions_by_message =
        chat_reactions_by_message(storage, &message_ids, local_user_id).await?;

    for message in messages {
        let reactions = reactions_by_message
            .remove(&message.message_id.0)
            .unwrap_or_default();
        let edit = storage.get_message_edit(&message.message_id).await?;
        let file_transfer = storage
            .get_file_transfer_for_message(&message.message_id)
            .await?
            .map(|transfer| file_transfer::file_transfer_summary_from_transfer(storage, transfer));
        let mut file_transfer = match file_transfer {
            Some(summary) => Some(summary.await?),
            None => None,
        };
        if let (Some(file_transfer), Some(edit)) = (&mut file_transfer, edit.as_ref())
            && edit.edit_kind == StoredMessageEditKind::FileCaption
        {
            file_transfer.caption = edit.edited_caption.clone();
        }

        let delivery_status = storage
            .display_delivery_status_for_message(&message)
            .await?
            .as_str()
            .to_owned();

        summaries.push(chat_message_summary(
            message,
            local_user_id,
            file_transfer,
            reactions,
            edit,
            delivery_status,
        )?);
    }

    Ok(summaries)
}

async fn chat_reactions_by_message(
    storage: &SqliteStorage,
    message_ids: &[MessageId],
    local_user_id: &UserId,
) -> Result<HashMap<String, Vec<ChatReactionSummary>>, HognetSdkError> {
    let summaries = storage
        .list_reaction_summaries_for_messages(message_ids, local_user_id)
        .await?;
    let mut by_message: HashMap<String, Vec<ChatReactionSummary>> = HashMap::new();

    for summary in summaries {
        by_message
            .entry(summary.target_message_id.0.clone())
            .or_default()
            .push(chat_reaction_summary(summary));
    }

    Ok(by_message)
}

fn chat_reaction_summary(summary: StoredReactionSummary) -> ChatReactionSummary {
    ChatReactionSummary {
        emoji: ReactionKind::from_key(&summary.reaction_key)
            .map(|reaction| reaction.emoji().to_owned())
            .unwrap_or_else(|| summary.reaction_key.clone()),
        reaction_key: summary.reaction_key,
        count: summary.count,
        reacted_by_me: summary.reacted_by_local_user,
        user_ids: summary
            .user_ids
            .into_iter()
            .map(|user_id| user_id.0)
            .collect(),
    }
}

fn chat_message_summary(
    message: StoredMessage,
    local_user_id: &UserId,
    file_transfer: Option<FileTransferSummary>,
    reactions: Vec<ChatReactionSummary>,
    edit: Option<StoredMessageEdit>,
    delivery_status: String,
) -> Result<ChatMessageSummary, HognetSdkError> {
    let mut text = String::from_utf8(message.ciphertext)
        .map_err(|_| HognetSdkError::Storage("message text is not valid UTF-8".to_owned()))?;
    let edited_at_millis = edit.as_ref().map(|edit| edit.edited_at.0);
    if let Some(edit) = edit.as_ref()
        && edit.edit_kind == StoredMessageEditKind::Text
        && let Some(edited_text) = edit.edited_text.as_ref()
    {
        text = edited_text.clone();
    }

    Ok(ChatMessageSummary {
        message_id: message.message_id.0,
        sender_user_id: message.sender.0.clone(),
        recipient_user_id: message.recipient.0,
        text,
        created_at_millis: message.created_at.0,
        edited_at_millis,
        is_edited: edited_at_millis.is_some(),
        is_pending_delete: message.pending_delete,
        is_outgoing: message.sender == *local_user_id,
        delivery_status,
        file_transfer,
        reply: message.reply.map(chat_reply_summary),
        forwarded: message.forwarded.map(chat_forward_summary),
        reactions,
    })
}

fn clamp_page_limit(limit: u32) -> u32 {
    limit.clamp(1, 200)
}

fn storage_cursor(cursor: ChatMessageCursor) -> StorageMessageCursor {
    StorageMessageCursor {
        created_at: Timestamp(cursor.created_at_millis),
        message_id: MessageId(cursor.message_id),
    }
}

fn storage_search_cursor(cursor: ChatMessageSearchCursor) -> StorageMessageSearchCursor {
    StorageMessageSearchCursor {
        created_at: Timestamp(cursor.created_at_millis),
        contact_user_id: UserId(cursor.contact_user_id),
        message_id: MessageId(cursor.message_id),
    }
}

fn chat_message_search_result(result: StorageMessageSearchResult) -> ChatMessageSearchResult {
    ChatMessageSearchResult {
        message_id: result.message_id.0,
        contact_user_id: result.contact_user_id.0,
        sender_user_id: result.sender_user_id.0,
        recipient_user_id: result.recipient_user_id.0,
        created_at_millis: result.created_at.0,
        preview_text: result.preview_text,
        matched_file_name: result.matched_file_name,
        file_transfer_id: result.file_transfer_id.map(|transfer_id| transfer_id.0),
    }
}

fn message_belongs_to_conversation(
    message: &StoredMessage,
    local_user_id: &UserId,
    contact_user_id: &UserId,
) -> bool {
    (message.sender == *local_user_id && message.recipient == *contact_user_id)
        || (message.sender == *contact_user_id && message.recipient == *local_user_id)
}

async fn get_visible_message_in_conversation(
    storage: &SqliteStorage,
    message_id: &MessageId,
    local_user_id: &UserId,
    contact_user_id: &UserId,
) -> Result<Option<StoredMessage>, HognetSdkError> {
    let Some(message) = storage.get_message(message_id).await? else {
        return Ok(None);
    };

    if !message_belongs_to_conversation(&message, local_user_id, contact_user_id)
        || message.is_deleted
        || message.pending_delete
        || storage.is_message_locally_hidden(message_id).await?
    {
        return Ok(None);
    }

    Ok(Some(message))
}

async fn get_incoming_message_target_in_conversation(
    storage: &SqliteStorage,
    message_id: &MessageId,
    local_user_id: &UserId,
    contact_user_id: &UserId,
) -> Result<Option<StoredMessage>, HognetSdkError> {
    let Some(message) = storage.get_message(message_id).await? else {
        return Ok(None);
    };

    if !message_belongs_to_conversation(&message, local_user_id, contact_user_id)
        || message.is_deleted
        || message.pending_delete
    {
        return Ok(None);
    }

    Ok(Some(message))
}

async fn validate_reaction_target(
    storage: &SqliteStorage,
    local_user_id: &UserId,
    contact_user_id: &UserId,
    target_message_id: &MessageId,
) -> Result<StoredMessage, HognetSdkError> {
    let target = storage
        .get_message(target_message_id)
        .await?
        .ok_or(HognetSdkError::InvalidMessageReference)?;

    if !message_belongs_to_conversation(&target, local_user_id, contact_user_id) {
        return Err(HognetSdkError::InvalidMessageReference);
    }

    Ok(target)
}

async fn validate_edit_target(
    storage: &SqliteStorage,
    local_user_id: &UserId,
    contact_user_id: &UserId,
    target_message_id: &MessageId,
    edit_kind: StoredMessageEditKind,
) -> Result<StoredMessage, HognetSdkError> {
    let target = get_visible_message_in_conversation(
        storage,
        target_message_id,
        local_user_id,
        contact_user_id,
    )
    .await?
    .ok_or(HognetSdkError::MessageNotEditable)?;

    if target.sender != *local_user_id || target.delivery_status != MessageDeliveryStatus::Sent {
        return Err(HognetSdkError::MessageNotEditable);
    }

    let file_transfer = storage
        .get_file_transfer_for_message(&target.message_id)
        .await?;

    match edit_kind {
        StoredMessageEditKind::Text if file_transfer.is_some() => {
            Err(HognetSdkError::InvalidMessageEdit)
        }
        StoredMessageEditKind::FileCaption if file_transfer.is_none() => {
            Err(HognetSdkError::InvalidMessageEdit)
        }
        StoredMessageEditKind::FileCaption
            if file_transfer
                .as_ref()
                .is_some_and(|transfer| transfer.status == FileTransferStatus::Failed) =>
        {
            Err(HognetSdkError::MessageNotEditable)
        }
        _ => Ok(target),
    }
}

async fn validate_delete_for_everyone_target(
    storage: &SqliteStorage,
    local_user_id: &UserId,
    contact_user_id: &UserId,
    target_message_id: &MessageId,
) -> Result<StoredMessage, HognetSdkError> {
    let target = get_visible_message_in_conversation(
        storage,
        target_message_id,
        local_user_id,
        contact_user_id,
    )
    .await?
    .ok_or(HognetSdkError::MessageNotDeletable)?;

    if target.sender != *local_user_id || target.delivery_status != MessageDeliveryStatus::Sent {
        return Err(HognetSdkError::MessageNotDeletable);
    }

    if storage
        .get_file_transfer_for_message(&target.message_id)
        .await?
        .is_some_and(|transfer| transfer.status == FileTransferStatus::Failed)
    {
        return Err(HognetSdkError::MessageNotDeletable);
    }

    Ok(target)
}

async fn validate_hide_target(
    storage: &SqliteStorage,
    local_user_id: &UserId,
    contact_user_id: &UserId,
    target_message_id: &MessageId,
) -> Result<StoredMessage, HognetSdkError> {
    get_visible_message_in_conversation(storage, target_message_id, local_user_id, contact_user_id)
        .await?
        .ok_or(HognetSdkError::MessageNotDeletable)
}

async fn materialized_message_text(
    storage: &SqliteStorage,
    message: &StoredMessage,
) -> Result<String, HognetSdkError> {
    if let Some(edit) = storage.get_message_edit(&message.message_id).await?
        && edit.edit_kind == StoredMessageEditKind::Text
        && let Some(text) = edit.edited_text
    {
        return Ok(text);
    }

    String::from_utf8(message.ciphertext.clone())
        .map_err(|_| HognetSdkError::Storage("message text is not valid UTF-8".to_owned()))
}

async fn incoming_edit_target_is_valid(
    storage: &SqliteStorage,
    editor_user_id: &UserId,
    local_user_id: &UserId,
    target_message_id: &MessageId,
    content: &MessageEditContent,
) -> Result<bool, HognetSdkError> {
    let Some(target) = get_incoming_message_target_in_conversation(
        storage,
        target_message_id,
        local_user_id,
        editor_user_id,
    )
    .await?
    else {
        return Ok(false);
    };

    if target.sender != *editor_user_id || target.delivery_status != MessageDeliveryStatus::Sent {
        return Ok(false);
    }

    let has_file_transfer = storage
        .get_file_transfer_for_message(&target.message_id)
        .await?
        .is_some();

    Ok(match content {
        MessageEditContent::Text { text } => !has_file_transfer && !text.trim().is_empty(),
        MessageEditContent::FileCaption { .. } => has_file_transfer,
    })
}

async fn incoming_delete_target_is_valid(
    storage: &SqliteStorage,
    deleter_user_id: &UserId,
    local_user_id: &UserId,
    target_message_id: &MessageId,
) -> Result<bool, HognetSdkError> {
    let Some(target) = get_incoming_message_target_in_conversation(
        storage,
        target_message_id,
        local_user_id,
        deleter_user_id,
    )
    .await?
    else {
        return Ok(true);
    };

    Ok(target.sender == *deleter_user_id && target.delivery_status == MessageDeliveryStatus::Sent)
}

async fn apply_message_edit_event(
    storage: &SqliteStorage,
    event_message_id: MessageId,
    sender: UserId,
    recipient: UserId,
    editor_user_id: UserId,
    event: MessageEditEvent,
) -> Result<bool, HognetSdkError> {
    let target_message_id = event.target_message_id.clone();
    let before = storage.get_message_edit(&target_message_id).await?;
    let (edit_kind, edited_text, edited_caption) = match event.content {
        MessageEditContent::Text { text } => (
            StoredMessageEditKind::Text,
            Some(text.trim().to_owned()),
            None,
        ),
        MessageEditContent::FileCaption { caption } => (
            StoredMessageEditKind::FileCaption,
            None,
            caption
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty()),
        ),
    };

    storage
        .save_message_edit_event(StoredMessageEditEvent {
            event_message_id,
            target_message_id: event.target_message_id,
            editor_user_id,
            edit_kind,
            edited_text,
            edited_caption,
            edited_at: event.edited_at,
            sender,
            recipient,
        })
        .await?;
    let after = storage.get_message_edit(&target_message_id).await?;

    Ok(before != after)
}

async fn apply_message_delete_event(
    storage: &SqliteStorage,
    event_message_id: MessageId,
    sender: UserId,
    recipient: UserId,
    deleter_user_id: UserId,
    event: MessageDeleteEvent,
) -> Result<bool, HognetSdkError> {
    storage
        .save_message_delete_event(StoredMessageDeleteEvent {
            event_message_id,
            target_message_id: event.target_message_id,
            deleter_user_id,
            deleted_at: event.deleted_at,
            sender,
            recipient,
        })
        .await
        .map_err(HognetSdkError::from)
}

async fn send_delivery_receipt_for_contact(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact_user_id: &UserId,
    message_ids: Vec<MessageId>,
    delivered_at_millis: i64,
) -> Result<(), HognetSdkError> {
    let mut seen = HashSet::new();
    let message_ids = message_ids
        .into_iter()
        .filter(|message_id| seen.insert(message_id.clone()))
        .collect::<Vec<_>>();

    if message_ids.is_empty() {
        return Ok(());
    }

    let contact = find_contact(storage, contact_user_id).await?;
    let message = encrypt_direct_message_for_identity_with_metadata(
        storage,
        identity,
        &contact,
        DirectMessageMetadata::default(),
        DirectMessagePayload::MessageReceipt(MessageReceiptEvent::Delivered {
            message_ids,
            delivered_at: Timestamp(delivered_at_millis),
        }),
        Timestamp(delivered_at_millis),
    )
    .await?;

    send_direct_message_via_any_relay(storage, identity, &message, delivered_at_millis).await
}

async fn send_read_receipt_for_contact(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact_user_id: &UserId,
    read_up_to: StoredMessage,
    read_at_millis: i64,
) -> Result<(), HognetSdkError> {
    let contact = find_contact(storage, contact_user_id).await?;
    let message = encrypt_direct_message_for_identity(
        storage,
        identity,
        &contact,
        DirectMessagePayload::MessageReceipt(MessageReceiptEvent::Read {
            read_up_to_message_id: read_up_to.message_id,
            read_up_to_created_at: read_up_to.created_at,
            read_at: Timestamp(read_at_millis),
        }),
        Timestamp(read_at_millis),
    )
    .await?;

    send_direct_message_via_any_relay(storage, identity, &message, read_at_millis).await
}

async fn apply_message_receipt_event(
    storage: &SqliteStorage,
    event_message_id: MessageId,
    sender: UserId,
    recipient: UserId,
    event: MessageReceiptEvent,
) -> Result<bool, HognetSdkError> {
    let stored = match event {
        MessageReceiptEvent::Delivered {
            message_ids,
            delivered_at,
        } => {
            let mut seen = HashSet::new();
            let mut valid_message_ids = Vec::new();

            for message_id in message_ids {
                if seen.insert(message_id.clone())
                    && incoming_receipt_target_is_valid(
                        storage,
                        &sender,
                        &recipient,
                        &message_id,
                        None,
                    )
                    .await?
                {
                    valid_message_ids.push(message_id);
                }
            }

            if valid_message_ids.is_empty() {
                return Ok(false);
            }

            StoredMessageReceiptEvent {
                event_message_id,
                receipt_kind: StoredMessageReceiptKind::Delivered,
                target_message_ids: valid_message_ids,
                read_up_to_message_id: None,
                read_up_to_created_at: None,
                receipt_at: delivered_at,
                sender,
                recipient,
            }
        }
        MessageReceiptEvent::Read {
            read_up_to_message_id,
            read_up_to_created_at,
            read_at,
        } => {
            if !incoming_receipt_target_is_valid(
                storage,
                &sender,
                &recipient,
                &read_up_to_message_id,
                Some(read_up_to_created_at),
            )
            .await?
            {
                return Ok(false);
            }

            StoredMessageReceiptEvent {
                event_message_id,
                receipt_kind: StoredMessageReceiptKind::Read,
                target_message_ids: Vec::new(),
                read_up_to_message_id: Some(read_up_to_message_id),
                read_up_to_created_at: Some(read_up_to_created_at),
                receipt_at: read_at,
                sender,
                recipient,
            }
        }
    };

    storage
        .save_message_receipt_event(stored)
        .await
        .map_err(HognetSdkError::from)
}

async fn incoming_receipt_target_is_valid(
    storage: &SqliteStorage,
    receipt_sender_user_id: &UserId,
    local_user_id: &UserId,
    target_message_id: &MessageId,
    expected_created_at: Option<Timestamp>,
) -> Result<bool, HognetSdkError> {
    let Some(target) = get_incoming_message_target_in_conversation(
        storage,
        target_message_id,
        local_user_id,
        receipt_sender_user_id,
    )
    .await?
    else {
        return Ok(false);
    };

    if target.sender != *local_user_id
        || target.recipient != *receipt_sender_user_id
        || target.delivery_status != MessageDeliveryStatus::Sent
    {
        return Ok(false);
    }

    Ok(expected_created_at.is_none_or(|created_at| target.created_at == created_at))
}

async fn file_inputs_and_caption_for_forward(
    storage: &SqliteStorage,
    source_message_id: &MessageId,
) -> Result<(Vec<FileTransferInput>, Option<String>), HognetSdkError> {
    let transfer = storage
        .get_file_transfer_for_message(source_message_id)
        .await?
        .ok_or(HognetSdkError::InvalidMessageReference)?;
    let caption = match storage.get_message_edit(source_message_id).await? {
        Some(edit) if edit.edit_kind == StoredMessageEditKind::FileCaption => {
            edit.edited_caption.clone()
        }
        _ => transfer.caption.clone(),
    };
    let items = storage.list_file_items(&transfer.transfer_id).await?;
    let mut inputs = Vec::with_capacity(items.len());

    for item in items {
        let voice = storage
            .get_voice_message_metadata(&item.file_id)
            .await?
            .map(|voice| VoiceMessageMetadata {
                duration_millis: voice.duration_millis,
                waveform: voice.waveform,
            });
        let video_note = storage
            .get_video_note_message_metadata(&item.file_id)
            .await?
            .filter(|_| item.presentation == "video_note");
        let (video_note, video_note_thumbnail) = match video_note {
            Some(video_note) => (
                Some(VideoNoteMessageMetadata {
                    duration_millis: video_note.duration_millis,
                    width: video_note.width,
                    height: video_note.height,
                }),
                Some(FileTransferThumbnailInput {
                    mime_type: video_note.thumbnail_mime_type,
                    width: video_note.thumbnail_width,
                    height: video_note.thumbnail_height,
                    bytes: video_note.thumbnail_bytes,
                }),
            ),
            None => (None, None),
        };
        let path = item.local_path.ok_or(HognetSdkError::InvalidFileTransfer)?;
        inputs.push(FileTransferInput {
            path,
            file_name: item.file_name,
            mime_type: item.mime_type,
            presentation: item.presentation,
            voice,
            video_note_thumbnail,
            video_note,
        });
    }

    Ok((inputs, caption))
}

async fn incoming_reaction_target_is_valid(
    storage: &SqliteStorage,
    sender: &UserId,
    recipient: &UserId,
    target_message_id: &MessageId,
) -> Result<bool, HognetSdkError> {
    let Some(target) = storage.get_message(target_message_id).await? else {
        return Ok(true);
    };

    Ok(message_belongs_to_conversation(&target, recipient, sender))
}

fn sort_and_dedupe_messages(messages: &mut Vec<StoredMessage>) {
    messages.sort_by(|left, right| {
        left.created_at
            .0
            .cmp(&right.created_at.0)
            .then_with(|| left.message_id.0.cmp(&right.message_id.0))
    });

    let mut seen = HashSet::new();
    messages.retain(|message| seen.insert(message.message_id.0.clone()));
}

fn local_message_id(
    sender: &UserId,
    recipient: &UserId,
    text: &str,
    created_at_millis: i64,
) -> MessageId {
    let mut hasher = Sha256::new();

    hasher.update(sender.0.as_bytes());
    hasher.update([0]);
    hasher.update(recipient.0.as_bytes());
    hasher.update([0]);
    hasher.update(created_at_millis.to_be_bytes());
    hasher.update([0]);
    hasher.update(text.as_bytes());

    MessageId(format!(
        "message:{}",
        URL_SAFE_NO_PAD.encode(hasher.finalize())
    ))
}

fn join_ack_chat_text(display_name: &str) -> String {
    let label = display_name.trim();

    if label.is_empty() {
        "Someone accepted your invite.".to_owned()
    } else {
        format!("{label} accepted your invite.")
    }
}

pub(crate) async fn find_contact(
    storage: &SqliteStorage,
    user_id: &UserId,
) -> Result<Contact, HognetSdkError> {
    storage
        .list_contacts()
        .await?
        .into_iter()
        .find(|contact| contact.user_id == *user_id)
        .ok_or(HognetSdkError::InvalidContactProfile)
}

async fn contact_is_trusted(
    storage: &SqliteStorage,
    user_id: &UserId,
) -> Result<bool, HognetSdkError> {
    Ok(storage
        .list_contacts()
        .await?
        .into_iter()
        .any(|contact| contact.user_id == *user_id))
}

pub(crate) async fn encrypt_direct_message_for_identity(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact: &Contact,
    payload: DirectMessagePayload,
    created_at: Timestamp,
) -> Result<Versioned<hognet_protocol::MessageSend>, HognetSdkError> {
    let metadata = presence::metadata_for_identity_send(storage, identity, created_at).await?;
    let metadata = direct_message::metadata_with_route_advertisement(
        storage,
        identity,
        metadata,
        created_at.0,
    )
    .await?;

    encrypt_direct_message_for_identity_with_metadata(
        storage, identity, contact, metadata, payload, created_at,
    )
    .await
}

pub(crate) async fn encrypt_direct_message_for_identity_with_metadata(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact: &Contact,
    metadata: DirectMessageMetadata,
    payload: DirectMessagePayload,
    created_at: Timestamp,
) -> Result<Versioned<hognet_protocol::MessageSend>, HognetSdkError> {
    let metadata = direct_message::metadata_with_route_advertisement(
        storage,
        identity,
        metadata,
        created_at.0,
    )
    .await?;

    direct_message::encrypt_direct_message_with_metadata(
        identity, contact, metadata, payload, created_at,
    )
}

async fn store_direct_route_advertisement(
    storage: &SqliteStorage,
    sender_profile: &hognet_protocol::PublicProfile,
    sender_user_id: &UserId,
    advertisement: Option<hognet_protocol::UserRouteAdvertisement>,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let Some(advertisement) = advertisement else {
        return Ok(());
    };

    if advertisement.user_id == sender_profile.user_id && sender_profile.user_id == *sender_user_id
    {
        if route_advertisement::validate_user_route_advertisement(
            &advertisement,
            &sender_profile.public_key,
            now_millis,
        )
        .is_err()
        {
            return Ok(());
        }

        match storage
            .save_user_route_advertisement(
                advertisement,
                now_millis,
                Some(sender_profile.user_id.clone()),
                "direct_message_metadata".to_owned(),
            )
            .await
        {
            Ok(()) => {}
            Err(error) if expected_route_advertisement_storage_drop(&error) => {}
            Err(error) => return Err(error.into()),
        }
        return Ok(());
    }

    store_third_party_route_advertisement(storage, advertisement, sender_user_id, now_millis).await
}

async fn store_third_party_route_advertisement(
    _storage: &SqliteStorage,
    _advertisement: hognet_protocol::UserRouteAdvertisement,
    _received_from: &UserId,
    _now_millis: i64,
) -> Result<(), HognetSdkError> {
    Ok(())
}

fn expected_route_advertisement_storage_drop(error: &StorageError) -> bool {
    matches!(
        error,
        StorageError::Backend(message)
            if message == "route advertisement sequence conflict"
    )
}

async fn drain_node_descriptor_gossip_for_contacts(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    now_millis: i64,
) -> Result<NodeGossipDrainSummary, HognetSdkError> {
    let contacts = storage.list_contacts().await?;
    let digest = node_gossip::build_node_descriptor_digest(
        storage,
        now_millis,
        node_gossip::DEFAULT_NODE_GOSSIP_HOPS,
    )
    .await?;
    let mut summary = NodeGossipDrainSummary {
        sent_count: 0,
        skipped_count: 0,
        failed_count: 0,
    };

    if digest.entries.is_empty() {
        summary.skipped_count = contacts.len();
        return Ok(summary);
    }

    for contact in contacts {
        if contact.user_id == identity.user_id {
            summary.skipped_count += 1;
            continue;
        }

        let gossip_seen_id = node_gossip::outbound_digest_seen_id(&contact.user_id, &digest);
        if storage
            .has_seen_node_gossip(&gossip_seen_id, now_millis)
            .await?
        {
            summary.skipped_count += 1;
            continue;
        }

        let send_result = send_node_gossip_payload(
            storage,
            identity,
            &contact.user_id,
            DirectMessagePayload::NodeDescriptorDigest(digest.clone()),
            now_millis,
        )
        .await;

        match send_result {
            Ok(()) => {
                storage
                    .record_node_gossip_seen(
                        gossip_seen_id,
                        now_millis,
                        now_millis.saturating_add(
                            node_gossip::NODE_DESCRIPTOR_GOSSIP_PUBLISH_COOLDOWN_MILLIS,
                        ),
                    )
                    .await?;
                summary.sent_count += 1;
            }
            Err(_) => summary.failed_count += 1,
        }
    }

    Ok(summary)
}

async fn send_node_gossip_payload(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact_user_id: &UserId,
    payload: DirectMessagePayload,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let contact = find_contact(storage, contact_user_id).await?;
    let message = encrypt_direct_message_for_identity(
        storage,
        identity,
        &contact,
        payload,
        Timestamp(now_millis),
    )
    .await?;

    send_direct_message_via_any_relay(storage, identity, &message, now_millis).await
}

async fn save_contact_and_enqueue_current_profile(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact: Contact,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let contact_user_id = contact.user_id.clone();

    storage.save_contact(contact).await?;
    profile::enqueue_current_profile_for_contact(storage, identity, contact_user_id, now_millis)
        .await
}

async fn save_verified_contact_and_enqueue_current_profile(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    sender_profile: &hognet_protocol::PublicProfile,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    save_contact_and_enqueue_current_profile(
        storage,
        identity,
        direct_message::contact_from_profile(sender_profile, Timestamp(now_millis)),
        now_millis,
    )
    .await
}

async fn ensure_invite_has_reachable_relay(
    invite: &Versioned<InviteBundle>,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    for relay in &invite.payload.bootstrap_relays {
        relay_client::validate_relay_descriptor_payload(relay, now_millis)?;
    }

    for relay in &invite.payload.bootstrap_relays {
        for endpoint in &relay.endpoints {
            if relay_client::check_relay_status(endpoint, now_millis).await
                == relay_client::RelayEndpointStatus::Online
            {
                return Ok(());
            }
        }
    }

    Err(HognetSdkError::NoReachableRelay)
}

async fn fetch_relay_descriptors_from_endpoints(
    endpoints: &[String],
    now_millis: i64,
) -> Result<Vec<RelayDescriptor>, HognetSdkError> {
    let mut relays = Vec::new();

    for endpoint in endpoints.iter().take(3) {
        let Ok(descriptor) = relay_client::fetch_relay_descriptor(endpoint, now_millis).await
        else {
            continue;
        };

        if relays
            .iter()
            .any(|relay: &RelayDescriptor| relay.relay_id == descriptor.payload.relay_id)
        {
            continue;
        }

        relays.push(descriptor.payload);
    }

    if relays.is_empty() {
        return Err(HognetSdkError::NoReachableRelay);
    }

    Ok(relays)
}

pub(crate) async fn send_direct_message_via_any_relay(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    message: &Versioned<hognet_protocol::MessageSend>,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    route_delivery::send_direct_message_via_routes(storage, identity, message, now_millis).await
}

pub(crate) async fn mailbox_sync_endpoints(
    storage: &SqliteStorage,
    now_millis: i64,
) -> Result<Vec<String>, HognetSdkError> {
    let mut endpoints = Vec::new();
    let mut seen = HashSet::new();

    for descriptor in storage.list_node_descriptors().await? {
        append_node_mailbox_endpoints(&descriptor, now_millis, &mut endpoints, &mut seen);
    }

    for relay in storage.list_relay_descriptors().await? {
        for endpoint in relay.endpoints {
            push_mailbox_sync_endpoint(&endpoint, &mut endpoints, &mut seen);
        }
    }

    Ok(endpoints)
}

fn append_node_mailbox_endpoints(
    descriptor: &NodeDescriptor,
    now_millis: i64,
    endpoints: &mut Vec<String>,
    seen: &mut HashSet<String>,
) {
    if node_descriptor::validate_node_descriptor(descriptor, now_millis).is_err()
        || !descriptor.capabilities.contains(&NodeCapability::Mailbox)
    {
        return;
    }

    for endpoint in &descriptor.endpoints {
        if endpoint.transport == NodeTransport::Https {
            push_mailbox_sync_endpoint(&endpoint.address, endpoints, seen);
        }
    }
}

fn push_mailbox_sync_endpoint(
    endpoint: &str,
    endpoints: &mut Vec<String>,
    seen: &mut HashSet<String>,
) {
    let endpoint = endpoint.trim_end_matches('/').to_owned();
    if endpoint.is_empty() || !seen.insert(endpoint.clone()) {
        return;
    }

    endpoints.push(endpoint);
}

pub(crate) fn current_time_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .try_into()
        .unwrap_or(i64::MAX)
}

pub(crate) async fn open_storage(database_path: &str) -> Result<SqliteStorage, HognetSdkError> {
    SqliteStorage::connect(database_path)
        .await
        .map_err(HognetSdkError::from)
}

impl From<StorageError> for HognetSdkError {
    fn from(error: StorageError) -> Self {
        match error {
            StorageError::BackupRestoreTargetNotEmpty => HognetSdkError::IdentityAlreadyExists,
            error => HognetSdkError::Storage(error.to_string()),
        }
    }
}

impl From<IdentityVaultError> for HognetSdkError {
    fn from(error: IdentityVaultError) -> Self {
        match error {
            IdentityVaultError::EmptyPassphrase | IdentityVaultError::DecryptionFailed => {
                HognetSdkError::InvalidPassphrase
            }
            IdentityVaultError::InvalidBundle
            | IdentityVaultError::UnsupportedVersion
            | IdentityVaultError::MalformedBundle => HognetSdkError::InvalidIdentityBundle,
        }
    }
}

impl From<InviteImportError> for HognetSdkError {
    fn from(error: InviteImportError) -> Self {
        match error {
            InviteImportError::UnsupportedVersion(_)
            | InviteImportError::Expired
            | InviteImportError::InvalidSignature
            | InviteImportError::InvalidIssuerIdentity => HognetSdkError::InvalidInviteCode,
        }
    }
}
