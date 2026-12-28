use hognet_identity::LocalIdentity;
use hognet_sdk::HognetSdk;
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

use crate::frb_generated::StreamSink;

static UNLOCKED_IDENTITY: OnceLock<Mutex<Option<LocalIdentity>>> = OnceLock::new();
static ACTIVE_FILE_DOWNLOADS: OnceLock<
    Mutex<HashMap<String, hognet_sdk::FileDownloadCancelToken>>,
> = OnceLock::new();
static ACTIVE_FILE_UPLOADS: OnceLock<Mutex<HashMap<String, hognet_sdk::FileUploadCancelToken>>> =
    OnceLock::new();
static ACTIVE_MAILBOX_STREAMS: OnceLock<
    Mutex<HashMap<String, hognet_sdk::MailboxStreamCancelToken>>,
> = OnceLock::new();

pub struct ClientStartupState {
    pub has_identity_vault: bool,
}

pub struct BootstrapState {
    pub relay_count: usize,
    pub contact_count: usize,
}

pub struct RelaySummary {
    pub relay_id: String,
    pub endpoint_count: usize,
    pub endpoints: Vec<String>,
    pub capabilities: Vec<String>,
    pub expires_at_millis: i64,
}

pub struct RelayStatusSummary {
    pub status: String,
}

pub struct RelayRefreshSummary {
    pub refreshed_count: usize,
    pub failed_count: usize,
}

pub struct NodeSummary {
    pub node_id: String,
    pub endpoint_count: usize,
    pub endpoints: Vec<NodeEndpointSummary>,
    pub capabilities: Vec<String>,
    pub issued_at_millis: i64,
    pub expires_at_millis: i64,
    pub sources: Vec<String>,
    pub status: NodeStatusSummary,
}

pub struct NodeEndpointSummary {
    pub endpoint_id: String,
    pub transport: String,
    pub address: String,
    pub priority: u16,
    pub declared_cost: u16,
    pub score: NodeStatusSummary,
    pub last_effective_cost: Option<u32>,
}

pub struct NodeStatusSummary {
    pub status: String,
}

pub struct NodeRefreshSummary {
    pub refreshed_count: usize,
    pub failed_count: usize,
}

pub struct NetworkStateSummary {
    pub state: String,
}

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

pub struct InviteSummary {
    pub inviter_user_id: String,
    pub relay_count: usize,
}

pub struct ChatMessageSummary {
    pub message_id: String,
    pub sender_user_id: String,
    pub recipient_user_id: String,
    pub text: String,
    pub created_at_millis: i64,
    pub edited_at_millis: Option<i64>,
    pub is_outgoing: bool,
    pub is_edited: bool,
    pub is_pending_delete: bool,
    pub delivery_status: String,
    pub file_transfer: Option<FileTransferSummary>,
    pub reply: Option<ChatReplySummary>,
    pub forwarded: Option<ChatForwardSummary>,
    pub reactions: Vec<ChatReactionSummary>,
}

pub struct ChatReplySummary {
    pub message_id: String,
    pub author_user_id: String,
    pub preview_text: String,
    pub file_name: Option<String>,
}

pub struct ChatForwardSummary {
    pub source_message_id: String,
    pub source_author_user_id: String,
    pub source_author_name: String,
    pub original_sent_at_millis: i64,
}

pub struct ChatReactionSummary {
    pub reaction_key: String,
    pub emoji: String,
    pub count: usize,
    pub reacted_by_me: bool,
    pub user_ids: Vec<String>,
}

pub struct ChatMessageCursor {
    pub created_at_millis: i64,
    pub message_id: String,
}

pub struct ChatMessageSearchCursor {
    pub created_at_millis: i64,
    pub contact_user_id: String,
    pub message_id: String,
}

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

pub struct VoiceMessageMetadata {
    pub duration_millis: u32,
    pub waveform: Vec<u8>,
}

pub struct VideoNoteMessageMetadata {
    pub duration_millis: u32,
    pub width: u16,
    pub height: u16,
}

pub struct FileTransferThumbnailInput {
    pub mime_type: String,
    pub width: u16,
    pub height: u16,
    pub bytes: Vec<u8>,
}

pub struct FileTransferInput {
    pub path: String,
    pub file_name: String,
    pub mime_type: String,
    pub presentation: String,
    pub video_note_thumbnail: Option<FileTransferThumbnailInput>,
    pub video_note: Option<VideoNoteMessageMetadata>,
    pub voice: Option<VoiceMessageMetadata>,
}

pub struct FileTransferSummary {
    pub transfer_id: String,
    pub message_id: String,
    pub contact_user_id: String,
    pub direction: String,
    pub status: String,
    pub presentation: String,
    pub caption: Option<String>,
    pub total_size: u64,
    pub created_at_millis: i64,
    pub ready_at_millis: Option<i64>,
    pub expires_at_millis: Option<i64>,
    pub files: Vec<FileItemSummary>,
}

pub struct FileItemSummary {
    pub file_id: String,
    pub file_name: String,
    pub mime_type: String,
    pub presentation: String,
    pub size: u64,
    pub local_path: Option<String>,
    pub status: String,
    pub voice_duration_millis: Option<u32>,
    pub voice_waveform: Option<Vec<u8>>,
    pub video_note_duration_millis: Option<u32>,
    pub video_note_width: Option<u16>,
    pub video_note_height: Option<u16>,
    pub video_note_thumbnail_mime_type: Option<String>,
    pub video_note_thumbnail_width: Option<u16>,
    pub video_note_thumbnail_height: Option<u16>,
    pub video_note_thumbnail_bytes: Option<Vec<u8>>,
}

