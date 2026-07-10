use super::*;

pub async fn download_file_transfer(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    transfer_id: String,
    output_dir: String,
    now_millis: i64,
) -> Result<FileTransferSummary, HognetSdkError> {
    download_file_transfer_with_progress(
        storage,
        identity,
        transfer_id,
        output_dir,
        now_millis,
        FileDownloadOptions::new(FileDownloadCancelToken::new(), |_| {}),
    )
    .await
}

pub async fn download_file_transfer_with_progress(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    transfer_id: String,
    output_dir: String,
    now_millis: i64,
    options: FileDownloadOptions<impl Fn(FileDownloadProgress) + Send + Sync>,
) -> Result<FileTransferSummary, HognetSdkError> {
    let FileDownloadOptions {
        cancel_token,
        on_progress,
    } = options;
    let transfer_id = FileTransferId(transfer_id);
    let transfer = storage
        .get_file_transfer(&transfer_id)
        .await?
        .ok_or(HognetSdkError::InvalidFileTransfer)?;
    if transfer.recipient != identity.user_id
        || !matches!(
            transfer.status,
            FileTransferStatus::Ready | FileTransferStatus::Downloading
        )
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
    let relay_targets = relay_targets(&transfer)?;
    let transfer_total_bytes = transfer.total_size;
    let output_dir = PathBuf::from(output_dir);
    fs::create_dir_all(&output_dir).map_err(file_io_error)?;
    let items = storage.list_file_items(&transfer_id).await?;

    storage
        .update_file_transfer_status(&transfer_id, FileTransferStatus::Downloading)
        .await?;

    let mut received_file_ids = Vec::new();
    let mut downloaded_files = Vec::new();
    let mut active_temp_path: Option<PathBuf> = None;
    macro_rules! fail_download {
        ($error:expr) => {{
            if let Some(path) = active_temp_path.take() {
                let _ = fs::remove_file(path);
            }
            cleanup_downloaded_files(&downloaded_files);
            let _ = storage
                .update_file_transfer_status(&transfer_id, FileTransferStatus::Ready)
                .await;
            return Err($error);
        }};
    }
    macro_rules! fail_if_cancelled {
        () => {{
            if cancel_token.is_cancelled() {
                fail_download!(HognetSdkError::FileTransferCanceled);
            }
        }};
    }
    let mut transfer_downloaded_bytes = 0_u64;
    for item in items {
        fail_if_cancelled!();
        let Some(file_key_bytes) = item.file_key.as_deref() else {
            fail_download!(HognetSdkError::InvalidFileTransfer);
        };
        let file_key = match fixed_32(file_key_bytes) {
            Ok(file_key) => file_key,
            Err(error) => fail_download!(error),
        };
        let chunks = match storage.list_file_chunks(&item.file_id).await {
            Ok(chunks) => chunks,
            Err(error) => fail_download!(HognetSdkError::from(error)),
        };
        let local_path = unique_output_path(&output_dir, &item.file_name);
        let temporary_path = temporary_output_path(&local_path);
        active_temp_path = Some(temporary_path.clone());
        let mut output = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary_path)
            .map_err(file_io_error)
        {
            Ok(output) => output,
            Err(error) => fail_download!(error),
        };
        let mut file_hasher = Sha256::new();
        let mut written_size = 0_u64;

        for chunk in &chunks {
            fail_if_cancelled!();
            let encrypted_bytes = match download_chunk_from_targets(
                storage,
                &relay_targets,
                identity,
                &transfer.sender,
                &transfer_id,
                chunk,
                now_millis,
            )
            .await
            {
                Ok(bytes) => bytes,
                Err(error) => fail_download!(error),
            };
            fail_if_cancelled!();
            if let Err(error) = verify_hash(&encrypted_bytes, &chunk.ciphertext_hash) {
                fail_download!(error);
            }
            let Some(nonce_bytes) = chunk.nonce.as_deref() else {
                fail_download!(HognetSdkError::InvalidFileTransfer);
            };
            let nonce = match fixed_24(nonce_bytes) {
                Ok(nonce) => nonce,
                Err(error) => fail_download!(error),
            };
            let encrypted = EncryptedFileChunk {
                nonce,
                ciphertext: encrypted_bytes,
            };
            let plaintext = match decrypt_file_chunk(&file_key, &encrypted)
                .map_err(|_| HognetSdkError::FileTransferFailed("chunk decryption failed".into()))
            {
                Ok(plaintext) => plaintext,
                Err(error) => fail_download!(error),
            };
            if let Err(error) = verify_hash(&plaintext, &chunk.plaintext_hash) {
                fail_download!(error);
            }
            file_hasher.update(&plaintext);
            let new_size = written_size
                .checked_add(plaintext.len() as u64)
                .ok_or_else(|| HognetSdkError::FileTransferFailed("file too large".to_owned()));
            let new_size = match new_size {
                Ok(new_size) => new_size,
                Err(error) => fail_download!(error),
            };
            if new_size > item.size {
                fail_download!(HognetSdkError::FileTransferFailed(
                    "downloaded file is larger than manifest".to_owned(),
                ));
            }
            written_size = new_size;
            if let Err(error) = output.write_all(&plaintext).map_err(file_io_error) {
                fail_download!(error);
            }
            let new_transfer_downloaded_bytes = transfer_downloaded_bytes
                .checked_add(plaintext.len() as u64)
                .ok_or_else(|| HognetSdkError::FileTransferFailed("file too large".to_owned()));
            transfer_downloaded_bytes = match new_transfer_downloaded_bytes {
                Ok(transfer_downloaded_bytes) => transfer_downloaded_bytes,
                Err(error) => fail_download!(error),
            };
            on_progress(FileDownloadProgress {
                transfer_id: transfer_id.0.clone(),
                file_id: item.file_id.0.clone(),
                file_name: item.file_name.clone(),
                downloaded_bytes: written_size,
                total_bytes: item.size,
                transfer_downloaded_bytes,
                transfer_total_bytes,
            });
        }

        fail_if_cancelled!();
        if let Err(error) = output.flush().map_err(file_io_error) {
            fail_download!(error);
        }
        drop(output);
        let final_hash = file_hasher.finalize();
        if final_hash.as_slice() != item.file_hash.as_slice() {
            fail_download!(HognetSdkError::FileTransferFailed(
                "final file hash mismatch".to_owned(),
            ));
        }
        if written_size != item.size {
            fail_download!(HognetSdkError::FileTransferFailed(
                "downloaded file size mismatch".to_owned(),
            ));
        }

        let item_presentation = match parse_presentation(&item.presentation) {
            Ok(presentation) => presentation,
            Err(error) => fail_download!(error),
        };
        if item_presentation == FilePresentation::VideoNote {
            let video_note = match storage.get_video_note_message_metadata(&item.file_id).await {
                Ok(Some(video_note)) => video_note,
                Ok(None) => fail_download!(HognetSdkError::InvalidFileTransfer),
                Err(error) => fail_download!(HognetSdkError::from(error)),
            };
            let path = temporary_path.to_string_lossy();
            if let Err(error) = validate_protocol_video_note_mp4_file(
                path.as_ref(),
                &hognet_protocol::VideoNoteMessageMetadata {
                    duration_millis: video_note.duration_millis,
                    width: video_note.width,
                    height: video_note.height,
                },
            ) {
                fail_download!(error);
            }
        }

        if let Err(error) = persist_temp_file(&temporary_path, &local_path) {
            fail_download!(error);
        }
        fail_if_cancelled!();
        active_temp_path = None;
        downloaded_files.push((item.file_id.clone(), local_path));
        received_file_ids.push(item.file_id);
    }

    fail_if_cancelled!();
    if let Err(error) =
        send_file_received_ack(storage, identity, &transfer, received_file_ids, now_millis).await
    {
        cleanup_downloaded_files(&downloaded_files);
        storage
            .update_file_transfer_status(&transfer_id, FileTransferStatus::Ready)
            .await?;
        return Err(error);
    }

    for (file_id, local_path) in &downloaded_files {
        storage
            .mark_file_item_stored_local(
                file_id,
                local_path.to_string_lossy(),
                FileItemStatus::StoredLocal,
            )
            .await?;
        storage.archive_file_chunks(file_id).await?;
    }

    storage
        .update_file_transfer_status(&transfer_id, FileTransferStatus::StoredLocal)
        .await?;

    let _ = acknowledge_blob_session(
        storage,
        &relay_targets,
        identity,
        &transfer.sender,
        &transfer_id,
        now_millis,
    )
    .await;

    file_transfer_summary(storage, &transfer_id).await
}

async fn send_file_received_ack(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    transfer: &StoredFileTransfer,
    file_ids: Vec<FileId>,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let contact = find_contact(storage, &transfer.sender).await?;
    let message = encrypt_direct_message_for_identity(
        storage,
        identity,
        &contact,
        DirectMessagePayload::FileReceivedAck(FileReceivedAck {
            transfer_id: transfer.transfer_id.clone(),
            file_ids,
            received_at: Timestamp(now_millis),
        }),
        Timestamp(now_millis),
    )
    .await?;

    send_direct_message_via_any_relay(storage, identity, &message, now_millis).await
}
