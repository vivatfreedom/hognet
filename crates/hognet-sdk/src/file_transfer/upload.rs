use super::*;

pub async fn upload_file_transfer(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    transfer_id: String,
    now_millis: i64,
) -> Result<FileTransferSummary, HognetSdkError> {
    upload_file_transfer_with_progress(
        storage,
        identity,
        transfer_id,
        now_millis,
        FileUploadOptions::new(FileUploadCancelToken::new(), |_| {}),
    )
    .await
}

pub async fn upload_file_transfer_with_progress(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    transfer_id: String,
    now_millis: i64,
    options: FileUploadOptions<impl Fn(FileUploadProgress) + Send + Sync>,
) -> Result<FileTransferSummary, HognetSdkError> {
    let transfer_id = FileTransferId(transfer_id);
    let mut transfer = storage
        .get_file_transfer(&transfer_id)
        .await?
        .ok_or(HognetSdkError::InvalidFileTransfer)?;
    if transfer.sender != identity.user_id || transfer.direction != FileTransferDirection::Outgoing
    {
        return Err(HognetSdkError::InvalidFileTransfer);
    }
    if transfer
        .expires_at
        .is_some_and(|expires_at| now_millis >= expires_at.0)
    {
        storage
            .update_file_transfer_status(&transfer_id, FileTransferStatus::Expired)
            .await?;
        return Err(HognetSdkError::InvalidFileTransfer);
    }

    storage
        .update_file_transfer_status(&transfer_id, FileTransferStatus::Uploading)
        .await?;

    let upload_result = async {
        let contact = find_contact(storage, &transfer.recipient).await?;
        let items = storage.list_file_items(&transfer_id).await?;
        let prepared_files = prepare_files_for_upload(storage, &items).await?;
        let upload_targets = select_blob_upload_targets(
            storage,
            identity,
            &transfer.recipient,
            now_millis,
            transfer.total_size,
        )
        .await?;
        let (relay_target, expires_at) = upload_prepared_files(
            &upload_targets,
            identity,
            &transfer,
            &prepared_files,
            now_millis,
            options,
        )
        .await?;
        let ready = FileReady {
            transfer_id: transfer_id.clone(),
            files: prepared_files
                .iter()
                .map(|file| file.manifest.clone())
                .collect(),
            relay_targets: vec![relay_target],
            ready_at: Timestamp(now_millis),
            expires_at,
        };
        let ready_message = encrypt_direct_message_for_identity(
            storage,
            identity,
            &contact,
            DirectMessagePayload::FileReady(ready.clone()),
            Timestamp(now_millis),
        )
        .await?;

        Ok::<_, HognetSdkError>((prepared_files, ready, ready_message))
    }
    .await;
    let (prepared_files, ready, ready_message) = match upload_result {
        Ok(result) => result,
        Err(error) => {
            storage
                .update_file_transfer_status(&transfer_id, FileTransferStatus::Failed)
                .await?;
            return Err(error);
        }
    };
    if let Err(error) =
        send_direct_message_via_any_relay(storage, identity, &ready_message, now_millis).await
    {
        save_ready_metadata(
            storage,
            &mut transfer,
            &prepared_files,
            &ready,
            FileTransferStatus::Failed,
        )
        .await?;
        return Err(file_ready_delivery_failed(error));
    }

    save_ready_metadata(
        storage,
        &mut transfer,
        &prepared_files,
        &ready,
        FileTransferStatus::Ready,
    )
    .await?;

    file_transfer_summary(storage, &transfer_id).await
}

fn file_ready_delivery_failed(error: HognetSdkError) -> HognetSdkError {
    HognetSdkError::FileTransferFailed(format!("file ready delivery failed: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_delivery_error_names_ready_stage() {
        let error = file_ready_delivery_failed(HognetSdkError::RelayDeliveryFailed);

        let HognetSdkError::FileTransferFailed(message) = error else {
            panic!("expected file transfer failure, got {error:?}");
        };
        assert!(message.contains("file ready delivery failed"));
        assert!(message.contains("relay delivery failed"));
    }
}
