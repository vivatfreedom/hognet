use hognet_crypto::EncryptedFileChunk;
use hognet_protocol::{FileChunkManifest, FileManifest, FilePresentation};
use hognet_storage::StoredFileItem;
use hognet_types::RelayId;
use serde::{Deserialize, Serialize};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub const MAX_FILE_TRANSFER_BYTES: u64 = 100 * 1024 * 1024;
pub const MAX_FILES_PER_TRANSFER: usize = 10;
pub const BLOB_CHUNK_BYTES: usize = 1024 * 1024;
pub const FILE_CHUNK_BYTES: usize = BLOB_CHUNK_BYTES - 16;
pub const MIN_VOICE_DURATION_MILLIS: u32 = 700;
pub const MAX_VOICE_DURATION_MILLIS: u32 = 10 * 60 * 1000;
pub const MAX_VOICE_TRANSFER_BYTES: u64 = 16 * 1024 * 1024;
pub const MIN_VOICE_WAVEFORM_SAMPLES: usize = 32;
pub const MAX_VOICE_WAVEFORM_SAMPLES: usize = 96;
pub const MIN_VIDEO_NOTE_DURATION_MILLIS: u32 = 700;
pub const MAX_VIDEO_NOTE_DURATION_MILLIS: u32 = 60_000;
pub const MAX_VIDEO_NOTE_TRANSFER_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_VIDEO_NOTE_THUMBNAIL_BYTES: usize = 64 * 1024;
pub const VIDEO_NOTE_THUMBNAIL_DIMENSION: u16 = 128;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceMessageMetadata {
    pub duration_millis: u32,
    pub waveform: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoNoteMessageMetadata {
    pub duration_millis: u32,
    pub width: u16,
    pub height: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTransferThumbnailInput {
    pub mime_type: String,
    pub width: u16,
    pub height: u16,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTransferInput {
    pub path: String,
    pub file_name: String,
    pub mime_type: String,
    pub presentation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_note_thumbnail: Option<FileTransferThumbnailInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_note: Option<VideoNoteMessageMetadata>,
    pub voice: Option<VoiceMessageMetadata>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDownloadProgress {
    pub transfer_id: String,
    pub file_id: String,
    pub file_name: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub transfer_downloaded_bytes: u64,
    pub transfer_total_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileUploadProgress {
    pub transfer_id: String,
    pub file_id: String,
    pub file_name: String,
    pub uploaded_bytes: u64,
    pub total_bytes: u64,
    pub transfer_uploaded_bytes: u64,
    pub transfer_total_bytes: u64,
}

#[derive(Clone, Debug, Default)]
pub struct FileDownloadCancelToken {
    cancelled: Arc<AtomicBool>,
}

impl FileDownloadCancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

pub struct FileDownloadOptions<F> {
    pub cancel_token: FileDownloadCancelToken,
    pub on_progress: F,
}

impl<F> FileDownloadOptions<F> {
    pub fn new(cancel_token: FileDownloadCancelToken, on_progress: F) -> Self {
        Self {
            cancel_token,
            on_progress,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct FileUploadCancelToken {
    cancelled: Arc<AtomicBool>,
}

impl FileUploadCancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

pub struct FileUploadOptions<F> {
    pub cancel_token: FileUploadCancelToken,
    pub on_progress: F,
}

impl<F> FileUploadOptions<F> {
    pub fn new(cancel_token: FileUploadCancelToken, on_progress: F) -> Self {
        Self {
            cancel_token,
            on_progress,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct ValidatedFileInput {
    pub(super) path: String,
    pub(super) file_name: String,
    pub(super) mime_type: String,
    pub(super) presentation: FilePresentation,
    pub(super) voice: Option<VoiceMessageMetadata>,
    pub(super) video_note: Option<VideoNoteMessageMetadata>,
    pub(super) video_note_thumbnail: Option<FileTransferThumbnailInput>,
    pub(super) size: u64,
    pub(super) source_hash: [u8; 32],
    pub(super) chunk_count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileTransferMessageAction {
    Applied,
    AckOnly,
    RetryLater,
}

#[derive(Clone, Debug)]
pub(super) struct BlobUploadTarget {
    pub(super) relay_id: RelayId,
    pub(super) endpoints: Vec<String>,
}

#[derive(Clone, Debug)]
pub(super) struct PreparedFile {
    pub(super) item: StoredFileItem,
    pub(super) manifest: FileManifest,
    pub(super) chunks: Vec<PreparedChunk>,
}

#[derive(Clone, Debug)]
pub(super) struct PreparedChunk {
    pub(super) manifest: FileChunkManifest,
    pub(super) encrypted: EncryptedFileChunk,
    pub(super) plaintext_size: u64,
}