#[derive(Clone)]
pub struct FileDownloadProgress {
    pub transfer_id: String,
    pub file_id: Option<String>,
    pub file_name: Option<String>,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct FileUploadProgress {
    pub transfer_id: String,
    pub file_id: Option<String>,
    pub file_name: Option<String>,
    pub uploaded_bytes: u64,
    pub total_bytes: u64,
    pub status: String,
    pub error: Option<String>,
}

pub struct MailboxStreamEvent {
    pub kind: String,
    pub active_stream_count: usize,
    pub total_endpoint_count: usize,
    pub all_endpoints_streaming: bool,
    pub endpoint: Option<String>,
    pub message_id: Option<String>,
    pub received_at_millis: Option<i64>,
}

pub struct MailboxSyncSummary {
    pub received_messages: usize,
    pub join_acks: usize,
    pub acknowledged_messages: usize,
    pub call_signal_applications: Vec<CallSignalApplySummary>,
}

pub struct CallSessionSummary {
    pub call_id: String,
    pub contact_user_id: String,
    pub direction: String,
    pub media_kind: String,
    pub status: String,
    pub started_at_millis: i64,
    pub answered_at_millis: Option<i64>,
    pub ended_at_millis: Option<i64>,
    pub end_reason: Option<String>,
    pub selected_candidate_type: Option<String>,
    pub used_relay_node_id: Option<String>,
    pub used_turn_transport: Option<String>,
    pub setup_time_ms: Option<u64>,
    pub ice_connected_time_ms: Option<u64>,
    pub packet_loss_ppm: Option<u32>,
    pub rtt_ms: Option<u32>,
    pub jitter_ms: Option<u32>,
}

pub struct IceServerSummary {
    pub urls: Vec<String>,
    pub username: String,
    pub credential: String,
}

pub struct CallRelayCredentialsSummary {
    pub node_id: String,
    pub ice_servers: Vec<IceServerSummary>,
    pub realm: Option<String>,
    pub expires_at_millis: i64,
}

pub struct CallSignalApplySummary {
    pub call_id: Option<String>,
    pub status: String,
    pub changed: bool,
    pub buffered: bool,
    pub applied_buffered_events: usize,
    pub ignored_reason: Option<String>,
    pub signals: Vec<AppliedCallSignalSummary>,
}

pub struct AppliedCallSignalSummary {
    pub kind: String,
    pub call_id: String,
    pub contact_user_id: Option<String>,
    pub media_kind: Option<String>,
    pub started_at_millis: Option<i64>,
    pub sdp: Option<String>,
    pub candidate: Option<String>,
    pub sdp_mid: Option<String>,
    pub sdp_mline_index: Option<u16>,
    pub revision: Option<u64>,
}

pub struct ContactCodePreview {
    pub code_kind: String,
    pub user_id: String,
    pub display_name: String,
    pub introducer_display_name: Option<String>,
    pub relay_count: usize,
    pub already_contact: bool,
}

pub struct IdentitySummary {
    pub user_id: String,
    pub display_name: String,
    pub public_key: Vec<u8>,
    pub device_count: usize,
    pub avatar_hash: Option<Vec<u8>>,
    pub avatar_mime_type: Option<String>,
    pub avatar_bytes: Option<Vec<u8>>,
}

#[derive(Clone, Debug)]
pub struct BackupExportOptions {
    pub include_messages: bool,
    pub include_media: bool,
    pub media_base_directory: Option<String>,
}

#[derive(Clone, Debug)]
pub struct BackupExportSummary {
    pub bytes: Vec<u8>,
    pub size_bytes: u64,
    pub includes_messages: bool,
    pub includes_media: bool,
}

#[derive(Clone, Debug)]
pub struct BackupImportSummary {
    pub user_id: String,
    pub display_name: String,
    pub contacts_count: usize,
    pub relays_count: usize,
    pub nodes_count: usize,
    pub messages_count: usize,
    pub media_files_count: usize,
}

#[derive(Clone, Debug)]
pub struct BackupSummary {
    pub user_id: String,
    pub display_name: String,
    pub created_at_millis: i64,
    pub includes_messages: bool,
    pub includes_media: bool,
}

pub fn sdk_version() -> String {
    HognetSdk::new().sdk_version().to_owned()
}

pub fn available_screen_labels() -> Vec<String> {
    HognetSdk::new()
        .available_screens()
        .into_iter()
        .map(|screen| screen.label)
        .collect()
}

pub fn generate_identity(display_name: String, created_at_millis: i64) -> IdentitySummary {
    let identity = HognetSdk::new().generate_identity(display_name, created_at_millis);

    IdentitySummary {
        user_id: identity.user_id,
        display_name: identity.display_name,
        public_key: identity.public_key,
        device_count: identity.device_count,
        avatar_hash: identity.avatar_hash,
        avatar_mime_type: identity.avatar_mime_type,
        avatar_bytes: identity.avatar_bytes,
    }
}

pub async fn startup_state(database_path: String) -> Result<ClientStartupState, String> {
    HognetSdk::new()
        .startup_state(database_path)
        .await
        .map(|state| ClientStartupState {
            has_identity_vault: state.has_identity_vault,
        })
        .map_err(|error| error.to_string())
}

pub async fn bootstrap_state(database_path: String) -> Result<BootstrapState, String> {
    HognetSdk::new()
        .bootstrap_state(database_path)
        .await
        .map(|state| BootstrapState {
            relay_count: state.relay_count,
            contact_count: state.contact_count,
        })
        .map_err(|error| error.to_string())
}

pub async fn list_contacts(database_path: String) -> Result<Vec<ContactSummary>, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .list_contacts_for_identity(database_path, identity.user_id.0)
        .await
        .map(|contacts| {
            contacts
                .into_iter()
                .map(|contact| ContactSummary {
                    user_id: contact.user_id,
                    display_name: contact.display_name,
                    public_key: contact.public_key,
                    encryption_public_key: contact.encryption_public_key,
                    avatar_hash: contact.avatar_hash,
                    avatar_mime_type: contact.avatar_mime_type,
                    avatar_bytes: contact.avatar_bytes,
                    last_seen_at_millis: contact.last_seen_at_millis,
                    online_until_millis: contact.online_until_millis,
                    unread_count: contact.unread_count,
                    last_message_text: contact.last_message_text,
                    last_message_at_millis: contact.last_message_at_millis,
                    last_message_id: contact.last_message_id,
                    last_message_is_outgoing: contact.last_message_is_outgoing,
                })
                .collect()
        })
        .map_err(|error| error.to_string())
}

pub async fn list_relays(database_path: String) -> Result<Vec<RelaySummary>, String> {
    HognetSdk::new()
        .list_relays(database_path)
        .await
        .map(|relays| relays.into_iter().map(relay_summary).collect())
        .map_err(|error| error.to_string())
}

pub async fn list_nodes(
    database_path: String,
    now_millis: i64,
) -> Result<Vec<NodeSummary>, String> {
    let sdk = HognetSdk::new();
    let nodes = sdk
        .list_nodes(&database_path, now_millis)
        .await
        .map_err(|error| error.to_string())?;

    if !nodes.is_empty() {
        return Ok(nodes.into_iter().map(node_summary).collect());
    }

    sdk.list_relays(database_path)
        .await
        .map(|relays| {
            relays
                .into_iter()
                .map(|relay| node_summary_from_relay(relay, now_millis))
                .collect()
        })
        .map_err(|error| error.to_string())
}

pub async fn list_chat_messages(
    database_path: String,
    local_user_id: String,
    contact_user_id: String,
) -> Result<Vec<ChatMessageSummary>, String> {
    let sdk = HognetSdk::new();
    let identity = current_unlocked_identity()?;

    if identity.user_id.0 != local_user_id {
        return Err("identity mismatch".to_owned());
    }

    sdk.sync_mailbox_for_identity(&database_path, &identity, current_time_millis())
        .await
        .map_err(|error| error.to_string())?;

    sdk.list_chat_messages(&database_path, identity.user_id.0, contact_user_id)
        .await
        .map(|messages| messages.into_iter().map(chat_message_summary).collect())
        .map_err(|error| error.to_string())
}

pub async fn mark_conversation_read(
    database_path: String,
    local_user_id: String,
    contact_user_id: String,
    read_at_millis: i64,
) -> Result<(), String> {
    let identity = current_unlocked_identity()?;

    if identity.user_id.0 != local_user_id {
        return Err("identity mismatch".to_owned());
    }

    HognetSdk::new()
        .mark_conversation_read_for_identity(
            &database_path,
            &identity,
            contact_user_id,
            read_at_millis,
        )
        .await
        .map_err(|error| error.to_string())
}

pub async fn list_chat_messages_by_ids(
    database_path: String,
    local_user_id: String,
    contact_user_id: String,
    message_ids: Vec<String>,
) -> Result<Vec<ChatMessageSummary>, String> {
    let identity = current_unlocked_identity()?;

    if identity.user_id.0 != local_user_id {
        return Err("identity mismatch".to_owned());
    }

    HognetSdk::new()
        .list_chat_messages_by_ids(
            database_path,
            identity.user_id.0,
            contact_user_id,
            message_ids,
        )
        .await
        .map(|messages| messages.into_iter().map(chat_message_summary).collect())
        .map_err(|error| error.to_string())
}

pub async fn list_chat_message_page(
    database_path: String,
    local_user_id: String,
    contact_user_id: String,
    before: Option<ChatMessageCursor>,
    after: Option<ChatMessageCursor>,
    limit: u32,
    sync_mailbox: bool,
) -> Result<Vec<ChatMessageSummary>, String> {
    let sdk = HognetSdk::new();
    let identity = current_unlocked_identity()?;

    if identity.user_id.0 != local_user_id {
        return Err("identity mismatch".to_owned());
    }

    if sync_mailbox {
        sdk.sync_mailbox_for_identity(&database_path, &identity, current_time_millis())
            .await
            .map_err(|error| error.to_string())?;
    }

    sdk.list_chat_message_page(
        &database_path,
        identity.user_id.0,
        contact_user_id,
        before.map(chat_message_cursor),
        after.map(chat_message_cursor),
        limit,
    )
    .await
    .map(|messages| messages.into_iter().map(chat_message_summary).collect())
    .map_err(|error| error.to_string())
}

pub async fn list_chat_message_window(
    database_path: String,
    local_user_id: String,
    contact_user_id: String,
    around: ChatMessageCursor,
    before_limit: u32,
    after_limit: u32,
) -> Result<Vec<ChatMessageSummary>, String> {
    let identity = current_unlocked_identity()?;

    if identity.user_id.0 != local_user_id {
        return Err("identity mismatch".to_owned());
    }

    HognetSdk::new()
        .list_chat_message_window(
            database_path,
            identity.user_id.0,
            contact_user_id,
            chat_message_cursor(around),
            before_limit,
            after_limit,
        )
        .await
        .map(|messages| messages.into_iter().map(chat_message_summary).collect())
        .map_err(|error| error.to_string())
}

