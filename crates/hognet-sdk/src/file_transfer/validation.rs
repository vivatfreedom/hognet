use hognet_protocol::{FileOffer, FilePresentation, FileReady, FileReceivedAck, MessageSend};
use hognet_storage::{
    FileTransferDirection, FileTransferStatus, SqliteStorage, StoredFileTransfer,
};
use std::fs;

use crate::HognetSdkError;

use super::support::{
    chunk_count, digest32, encrypted_size_upper_bound, expected_ciphertext_chunk_size,
    file_io_error, hash_file, normalized_file_name, parse_presentation, presentation_string,
    transfer_presentation,
};
use super::types::{
    FileTransferInput, FileTransferThumbnailInput, MAX_FILE_TRANSFER_BYTES, MAX_FILES_PER_TRANSFER,
    MAX_VIDEO_NOTE_DURATION_MILLIS, MAX_VIDEO_NOTE_THUMBNAIL_BYTES, MAX_VIDEO_NOTE_TRANSFER_BYTES,
    MAX_VOICE_DURATION_MILLIS, MAX_VOICE_TRANSFER_BYTES, MAX_VOICE_WAVEFORM_SAMPLES,
    MIN_VIDEO_NOTE_DURATION_MILLIS, MIN_VOICE_DURATION_MILLIS, MIN_VOICE_WAVEFORM_SAMPLES,
    VIDEO_NOTE_THUMBNAIL_DIMENSION, ValidatedFileInput, VideoNoteMessageMetadata,
    VoiceMessageMetadata,
};

pub(super) fn validate_file_inputs(
    files: Vec<FileTransferInput>,
) -> Result<Vec<ValidatedFileInput>, HognetSdkError> {
    if files.is_empty() || files.len() > MAX_FILES_PER_TRANSFER {
        return Err(HognetSdkError::InvalidFileTransfer);
    }

    let input_count = files.len();
    let mut total_size = 0_u64;
    let mut total_encrypted_size = 0_u64;
    let mut validated = Vec::with_capacity(files.len());
    for file in files {
        let path = file.path.trim();
        if path.is_empty() {
            return Err(HognetSdkError::InvalidFileTransfer);
        }

        let metadata = fs::metadata(path).map_err(file_io_error)?;
        if !metadata.is_file() || metadata.len() == 0 {
            return Err(HognetSdkError::InvalidFileTransfer);
        }

        total_size = total_size
            .checked_add(metadata.len())
            .ok_or(HognetSdkError::InvalidFileTransfer)?;
        total_encrypted_size = total_encrypted_size
            .checked_add(encrypted_size_upper_bound(metadata.len())?)
            .ok_or(HognetSdkError::InvalidFileTransfer)?;

        let file_name = normalized_file_name(path, &file.file_name);
        let mime_type = if file.mime_type.trim().is_empty() {
            "application/octet-stream".to_owned()
        } else {
            file.mime_type.trim().to_owned()
        };
        let presentation = parse_presentation(&file.presentation)?;
        if matches!(presentation, FilePresentation::Voice) && mime_type != "audio/mp4" {
            return Err(HognetSdkError::InvalidFileTransfer);
        }
        let voice = validate_voice_metadata(&presentation, metadata.len(), file.voice)?;
        let (video_note, video_note_thumbnail) = validate_video_note_input_metadata(
            &presentation,
            input_count,
            metadata.len(),
            mime_type.as_str(),
            path,
            file.video_note,
            file.video_note_thumbnail,
        )?;
        let source_hash = hash_file(path)?;
        let chunk_count = chunk_count(metadata.len())?;

        validated.push(ValidatedFileInput {
            path: path.to_owned(),
            file_name,
            mime_type,
            presentation,
            voice,
            video_note,
            video_note_thumbnail,
            size: metadata.len(),
            source_hash,
            chunk_count,
        });
    }

    if total_size > MAX_FILE_TRANSFER_BYTES || total_encrypted_size > MAX_FILE_TRANSFER_BYTES {
        return Err(HognetSdkError::InvalidFileTransfer);
    }

    Ok(validated)
}

