use super::*;

pub(super) async fn save_outgoing_offer(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    recipient: &UserId,
    message_id: &MessageId,
    offer: &FileOffer,
    inputs: &[ValidatedFileInput],
) -> Result<(), HognetSdkError> {
    storage
        .save_file_transfer(StoredFileTransfer {
            transfer_id: offer.transfer_id.clone(),
            message_id: message_id.clone(),
            sender: identity.user_id.clone(),
            recipient: recipient.clone(),
            direction: FileTransferDirection::Outgoing,
            status: FileTransferStatus::Offered,
            presentation: presentation_string(&offer.presentation).to_owned(),
            caption: offer.caption.clone(),
            total_size: offer.total_size,
            created_at: offer.created_at,
            ready_at: None,
            expires_at: Some(offer.upload_expires_at),
            relay_targets_json: None,
        })
        .await?;

    for (index, input) in inputs.iter().enumerate() {
        let file_id = make_file_id(&offer.transfer_id, index, input);
        storage
            .save_file_item_with_media_metadata(
                StoredFileItem {
                    file_id: file_id.clone(),
                    transfer_id: offer.transfer_id.clone(),
                    file_name: input.file_name.clone(),
                    mime_type: input.mime_type.clone(),
                    presentation: presentation_string(&input.presentation).to_owned(),
                    size: input.size,
                    file_hash: input.source_hash.to_vec(),
                    local_path: Some(input.path.clone()),
                    status: FileItemStatus::Pending,
                    file_key: None,
                },
                stored_voice_from_input(&file_id, input),
                stored_video_note_from_input(&file_id, input),
            )
            .await?;
    }

    Ok(())
}