pub async fn list_chat_message_window_by_id(
    database_path: String,
    local_user_id: String,
    contact_user_id: String,
    message_id: String,
    before_limit: u32,
    after_limit: u32,
) -> Result<Vec<ChatMessageSummary>, String> {
    let identity = current_unlocked_identity()?;

    if identity.user_id.0 != local_user_id {
        return Err("identity mismatch".to_owned());
    }

    HognetSdk::new()
        .list_chat_message_window_by_id(
            database_path,
            identity.user_id.0,
            contact_user_id,
            message_id,
            before_limit,
            after_limit,
        )
        .await
        .map(|messages| messages.into_iter().map(chat_message_summary).collect())
        .map_err(|error| error.to_string())
}

pub async fn search_messages_in_conversation(
    database_path: String,
    local_user_id: String,
    contact_user_id: String,
    query: String,
    before: Option<ChatMessageCursor>,
    limit: u32,
) -> Result<Vec<ChatMessageSearchResult>, String> {
    let identity = current_unlocked_identity()?;

    if identity.user_id.0 != local_user_id {
        return Err("identity mismatch".to_owned());
    }

    HognetSdk::new()
        .search_messages_in_conversation(
            database_path,
            identity.user_id.0,
            contact_user_id,
            query,
            before.map(chat_message_cursor),
            limit,
        )
        .await
        .map(|results| {
            results
                .into_iter()
                .map(chat_message_search_result)
                .collect()
        })
        .map_err(|error| error.to_string())
}

pub async fn search_messages_across_conversations(
    database_path: String,
    local_user_id: String,
    query: String,
    before: Option<ChatMessageSearchCursor>,
    limit: u32,
) -> Result<Vec<ChatMessageSearchResult>, String> {
    let identity = current_unlocked_identity()?;

    if identity.user_id.0 != local_user_id {
        return Err("identity mismatch".to_owned());
    }

    HognetSdk::new()
        .search_messages_across_conversations(
            database_path,
            identity.user_id.0,
            query,
            before.map(chat_message_search_cursor),
            limit,
        )
        .await
        .map(|results| {
            results
                .into_iter()
                .map(chat_message_search_result)
                .collect()
        })
        .map_err(|error| error.to_string())
}

pub async fn list_auto_download_file_transfers(
    database_path: String,
    local_user_id: String,
    max_total_size: u64,
    voice_max_total_size: u64,
    video_note_max_total_size: u64,
    limit: u32,
) -> Result<Vec<FileTransferSummary>, String> {
    let identity = current_unlocked_identity()?;

    if identity.user_id.0 != local_user_id {
        return Err("identity mismatch".to_owned());
    }

    HognetSdk::new()
        .list_auto_download_file_transfers(
            database_path,
            identity.user_id.0,
            max_total_size,
            voice_max_total_size,
            video_note_max_total_size,
            limit,
        )
        .await
        .map(|transfers| transfers.into_iter().map(file_transfer_summary).collect())
        .map_err(|error| error.to_string())
}

pub async fn save_local_chat_message(
    database_path: String,
    sender_user_id: String,
    recipient_user_id: String,
    text: String,
    created_at_millis: i64,
    reply_to_message_id: Option<String>,
) -> Result<ChatMessageSummary, String> {
    let identity = current_unlocked_identity()?;

    if identity.user_id.0 != sender_user_id {
        return Err("identity mismatch".to_owned());
    }

    HognetSdk::new()
        .send_chat_message_for_identity(
            database_path,
            &identity,
            recipient_user_id,
            text,
            created_at_millis,
            reply_to_message_id,
        )
        .await
        .map(chat_message_summary)
        .map_err(|error| error.to_string())
}

pub async fn set_message_reaction(
    database_path: String,
    contact_user_id: String,
    target_message_id: String,
    reaction_key: String,
    reacted_at_millis: i64,
) -> Result<ChatMessageSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .set_message_reaction_for_identity(
            database_path,
            &identity,
            contact_user_id,
            target_message_id,
            reaction_key,
            reacted_at_millis,
        )
        .await
        .map(chat_message_summary)
        .map_err(|error| error.to_string())
}

pub async fn clear_message_reaction(
    database_path: String,
    contact_user_id: String,
    target_message_id: String,
    reacted_at_millis: i64,
) -> Result<ChatMessageSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .clear_message_reaction_for_identity(
            database_path,
            &identity,
            contact_user_id,
            target_message_id,
            reacted_at_millis,
        )
        .await
        .map(chat_message_summary)
        .map_err(|error| error.to_string())
}

pub async fn edit_chat_message_text(
    database_path: String,
    contact_user_id: String,
    target_message_id: String,
    text: String,
    edited_at_millis: i64,
) -> Result<ChatMessageSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .edit_chat_message_text_for_identity(
            database_path,
            &identity,
            contact_user_id,
            target_message_id,
            text,
            edited_at_millis,
        )
        .await
        .map(chat_message_summary)
        .map_err(|error| error.to_string())
}

pub async fn edit_file_offer_caption(
    database_path: String,
    contact_user_id: String,
    target_message_id: String,
    caption: Option<String>,
    edited_at_millis: i64,
) -> Result<ChatMessageSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .edit_file_offer_caption_for_identity(
            database_path,
            &identity,
            contact_user_id,
            target_message_id,
            caption,
            edited_at_millis,
        )
        .await
        .map(chat_message_summary)
        .map_err(|error| error.to_string())
}

pub async fn hide_chat_message(
    database_path: String,
    local_user_id: String,
    contact_user_id: String,
    target_message_id: String,
    hidden_at_millis: i64,
) -> Result<(), String> {
    let local_user_id = validated_unlocked_user_id(local_user_id)?;

    HognetSdk::new()
        .hide_chat_message_for_identity(
            database_path,
            local_user_id,
            contact_user_id,
            target_message_id,
            hidden_at_millis,
        )
        .await
        .map_err(|error| error.to_string())
}

pub async fn delete_chat_message_for_everyone(
    database_path: String,
    contact_user_id: String,
    target_message_id: String,
    deleted_at_millis: i64,
) -> Result<(), String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .delete_chat_message_for_everyone_for_identity(
            database_path,
            &identity,
            contact_user_id,
            target_message_id,
            deleted_at_millis,
        )
        .await
        .map_err(|error| error.to_string())
}

pub async fn find_last_editable_sent_message(
    database_path: String,
    local_user_id: String,
    contact_user_id: String,
) -> Result<Option<ChatMessageSummary>, String> {
    let local_user_id = validated_unlocked_user_id(local_user_id)?;

    HognetSdk::new()
        .find_last_editable_sent_message_for_identity(database_path, local_user_id, contact_user_id)
        .await
        .map(|message| message.map(chat_message_summary))
        .map_err(|error| error.to_string())
}

pub async fn retry_chat_message(
    database_path: String,
    message_id: String,
    now_millis: i64,
) -> Result<ChatMessageSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .retry_chat_message_for_identity(database_path, &identity, message_id, now_millis)
        .await
        .map(chat_message_summary)
        .map_err(|error| error.to_string())
}

pub async fn forward_chat_message(
    database_path: String,
    source_contact_user_id: String,
    target_contact_user_id: String,
    source_message_id: String,
    created_at_millis: i64,
) -> Result<ChatMessageSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .forward_chat_message_for_identity(
            database_path,
            &identity,
            source_contact_user_id,
            target_contact_user_id,
            source_message_id,
            created_at_millis,
        )
        .await
        .map(chat_message_summary)
        .map_err(|error| error.to_string())
}

pub async fn create_file_offer(
    database_path: String,
    recipient_user_id: String,
    files: Vec<FileTransferInput>,
    created_at_millis: i64,
    upload_expires_at_millis: i64,
    caption: Option<String>,
    reply_to_message_id: Option<String>,
) -> Result<FileTransferSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .create_file_offer_for_identity(
            database_path,
            &identity,
            hognet_sdk::CreateFileOfferRequest {
                recipient_user_id,
                files: files
                    .into_iter()
                    .map(|file| hognet_sdk::FileTransferInput {
                        path: file.path,
                        file_name: file.file_name,
                        mime_type: file.mime_type,
                        presentation: file.presentation,
                        video_note_thumbnail: file.video_note_thumbnail.map(|thumbnail| {
                            hognet_sdk::FileTransferThumbnailInput {
                                mime_type: thumbnail.mime_type,
                                width: thumbnail.width,
                                height: thumbnail.height,
                                bytes: thumbnail.bytes,
                            }
                        }),
                        video_note: file.video_note.map(|video_note| {
                            hognet_sdk::VideoNoteMessageMetadata {
                                duration_millis: video_note.duration_millis,
                                width: video_note.width,
                                height: video_note.height,
                            }
                        }),
                        voice: file.voice.map(|voice| hognet_sdk::VoiceMessageMetadata {
                            duration_millis: voice.duration_millis,
                            waveform: voice.waveform,
                        }),
                    })
                    .collect(),
                created_at_millis,
                upload_expires_at_millis,
                caption,
                reply_to_message_id,
            },
        )
        .await
        .map(file_transfer_summary)
        .map_err(|error| error.to_string())
}

