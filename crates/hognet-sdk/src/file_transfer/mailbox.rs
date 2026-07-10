use super::*;

pub async fn store_incoming_offer(
    storage: &SqliteStorage,
    message: &MessageSend,
    sender_profile: &PublicProfile,
    offer: FileOffer,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    validate_incoming_offer(&offer)?;
    if let Some(existing) = storage.get_file_transfer(&offer.transfer_id).await? {
        validate_incoming_control_message(&existing, message, FileTransferDirection::Incoming)?;
        if existing.status != FileTransferStatus::Offered {
            return Err(HognetSdkError::InvalidFileTransfer);
        }
    }
    let chat_text = incoming_offer_text(sender_profile, &offer);
    let reply = offer.reply_to.clone().map(stored_reply_from_protocol);
    let forwarded = offer
        .forwarded_from
        .clone()
        .map(crate::stored_forward_from_protocol);
    let transfer = StoredFileTransfer {
        transfer_id: offer.transfer_id.clone(),
        message_id: message.message_id.clone(),
        sender: message.sender.clone(),
        recipient: message.recipient.clone(),
        direction: FileTransferDirection::Incoming,
        status: FileTransferStatus::Offered,
        presentation: presentation_string(&offer.presentation).to_owned(),
        caption: offer.caption.clone(),
        total_size: offer.total_size,
        created_at: offer.created_at,
        ready_at: None,
        expires_at: Some(offer.upload_expires_at),
        relay_targets_json: None,
    };
    storage.save_file_transfer(transfer).await?;

    for item in offer.files {
        let file_id = item.file_id.clone();
        storage
            .save_file_item_with_media_metadata(
                StoredFileItem {
                    file_id: file_id.clone(),
                    transfer_id: offer.transfer_id.clone(),
                    file_name: item.file_name,
                    mime_type: item.mime_type,
                    presentation: presentation_string(&item.presentation).to_owned(),
                    size: item.size,
                    file_hash: Vec::new(),
                    local_path: None,
                    status: FileItemStatus::Pending,
                    file_key: None,
                },
                stored_voice_from_protocol(&file_id, item.voice.as_ref()),
                stored_video_note_from_protocol_offer(
                    &file_id,
                    item.video_note.as_ref(),
                    item.video_note_thumbnail.as_ref(),
                ),
            )
            .await?;
    }

    storage
        .save_message(StoredMessage {
            message_id: message.message_id.clone(),
            sender: message.sender.clone(),
            recipient: message.recipient.clone(),
            ciphertext: chat_text.into_bytes(),
            created_at: message.created_at,
            delivery_status: MessageDeliveryStatus::Sent,
            reply,
            forwarded,
            is_deleted: false,
            pending_delete: false,
            deleted_at: None,
            delete_event_message_id: None,
        })
        .await?;

    storage
        .save_contact(direct_message::contact_from_profile(
            sender_profile,
            Timestamp(now_millis),
        ))
        .await?;

    Ok(())
}

pub async fn handle_incoming_offer(
    storage: &SqliteStorage,
    message: &MessageSend,
    sender_profile: &PublicProfile,
    offer: FileOffer,
    now_millis: i64,
) -> Result<FileTransferMessageAction, HognetSdkError> {
    classify_file_transfer_apply_result(
        store_incoming_offer(storage, message, sender_profile, offer, now_millis).await,
    )
}

pub async fn store_incoming_ready(
    storage: &SqliteStorage,
    message: &MessageSend,
    sender_profile: &PublicProfile,
    ready: FileReady,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let existing = storage
        .get_file_transfer(&ready.transfer_id)
        .await?
        .ok_or(HognetSdkError::InvalidFileTransfer)?;
    validate_incoming_ready(&existing, message, &ready, storage).await?;
    let presentation = existing.presentation.clone();
    let total_size = ready.files.iter().map(|file| file.size).sum();
    let message_id = existing.message_id.clone();
    let transfer = StoredFileTransfer {
        transfer_id: ready.transfer_id.clone(),
        message_id,
        sender: message.sender.clone(),
        recipient: message.recipient.clone(),
        direction: FileTransferDirection::Incoming,
        status: FileTransferStatus::Ready,
        presentation,
        caption: existing.caption,
        total_size,
        created_at: existing.created_at,
        ready_at: Some(ready.ready_at),
        expires_at: Some(ready.expires_at),
        relay_targets_json: Some(
            serde_json::to_string(&ready.relay_targets)
                .map_err(|_| HognetSdkError::InvalidFileTransfer)?,
        ),
    };

    storage.save_file_transfer(transfer).await?;
    save_ready_files(storage, &ready).await?;
    storage
        .save_contact(direct_message::contact_from_profile(
            sender_profile,
            Timestamp(now_millis),
        ))
        .await?;

    Ok(())
}

