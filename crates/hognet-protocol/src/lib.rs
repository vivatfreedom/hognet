use hognet_types::{
    BlobId, BlobSessionId, DeviceId, FileId, FileTransferId, InviteId, MessageId, RelayId,
    Timestamp, UserId,
};
use serde::{Deserialize, Serialize};

mod calls;
mod node_descriptor;
mod node_gossip;
mod route_advertisement;
mod route_discovery;
mod string_enum;

pub use calls::*;
pub use node_descriptor::*;
pub use node_gossip::*;
pub use route_advertisement::*;
pub use route_discovery::*;

pub const CURRENT_PROTOCOL_VERSION: u16 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Versioned<T> {
    pub version: u16,
    pub payload: T,
}

impl<T> Versioned<T> {
    pub fn current(payload: T) -> Self {
        Self {
            version: CURRENT_PROTOCOL_VERSION,
            payload,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    pub user_id: UserId,
    pub device_id: DeviceId,
    pub supported_versions: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteAccept {
    pub invite_id: InviteId,
    pub user_id: UserId,
    pub device_id: DeviceId,
    pub accepted_at: Timestamp,
    pub signature: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteIssuer {
    pub user_id: UserId,
    pub display_name: String,
    pub public_key: Vec<u8>,
    pub encryption_public_key: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteBundle {
    pub invite_id: InviteId,
    pub issuer: InviteIssuer,
    pub bootstrap_relays: Vec<RelayDescriptor>,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
    pub signature: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct InviteBundleSigningPayload<'a> {
    invite_id: &'a InviteId,
    issuer: &'a InviteIssuer,
    bootstrap_relays: &'a [RelayDescriptor],
    created_at: Timestamp,
    expires_at: Timestamp,
}

impl InviteBundle {
    pub fn signing_bytes(&self) -> Vec<u8> {
        let payload = InviteBundleSigningPayload {
            invite_id: &self.invite_id,
            issuer: &self.issuer,
            bootstrap_relays: &self.bootstrap_relays,
            created_at: self.created_at,
            expires_at: self.expires_at,
        };

        serde_json::to_vec(&payload).expect("invite signing payload is serializable")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayDescriptor {
    pub relay_id: RelayId,
    pub public_key: Vec<u8>,
    pub endpoints: Vec<String>,
    pub capabilities: Vec<String>,
    pub expires_at: Timestamp,
    pub signature: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct RelayDescriptorSigningPayload<'a> {
    relay_id: &'a RelayId,
    public_key: &'a [u8],
    endpoints: &'a [String],
    capabilities: &'a [String],
    expires_at: Timestamp,
}

impl RelayDescriptor {
    pub fn signing_bytes(&self) -> Vec<u8> {
        let payload = RelayDescriptorSigningPayload {
            relay_id: &self.relay_id,
            public_key: &self.public_key,
            endpoints: &self.endpoints,
            capabilities: &self.capabilities,
            expires_at: self.expires_at,
        };

        serde_json::to_vec(&payload).expect("relay descriptor signing payload is serializable")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayAnnounce {
    pub descriptor: RelayDescriptor,
    pub announced_by: UserId,
    pub announced_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayRemove {
    pub relay_id: RelayId,
    pub removed_by: UserId,
    pub removed_at: Timestamp,
    pub signature: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicProfile {
    pub user_id: UserId,
    pub display_name: String,
    pub public_key: Vec<u8>,
    pub encryption_public_key: Vec<u8>,
    pub signature: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct PublicProfileSigningPayload<'a> {
    domain: &'static str,
    user_id: &'a UserId,
    display_name: &'a str,
    public_key: &'a [u8],
    encryption_public_key: &'a [u8],
}

impl PublicProfile {
    pub fn signing_bytes(&self) -> Vec<u8> {
        let payload = PublicProfileSigningPayload {
            domain: "hognet-public-profile-v1",
            user_id: &self.user_id,
            display_name: &self.display_name,
            public_key: &self.public_key,
            encryption_public_key: &self.encryption_public_key,
        };

        serde_json::to_vec(&payload).expect("public profile signing payload is serializable")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactShareProfile {
    pub user_id: UserId,
    pub display_name: String,
    pub public_key: Vec<u8>,
    pub encryption_public_key: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactShareBundle {
    pub share_id: String,
    pub shared: ContactShareProfile,
    pub introducer: ContactShareProfile,
    pub relays: Vec<RelayDescriptor>,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
    pub signature: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct ContactShareBundleSigningPayload<'a> {
    domain: &'static str,
    share_id: &'a str,
    shared: &'a ContactShareProfile,
    introducer: &'a ContactShareProfile,
    relays: &'a [RelayDescriptor],
    created_at: Timestamp,
    expires_at: Timestamp,
}

impl ContactShareBundle {
    pub fn signing_bytes(&self) -> Vec<u8> {
        let payload = ContactShareBundleSigningPayload {
            domain: "hognet-contact-share-v1",
            share_id: &self.share_id,
            shared: &self.shared,
            introducer: &self.introducer,
            relays: &self.relays,
            created_at: self.created_at,
            expires_at: self.expires_at,
        };

        serde_json::to_vec(&payload).expect("contact share signing payload is serializable")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedDirectMessage {
    pub sender_profile: PublicProfile,
    pub recipient: UserId,
    pub nonce: Vec<u8>,
    pub ciphertext: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectMessageMetadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sender_device_id: Option<DeviceId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sender_activity_seen_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_advertisement: Option<UserRouteAdvertisement>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectMessagePlaintext {
    #[serde(default)]
    pub metadata: DirectMessageMetadata,
    pub payload: DirectMessagePayload,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilePresentation {
    File,
    Image,
    Video,
    Audio,
    Voice,
    VideoNote,
    MediaGroup,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceMessageMetadata {
    pub duration_millis: u32,
    pub waveform: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoNoteThumbnail {
    pub mime_type: String,
    pub width: u16,
    pub height: u16,
    pub bytes: Vec<u8>,
    pub thumbnail_hash: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoNoteMessageMetadata {
    pub duration_millis: u32,
    pub width: u16,
    pub height: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileOfferItem {
    pub file_id: FileId,
    pub file_name: String,
    pub mime_type: String,
    pub presentation: FilePresentation,
    pub size: u64,
    pub chunk_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<VoiceMessageMetadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_note: Option<VideoNoteMessageMetadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_note_thumbnail: Option<VideoNoteThumbnail>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageReplyRef {
    pub message_id: MessageId,
    pub author_user_id: UserId,
    pub preview_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageForwardRef {
    pub source_message_id: MessageId,
    pub source_author_user_id: UserId,
    pub source_author_name: String,
    pub original_sent_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileOffer {
    pub transfer_id: FileTransferId,
    pub files: Vec<FileOfferItem>,
    pub presentation: FilePresentation,
    pub total_size: u64,
    pub created_at: Timestamp,
    pub upload_expires_at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<MessageReplyRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forwarded_from: Option<MessageForwardRef>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobRelayTarget {
    pub relay_id: RelayId,
    pub endpoints: Vec<String>,
    pub session_id: BlobSessionId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobChunkDeclaration {
    pub blob_id: BlobId,
    pub size: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobSessionCreate {
    pub transfer_id: FileTransferId,
    pub sender: UserId,
    pub recipient: UserId,
    pub total_encrypted_bytes: u64,
    pub chunks: Vec<BlobChunkDeclaration>,
    pub requested_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobSessionCreated {
    pub transfer_id: FileTransferId,
    pub session_id: BlobSessionId,
    pub upload_expires_at: Timestamp,
    pub blob_expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobSessionComplete {
    pub transfer_id: FileTransferId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobSessionAck {
    pub transfer_id: FileTransferId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobSessionCancel {
    pub transfer_id: FileTransferId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlobSessionStatus {
    Uploading,
    Ready,
    Accepted,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobSessionState {
    pub transfer_id: FileTransferId,
    pub session_id: BlobSessionId,
    pub status: BlobSessionStatus,
    pub expected_chunks: u32,
    pub received_chunks: u32,
    pub total_encrypted_bytes: u64,
    pub received_bytes: u64,
    pub upload_expires_at: Timestamp,
    pub blob_expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedThumbnail {
    pub mime_type: String,
    pub nonce: [u8; 24],
    pub ciphertext: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileChunkManifest {
    pub index: u32,
    pub size: u32,
    pub blob_id: BlobId,
    pub plaintext_hash: [u8; 32],
    pub ciphertext_hash: [u8; 32],
    pub nonce: [u8; 24],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileManifest {
    pub file_id: FileId,
    pub file_name: String,
    pub mime_type: String,
    pub presentation: FilePresentation,
    pub size: u64,
    pub file_hash: [u8; 32],
    pub file_key: [u8; 32],
    pub chunks: Vec<FileChunkManifest>,
    pub thumbnail: Option<EncryptedThumbnail>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<VoiceMessageMetadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_note: Option<VideoNoteMessageMetadata>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileReady {
    pub transfer_id: FileTransferId,
    pub files: Vec<FileManifest>,
    pub relay_targets: Vec<BlobRelayTarget>,
    pub ready_at: Timestamp,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileCancelReason {
    SenderCanceled,
    UploadFailed,
    Expired,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileCancel {
    pub transfer_id: FileTransferId,
    pub reason: FileCancelReason,
    pub canceled_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileReceivedAck {
    pub transfer_id: FileTransferId,
    pub file_ids: Vec<FileId>,
    pub received_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvatarRef {
    pub transfer_id: FileTransferId,
    pub relay_targets: Vec<BlobRelayTarget>,
    pub blob_id: BlobId,
    pub hash: Vec<u8>,
    pub ciphertext_hash: Vec<u8>,
    pub mime_type: String,
    pub size: u64,
    pub encrypted_size: u64,
    pub width: u16,
    pub height: u16,
    pub encrypted_key: Vec<u8>,
    pub nonce: Vec<u8>,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileUpdate {
    pub profile_version: u64,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_ref: Option<AvatarRef>,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileUpdateAck {
    pub profile_version: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_hash: Option<Vec<u8>>,
    pub acknowledged_at: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresencePolicy {
    Exact,
    Coarse5Min,
    Coarse1H,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnlinePolicy {
    ActiveChatOnly,
    RecentContacts,
    Disabled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresenceUpdate {
    pub device_id: DeviceId,
    pub presence_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub online_until: Option<Timestamp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReactionKind {
    ThumbsUp,
    Heart,
    Laugh,
    Surprise,
    Sad,
    Pray,
    Angry,
}

impl ReactionKind {
    pub const ALL: [Self; 7] = [
        Self::ThumbsUp,
        Self::Heart,
        Self::Laugh,
        Self::Surprise,
        Self::Sad,
        Self::Pray,
        Self::Angry,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::ThumbsUp => "thumbs_up",
            Self::Heart => "heart",
            Self::Laugh => "laugh",
            Self::Surprise => "surprise",
            Self::Sad => "sad",
            Self::Pray => "pray",
            Self::Angry => "angry",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::ThumbsUp => "👍",
            Self::Heart => "❤️",
            Self::Laugh => "😂",
            Self::Surprise => "😮",
            Self::Sad => "😢",
            Self::Pray => "🙏",
            Self::Angry => "😡",
        }
    }

    pub fn from_key(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == value)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageReactionEvent {
    pub target_message_id: MessageId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reaction_key: Option<String>,
    pub reacted_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "edit_kind", rename_all = "snake_case")]
pub enum MessageEditContent {
    Text {
        text: String,
    },
    FileCaption {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageEditEvent {
    pub target_message_id: MessageId,
    pub content: MessageEditContent,
    pub edited_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageDeleteEvent {
    pub target_message_id: MessageId,
    pub deleted_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "receipt_kind", rename_all = "snake_case")]
pub enum MessageReceiptEvent {
    Delivered {
        message_ids: Vec<MessageId>,
        delivered_at: Timestamp,
    },
    Read {
        read_up_to_message_id: MessageId,
        read_up_to_created_at: Timestamp,
        read_at: Timestamp,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DirectMessagePayload {
    Text {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reply_to: Option<MessageReplyRef>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        forwarded_from: Option<MessageForwardRef>,
    },
    JoinAck {
        invite_id: InviteId,
    },
    FileOffer(FileOffer),
    FileReady(FileReady),
    FileCancel(FileCancel),
    FileReceivedAck(FileReceivedAck),
    Reaction(MessageReactionEvent),
    #[serde(rename = "message_edit")]
    MessageEdit(MessageEditEvent),
    #[serde(rename = "message_delete")]
    MessageDelete(MessageDeleteEvent),
    #[serde(rename = "message_receipt")]
    MessageReceipt(MessageReceiptEvent),
    #[serde(rename = "profile_update")]
    ProfileUpdate(ProfileUpdate),
    #[serde(rename = "profile_update_ack")]
    ProfileUpdateAck(ProfileUpdateAck),
    #[serde(rename = "presence_update")]
    PresenceUpdate(PresenceUpdate),
    NodeDescriptorDigest(NodeDescriptorDigest),
    NodeDescriptorRequest(NodeDescriptorRequest),
    NodeDescriptorBundle(NodeDescriptorBundle),
    #[serde(rename = "call_signal")]
    CallSignal(CallSignalEnvelope),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageSend {
    pub message_id: MessageId,
    pub sender: UserId,
    pub recipient: UserId,
    pub relay_hint: Option<RelayId>,
    pub ciphertext: Vec<u8>,
    pub created_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageAck {
    pub message_id: MessageId,
    pub received_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailboxMessages {
    pub recipient: UserId,
    pub messages: Vec<Versioned<MessageSend>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailboxAcknowledge {
    pub message_ids: Vec<MessageId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailboxStreamEvent {
    pub recipient: UserId,
    pub message_id: Option<MessageId>,
    pub received_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayAuth {
    pub user_id: UserId,
    pub public_key: Vec<u8>,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
    pub nonce: String,
    pub signature: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct RelayAuthSigningPayload<'a> {
    domain: &'static str,
    method: &'a str,
    path: &'a str,
    body_sha256: &'a str,
    user_id: &'a UserId,
    public_key: &'a [u8],
    created_at: Timestamp,
    expires_at: Timestamp,
    nonce: &'a str,
}

impl RelayAuth {
    pub fn signing_bytes(&self, method: &str, path: &str, body_sha256: &str) -> Vec<u8> {
        let payload = RelayAuthSigningPayload {
            domain: "hognet-relay-auth-v1",
            method,
            path,
            body_sha256,
            user_id: &self.user_id,
            public_key: &self.public_key,
            created_at: self.created_at,
            expires_at: self.expires_at,
            nonce: &self.nonce,
        };

        serde_json::to_vec(&payload).expect("relay auth signing payload is serializable")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayPoolSync {
    pub relays: Vec<RelayDescriptor>,
    pub generated_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "message", rename_all = "snake_case")]
pub enum ProtocolMessage {
    Hello(Versioned<Hello>),
    InviteAccept(Versioned<InviteAccept>),
    RelayAnnounce(Versioned<RelayAnnounce>),
    RelayRemove(Versioned<RelayRemove>),
    MessageSend(Versioned<MessageSend>),
    MessageAck(Versioned<MessageAck>),
    RelayPoolSync(Versioned<RelayPoolSync>),
}

impl ProtocolMessage {
    pub fn version(&self) -> u16 {
        match self {
            Self::Hello(message) => message.version,
            Self::InviteAccept(message) => message.version,
            Self::RelayAnnounce(message) => message.version,
            Self::RelayRemove(message) => message.version,
            Self::MessageSend(message) => message.version,
            Self::MessageAck(message) => message.version,
            Self::RelayPoolSync(message) => message.version,
        }
    }
}
