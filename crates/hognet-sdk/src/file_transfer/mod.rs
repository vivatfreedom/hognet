use hognet_crypto::{EncryptedFileChunk, decrypt_file_chunk};
use hognet_identity::LocalIdentity;
use hognet_protocol::{
    DirectMessagePayload, FileCancel, FileCancelReason, FileOffer, FileOfferItem, FilePresentation,
    FileReady, FileReceivedAck, MessageReplyRef, MessageSend, PublicProfile,
};
use hognet_storage::{
    FileChunkStatus, FileItemStatus, FileTransferDirection, FileTransferStatus,
    MessageDeliveryStatus, SqliteStorage, StoredFileChunk, StoredFileItem, StoredFileTransfer,
    StoredMessage, StoredVideoNoteMessageMetadata, StoredVoiceMessageMetadata,
};
use hognet_types::{FileId, FileTransferId, MessageId, Timestamp, UserId};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
};

use crate::{
    HognetSdkError, direct_message, encrypt_direct_message_for_identity, find_contact,
    send_direct_message_via_any_relay, stored_reply_from_protocol,
};

mod blob_transfer;
mod crypto_pipeline;
mod download;
mod mailbox;
mod mp4_probe;
mod offer;
mod persistence;
mod summary;
mod support;
mod types;
mod upload;
mod validation;

pub(crate) use mailbox::{
    handle_incoming_cancel, handle_incoming_offer, handle_incoming_ready, handle_received_ack,
};
pub(crate) use summary::file_transfer_summary_from_transfer;
pub(crate) use types::FileTransferMessageAction;
pub use types::{
    FileDownloadCancelToken, FileDownloadOptions, FileDownloadProgress, FileItemSummary,
    FileTransferInput, FileTransferSummary, FileTransferThumbnailInput, FileUploadCancelToken,
    FileUploadOptions, FileUploadProgress, MAX_VIDEO_NOTE_DURATION_MILLIS,
    MAX_VIDEO_NOTE_THUMBNAIL_BYTES, MAX_VIDEO_NOTE_TRANSFER_BYTES, MAX_VOICE_DURATION_MILLIS,
    MAX_VOICE_TRANSFER_BYTES, MAX_VOICE_WAVEFORM_SAMPLES, MIN_VIDEO_NOTE_DURATION_MILLIS,
    MIN_VOICE_DURATION_MILLIS, MIN_VOICE_WAVEFORM_SAMPLES, VIDEO_NOTE_THUMBNAIL_DIMENSION,
    VideoNoteMessageMetadata, VoiceMessageMetadata,
};
pub use {
    download::{download_file_transfer, download_file_transfer_with_progress},
    offer::create_file_offer,
    summary::get_file_transfer_summary,
    upload::{upload_file_transfer, upload_file_transfer_with_progress},
};

use blob_transfer::*;
use crypto_pipeline::*;
use persistence::*;
use summary::*;
use support::*;
use types::*;
use validation::*;
