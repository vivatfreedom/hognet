use hognet_crypto::encrypt_file_chunk;
use hognet_protocol::{FileChunkManifest, FileManifest};
use hognet_storage::{FileItemStatus, SqliteStorage, StoredFileItem};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read};

use crate::HognetSdkError;

use super::support::{
    digest32, file_io_error, fixed_32, fixed_digest, make_blob_id, parse_presentation,
};
use super::types::{FILE_CHUNK_BYTES, PreparedChunk, PreparedFile};
use super::validation::{
    validate_protocol_video_note_manifest_metadata, validate_protocol_voice_metadata,
};

pub(super) async fn prepare_files_for_upload(
    storage: &SqliteStorage,
    items: &[StoredFileItem],
) -> Result<Vec<PreparedFile>, HognetSdkError> {
    let mut files = Vec::with_capacity(items.len());

    for item in items {
        let path = item
            .local_path
            .as_ref()
            .ok_or(HognetSdkError::InvalidFileTransfer)?;
        let offered_hash = fixed_32(&item.file_hash)?;
        let presentation = parse_presentation(&item.presentation)?;
        let voice = storage
            .get_voice_message_metadata(&item.file_id)
            .await?
            .map(|voice| hognet_protocol::VoiceMessageMetadata {
                duration_millis: voice.duration_millis,
                waveform: voice.waveform,
            });
        let video_note = storage
            .get_video_note_message_metadata(&item.file_id)
            .await?
            .map(|video_note| hognet_protocol::VideoNoteMessageMetadata {
                duration_millis: video_note.duration_millis,
                width: video_note.width,
                height: video_note.height,
            });
        validate_protocol_voice_metadata(
            &presentation,
            item.size,
            item.mime_type.as_str(),
            voice.as_ref(),
        )?;
        validate_protocol_video_note_manifest_metadata(
            &presentation,
            item.size,
            item.mime_type.as_str(),
            None,
            video_note.as_ref(),
        )?;
        let mut source = File::open(path).map_err(file_io_error)?;
        let mut file_key = [0_u8; 32];
        OsRng.fill_bytes(&mut file_key);
        let mut index = 0_u32;
        let mut chunks = Vec::new();
        let mut file_hasher = Sha256::new();
        let mut buffer = vec![0_u8; FILE_CHUNK_BYTES];
        let mut total_read = 0_u64;

        loop {
            let read = source.read(&mut buffer).map_err(file_io_error)?;
            if read == 0 {
                break;
            }

            let plaintext = &buffer[..read];
            total_read = total_read
                .checked_add(u64::try_from(read).map_err(|_| HognetSdkError::InvalidFileTransfer)?)
                .ok_or(HognetSdkError::InvalidFileTransfer)?;
            if total_read > item.size {
                return Err(HognetSdkError::InvalidFileTransfer);
            }
            file_hasher.update(plaintext);
            let plaintext_hash = digest32(plaintext);
            let encrypted = encrypt_file_chunk(&file_key, plaintext).map_err(|_| {
                HognetSdkError::FileTransferFailed("chunk encryption failed".into())
            })?;
            let ciphertext_hash = digest32(&encrypted.ciphertext);
            let blob_id = make_blob_id(&item.file_id, index);
            let size = u32::try_from(encrypted.ciphertext.len())
                .map_err(|_| HognetSdkError::InvalidFileTransfer)?;

            chunks.push(PreparedChunk {
                manifest: FileChunkManifest {
                    index,
                    size,
                    blob_id,
                    plaintext_hash,
                    ciphertext_hash,
                    nonce: encrypted.nonce,
                },
                encrypted,
                plaintext_size: u64::try_from(read)
                    .map_err(|_| HognetSdkError::InvalidFileTransfer)?,
            });
            index = index
                .checked_add(1)
                .ok_or(HognetSdkError::InvalidFileTransfer)?;
        }
        if total_read != item.size {
            return Err(HognetSdkError::InvalidFileTransfer);
        }

        let file_hash = fixed_digest(file_hasher);
        if file_hash != offered_hash {
            return Err(HognetSdkError::InvalidFileTransfer);
        }
        let mut ready_item = item.clone();
        ready_item.file_hash = file_hash.to_vec();
        ready_item.file_key = Some(file_key.to_vec());
        ready_item.status = FileItemStatus::Ready;

        files.push(PreparedFile {
            item: ready_item,
            manifest: FileManifest {
                file_id: item.file_id.clone(),
                file_name: item.file_name.clone(),
                mime_type: item.mime_type.clone(),
                presentation,
                size: item.size,
                file_hash,
                file_key,
                chunks: chunks.iter().map(|chunk| chunk.manifest.clone()).collect(),
                thumbnail: None,
                voice,
                video_note,
            },
            chunks,
        });
    }

    Ok(files)
}
