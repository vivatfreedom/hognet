use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hognet_protocol::{BlobRelayTarget, FileOffer, FileOfferItem, FilePresentation, PublicProfile};
use hognet_storage::StoredFileTransfer;
use hognet_types::{BlobId, FileId, FileTransferId, UserId};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

use crate::HognetSdkError;

use super::types::{FILE_CHUNK_BYTES, ValidatedFileInput};

pub(super) fn relay_targets(
    transfer: &StoredFileTransfer,
) -> Result<Vec<BlobRelayTarget>, HognetSdkError> {
    let json = transfer
        .relay_targets_json
        .as_ref()
        .ok_or(HognetSdkError::InvalidFileTransfer)?;

    serde_json::from_str(json).map_err(|_| HognetSdkError::InvalidFileTransfer)
}

pub(super) fn make_transfer_id(
    sender: &UserId,
    recipient: &UserId,
    created_at_millis: i64,
    files: &[ValidatedFileInput],
) -> FileTransferId {
    let mut hasher = Sha256::new();
    hasher.update(sender.0.as_bytes());
    hasher.update([0]);
    hasher.update(recipient.0.as_bytes());
    hasher.update([0]);
    hasher.update(created_at_millis.to_be_bytes());

    for file in files {
        hasher.update([0]);
        hasher.update(file.file_name.as_bytes());
        hasher.update([0]);
        hasher.update(file.mime_type.as_bytes());
        hasher.update([0]);
        hasher.update(file.size.to_be_bytes());
    }

    FileTransferId(format!(
        "transfer:{}",
        URL_SAFE_NO_PAD.encode(hasher.finalize())
    ))
}

pub(super) fn make_file_id(
    transfer_id: &FileTransferId,
    index: usize,
    file: &ValidatedFileInput,
) -> FileId {
    let mut hasher = Sha256::new();
    hasher.update(transfer_id.0.as_bytes());
    hasher.update([0]);
    hasher.update(index.to_be_bytes());
    hasher.update([0]);
    hasher.update(file.file_name.as_bytes());
    hasher.update([0]);
    hasher.update(file.size.to_be_bytes());

    FileId(format!(
        "file:{}",
        URL_SAFE_NO_PAD.encode(hasher.finalize())
    ))
}

pub(super) fn make_blob_id(file_id: &FileId, index: u32) -> BlobId {
    let mut hasher = Sha256::new();
    hasher.update(file_id.0.as_bytes());
    hasher.update([0]);
    hasher.update(index.to_be_bytes());

    BlobId(format!(
        "blob:{}",
        URL_SAFE_NO_PAD.encode(hasher.finalize())
    ))
}

pub(super) fn normalized_file_name(path: &str, file_name: &str) -> String {
    let label = if file_name.trim().is_empty() {
        Path::new(path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("file")
    } else {
        file_name.trim()
    };

    sanitize_file_name(label)
}

pub(super) fn sanitize_file_name(file_name: &str) -> String {
    let sanitized = file_name
        .chars()
        .map(|ch| match ch {
            '/' | '\\' | '\0' => '_',
            _ => ch,
        })
        .collect::<String>();

    if sanitized.trim().is_empty() || sanitized == "." || sanitized == ".." {
        "file".to_owned()
    } else {
        sanitized
    }
}

pub(super) fn temporary_output_path(local_path: &Path) -> PathBuf {
    let parent = local_path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = local_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    let mut random = [0_u8; 8];
    OsRng.fill_bytes(&mut random);

    parent.join(format!(
        ".{file_name}.{}.hognet-part",
        URL_SAFE_NO_PAD.encode(random)
    ))
}

pub(super) fn persist_temp_file(
    temporary_path: &Path,
    local_path: &Path,
) -> Result<(), HognetSdkError> {
    let mut source = File::open(temporary_path).map_err(file_io_error)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(local_path)
        .map_err(file_io_error)?;

    if let Err(error) = std::io::copy(&mut source, &mut output)
        .map_err(file_io_error)
        .and_then(|_| output.flush().map_err(file_io_error))
    {
        let _ = fs::remove_file(local_path);
        return Err(error);
    }

    fs::remove_file(temporary_path).map_err(file_io_error)
}

pub(super) fn cleanup_downloaded_files(downloaded_files: &[(FileId, PathBuf)]) {
    for (_, path) in downloaded_files {
        let _ = fs::remove_file(path);
    }
}

pub(super) fn unique_output_path(output_dir: &Path, file_name: &str) -> PathBuf {
    let file_name = sanitize_file_name(file_name);
    let candidate = output_dir.join(&file_name);
    if !candidate.exists() {
        return candidate;
    }

    for index in 1.. {
        let next = output_dir.join(format!("{index}-{file_name}"));
        if !next.exists() {
            return next;
        }
    }

    unreachable!("unbounded filename suffix search must return")
}

pub(super) fn chunk_count(size: u64) -> Result<u32, HognetSdkError> {
    let chunk_size = FILE_CHUNK_BYTES as u64;
    let count = size.div_ceil(chunk_size);

    u32::try_from(count).map_err(|_| HognetSdkError::InvalidFileTransfer)
}

pub(super) fn encrypted_size_upper_bound(plaintext_size: u64) -> Result<u64, HognetSdkError> {
    let chunk_count = u64::from(chunk_count(plaintext_size)?);

    plaintext_size
        .checked_add(chunk_count.saturating_mul(16))
        .ok_or(HognetSdkError::InvalidFileTransfer)
}

pub(super) fn expected_ciphertext_chunk_size(
    plaintext_size: u64,
    chunk_index: usize,
) -> Result<u64, HognetSdkError> {
    let chunk_start = u64::try_from(chunk_index)
        .map_err(|_| HognetSdkError::InvalidFileTransfer)?
        .checked_mul(FILE_CHUNK_BYTES as u64)
        .ok_or(HognetSdkError::InvalidFileTransfer)?;
    if chunk_start >= plaintext_size {
        return Err(HognetSdkError::InvalidFileTransfer);
    }

    let remaining = plaintext_size - chunk_start;
    let plaintext_chunk_size = remaining.min(FILE_CHUNK_BYTES as u64);

    plaintext_chunk_size
        .checked_add(16)
        .ok_or(HognetSdkError::InvalidFileTransfer)
}

pub(super) fn transfer_presentation(items: &[FileOfferItem]) -> FilePresentation {
    if items.len() > 1 {
        FilePresentation::MediaGroup
    } else {
        items
            .first()
            .map(|item| item.presentation.clone())
            .unwrap_or(FilePresentation::File)
    }
}

pub(super) fn parse_presentation(value: &str) -> Result<FilePresentation, HognetSdkError> {
    match value.trim() {
        "" | "file" => Ok(FilePresentation::File),
        "image" => Ok(FilePresentation::Image),
        "video" => Ok(FilePresentation::Video),
        "audio" => Ok(FilePresentation::Audio),
        "voice" => Ok(FilePresentation::Voice),
        "video_note" => Ok(FilePresentation::VideoNote),
        "media_group" => Ok(FilePresentation::MediaGroup),
        _ => Err(HognetSdkError::InvalidFileTransfer),
    }
}

pub(super) fn presentation_string(presentation: &FilePresentation) -> &'static str {
    match presentation {
        FilePresentation::File => "file",
        FilePresentation::Image => "image",
        FilePresentation::Video => "video",
        FilePresentation::Audio => "audio",
        FilePresentation::Voice => "voice",
        FilePresentation::VideoNote => "video_note",
        FilePresentation::MediaGroup => "media_group",
    }
}

