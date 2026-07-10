use super::*;
use hognet_protocol::MessageForwardRef;

#[allow(clippy::too_many_arguments)]
pub async fn create_file_offer(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    recipient_user_id: String,
    files: Vec<FileTransferInput>,
    created_at_millis: i64,
    upload_expires_at_millis: i64,
    caption: Option<String>,
    reply_to: Option<MessageReplyRef>,
    forwarded_from: Option<MessageForwardRef>,
) -> Result<FileTransferSummary, HognetSdkError> {
    let recipient = UserId(recipient_user_id);
    if upload_expires_at_millis <= created_at_millis {
        return Err(HognetSdkError::InvalidFileTransfer);
    }
    let inputs = validate_file_inputs(files)?;
    let total_size = inputs.iter().map(|file| file.size).sum::<u64>();
    let transfer_id = make_transfer_id(&identity.user_id, &recipient, created_at_millis, &inputs);
    let contact = find_contact(storage, &recipient).await?;
    let caption = normalize_caption(caption);
    let offer_items = inputs
        .iter()
        .enumerate()
        .map(|(index, file)| FileOfferItem {
            file_id: make_file_id(&transfer_id, index, file),
            file_name: file.file_name.clone(),
            mime_type: file.mime_type.clone(),
            presentation: file.presentation.clone(),
            size: file.size,
            chunk_count: file.chunk_count,
            voice: file
                .voice
                .as_ref()
                .map(|voice| hognet_protocol::VoiceMessageMetadata {
                    duration_millis: voice.duration_millis,
                    waveform: voice.waveform.clone(),
                }),
            video_note: file.video_note.as_ref().map(|video_note| {
                hognet_protocol::VideoNoteMessageMetadata {
                    duration_millis: video_note.duration_millis,
                    width: video_note.width,
                    height: video_note.height,
                }
            }),
            video_note_thumbnail: file.video_note_thumbnail.as_ref().map(|thumbnail| {
                hognet_protocol::VideoNoteThumbnail {
                    mime_type: thumbnail.mime_type.clone(),
                    width: thumbnail.width,
                    height: thumbnail.height,
                    bytes: thumbnail.bytes.clone(),
                    thumbnail_hash: digest32(&thumbnail.bytes),
                }
            }),
        })
        .collect::<Vec<_>>();
    let presentation = transfer_presentation(&offer_items);
    let offer = FileOffer {
        transfer_id: transfer_id.clone(),
        files: offer_items.clone(),
        presentation: presentation.clone(),
        total_size,
        created_at: Timestamp(created_at_millis),
        upload_expires_at: Timestamp(upload_expires_at_millis),
        caption,
        reply_to,
        forwarded_from,
    };
    let message = encrypt_direct_message_for_identity(
        storage,
        identity,
        &contact,
        DirectMessagePayload::FileOffer(offer.clone()),
        Timestamp(created_at_millis),
    )
    .await?;

    save_offer_message(
        storage,
        &message.payload,
        &offer,
        MessageDeliveryStatus::Failed,
    )
    .await?;
    save_outgoing_offer(
        storage,
        identity,
        &recipient,
        &message.payload.message_id,
        &offer,
        &inputs,
    )
    .await?;
    send_direct_message_via_any_relay(storage, identity, &message, created_at_millis).await?;
    storage
        .update_message_delivery_status(&message.payload.message_id, MessageDeliveryStatus::Sent)
        .await?;

    file_transfer_summary(storage, &transfer_id).await
}

fn normalize_caption(caption: Option<String>) -> Option<String> {
    caption
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}