pub async fn forward_file_offer(
    database_path: String,
    source_contact_user_id: String,
    target_contact_user_id: String,
    source_message_id: String,
    created_at_millis: i64,
    upload_expires_at_millis: i64,
) -> Result<FileTransferSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .forward_file_offer_for_identity(
            database_path,
            &identity,
            source_contact_user_id,
            target_contact_user_id,
            source_message_id,
            created_at_millis,
            upload_expires_at_millis,
        )
        .await
        .map(file_transfer_summary)
        .map_err(|error| error.to_string())
}

pub async fn upload_file_transfer(
    database_path: String,
    transfer_id: String,
    now_millis: i64,
) -> Result<FileTransferSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .upload_file_transfer_for_identity(database_path, &identity, transfer_id, now_millis)
        .await
        .map(file_transfer_summary)
        .map_err(|error| error.to_string())
}

pub async fn upload_file_transfer_with_progress(
    database_path: String,
    transfer_id: String,
    now_millis: i64,
    progress: StreamSink<FileUploadProgress>,
) {
    let identity = match current_unlocked_identity() {
        Ok(identity) => identity,
        Err(error) => {
            emit_upload_event(
                &progress,
                FileUploadProgress {
                    transfer_id: transfer_id.clone(),
                    file_id: None,
                    file_name: None,
                    uploaded_bytes: 0,
                    total_bytes: 0,
                    status: "failed".to_owned(),
                    error: Some(error),
                },
            );
            return;
        }
    };

    let cancel_token = hognet_sdk::FileUploadCancelToken::new();
    active_file_uploads()
        .lock()
        .expect("upload registry mutex poisoned")
        .insert(transfer_id.clone(), cancel_token.clone());

    let progress_sink = progress.clone();
    let result = HognetSdk::new()
        .upload_file_transfer_for_identity_with_progress(
            database_path,
            &identity,
            transfer_id.clone(),
            now_millis,
            hognet_sdk::FileUploadOptions::new(
                cancel_token,
                move |event: hognet_sdk::FileUploadProgress| {
                    emit_upload_event(
                        &progress_sink,
                        FileUploadProgress {
                            transfer_id: event.transfer_id,
                            file_id: Some(event.file_id),
                            file_name: Some(event.file_name),
                            uploaded_bytes: event.uploaded_bytes,
                            total_bytes: event.total_bytes,
                            status: "uploading".to_owned(),
                            error: None,
                        },
                    );
                },
            ),
        )
        .await;

    active_file_uploads()
        .lock()
        .expect("upload registry mutex poisoned")
        .remove(&transfer_id);

    match result {
        Ok(transfer) => emit_upload_event(
            &progress,
            FileUploadProgress {
                transfer_id: transfer.transfer_id,
                file_id: None,
                file_name: None,
                uploaded_bytes: transfer.total_size,
                total_bytes: transfer.total_size,
                status: "completed".to_owned(),
                error: None,
            },
        ),
        Err(hognet_sdk::HognetSdkError::FileTransferCanceled) => emit_upload_event(
            &progress,
            FileUploadProgress {
                transfer_id: transfer_id.clone(),
                file_id: None,
                file_name: None,
                uploaded_bytes: 0,
                total_bytes: 0,
                status: "canceled".to_owned(),
                error: None,
            },
        ),
        Err(error) => emit_upload_event(
            &progress,
            FileUploadProgress {
                transfer_id: transfer_id.clone(),
                file_id: None,
                file_name: None,
                uploaded_bytes: 0,
                total_bytes: 0,
                status: "failed".to_owned(),
                error: Some(error.to_string()),
            },
        ),
    }
}

pub fn cancel_file_transfer_upload(transfer_id: String) {
    if let Some(cancel_token) = active_file_uploads()
        .lock()
        .expect("upload registry mutex poisoned")
        .get(&transfer_id)
    {
        cancel_token.cancel();
    }
}

pub async fn download_file_transfer(
    database_path: String,
    transfer_id: String,
    output_dir: String,
    now_millis: i64,
) -> Result<FileTransferSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .download_file_transfer_for_identity(
            database_path,
            &identity,
            transfer_id,
            output_dir,
            now_millis,
        )
        .await
        .map(file_transfer_summary)
        .map_err(|error| error.to_string())
}

pub async fn download_file_transfer_with_progress(
    database_path: String,
    transfer_id: String,
    output_dir: String,
    now_millis: i64,
    progress: StreamSink<FileDownloadProgress>,
) {
    let identity = match current_unlocked_identity() {
        Ok(identity) => identity,
        Err(error) => {
            emit_download_event(
                &progress,
                FileDownloadProgress {
                    transfer_id: transfer_id.clone(),
                    file_id: None,
                    file_name: None,
                    downloaded_bytes: 0,
                    total_bytes: 0,
                    status: "failed".to_owned(),
                    error: Some(error),
                },
            );
            return;
        }
    };

    let cancel_token = hognet_sdk::FileDownloadCancelToken::new();
    active_file_downloads()
        .lock()
        .expect("download registry mutex poisoned")
        .insert(transfer_id.clone(), cancel_token.clone());

    let progress_sink = progress.clone();
    let result = HognetSdk::new()
        .download_file_transfer_for_identity_with_progress(
            database_path,
            &identity,
            transfer_id.clone(),
            output_dir,
            now_millis,
            hognet_sdk::FileDownloadOptions::new(
                cancel_token,
                move |event: hognet_sdk::FileDownloadProgress| {
                    emit_download_event(
                        &progress_sink,
                        FileDownloadProgress {
                            transfer_id: event.transfer_id,
                            file_id: Some(event.file_id),
                            file_name: Some(event.file_name),
                            downloaded_bytes: event.downloaded_bytes,
                            total_bytes: event.total_bytes,
                            status: "downloading".to_owned(),
                            error: None,
                        },
                    );
                },
            ),
        )
        .await;

    active_file_downloads()
        .lock()
        .expect("download registry mutex poisoned")
        .remove(&transfer_id);

    match result {
        Ok(transfer) => emit_download_event(
            &progress,
            FileDownloadProgress {
                transfer_id: transfer.transfer_id,
                file_id: None,
                file_name: None,
                downloaded_bytes: transfer.total_size,
                total_bytes: transfer.total_size,
                status: "completed".to_owned(),
                error: None,
            },
        ),
        Err(hognet_sdk::HognetSdkError::FileTransferCanceled) => emit_download_event(
            &progress,
            FileDownloadProgress {
                transfer_id: transfer_id.clone(),
                file_id: None,
                file_name: None,
                downloaded_bytes: 0,
                total_bytes: 0,
                status: "canceled".to_owned(),
                error: None,
            },
        ),
        Err(error) => emit_download_event(
            &progress,
            FileDownloadProgress {
                transfer_id: transfer_id.clone(),
                file_id: None,
                file_name: None,
                downloaded_bytes: 0,
                total_bytes: 0,
                status: "failed".to_owned(),
                error: Some(error.to_string()),
            },
        ),
    }
}

pub fn cancel_file_transfer_download(transfer_id: String) {
    if let Some(cancel_token) = active_file_downloads()
        .lock()
        .expect("download registry mutex poisoned")
        .get(&transfer_id)
    {
        cancel_token.cancel();
    }
}

pub async fn get_file_transfer(
    database_path: String,
    transfer_id: String,
) -> Result<FileTransferSummary, String> {
    HognetSdk::new()
        .get_file_transfer(database_path, transfer_id)
        .await
        .map(file_transfer_summary)
        .map_err(|error| error.to_string())
}