pub(super) fn offer_text(offer: &FileOffer) -> String {
    if let Some(caption) = offer.caption.as_ref().filter(|value| !value.is_empty()) {
        return caption.clone();
    }

    match offer.files.as_slice() {
        [file] if file.presentation == FilePresentation::Voice => {
            format!(
                "Voice message ({})",
                voice_duration_text(file.voice.as_ref())
            )
        }
        [file] if file.presentation == FilePresentation::VideoNote => format!(
            "Video message ({})",
            video_note_duration_text(file.video_note.as_ref())
        ),
        [file] => format!("File: {}", file.file_name),
        files => format!("Files: {}", files.len()),
    }
}

pub(super) fn incoming_offer_text(sender_profile: &PublicProfile, offer: &FileOffer) -> String {
    if let Some(caption) = offer.caption.as_ref().filter(|value| !value.is_empty()) {
        return caption.clone();
    }

    match offer.files.as_slice() {
        [file] if file.presentation == FilePresentation::Voice => format!(
            "{} offered voice message ({})",
            sender_profile.display_name,
            voice_duration_text(file.voice.as_ref())
        ),
        [file] if file.presentation == FilePresentation::VideoNote => format!(
            "{} offered video message ({})",
            sender_profile.display_name,
            video_note_duration_text(file.video_note.as_ref())
        ),
        [file] => format!(
            "{} offered file: {}",
            sender_profile.display_name, file.file_name
        ),
        files => format!(
            "{} offered {} files",
            sender_profile.display_name,
            files.len()
        ),
    }
}

fn voice_duration_text(voice: Option<&hognet_protocol::VoiceMessageMetadata>) -> String {
    voice
        .map(|voice| format_voice_duration(voice.duration_millis))
        .unwrap_or_else(|| "0:00".to_owned())
}

fn video_note_duration_text(
    video_note: Option<&hognet_protocol::VideoNoteMessageMetadata>,
) -> String {
    video_note
        .map(|video_note| format_voice_duration(video_note.duration_millis))
        .unwrap_or_else(|| "0:00".to_owned())
}

fn format_voice_duration(duration_millis: u32) -> String {
    let total_seconds = duration_millis.div_ceil(1000);
    format!("{}:{:02}", total_seconds / 60, total_seconds % 60)
}

pub(super) fn digest32(bytes: &[u8]) -> [u8; 32] {
    fixed_digest(Sha256::new_with_prefix(bytes))
}

pub(super) fn fixed_digest(digest: Sha256) -> [u8; 32] {
    digest.finalize().into()
}

pub(super) fn hash_file(path: &str) -> Result<[u8; 32], HognetSdkError> {
    let mut file = File::open(path).map_err(file_io_error)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; FILE_CHUNK_BYTES];

    loop {
        let read = file.read(&mut buffer).map_err(file_io_error)?;
        if read == 0 {
            break;
        }

        hasher.update(&buffer[..read]);
    }

    Ok(fixed_digest(hasher))
}

pub(super) fn fixed_32(bytes: &[u8]) -> Result<[u8; 32], HognetSdkError> {
    bytes
        .try_into()
        .map_err(|_| HognetSdkError::InvalidFileTransfer)
}

pub(super) fn fixed_24(bytes: &[u8]) -> Result<[u8; 24], HognetSdkError> {
    bytes
        .try_into()
        .map_err(|_| HognetSdkError::InvalidFileTransfer)
}

pub(super) fn verify_hash(bytes: &[u8], expected: &[u8]) -> Result<(), HognetSdkError> {
    if digest32(bytes).as_slice() == expected {
        Ok(())
    } else {
        Err(HognetSdkError::FileTransferFailed(
            "chunk hash mismatch".to_owned(),
        ))
    }
}

pub(super) fn file_io_error(error: std::io::Error) -> HognetSdkError {
    HognetSdkError::FileTransferFailed(error.to_string())
}