fn validate_video_note_input_metadata(
    presentation: &FilePresentation,
    file_count: usize,
    size: u64,
    mime_type: &str,
    path: &str,
    video_note: Option<VideoNoteMessageMetadata>,
    thumbnail: Option<FileTransferThumbnailInput>,
) -> Result<
    (
        Option<VideoNoteMessageMetadata>,
        Option<FileTransferThumbnailInput>,
    ),
    HognetSdkError,
> {
    match (presentation, video_note, thumbnail) {
        (FilePresentation::VideoNote, Some(video_note), Some(thumbnail)) => {
            if file_count != 1
                || mime_type != "video/mp4"
                || size > MAX_VIDEO_NOTE_TRANSFER_BYTES
                || !video_note_metadata_fields_are_valid(
                    video_note.duration_millis,
                    u32::from(video_note.width),
                    u32::from(video_note.height),
                )
                || !thumbnail_fields_are_valid(
                    thumbnail.mime_type.as_str(),
                    thumbnail.width,
                    thumbnail.height,
                    thumbnail.bytes.len(),
                )
            {
                return Err(HognetSdkError::InvalidFileTransfer);
            }
            validate_video_note_mp4_file(path, &video_note)?;
            Ok((Some(video_note), Some(thumbnail)))
        }
        (FilePresentation::VideoNote, _, _) => Err(HognetSdkError::InvalidFileTransfer),
        (_, Some(_), _) | (_, _, Some(_)) => Err(HognetSdkError::InvalidFileTransfer),
        (_, None, None) => Ok((None, None)),
    }
}

fn validate_voice_metadata(
    presentation: &FilePresentation,
    size: u64,
    voice: Option<VoiceMessageMetadata>,
) -> Result<Option<VoiceMessageMetadata>, HognetSdkError> {
    match (presentation, voice) {
        (FilePresentation::Voice, Some(voice)) => {
            if size > MAX_VOICE_TRANSFER_BYTES
                || !voice_metadata_fields_are_valid(voice.duration_millis, voice.waveform.len())
            {
                return Err(HognetSdkError::InvalidFileTransfer);
            }
            Ok(Some(voice))
        }
        (FilePresentation::Voice, None) => Err(HognetSdkError::InvalidFileTransfer),
        (_, Some(_)) => Err(HognetSdkError::InvalidFileTransfer),
        (_, None) => Ok(None),
    }
}

pub(super) fn validate_protocol_voice_metadata(
    presentation: &FilePresentation,
    size: u64,
    mime_type: &str,
    voice: Option<&hognet_protocol::VoiceMessageMetadata>,
) -> Result<(), HognetSdkError> {
    match (presentation, voice) {
        (FilePresentation::Voice, Some(voice)) => {
            if mime_type != "audio/mp4"
                || size > MAX_VOICE_TRANSFER_BYTES
                || !voice_metadata_fields_are_valid(voice.duration_millis, voice.waveform.len())
            {
                return Err(HognetSdkError::InvalidFileTransfer);
            }
            Ok(())
        }
        (FilePresentation::Voice, None) => Err(HognetSdkError::InvalidFileTransfer),
        (_, Some(_)) => Err(HognetSdkError::InvalidFileTransfer),
        (_, None) => Ok(()),
    }
}

pub(super) fn validate_protocol_video_note_offer_metadata(
    presentation: &FilePresentation,
    file_count: usize,
    size: u64,
    mime_type: &str,
    voice: Option<&hognet_protocol::VoiceMessageMetadata>,
    video_note: Option<&hognet_protocol::VideoNoteMessageMetadata>,
    thumbnail: Option<&hognet_protocol::VideoNoteThumbnail>,
) -> Result<(), HognetSdkError> {
    if voice.is_some() && matches!(presentation, FilePresentation::VideoNote) {
        return Err(HognetSdkError::InvalidFileTransfer);
    }
    match (presentation, video_note, thumbnail) {
        (FilePresentation::VideoNote, Some(video_note), Some(thumbnail)) => {
            if file_count != 1
                || mime_type != "video/mp4"
                || size > MAX_VIDEO_NOTE_TRANSFER_BYTES
                || !video_note_metadata_fields_are_valid(
                    video_note.duration_millis,
                    u32::from(video_note.width),
                    u32::from(video_note.height),
                )
                || !thumbnail_fields_are_valid(
                    thumbnail.mime_type.as_str(),
                    thumbnail.width,
                    thumbnail.height,
                    thumbnail.bytes.len(),
                )
                || digest32(&thumbnail.bytes) != thumbnail.thumbnail_hash
            {
                return Err(HognetSdkError::InvalidFileTransfer);
            }
            Ok(())
        }
        (FilePresentation::VideoNote, _, _) => Err(HognetSdkError::InvalidFileTransfer),
        (_, Some(_), _) | (_, _, Some(_)) => Err(HognetSdkError::InvalidFileTransfer),
        (_, None, None) => Ok(()),
    }
}