pub async fn watch_mailbox_stream(
    database_path: String,
    stream_id: String,
    events: StreamSink<MailboxStreamEvent>,
) -> Result<(), String> {
    let identity = current_unlocked_identity()?;
    let cancel_token = hognet_sdk::MailboxStreamCancelToken::new();

    active_mailbox_streams()
        .lock()
        .expect("mailbox stream registry mutex poisoned")
        .insert(stream_id.clone(), cancel_token.clone());

    let result = HognetSdk::new()
        .watch_mailbox_stream_for_identity(database_path, &identity, cancel_token, move |update| {
            emit_mailbox_stream_event(
                &events,
                MailboxStreamEvent {
                    kind: update.kind,
                    active_stream_count: update.active_stream_count,
                    total_endpoint_count: update.total_endpoint_count,
                    all_endpoints_streaming: update.all_endpoints_streaming,
                    endpoint: update.endpoint,
                    message_id: update.message_id,
                    received_at_millis: update.received_at_millis,
                },
            );
        })
        .await
        .map_err(|error| error.to_string());

    active_mailbox_streams()
        .lock()
        .expect("mailbox stream registry mutex poisoned")
        .remove(&stream_id);

    result
}

pub fn cancel_mailbox_stream(stream_id: String) {
    if let Some(cancel_token) = active_mailbox_streams()
        .lock()
        .expect("mailbox stream registry mutex poisoned")
        .remove(&stream_id)
    {
        cancel_token.cancel();
    }
}

pub async fn sync_mailbox(
    database_path: String,
    now_millis: i64,
) -> Result<MailboxSyncSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .sync_mailbox_for_identity(database_path, &identity, now_millis)
        .await
        .map(|summary| MailboxSyncSummary {
            received_messages: summary.received_messages,
            join_acks: summary.join_acks,
            acknowledged_messages: summary.acknowledged_messages,
            call_signal_applications: summary
                .call_signal_applications
                .into_iter()
                .map(call_signal_apply_summary)
                .collect(),
        })
        .map_err(|error| error.to_string())
}

pub async fn start_voice_call(
    database_path: String,
    contact_user_id: String,
    now_millis: i64,
) -> Result<CallSessionSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .start_voice_call_for_identity(database_path, &identity, contact_user_id, now_millis)
        .await
        .map(call_session_summary)
        .map_err(|error| error.to_string())
}

pub async fn accept_call(
    database_path: String,
    call_id: String,
    now_millis: i64,
) -> Result<CallSessionSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .accept_call_for_identity(database_path, &identity, call_id, now_millis)
        .await
        .map(call_session_summary)
        .map_err(|error| error.to_string())
}

pub async fn decline_call(
    database_path: String,
    call_id: String,
    now_millis: i64,
    reason: Option<String>,
) -> Result<CallSessionSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .decline_call_for_identity(
            database_path,
            &identity,
            call_id,
            call_end_reason_from_string(reason),
            now_millis,
        )
        .await
        .map(call_session_summary)
        .map_err(|error| error.to_string())
}

pub async fn hang_up_call(
    database_path: String,
    call_id: String,
    now_millis: i64,
) -> Result<CallSessionSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .hang_up_call_for_identity(database_path, &identity, call_id, now_millis)
        .await
        .map(call_session_summary)
        .map_err(|error| error.to_string())
}

pub async fn list_call_history(
    database_path: String,
    contact_user_id: String,
    limit: u32,
) -> Result<Vec<CallSessionSummary>, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .list_call_history_for_identity(database_path, &identity, contact_user_id, limit)
        .await
        .map(|sessions| sessions.into_iter().map(call_session_summary).collect())
        .map_err(|error| error.to_string())
}

pub async fn fetch_call_relay_credentials(
    database_path: String,
    call_id: String,
    now_millis: i64,
) -> Result<CallRelayCredentialsSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .fetch_call_relay_credentials_for_identity(database_path, &identity, call_id, now_millis)
        .await
        .map(call_relay_credentials_summary)
        .map_err(|error| error.to_string())
}

pub async fn apply_call_signal_message(
    database_path: String,
    message_id: String,
    now_millis: i64,
) -> Result<CallSignalApplySummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .apply_call_signal_message_for_identity(database_path, &identity, message_id, now_millis)
        .await
        .map(call_signal_apply_summary)
        .map_err(|error| error.to_string())
}

pub async fn send_call_offer(
    database_path: String,
    call_id: String,
    sdp: String,
    revision: u64,
    now_millis: i64,
) -> Result<(), String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .send_call_offer_for_identity(database_path, &identity, call_id, sdp, revision, now_millis)
        .await
        .map_err(|error| error.to_string())
}

pub async fn send_call_answer(
    database_path: String,
    call_id: String,
    sdp: String,
    revision: u64,
    now_millis: i64,
) -> Result<(), String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .send_call_answer_for_identity(database_path, &identity, call_id, sdp, revision, now_millis)
        .await
        .map_err(|error| error.to_string())
}

pub async fn send_call_ice_candidate(
    database_path: String,
    call_id: String,
    candidate: String,
    sdp_mid: Option<String>,
    sdp_mline_index: Option<u16>,
    revision: u64,
    now_millis: i64,
) -> Result<(), String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .send_call_ice_candidate_for_identity(
            database_path,
            &identity,
            call_id,
            candidate,
            sdp_mid,
            sdp_mline_index,
            revision,
            now_millis,
        )
        .await
        .map_err(|error| error.to_string())
}

pub async fn send_presence_update(
    database_path: String,
    contact_user_id: String,
    last_seen_at_millis: i64,
    online_until_millis: i64,
    now_millis: i64,
) -> Result<(), String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .send_presence_update_for_identity(
            database_path,
            &identity,
            contact_user_id,
            Some(last_seen_at_millis),
            Some(online_until_millis),
            now_millis,
        )
        .await
        .map_err(|error| error.to_string())
}

pub async fn preview_contact_code(
    database_path: String,
    code: String,
    now_millis: i64,
) -> Result<ContactCodePreview, String> {
    HognetSdk::new()
        .preview_contact_code(database_path, code, now_millis)
        .await
        .map(|preview| ContactCodePreview {
            code_kind: preview.code_kind,
            user_id: preview.user_id,
            display_name: preview.display_name,
            introducer_display_name: preview.introducer_display_name,
            relay_count: preview.relay_count,
            already_contact: preview.already_contact,
        })
        .map_err(|error| error.to_string())
}

pub async fn add_contact_code(
    database_path: String,
    code: String,
    imported_at_millis: i64,
) -> Result<ContactSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .add_contact_code_for_identity(database_path, &identity, code, imported_at_millis)
        .await
        .map(contact_summary)
        .map_err(|error| error.to_string())
}

pub async fn create_contact_share(
    database_path: String,
    contact_user_id: String,
    created_at_millis: i64,
    expires_at_millis: i64,
) -> Result<String, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .create_contact_share_for_identity(
            database_path,
            &identity,
            contact_user_id,
            created_at_millis,
            expires_at_millis,
        )
        .await
        .map_err(|error| error.to_string())
}

pub async fn add_relay(
    database_path: String,
    endpoint: String,
    now_millis: i64,
) -> Result<RelaySummary, String> {
    HognetSdk::new()
        .add_relay(database_path, endpoint, now_millis)
        .await
        .map(relay_summary)
        .map_err(|error| error.to_string())
}

pub async fn add_node(
    database_path: String,
    endpoint: String,
    now_millis: i64,
) -> Result<NodeSummary, String> {
    let sdk = HognetSdk::new();
    let relay = sdk
        .add_relay(&database_path, &endpoint, now_millis)
        .await
        .map_err(|error| error.to_string())?;
    let nodes = sdk
        .list_nodes(&database_path, now_millis)
        .await
        .map_err(|error| error.to_string())?;

    nodes
        .into_iter()
        .find(|node| {
            node.endpoints
                .iter()
                .any(|node_endpoint| node_endpoint.address == endpoint)
        })
        .map(node_summary)
        .or_else(|| Some(node_summary_from_relay(relay, now_millis)))
        .ok_or_else(|| "node was not added".to_owned())
}

pub async fn remove_node(database_path: String, node_id: String) -> Result<(), String> {
    HognetSdk::new()
        .remove_node(database_path, node_id)
        .await
        .map_err(|error| error.to_string())
}