pub(super) async fn save_offer_message(
    storage: &SqliteStorage,
    message: &MessageSend,
    offer: &FileOffer,
    delivery_status: MessageDeliveryStatus,
) -> Result<(), HognetSdkError> {
    storage
        .save_message(StoredMessage {
            message_id: message.message_id.clone(),
            sender: message.sender.clone(),
            recipient: message.recipient.clone(),
            ciphertext: offer_text(offer).into_bytes(),
            created_at: message.created_at,
            delivery_status,
            reply: offer.reply_to.clone().map(stored_reply_from_protocol),
            forwarded: offer
                .forwarded_from
                .clone()
                .map(crate::stored_forward_from_protocol),
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await?;

    Ok(())
}

pub(super) async fn save_ready_metadata(
    storage: &SqliteStorage,
    transfer: &mut StoredFileTransfer,
    prepared_files: &[PreparedFile],
    ready: &FileReady,
    status: FileTransferStatus,
) -> Result<(), HognetSdkError> {
    transfer.status = status;
    transfer.ready_at = Some(ready.ready_at);
    transfer.expires_at = Some(ready.expires_at);
    transfer.relay_targets_json = Some(
        serde_json::to_string(&ready.relay_targets)
            .map_err(|_| HognetSdkError::InvalidFileTransfer)?,
    );
    storage.save_file_transfer(transfer.clone()).await?;

    for file in prepared_files {
        storage
            .save_file_item_with_media_metadata(
                file.item.clone(),
                stored_voice_from_protocol(&file.manifest.file_id, file.manifest.voice.as_ref()),
                stored_video_note_from_ready_manifest(
                    storage,
                    &file.manifest.file_id,
                    file.manifest.video_note.as_ref(),
                )
                .await?,
            )
            .await?;
        for chunk in &file.chunks {
            storage
                .save_file_chunk(StoredFileChunk {
                    file_id: file.item.file_id.clone(),
                    chunk_index: chunk.manifest.index,
                    blob_id: chunk.manifest.blob_id.clone(),
                    relay_id: ready
                        .relay_targets
                        .first()
                        .map(|target| target.relay_id.clone()),
                    size: chunk.manifest.size,
                    plaintext_hash: chunk.manifest.plaintext_hash.to_vec(),
                    ciphertext_hash: chunk.manifest.ciphertext_hash.to_vec(),
                    status: FileChunkStatus::Uploaded,
                    nonce: Some(chunk.manifest.nonce.to_vec()),
                })
                .await?;
        }
    }

    Ok(())
}

pub(super) async fn save_ready_files(
    storage: &SqliteStorage,
    ready: &FileReady,
) -> Result<(), HognetSdkError> {
    let relay_id = ready
        .relay_targets
        .first()
        .map(|target| target.relay_id.clone());

    for file in &ready.files {
        storage
            .save_file_item_with_media_metadata(
                StoredFileItem {
                    file_id: file.file_id.clone(),
                    transfer_id: ready.transfer_id.clone(),
                    file_name: file.file_name.clone(),
                    mime_type: file.mime_type.clone(),
                    presentation: presentation_string(&file.presentation).to_owned(),
                    size: file.size,
                    file_hash: file.file_hash.to_vec(),
                    local_path: None,
                    status: FileItemStatus::Ready,
                    file_key: Some(file.file_key.to_vec()),
                },
                stored_voice_from_protocol(&file.file_id, file.voice.as_ref()),
                stored_video_note_from_ready_manifest(
                    storage,
                    &file.file_id,
                    file.video_note.as_ref(),
                )
                .await?,
            )
            .await?;
        for chunk in &file.chunks {
            storage
                .save_file_chunk(StoredFileChunk {
                    file_id: file.file_id.clone(),
                    chunk_index: chunk.index,
                    blob_id: chunk.blob_id.clone(),
                    relay_id: relay_id.clone(),
                    size: chunk.size,
                    plaintext_hash: chunk.plaintext_hash.to_vec(),
                    ciphertext_hash: chunk.ciphertext_hash.to_vec(),
                    status: FileChunkStatus::Pending,
                    nonce: Some(chunk.nonce.to_vec()),
                })
                .await?;
        }
    }

    Ok(())
}

pub(super) fn stored_voice_from_protocol(
    file_id: &FileId,
    voice: Option<&hognet_protocol::VoiceMessageMetadata>,
) -> Option<StoredVoiceMessageMetadata> {
    voice.map(|voice| StoredVoiceMessageMetadata {
        file_id: file_id.clone(),
        duration_millis: voice.duration_millis,
        waveform: voice.waveform.clone(),
    })
}

pub(super) fn stored_video_note_from_protocol_offer(
    file_id: &FileId,
    video_note: Option<&hognet_protocol::VideoNoteMessageMetadata>,
    thumbnail: Option<&hognet_protocol::VideoNoteThumbnail>,
) -> Option<StoredVideoNoteMessageMetadata> {
    match (video_note, thumbnail) {
        (Some(video_note), Some(thumbnail)) => Some(StoredVideoNoteMessageMetadata {
            file_id: file_id.clone(),
            duration_millis: video_note.duration_millis,
            width: video_note.width,
            height: video_note.height,
            thumbnail_mime_type: thumbnail.mime_type.clone(),
            thumbnail_width: thumbnail.width,
            thumbnail_height: thumbnail.height,
            thumbnail_bytes: thumbnail.bytes.clone(),
            thumbnail_hash: thumbnail.thumbnail_hash.to_vec(),
        }),
        _ => None,
    }
}

fn stored_voice_from_input(
    file_id: &FileId,
    input: &ValidatedFileInput,
) -> Option<StoredVoiceMessageMetadata> {
    input
        .voice
        .as_ref()
        .map(|voice| StoredVoiceMessageMetadata {
            file_id: file_id.clone(),
            duration_millis: voice.duration_millis,
            waveform: voice.waveform.clone(),
        })
}

fn stored_video_note_from_input(
    file_id: &FileId,
    input: &ValidatedFileInput,
) -> Option<StoredVideoNoteMessageMetadata> {
    match (
        input.video_note.as_ref(),
        input.video_note_thumbnail.as_ref(),
    ) {
        (Some(video_note), Some(thumbnail)) => Some(StoredVideoNoteMessageMetadata {
            file_id: file_id.clone(),
            duration_millis: video_note.duration_millis,
            width: video_note.width,
            height: video_note.height,
            thumbnail_mime_type: thumbnail.mime_type.clone(),
            thumbnail_width: thumbnail.width,
            thumbnail_height: thumbnail.height,
            thumbnail_bytes: thumbnail.bytes.clone(),
            thumbnail_hash: digest32(&thumbnail.bytes).to_vec(),
        }),
        _ => None,
    }
}

async fn stored_video_note_from_ready_manifest(
    storage: &SqliteStorage,
    file_id: &FileId,
    video_note: Option<&hognet_protocol::VideoNoteMessageMetadata>,
) -> Result<Option<StoredVideoNoteMessageMetadata>, HognetSdkError> {
    let Some(video_note) = video_note else {
        return Ok(None);
    };
    let stored = storage
        .get_video_note_message_metadata(file_id)
        .await?
        .ok_or(HognetSdkError::InvalidFileTransfer)?;
    if stored.duration_millis != video_note.duration_millis
        || stored.width != video_note.width
        || stored.height != video_note.height
    {
        return Err(HognetSdkError::InvalidFileTransfer);
    }

    Ok(Some(stored))
}