pub(super) fn validate_protocol_video_note_manifest_metadata(
    presentation: &FilePresentation,
    size: u64,
    mime_type: &str,
    thumbnail: Option<&hognet_protocol::EncryptedThumbnail>,
    video_note: Option<&hognet_protocol::VideoNoteMessageMetadata>,
) -> Result<(), HognetSdkError> {
    match (presentation, video_note) {
        (FilePresentation::VideoNote, Some(video_note)) => {
            if thumbnail.is_some()
                || mime_type != "video/mp4"
                || size > MAX_VIDEO_NOTE_TRANSFER_BYTES
                || !video_note_metadata_fields_are_valid(
                    video_note.duration_millis,
                    u32::from(video_note.width),
                    u32::from(video_note.height),
                )
            {
                return Err(HognetSdkError::InvalidFileTransfer);
            }
            Ok(())
        }
        (FilePresentation::VideoNote, None) => Err(HognetSdkError::InvalidFileTransfer),
        (_, Some(_)) => Err(HognetSdkError::InvalidFileTransfer),
        (_, None) => Ok(()),
    }
}

pub(super) fn validate_video_note_mp4_file(
    path: &str,
    metadata: &VideoNoteMessageMetadata,
) -> Result<(), HognetSdkError> {
    validate_video_note_mp4_probe(
        super::mp4_probe::probe_mp4_file(path)?,
        u32::from(metadata.width),
        u32::from(metadata.height),
    )
}

pub(super) fn validate_protocol_video_note_mp4_file(
    path: &str,
    metadata: &hognet_protocol::VideoNoteMessageMetadata,
) -> Result<(), HognetSdkError> {
    validate_video_note_mp4_probe(
        super::mp4_probe::probe_mp4_file(path)?,
        u32::from(metadata.width),
        u32::from(metadata.height),
    )
}

fn validate_video_note_mp4_probe(
    probe: super::mp4_probe::Mp4Probe,
    expected_width: u32,
    expected_height: u32,
) -> Result<(), HognetSdkError> {
    if !probe.has_video || !probe.has_audio {
        return Err(HognetSdkError::InvalidFileTransfer);
    }
    let (Some(width), Some(height)) = (probe.width, probe.height) else {
        return Err(HognetSdkError::InvalidFileTransfer);
    };
    if width == 0 || height == 0 || expected_width == 0 || expected_height == 0 {
        return Err(HognetSdkError::InvalidFileTransfer);
    }
    Ok(())
}

fn voice_metadata_fields_are_valid(duration_millis: u32, waveform_samples: usize) -> bool {
    (MIN_VOICE_DURATION_MILLIS..=MAX_VOICE_DURATION_MILLIS).contains(&duration_millis)
        && (MIN_VOICE_WAVEFORM_SAMPLES..=MAX_VOICE_WAVEFORM_SAMPLES).contains(&waveform_samples)
}

fn video_note_metadata_fields_are_valid(duration_millis: u32, width: u32, height: u32) -> bool {
    (MIN_VIDEO_NOTE_DURATION_MILLIS..=MAX_VIDEO_NOTE_DURATION_MILLIS).contains(&duration_millis)
        && width > 0
        && height > 0
        && width == height
}

fn thumbnail_fields_are_valid(mime_type: &str, width: u16, height: u16, byte_len: usize) -> bool {
    matches!(mime_type, "image/jpeg" | "image/webp")
        && width == VIDEO_NOTE_THUMBNAIL_DIMENSION
        && height == VIDEO_NOTE_THUMBNAIL_DIMENSION
        && byte_len > 0
        && byte_len <= MAX_VIDEO_NOTE_THUMBNAIL_BYTES
}