pub async fn check_relay_status(
    endpoint: String,
    now_millis: i64,
) -> Result<RelayStatusSummary, String> {
    HognetSdk::new()
        .check_relay_status(endpoint, now_millis)
        .await
        .map(|summary| RelayStatusSummary {
            status: summary.status,
        })
        .map_err(|error| error.to_string())
}

pub async fn check_node_status(
    endpoint: String,
    now_millis: i64,
) -> Result<NodeStatusSummary, String> {
    HognetSdk::new()
        .check_relay_status(endpoint, now_millis)
        .await
        .map(|summary| NodeStatusSummary {
            status: summary.status,
        })
        .map_err(|error| error.to_string())
}

pub async fn refresh_relays(
    database_path: String,
    now_millis: i64,
) -> Result<RelayRefreshSummary, String> {
    HognetSdk::new()
        .refresh_relays(database_path, now_millis)
        .await
        .map(|summary| RelayRefreshSummary {
            refreshed_count: summary.refreshed_count,
            failed_count: summary.failed_count,
        })
        .map_err(|error| error.to_string())
}

pub async fn refresh_nodes(
    database_path: String,
    now_millis: i64,
) -> Result<NodeRefreshSummary, String> {
    HognetSdk::new()
        .refresh_relays(database_path, now_millis)
        .await
        .map(|summary| NodeRefreshSummary {
            refreshed_count: summary.refreshed_count,
            failed_count: summary.failed_count,
        })
        .map_err(|error| error.to_string())
}

pub async fn network_state(
    database_path: String,
    now_millis: i64,
) -> Result<NetworkStateSummary, String> {
    let sdk = HognetSdk::new();
    let nodes = sdk
        .list_nodes(&database_path, now_millis)
        .await
        .map_err(|error| error.to_string())?;

    if nodes.iter().any(|node| !node.endpoints.is_empty()) {
        return Ok(NetworkStateSummary {
            state: "connected".to_owned(),
        });
    }

    let relays = sdk
        .list_relays(database_path)
        .await
        .map_err(|error| error.to_string())?;

    Ok(NetworkStateSummary {
        state: if relays.iter().any(|relay| !relay.endpoints.is_empty()) {
            "recovering"
        } else {
            "no_available_path"
        }
        .to_owned(),
    })
}

pub async fn resolve_routes(
    database_path: String,
    target_user_id: String,
    purpose: String,
    now_millis: i64,
) -> Result<Vec<String>, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .resolve_routes(
            database_path,
            &identity,
            target_user_id,
            purpose,
            now_millis,
        )
        .await
        .map(|routes| {
            routes
                .into_iter()
                .flat_map(|route| route.endpoints.into_iter().map(|endpoint| endpoint.address))
                .collect()
        })
        .map_err(|error| error.to_string())
}

pub async fn create_identity(
    database_path: String,
    display_name: String,
    passphrase: String,
    created_at_millis: i64,
) -> Result<IdentitySummary, String> {
    let sdk = HognetSdk::new();
    let identity = sdk
        .create_identity(
            &database_path,
            display_name,
            passphrase.clone(),
            created_at_millis,
        )
        .await
        .map_err(|error| error.to_string())?;
    let unlocked_identity = sdk
        .load_identity(&database_path, passphrase)
        .await
        .map_err(|error| error.to_string())?;

    set_unlocked_identity(unlocked_identity);

    Ok(identity_summary(identity))
}

pub async fn unlock_identity(
    database_path: String,
    passphrase: String,
) -> Result<IdentitySummary, String> {
    let sdk = HognetSdk::new();
    let identity = sdk
        .unlock_identity(&database_path, passphrase.clone())
        .await
        .map_err(|error| error.to_string())?;
    let unlocked_identity = sdk
        .load_identity(database_path, passphrase)
        .await
        .map_err(|error| error.to_string())?;

    set_unlocked_identity(unlocked_identity);

    Ok(identity_summary(identity))
}

pub async fn export_identity(database_path: String, passphrase: String) -> Result<String, String> {
    HognetSdk::new()
        .export_identity(database_path, passphrase)
        .await
        .map_err(|error| error.to_string())
}

pub async fn export_backup(
    database_path: String,
    passphrase: String,
    options: BackupExportOptions,
    created_at_millis: i64,
) -> Result<BackupExportSummary, String> {
    let summary = HognetSdk::new()
        .export_backup(
            database_path,
            passphrase,
            hognet_sdk::BackupExportOptions {
                include_messages: options.include_messages,
                include_media: options.include_media,
                media_base_directory: options.media_base_directory,
            },
            created_at_millis,
        )
        .await
        .map_err(|error| error.to_string())?;

    Ok(BackupExportSummary {
        bytes: summary.bytes,
        size_bytes: summary.size_bytes,
        includes_messages: summary.includes_messages,
        includes_media: summary.includes_media,
    })
}

pub async fn inspect_backup(
    backup_bytes: Vec<u8>,
    passphrase: String,
) -> Result<BackupSummary, String> {
    let summary = HognetSdk::new()
        .inspect_backup(backup_bytes, passphrase)
        .await
        .map_err(|error| error.to_string())?;

    Ok(BackupSummary {
        user_id: summary.user_id,
        display_name: summary.display_name,
        created_at_millis: summary.created_at_millis,
        includes_messages: summary.includes_messages,
        includes_media: summary.includes_media,
    })
}

pub async fn import_backup(
    database_path: String,
    backup_bytes: Vec<u8>,
    passphrase: String,
    imported_at_millis: i64,
    media_restore_directory: Option<String>,
) -> Result<BackupImportSummary, String> {
    let sdk = HognetSdk::new();
    let summary = sdk
        .import_backup(
            &database_path,
            backup_bytes,
            passphrase.clone(),
            imported_at_millis,
            media_restore_directory,
        )
        .await
        .map_err(|error| error.to_string())?;
    let unlocked_identity = sdk
        .load_identity(&database_path, passphrase)
        .await
        .map_err(|error| error.to_string())?;

    set_unlocked_identity(unlocked_identity);

    Ok(BackupImportSummary {
        user_id: summary.user_id,
        display_name: summary.display_name,
        contacts_count: summary.contacts_count,
        relays_count: summary.relays_count,
        nodes_count: summary.nodes_count,
        messages_count: summary.messages_count,
        media_files_count: summary.media_files_count,
    })
}

pub async fn import_identity(
    database_path: String,
    bundle_json: String,
    passphrase: String,
    imported_at_millis: i64,
) -> Result<IdentitySummary, String> {
    let sdk = HognetSdk::new();
    let identity = sdk
        .import_identity(
            &database_path,
            bundle_json,
            passphrase.clone(),
            imported_at_millis,
        )
        .await
        .map_err(|error| error.to_string())?;
    let unlocked_identity = sdk
        .load_identity(&database_path, passphrase)
        .await
        .map_err(|error| error.to_string())?;

    set_unlocked_identity(unlocked_identity);

    Ok(identity_summary(identity))
}

pub async fn rename_identity(
    database_path: String,
    passphrase: String,
    display_name: String,
    updated_at_millis: i64,
) -> Result<IdentitySummary, String> {
    let sdk = HognetSdk::new();
    let identity = sdk
        .rename_identity(
            &database_path,
            passphrase.clone(),
            display_name,
            updated_at_millis,
        )
        .await
        .map_err(|error| error.to_string())?;
    let unlocked_identity = sdk
        .load_identity(&database_path, passphrase)
        .await
        .map_err(|error| error.to_string())?;

    set_unlocked_identity(unlocked_identity);

    Ok(identity_summary(identity))
}

pub async fn update_avatar(
    database_path: String,
    bytes: Vec<u8>,
    mime_type: String,
    width: u16,
    height: u16,
    now_millis: i64,
) -> Result<IdentitySummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .update_avatar_for_identity(
            database_path,
            &identity,
            hognet_sdk::profile::AvatarInput {
                mime_type,
                bytes,
                width,
                height,
            },
            now_millis,
        )
        .await
        .map(identity_summary)
        .map_err(|error| error.to_string())
}

pub async fn remove_avatar(
    database_path: String,
    now_millis: i64,
) -> Result<IdentitySummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .remove_avatar_for_identity(database_path, &identity, now_millis)
        .await
        .map(identity_summary)
        .map_err(|error| error.to_string())
}