pub async fn handle_incoming_ready(
    storage: &SqliteStorage,
    message: &MessageSend,
    sender_profile: &PublicProfile,
    ready: FileReady,
    now_millis: i64,
) -> Result<FileTransferMessageAction, HognetSdkError> {
    let Some(existing) = storage.get_file_transfer(&ready.transfer_id).await? else {
        return Ok(FileTransferMessageAction::RetryLater);
    };
    if validate_incoming_control_message(&existing, message, FileTransferDirection::Incoming)
        .is_err()
        || existing.status != FileTransferStatus::Offered
    {
        return Ok(FileTransferMessageAction::AckOnly);
    }

    classify_file_transfer_apply_result(
        store_incoming_ready(storage, message, sender_profile, ready, now_millis).await,
    )
}

pub async fn store_incoming_cancel(
    storage: &SqliteStorage,
    message: &MessageSend,
    cancel: FileCancel,
) -> Result<(), HognetSdkError> {
    let transfer = storage
        .get_file_transfer(&cancel.transfer_id)
        .await?
        .ok_or(HognetSdkError::InvalidFileTransfer)?;
    validate_incoming_control_message(&transfer, message, FileTransferDirection::Incoming)?;
    if transfer.status != FileTransferStatus::Offered {
        return Err(HognetSdkError::InvalidFileTransfer);
    }
    let status = match cancel.reason {
        FileCancelReason::Expired => FileTransferStatus::Expired,
        FileCancelReason::SenderCanceled | FileCancelReason::UploadFailed => {
            FileTransferStatus::Failed
        }
    };

    storage
        .update_file_transfer_status(&cancel.transfer_id, status)
        .await
        .map_err(HognetSdkError::from)
}

pub async fn handle_incoming_cancel(
    storage: &SqliteStorage,
    message: &MessageSend,
    cancel: FileCancel,
) -> Result<FileTransferMessageAction, HognetSdkError> {
    let Some(transfer) = storage.get_file_transfer(&cancel.transfer_id).await? else {
        return Ok(FileTransferMessageAction::AckOnly);
    };
    if validate_incoming_control_message(&transfer, message, FileTransferDirection::Incoming)
        .is_err()
        || transfer.status != FileTransferStatus::Offered
    {
        return Ok(FileTransferMessageAction::AckOnly);
    }

    classify_file_transfer_apply_result(store_incoming_cancel(storage, message, cancel).await)
}

pub async fn store_received_ack(
    storage: &SqliteStorage,
    message: &MessageSend,
    ack: FileReceivedAck,
) -> Result<(), HognetSdkError> {
    let transfer = storage
        .get_file_transfer(&ack.transfer_id)
        .await?
        .ok_or(HognetSdkError::InvalidFileTransfer)?;
    validate_incoming_control_message(&transfer, message, FileTransferDirection::Outgoing)?;
    validate_received_ack(storage, &transfer, &ack).await?;
    storage
        .update_file_transfer_status(&ack.transfer_id, FileTransferStatus::StoredLocal)
        .await?;

    Ok(())
}

pub async fn handle_received_ack(
    storage: &SqliteStorage,
    message: &MessageSend,
    ack: FileReceivedAck,
) -> Result<FileTransferMessageAction, HognetSdkError> {
    let Some(transfer) = storage.get_file_transfer(&ack.transfer_id).await? else {
        return Ok(FileTransferMessageAction::AckOnly);
    };
    if validate_incoming_control_message(&transfer, message, FileTransferDirection::Outgoing)
        .is_err()
        || !matches!(
            transfer.status,
            FileTransferStatus::Ready | FileTransferStatus::StoredLocal
        )
    {
        return Ok(FileTransferMessageAction::AckOnly);
    }

    classify_file_transfer_apply_result(store_received_ack(storage, message, ack).await)
}

fn classify_file_transfer_apply_result(
    result: Result<(), HognetSdkError>,
) -> Result<FileTransferMessageAction, HognetSdkError> {
    match result {
        Ok(()) => Ok(FileTransferMessageAction::Applied),
        Err(HognetSdkError::InvalidFileTransfer) => Ok(FileTransferMessageAction::AckOnly),
        Err(error) => Err(error),
    }
}