pub(super) fn validate_incoming_offer(offer: &FileOffer) -> Result<(), HognetSdkError> {
    if offer.files.is_empty()
        || offer.files.len() > MAX_FILES_PER_TRANSFER
        || offer.upload_expires_at.0 <= offer.created_at.0
    {
        return Err(HognetSdkError::InvalidFileTransfer);
    }

    let mut total_size = 0_u64;
    let mut total_encrypted_size = 0_u64;
    let mut file_ids = offer
        .files
        .iter()
        .map(|file| file.file_id.clone())
        .collect::<Vec<_>>();
    file_ids.sort();
    file_ids.dedup();
    if file_ids.len() != offer.files.len() {
        return Err(HognetSdkError::InvalidFileTransfer);
    }
    if offer.presentation != transfer_presentation(&offer.files) {
        return Err(HognetSdkError::InvalidFileTransfer);
    }

    for file in &offer.files {
        if file.file_name.trim().is_empty()
            || file.size == 0
            || file.chunk_count == 0
            || file.chunk_count != chunk_count(file.size)?
        {
            return Err(HognetSdkError::InvalidFileTransfer);
        }
        validate_protocol_voice_metadata(
            &file.presentation,
            file.size,
            file.mime_type.as_str(),
            file.voice.as_ref(),
        )?;
        validate_protocol_video_note_offer_metadata(
            &file.presentation,
            offer.files.len(),
            file.size,
            file.mime_type.as_str(),
            file.voice.as_ref(),
            file.video_note.as_ref(),
            file.video_note_thumbnail.as_ref(),
        )?;
        total_size = total_size
            .checked_add(file.size)
            .ok_or(HognetSdkError::InvalidFileTransfer)?;
        total_encrypted_size = total_encrypted_size
            .checked_add(encrypted_size_upper_bound(file.size)?)
            .ok_or(HognetSdkError::InvalidFileTransfer)?;
    }

    if total_size != offer.total_size
        || total_size > MAX_FILE_TRANSFER_BYTES
        || total_encrypted_size > MAX_FILE_TRANSFER_BYTES
    {
        return Err(HognetSdkError::InvalidFileTransfer);
    }

    Ok(())
}