pub async fn accept_invite(
    database_path: String,
    invite_code: String,
    imported_at_millis: i64,
) -> Result<InviteSummary, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .accept_invite_for_identity(database_path, &identity, invite_code, imported_at_millis)
        .await
        .map(|invite| InviteSummary {
            inviter_user_id: invite.inviter_user_id,
            relay_count: invite.relay_count,
        })
        .map_err(|error| error.to_string())
}

pub async fn create_invite(
    database_path: String,
    created_at_millis: i64,
    expires_at_millis: i64,
) -> Result<String, String> {
    let identity = current_unlocked_identity()?;

    HognetSdk::new()
        .create_invite_for_identity(
            database_path,
            &identity,
            created_at_millis,
            expires_at_millis,
        )
        .await
        .map_err(|error| error.to_string())
}

pub async fn reset_identity(database_path: String) -> Result<(), String> {
    let result = HognetSdk::new()
        .reset_identity(database_path)
        .await
        .map_err(|error| error.to_string());

    clear_unlocked_identity();

    result
}

fn identity_summary(identity: hognet_sdk::IdentitySummary) -> IdentitySummary {
    IdentitySummary {
        user_id: identity.user_id,
        display_name: identity.display_name,
        public_key: identity.public_key,
        device_count: identity.device_count,
        avatar_hash: identity.avatar_hash,
        avatar_mime_type: identity.avatar_mime_type,
        avatar_bytes: identity.avatar_bytes,
    }
}

fn relay_summary(relay: hognet_sdk::RelaySummary) -> RelaySummary {
    RelaySummary {
        relay_id: relay.relay_id,
        endpoint_count: relay.endpoint_count,
        endpoints: relay.endpoints,
        capabilities: relay.capabilities,
        expires_at_millis: relay.expires_at_millis,
    }
}

fn node_summary(node: hognet_sdk::NodeSummary) -> NodeSummary {
    let status = node_status_from_reachability(&node.score.reachability);

    NodeSummary {
        node_id: node.node_id,
        endpoint_count: node.endpoint_count,
        endpoints: node
            .endpoints
            .into_iter()
            .map(node_endpoint_summary)
            .collect(),
        capabilities: node.capabilities,
        issued_at_millis: node.issued_at_millis,
        expires_at_millis: node.expires_at_millis,
        sources: node.sources,
        status,
    }
}

fn node_endpoint_summary(endpoint: hognet_sdk::NodeEndpointSummary) -> NodeEndpointSummary {
    NodeEndpointSummary {
        endpoint_id: endpoint.endpoint_id,
        transport: endpoint.transport,
        address: endpoint.address,
        priority: endpoint.priority,
        declared_cost: endpoint.declared_cost,
        score: node_status_from_reachability(&endpoint.score.reachability),
        last_effective_cost: endpoint.last_effective_cost,
    }
}

fn node_summary_from_relay(relay: hognet_sdk::RelaySummary, now_millis: i64) -> NodeSummary {
    NodeSummary {
        node_id: relay.relay_id,
        endpoint_count: relay.endpoint_count,
        endpoints: relay
            .endpoints
            .into_iter()
            .enumerate()
            .map(|(index, address)| NodeEndpointSummary {
                endpoint_id: format!("endpoint:{index}"),
                transport: transport_from_address(&address),
                address,
                priority: 0,
                declared_cost: 20,
                score: NodeStatusSummary {
                    status: "unknown".to_owned(),
                },
                last_effective_cost: None,
            })
            .collect(),
        capabilities: relay.capabilities,
        issued_at_millis: now_millis,
        expires_at_millis: relay.expires_at_millis,
        sources: vec!["compatibility".to_owned()],
        status: NodeStatusSummary {
            status: "unknown".to_owned(),
        },
    }
}

fn node_status_from_reachability(reachability: &str) -> NodeStatusSummary {
    NodeStatusSummary {
        status: match reachability {
            "reachable" => "online",
            "unreachable" => "offline",
            other => other,
        }
        .to_owned(),
    }
}

fn transport_from_address(address: &str) -> String {
    address
        .split_once("://")
        .map(|(transport, _)| transport.to_owned())
        .unwrap_or_else(|| "unknown".to_owned())
}

fn contact_summary(contact: hognet_sdk::ContactSummary) -> ContactSummary {
    ContactSummary {
        user_id: contact.user_id,
        display_name: contact.display_name,
        public_key: contact.public_key,
        encryption_public_key: contact.encryption_public_key,
        avatar_hash: contact.avatar_hash,
        avatar_mime_type: contact.avatar_mime_type,
        avatar_bytes: contact.avatar_bytes,
        last_seen_at_millis: contact.last_seen_at_millis,
        online_until_millis: contact.online_until_millis,
        unread_count: contact.unread_count,
        last_message_text: contact.last_message_text,
        last_message_at_millis: contact.last_message_at_millis,
        last_message_id: contact.last_message_id,
        last_message_is_outgoing: contact.last_message_is_outgoing,
    }
}

fn chat_message_summary(message: hognet_sdk::ChatMessageSummary) -> ChatMessageSummary {
    ChatMessageSummary {
        message_id: message.message_id,
        sender_user_id: message.sender_user_id,
        recipient_user_id: message.recipient_user_id,
        text: message.text,
        created_at_millis: message.created_at_millis,
        edited_at_millis: message.edited_at_millis,
        is_outgoing: message.is_outgoing,
        is_edited: message.is_edited,
        is_pending_delete: message.is_pending_delete,
        delivery_status: message.delivery_status,
        file_transfer: message.file_transfer.map(file_transfer_summary),
        reply: message.reply.map(chat_reply_summary),
        forwarded: message.forwarded.map(chat_forward_summary),
        reactions: message
            .reactions
            .into_iter()
            .map(chat_reaction_summary)
            .collect(),
    }
}

fn chat_reply_summary(reply: hognet_sdk::ChatReplySummary) -> ChatReplySummary {
    ChatReplySummary {
        message_id: reply.message_id,
        author_user_id: reply.author_user_id,
        preview_text: reply.preview_text,
        file_name: reply.file_name,
    }
}

fn chat_forward_summary(forwarded: hognet_sdk::ChatForwardSummary) -> ChatForwardSummary {
    ChatForwardSummary {
        source_message_id: forwarded.source_message_id,
        source_author_user_id: forwarded.source_author_user_id,
        source_author_name: forwarded.source_author_name,
        original_sent_at_millis: forwarded.original_sent_at_millis,
    }
}

fn chat_reaction_summary(reaction: hognet_sdk::ChatReactionSummary) -> ChatReactionSummary {
    ChatReactionSummary {
        reaction_key: reaction.reaction_key,
        emoji: reaction.emoji,
        count: reaction.count,
        reacted_by_me: reaction.reacted_by_me,
        user_ids: reaction.user_ids,
    }
}

fn call_session_summary(session: hognet_sdk::CallSessionSummary) -> CallSessionSummary {
    CallSessionSummary {
        call_id: session.call_id,
        contact_user_id: session.contact_user_id,
        direction: session.direction,
        media_kind: session.media_kind,
        status: session.status,
        started_at_millis: session.started_at_millis,
        answered_at_millis: session.answered_at_millis,
        ended_at_millis: session.ended_at_millis,
        end_reason: session.end_reason,
        selected_candidate_type: session.selected_candidate_type,
        used_relay_node_id: session.used_relay_node_id,
        used_turn_transport: session.used_turn_transport,
        setup_time_ms: session.setup_time_ms,
        ice_connected_time_ms: session.ice_connected_time_ms,
        packet_loss_ppm: session.packet_loss_ppm,
        rtt_ms: session.rtt_ms,
        jitter_ms: session.jitter_ms,
    }
}

fn call_relay_credentials_summary(
    credentials: hognet_sdk::CallRelayCredentialsSummary,
) -> CallRelayCredentialsSummary {
    CallRelayCredentialsSummary {
        node_id: credentials.node_id,
        ice_servers: credentials
            .ice_servers
            .into_iter()
            .map(ice_server_summary)
            .collect(),
        realm: credentials.realm,
        expires_at_millis: credentials.expires_at_millis,
    }
}

fn ice_server_summary(server: hognet_sdk::IceServerSummary) -> IceServerSummary {
    IceServerSummary {
        urls: server.urls,
        username: server.username,
        credential: server.credential,
    }
}

