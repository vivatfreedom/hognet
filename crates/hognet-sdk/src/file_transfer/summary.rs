use super::*;

pub async fn get_file_transfer_summary(
    storage: &SqliteStorage,
    transfer_id: String,
) -> Result<FileTransferSummary, HognetSdkError> {
    file_transfer_summary(storage, &FileTransferId(transfer_id)).await
}

pub(super) async fn file_transfer_summary(
    storage: &SqliteStorage,
    transfer_id: &FileTransferId,
) -> Result<FileTransferSummary, HognetSdkError> {
    let transfer = storage
        .get_file_transfer(transfer_id)
        .await?
        .ok_or(HognetSdkError::InvalidFileTransfer)?;
    file_transfer_summary_from_transfer(storage, transfer).await
}

pub(crate) async fn file_transfer_summary_from_transfer(
    storage: &SqliteStorage,
    transfer: StoredFileTransfer,
) -> Result<FileTransferSummary, HognetSdkError> {
    let contact_user_id = match transfer.direction {
        FileTransferDirection::Outgoing => transfer.recipient.0.clone(),
        FileTransferDirection::Incoming => transfer.sender.0.clone(),
    };
    let files = storage.list_file_items(&transfer.transfer_id).await?;
    let mut summaries = Vec::with_capacity(files.len());
    for item in files {
        let voice = storage.get_voice_message_metadata(&item.file_id).await?;
        let video_note = storage
            .get_video_note_message_metadata(&item.file_id)
            .await?;
        summaries.push(file_item_summary(item, voice, video_note));
    }

    Ok(FileTransferSummary {
        transfer_id: transfer.transfer_id.0,
        message_id: transfer.message_id.0,
        contact_user_id,
        direction: transfer.direction.as_str().to_owned(),
        status: transfer.status.as_str().to_owned(),
        presentation: transfer.presentation,
        caption: transfer.caption,
        total_size: transfer.total_size,
        created_at_millis: transfer.created_at.0,
        ready_at_millis: transfer.ready_at.map(|timestamp| timestamp.0),
        expires_at_millis: transfer.expires_at.map(|timestamp| timestamp.0),
        files: summaries,
    })
}

fn file_item_summary(
    item: StoredFileItem,
    voice: Option<StoredVoiceMessageMetadata>,
    video_note: Option<StoredVideoNoteMessageMetadata>,
) -> FileItemSummary {
    let voice = if item.presentation == "voice" {
        voice
    } else {
        None
    };
    let video_note = if item.presentation == "video_note" {
        video_note
    } else {
        None
    };
    FileItemSummary {
        file_id: item.file_id.0,
        file_name: item.file_name,
        mime_type: item.mime_type,
        presentation: item.presentation,
        size: item.size,
        local_path: item.local_path,
        status: item.status.as_str().to_owned(),
        voice_duration_millis: voice.as_ref().map(|metadata| metadata.duration_millis),
        voice_waveform: voice.map(|metadata| metadata.waveform),
        video_note_duration_millis: video_note.as_ref().map(|metadata| metadata.duration_millis),
        video_note_width: video_note.as_ref().map(|metadata| metadata.width),
        video_note_height: video_note.as_ref().map(|metadata| metadata.height),
        video_note_thumbnail_mime_type: video_note
            .as_ref()
            .map(|metadata| metadata.thumbnail_mime_type.clone()),
        video_note_thumbnail_width: video_note.as_ref().map(|metadata| metadata.thumbnail_width),
        video_note_thumbnail_height: video_note
            .as_ref()
            .map(|metadata| metadata.thumbnail_height),
        video_note_thumbnail_bytes: video_note.map(|metadata| metadata.thumbnail_bytes),
    }
}