pub(super) async fn validate_incoming_ready(
    existing: &StoredFileTransfer,
    message: &MessageSend,
    ready: &FileReady,
    storage: &SqliteStorage,
) -> Result<(), HognetSdkError> {
    validate_incoming_control_message(existing, message, FileTransferDirection::Incoming)?;
    if existing.status != FileTransferStatus::Offered
        || ready.expires_at.0 <= ready.ready_at.0
        || ready.relay_targets.is_empty()
        || ready.files.is_empty()
        || ready.files.len() > MAX_FILES_PER_TRANSFER
    {
        return Err(HognetSdkError::InvalidFileTransfer);
    }

    for target in &ready.relay_targets {
        if target.endpoints.is_empty() {
            return Err(HognetSdkError::InvalidFileTransfer);
        }
    }

    let offered_items = storage.list_file_items(&ready.transfer_id).await?;
    if offered_items.len() != ready.files.len() {
        return Err(HognetSdkError::InvalidFileTransfer);
    }
    let mut manifest_file_ids = ready
        .files
        .iter()
        .map(|file| file.file_id.clone())
        .collect::<Vec<_>>();
    manifest_file_ids.sort();
    manifest_file_ids.dedup();
    if manifest_file_ids.len() != ready.files.len() {
        return Err(HognetSdkError::InvalidFileTransfer);
    }

    let mut total_size = 0_u64;
    let mut total_encrypted_size = 0_u64;
    for manifest in &ready.files {
        let Some(offered) = offered_items
            .iter()
            .find(|item| item.file_id == manifest.file_id)
        else {
            return Err(HognetSdkError::InvalidFileTransfer);
        };
        if offered.file_name != manifest.file_name
            || offered.mime_type != manifest.mime_type
            || offered.presentation != presentation_string(&manifest.presentation)
            || offered.size != manifest.size
            || manifest.size == 0
            || manifest.chunks.is_empty()
        {
            return Err(HognetSdkError::InvalidFileTransfer);
        }
        validate_protocol_voice_metadata(
            &manifest.presentation,
            manifest.size,
            manifest.mime_type.as_str(),
            manifest.voice.as_ref(),
        )?;
        validate_protocol_video_note_manifest_metadata(
            &manifest.presentation,
            manifest.size,
            manifest.mime_type.as_str(),
            manifest.thumbnail.as_ref(),
            manifest.video_note.as_ref(),
        )?;
        let stored_voice = storage
            .get_voice_message_metadata(&manifest.file_id)
            .await?;
        if stored_voice
            .as_ref()
            .map(|voice| (voice.duration_millis, voice.waveform.as_slice()))
            != manifest
                .voice
                .as_ref()
                .map(|voice| (voice.duration_millis, voice.waveform.as_slice()))
        {
            return Err(HognetSdkError::InvalidFileTransfer);
        }
        let stored_video_note = storage
            .get_video_note_message_metadata(&manifest.file_id)
            .await?;
        if stored_video_note.as_ref().map(|video_note| {
            (
                video_note.duration_millis,
                video_note.width,
                video_note.height,
            )
        }) != manifest.video_note.as_ref().map(|video_note| {
            (
                video_note.duration_millis,
                video_note.width,
                video_note.height,
            )
        }) {
            return Err(HognetSdkError::InvalidFileTransfer);
        }
        let expected_chunk_count = chunk_count(manifest.size)?;
        if manifest.chunks.len() != usize::try_from(expected_chunk_count).unwrap_or(usize::MAX) {
            return Err(HognetSdkError::InvalidFileTransfer);
        }
        total_size = total_size
            .checked_add(manifest.size)
            .ok_or(HognetSdkError::InvalidFileTransfer)?;

        for (expected_index, chunk) in manifest.chunks.iter().enumerate() {
            let expected_chunk_size =
                expected_ciphertext_chunk_size(manifest.size, expected_index)?;
            if chunk.index != expected_index as u32 || u64::from(chunk.size) != expected_chunk_size
            {
                return Err(HognetSdkError::InvalidFileTransfer);
            }
            total_encrypted_size = total_encrypted_size
                .checked_add(u64::from(chunk.size))
                .ok_or(HognetSdkError::InvalidFileTransfer)?;
        }
    }

    if total_size != existing.total_size
        || total_size > MAX_FILE_TRANSFER_BYTES
        || total_encrypted_size > MAX_FILE_TRANSFER_BYTES
    {
        return Err(HognetSdkError::InvalidFileTransfer);
    }

    Ok(())
}

pub(super) fn validate_incoming_control_message(
    transfer: &StoredFileTransfer,
    message: &MessageSend,
    expected_direction: FileTransferDirection,
) -> Result<(), HognetSdkError> {
    match expected_direction {
        FileTransferDirection::Incoming => {
            if transfer.direction != FileTransferDirection::Incoming
                || transfer.sender != message.sender
                || transfer.recipient != message.recipient
            {
                return Err(HognetSdkError::InvalidFileTransfer);
            }
        }
        FileTransferDirection::Outgoing => {
            if transfer.direction != FileTransferDirection::Outgoing
                || transfer.sender != message.recipient
                || transfer.recipient != message.sender
            {
                return Err(HognetSdkError::InvalidFileTransfer);
            }
        }
    }

    Ok(())
}

pub(super) async fn validate_received_ack(
    storage: &SqliteStorage,
    transfer: &StoredFileTransfer,
    ack: &FileReceivedAck,
) -> Result<(), HognetSdkError> {
    if !matches!(
        transfer.status,
        FileTransferStatus::Ready | FileTransferStatus::StoredLocal
    ) || ack.file_ids.is_empty()
    {
        return Err(HognetSdkError::InvalidFileTransfer);
    }

    let items = storage.list_file_items(&ack.transfer_id).await?;
    let mut unique_file_ids = ack.file_ids.clone();
    unique_file_ids.sort();
    unique_file_ids.dedup();
    if ack.file_ids.len() != items.len()
        || unique_file_ids.len() != ack.file_ids.len()
        || ack
            .file_ids
            .iter()
            .any(|file_id| !items.iter().any(|item| item.file_id == *file_id))
    {
        return Err(HognetSdkError::InvalidFileTransfer);
    }

    Ok(())
}