fn call_signal_apply_summary(
    summary: hognet_sdk::CallSignalApplySummary,
) -> CallSignalApplySummary {
    let (call_id, status) = summary
        .session
        .map(|session| (Some(session.call_id), session.status))
        .unwrap_or_else(|| {
            (
                None,
                if summary.buffered {
                    "buffered".to_owned()
                } else {
                    "ignored".to_owned()
                },
            )
        });

    CallSignalApplySummary {
        call_id,
        status,
        changed: summary.changed,
        buffered: summary.buffered,
        applied_buffered_events: summary.applied_buffered_events,
        ignored_reason: summary.ignored_reason,
        signals: summary
            .signals
            .into_iter()
            .map(applied_call_signal_summary)
            .collect(),
    }
}

fn applied_call_signal_summary(
    signal: hognet_sdk::AppliedCallSignalSummary,
) -> AppliedCallSignalSummary {
    AppliedCallSignalSummary {
        kind: signal.kind,
        call_id: signal.call_id,
        contact_user_id: signal.contact_user_id,
        media_kind: signal.media_kind,
        started_at_millis: signal.started_at_millis,
        sdp: signal.sdp,
        candidate: signal.candidate,
        sdp_mid: signal.sdp_mid,
        sdp_mline_index: signal.sdp_mline_index,
        revision: signal.revision,
    }
}

fn call_end_reason_from_string(reason: Option<String>) -> Option<hognet_protocol::CallEndReason> {
    match reason.as_deref() {
        Some("busy") => Some(hognet_protocol::CallEndReason::Busy),
        Some("unsupported" | "unsupported_media_kind") => {
            Some(hognet_protocol::CallEndReason::Unsupported)
        }
        Some("timeout") => Some(hognet_protocol::CallEndReason::Timeout),
        Some("failed") => Some(hognet_protocol::CallEndReason::Failed),
        _ => None,
    }
}

fn chat_message_cursor(cursor: ChatMessageCursor) -> hognet_sdk::ChatMessageCursor {
    hognet_sdk::ChatMessageCursor {
        created_at_millis: cursor.created_at_millis,
        message_id: cursor.message_id,
    }
}

fn chat_message_search_cursor(
    cursor: ChatMessageSearchCursor,
) -> hognet_sdk::ChatMessageSearchCursor {
    hognet_sdk::ChatMessageSearchCursor {
        created_at_millis: cursor.created_at_millis,
        contact_user_id: cursor.contact_user_id,
        message_id: cursor.message_id,
    }
}

fn chat_message_search_result(
    result: hognet_sdk::ChatMessageSearchResult,
) -> ChatMessageSearchResult {
    ChatMessageSearchResult {
        message_id: result.message_id,
        contact_user_id: result.contact_user_id,
        sender_user_id: result.sender_user_id,
        recipient_user_id: result.recipient_user_id,
        created_at_millis: result.created_at_millis,
        preview_text: result.preview_text,
        matched_file_name: result.matched_file_name,
        file_transfer_id: result.file_transfer_id,
    }
}

fn file_transfer_summary(transfer: hognet_sdk::FileTransferSummary) -> FileTransferSummary {
    FileTransferSummary {
        transfer_id: transfer.transfer_id,
        message_id: transfer.message_id,
        contact_user_id: transfer.contact_user_id,
        direction: transfer.direction,
        status: transfer.status,
        presentation: transfer.presentation,
        caption: transfer.caption,
        total_size: transfer.total_size,
        created_at_millis: transfer.created_at_millis,
        ready_at_millis: transfer.ready_at_millis,
        expires_at_millis: transfer.expires_at_millis,
        files: transfer.files.into_iter().map(file_item_summary).collect(),
    }
}

fn file_item_summary(item: hognet_sdk::FileItemSummary) -> FileItemSummary {
    FileItemSummary {
        file_id: item.file_id,
        file_name: item.file_name,
        mime_type: item.mime_type,
        presentation: item.presentation,
        size: item.size,
        local_path: item.local_path,
        status: item.status,
        voice_duration_millis: item.voice_duration_millis,
        voice_waveform: item.voice_waveform,
        video_note_duration_millis: item.video_note_duration_millis,
        video_note_width: item.video_note_width,
        video_note_height: item.video_note_height,
        video_note_thumbnail_mime_type: item.video_note_thumbnail_mime_type,
        video_note_thumbnail_width: item.video_note_thumbnail_width,
        video_note_thumbnail_height: item.video_note_thumbnail_height,
        video_note_thumbnail_bytes: item.video_note_thumbnail_bytes,
    }
}

fn unlocked_identity_cell() -> &'static Mutex<Option<LocalIdentity>> {
    UNLOCKED_IDENTITY.get_or_init(|| Mutex::new(None))
}

fn active_file_downloads() -> &'static Mutex<HashMap<String, hognet_sdk::FileDownloadCancelToken>> {
    ACTIVE_FILE_DOWNLOADS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn active_file_uploads() -> &'static Mutex<HashMap<String, hognet_sdk::FileUploadCancelToken>> {
    ACTIVE_FILE_UPLOADS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn active_mailbox_streams() -> &'static Mutex<HashMap<String, hognet_sdk::MailboxStreamCancelToken>>
{
    ACTIVE_MAILBOX_STREAMS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn set_unlocked_identity(identity: LocalIdentity) {
    *unlocked_identity_cell()
        .lock()
        .expect("unlocked identity mutex poisoned") = Some(identity);
}

fn clear_unlocked_identity() {
    *unlocked_identity_cell()
        .lock()
        .expect("unlocked identity mutex poisoned") = None;
}

fn emit_download_event(progress: &StreamSink<FileDownloadProgress>, event: FileDownloadProgress) {
    let _ = progress.add(event);
}

fn emit_upload_event(progress: &StreamSink<FileUploadProgress>, event: FileUploadProgress) {
    let _ = progress.add(event);
}

fn emit_mailbox_stream_event(events: &StreamSink<MailboxStreamEvent>, event: MailboxStreamEvent) {
    let _ = events.add(event);
}

fn current_unlocked_identity() -> Result<LocalIdentity, String> {
    unlocked_identity_cell()
        .lock()
        .expect("unlocked identity mutex poisoned")
        .clone()
        .ok_or_else(|| "identity is locked".to_owned())
}

fn validated_unlocked_user_id(local_user_id: String) -> Result<String, String> {
    let identity = current_unlocked_identity()?;

    if identity.user_id.0 != local_user_id {
        return Err("identity mismatch".to_owned());
    }

    Ok(identity.user_id.0)
}

fn current_time_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock is before unix epoch")
        .as_millis()
        .try_into()
        .expect("current timestamp does not fit into i64")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_chat_message_cursor_to_sdk_cursor() {
        let cursor = chat_message_cursor(ChatMessageCursor {
            created_at_millis: 123,
            message_id: "message:1".to_owned(),
        });

        assert_eq!(cursor.created_at_millis, 123);
        assert_eq!(cursor.message_id, "message:1");
    }

    #[test]
    fn maps_chat_message_search_cursor_to_sdk_cursor() {
        let cursor = chat_message_search_cursor(ChatMessageSearchCursor {
            created_at_millis: 456,
            contact_user_id: "user:contact".to_owned(),
            message_id: "message:2".to_owned(),
        });

        assert_eq!(cursor.created_at_millis, 456);
        assert_eq!(cursor.contact_user_id, "user:contact");
        assert_eq!(cursor.message_id, "message:2");
    }

    #[test]
    fn maps_sdk_chat_message_search_result_to_frb_result() {
        let result = chat_message_search_result(hognet_sdk::ChatMessageSearchResult {
            message_id: "message:3".to_owned(),
            contact_user_id: "user:contact".to_owned(),
            sender_user_id: "user:sender".to_owned(),
            recipient_user_id: "user:recipient".to_owned(),
            created_at_millis: 789,
            preview_text: "matched text".to_owned(),
            matched_file_name: Some("photo.jpg".to_owned()),
            file_transfer_id: Some("transfer:1".to_owned()),
        });

        assert_eq!(result.message_id, "message:3");
        assert_eq!(result.contact_user_id, "user:contact");
        assert_eq!(result.sender_user_id, "user:sender");
        assert_eq!(result.recipient_user_id, "user:recipient");
        assert_eq!(result.created_at_millis, 789);
        assert_eq!(result.preview_text, "matched text");
        assert_eq!(result.matched_file_name.as_deref(), Some("photo.jpg"));
        assert_eq!(result.file_transfer_id.as_deref(), Some("transfer:1"));
    }
}
