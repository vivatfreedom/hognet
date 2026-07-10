use hognet_crypto::{
    Ed25519PublicKey, EncryptedMessage, PassphraseKdfParams, SignatureBytes, decrypt_message,
    derive_passphrase_key, encrypt_message, generate_passphrase_kdf_params, verify,
};
use hognet_identity::{LocalIdentity, derive_node_id, derive_user_id};
use hognet_protocol::{NodeDescriptor, NodeServices, RelayDescriptor};
use hognet_storage::{
    BackupRestoreMessagesSnapshot, BackupRestoreSnapshot, Contact, FileItemStatus,
    FileTransferStatus, SqliteStorage, StoredContactProfile, StoredConversationReadState,
    StoredFileChunk, StoredFileItem, StoredFileTransfer, StoredLocalHiddenMessage,
    StoredLocalPresenceSettings, StoredLocalProfile, StoredLocalRoutePolicy, StoredMessage,
    StoredMessageDeleteEvent, StoredMessageEditEvent, StoredMessageReceiptEvent,
    StoredNodeDescriptorSource, StoredReactionEvent, StoredUserRouteAdvertisement,
    StoredVideoNoteMessageMetadata, StoredVoiceMessageMetadata,
};
use hognet_types::UserId;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
    path::{Component, Path},
};

use crate::HognetSdkError;

pub const BACKUP_FORMAT: &str = "hognet-backup";
pub const BACKUP_VERSION: u16 = 1;
const BACKUP_KDF_MEMORY_COST_KIB: u32 = 19_456;
const BACKUP_KDF_TIME_COST: u32 = 2;
const BACKUP_KDF_PARALLELISM: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupExportOptions {
    pub include_messages: bool,
    pub include_media: bool,
    pub media_base_directory: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupExportSummary {
    pub bytes: Vec<u8>,
    pub size_bytes: u64,
    pub includes_messages: bool,
    pub includes_media: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupSummary {
    pub user_id: String,
    pub display_name: String,
    pub created_at_millis: i64,
    pub includes_messages: bool,
    pub includes_media: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupImportSummary {
    pub user_id: String,
    pub display_name: String,
    pub contacts_count: usize,
    pub relays_count: usize,
    pub nodes_count: usize,
    pub messages_count: usize,
    pub media_files_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupEnvelopeV1 {
    pub format: String,
    pub version: u16,
    pub kdf: hognet_crypto::PassphraseKdfParams,
    pub ciphertext: EncryptedMessage,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupPayloadV1 {
    pub manifest: BackupManifestV1,
    pub identity_vault_json: String,
    pub core: BackupCoreV1,
    pub messages: Option<BackupMessagesV1>,
    pub media: Vec<BackupMediaFileV1>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupManifestV1 {
    pub version: u16,
    pub created_at_millis: i64,
    pub includes_messages: bool,
    pub includes_media: bool,
    pub user_id: UserId,
    pub display_name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupCoreV1 {
    pub local_profile: Option<StoredLocalProfile>,
    pub contacts: Vec<Contact>,
    pub contact_profiles: Vec<StoredContactProfile>,
    pub relay_descriptors: Vec<RelayDescriptor>,
    pub node_descriptors: Vec<NodeDescriptor>,
    pub node_descriptor_sources: Vec<StoredNodeDescriptorSource>,
    pub local_route_policies: Vec<StoredLocalRoutePolicy>,
    pub user_route_advertisements: Vec<StoredUserRouteAdvertisement>,
    pub local_presence_settings: Vec<StoredLocalPresenceSettings>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupMessagesV1 {
    pub messages: Vec<StoredMessage>,
    pub reaction_events: Vec<StoredReactionEvent>,
    pub edit_events: Vec<StoredMessageEditEvent>,
    pub delete_events: Vec<StoredMessageDeleteEvent>,
    pub receipt_events: Vec<StoredMessageReceiptEvent>,
    pub local_hidden_messages: Vec<StoredLocalHiddenMessage>,
    pub conversation_read_states: Vec<StoredConversationReadState>,
    pub file_transfers: Vec<StoredFileTransfer>,
    pub file_items: Vec<StoredFileItem>,
    pub voice_message_metadata: Vec<StoredVoiceMessageMetadata>,
    pub video_note_message_metadata: Vec<StoredVideoNoteMessageMetadata>,
    pub file_chunks: Vec<StoredFileChunk>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupMediaFileV1 {
    pub file_id: String,
    pub relative_path: String,
    pub bytes: Vec<u8>,
    pub sha256: Vec<u8>,
}

pub fn encrypt_payload(
    payload: &BackupPayloadV1,
    passphrase: &str,
) -> Result<Vec<u8>, HognetSdkError> {
    let kdf = generate_passphrase_kdf_params();
    let key =
        derive_passphrase_key(passphrase, &kdf).map_err(|_| HognetSdkError::InvalidPassphrase)?;
    let payload_json = serde_json::to_vec(payload).map_err(|_| HognetSdkError::InvalidBackup)?;
    let compressed = zstd::stream::encode_all(payload_json.as_slice(), 0)
        .map_err(|_| HognetSdkError::InvalidBackup)?;
    let ciphertext =
        encrypt_message(&key, &compressed).map_err(|_| HognetSdkError::InvalidBackup)?;
    let envelope = BackupEnvelopeV1 {
        format: BACKUP_FORMAT.to_owned(),
        version: BACKUP_VERSION,
        kdf,
        ciphertext,
    };

    serde_json::to_vec(&envelope).map_err(|_| HognetSdkError::InvalidBackup)
}

pub fn decrypt_payload(bytes: &[u8], passphrase: &str) -> Result<BackupPayloadV1, HognetSdkError> {
    let envelope: BackupEnvelopeV1 =
        serde_json::from_slice(bytes).map_err(|_| HognetSdkError::InvalidBackup)?;
    if envelope.format != BACKUP_FORMAT || envelope.version != BACKUP_VERSION {
        return Err(HognetSdkError::InvalidBackup);
    }
    validate_kdf_params(&envelope.kdf)?;

    let key = derive_passphrase_key(passphrase, &envelope.kdf)
        .map_err(|_| HognetSdkError::InvalidBackup)?;
    let compressed = decrypt_message(&key, &envelope.ciphertext)
        .map_err(|_| HognetSdkError::InvalidPassphrase)?;
    let payload_json = zstd::stream::decode_all(compressed.as_slice())
        .map_err(|_| HognetSdkError::InvalidBackup)?;
    let payload: BackupPayloadV1 =
        serde_json::from_slice(&payload_json).map_err(|_| HognetSdkError::InvalidBackup)?;

    validate_payload(&payload)?;

    Ok(payload)
}

pub fn summary(payload: &BackupPayloadV1) -> BackupSummary {
    BackupSummary {
        user_id: payload.manifest.user_id.0.clone(),
        display_name: payload.manifest.display_name.clone(),
        created_at_millis: payload.manifest.created_at_millis,
        includes_messages: payload.manifest.includes_messages,
        includes_media: payload.manifest.includes_media,
    }
}

pub async fn collect_core(
    storage: &SqliteStorage,
    local_user_id: &UserId,
) -> Result<BackupCoreV1, HognetSdkError> {
    let local_profile = storage
        .list_local_profiles()
        .await?
        .into_iter()
        .find(|profile| profile.local_user_id == *local_user_id);

    Ok(BackupCoreV1 {
        local_profile,
        contacts: storage.list_contacts().await?,
        contact_profiles: storage.list_contact_profiles().await?,
        relay_descriptors: storage.list_relay_descriptors().await?,
        node_descriptors: storage.list_node_descriptors().await?,
        node_descriptor_sources: storage.list_all_node_descriptor_sources().await?,
        local_route_policies: storage.list_local_route_policies().await?,
        user_route_advertisements: storage.list_user_route_advertisements().await?,
        local_presence_settings: storage.list_local_presence_settings().await?,
    })
}

pub async fn restore_core(
    storage: &SqliteStorage,
    identity_vault_json: String,
    core: BackupCoreV1,
    imported_at_millis: i64,
) -> Result<(), HognetSdkError> {
    storage
        .restore_backup_snapshot(
            core_restore_snapshot(identity_vault_json, core),
            imported_at_millis,
        )
        .await?;

    Ok(())
}

pub fn core_restore_snapshot(
    identity_vault_json: String,
    core: BackupCoreV1,
) -> BackupRestoreSnapshot {
    BackupRestoreSnapshot {
        identity_vault_json,
        local_profile: core.local_profile,
        contacts: core.contacts,
        contact_profiles: core.contact_profiles,
        relay_descriptors: core.relay_descriptors,
        node_descriptors: core.node_descriptors,
        node_descriptor_sources: core.node_descriptor_sources,
        local_route_policies: core.local_route_policies,
        user_route_advertisements: core.user_route_advertisements,
        local_presence_settings: core.local_presence_settings,
    }
}

pub async fn collect_messages(
    storage: &SqliteStorage,
    include_media: bool,
) -> Result<BackupMessagesV1, HognetSdkError> {
    let mut file_items = storage.list_all_file_items().await?;
    let mut file_transfers = storage.list_all_file_transfers().await?;
    if !include_media {
        for item in &mut file_items {
            item.local_path = None;
            if item.status == FileItemStatus::StoredLocal {
                item.status = FileItemStatus::Ready;
            }
        }
        for transfer in &mut file_transfers {
            if transfer.status == FileTransferStatus::StoredLocal {
                transfer.status = FileTransferStatus::Ready;
            }
        }
    }

    Ok(BackupMessagesV1 {
        messages: storage.list_all_messages().await?,
        reaction_events: storage.list_all_message_reaction_events().await?,
        edit_events: storage.list_all_message_edit_events().await?,
        delete_events: storage.list_all_message_delete_events().await?,
        receipt_events: storage.list_all_message_receipt_events().await?,
        local_hidden_messages: storage.list_all_local_hidden_messages().await?,
        conversation_read_states: storage.list_all_conversation_read_states().await?,
        file_transfers,
        file_items,
        voice_message_metadata: storage.list_all_voice_message_metadata().await?,
        video_note_message_metadata: storage.list_all_video_note_message_metadata().await?,
        file_chunks: storage.list_all_file_chunks().await?,
    })
}

pub fn collect_media_files(
    messages: &BackupMessagesV1,
) -> Result<Vec<BackupMediaFileV1>, HognetSdkError> {
    let mut media = Vec::new();
    for item in &messages.file_items {
        let Some(path) = &item.local_path else {
            continue;
        };
        let metadata = fs::metadata(path).map_err(|_| HognetSdkError::InvalidBackup)?;
        if !metadata.is_file() {
            return Err(HognetSdkError::InvalidBackup);
        }

        let bytes = fs::read(path).map_err(|_| HognetSdkError::InvalidBackup)?;
        let sha256 = Sha256::digest(&bytes).to_vec();
        if item.file_hash.as_slice() != sha256.as_slice() {
            return Err(HognetSdkError::InvalidBackup);
        }
        media.push(BackupMediaFileV1 {
            file_id: item.file_id.0.clone(),
            relative_path: safe_media_relative_path(&item.file_id.0, &item.file_name),
            sha256,
            bytes,
        });
    }

    Ok(media)
}

pub fn validate_media_files(
    messages: &BackupMessagesV1,
    media: &[BackupMediaFileV1],
) -> Result<(), HognetSdkError> {
    let mut file_items_by_id = HashMap::new();
    let mut duplicate_file_item_ids = HashSet::new();
    for item in &messages.file_items {
        let file_id = item.file_id.0.as_str();
        if file_items_by_id.insert(file_id, item).is_some() {
            duplicate_file_item_ids.insert(file_id);
        }
    }

    let mut media_file_ids = HashSet::new();
    for file in media {
        let file_id = file.file_id.as_str();
        if !media_file_ids.insert(file_id) || duplicate_file_item_ids.contains(file_id) {
            return Err(HognetSdkError::InvalidBackup);
        }

        let item = file_items_by_id
            .get(file_id)
            .ok_or(HognetSdkError::InvalidBackup)?;
        let digest = Sha256::digest(&file.bytes).to_vec();
        if file.sha256 != digest || item.file_hash.as_slice() != file.sha256.as_slice() {
            return Err(HognetSdkError::InvalidBackup);
        }
    }

    Ok(())
}

pub fn restore_media_files(
    media: Vec<BackupMediaFileV1>,
    restore_directory: &str,
) -> Result<HashMap<String, String>, HognetSdkError> {
    let mut media_file_ids = HashSet::new();
    let mut media_relative_paths = HashSet::new();
    for file in &media {
        if Sha256::digest(&file.bytes).to_vec() != file.sha256 {
            return Err(HognetSdkError::InvalidBackup);
        }
        if !is_safe_media_relative_path(&file.relative_path) {
            return Err(HognetSdkError::InvalidBackup);
        }
        if !media_file_ids.insert(file.file_id.as_str())
            || !media_relative_paths.insert(file.relative_path.as_str())
        {
            return Err(HognetSdkError::InvalidBackup);
        }
    }

    fs::create_dir_all(restore_directory).map_err(|_| HognetSdkError::InvalidBackup)?;
    let restore_directory =
        fs::canonicalize(restore_directory).map_err(|_| HognetSdkError::InvalidBackup)?;
    let mut target_paths = Vec::with_capacity(media.len());
    for file in &media {
        let path = restore_directory.join(&file.relative_path);
        match fs::symlink_metadata(&path) {
            Ok(_) => return Err(HognetSdkError::InvalidBackup),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(HognetSdkError::InvalidBackup),
        }
        target_paths.push(path);
    }

    let mut paths = HashMap::new();
    for (file, path) in media.into_iter().zip(target_paths) {
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|_| HognetSdkError::InvalidBackup)?;
        output
            .write_all(&file.bytes)
            .map_err(|_| HognetSdkError::InvalidBackup)?;

        if paths
            .insert(file.file_id, path.to_string_lossy().into_owned())
            .is_some()
        {
            return Err(HognetSdkError::InvalidBackup);
        }
    }

    Ok(paths)
}

pub fn remap_media_paths(
    messages: &mut BackupMessagesV1,
    restored_paths: &HashMap<String, String>,
) {
    for item in &mut messages.file_items {
        if let Some(path) = restored_paths.get(&item.file_id.0) {
            item.local_path = Some(path.clone());
            item.status = FileItemStatus::StoredLocal;
        } else {
            item.local_path = None;
            if item.status == FileItemStatus::StoredLocal {
                item.status = FileItemStatus::Ready;
            }
        }
    }

    for transfer in &mut messages.file_transfers {
        let mut transfer_items = messages
            .file_items
            .iter()
            .filter(|item| item.transfer_id == transfer.transfer_id);
        let has_file_items = transfer_items.clone().next().is_some();
        let all_items_stored_local =
            transfer_items.all(|item| item.status == FileItemStatus::StoredLocal);
        if transfer.status == FileTransferStatus::StoredLocal
            && (!has_file_items || !all_items_stored_local)
        {
            transfer.status = FileTransferStatus::Ready;
        }
    }
}

pub fn remove_restored_media_files(restored_paths: &HashMap<String, String>) {
    for path in restored_paths.values() {
        let _ = fs::remove_file(path);
    }
}

pub async fn restore_messages(
    storage: &SqliteStorage,
    messages: BackupMessagesV1,
) -> Result<(), HognetSdkError> {
    for message in messages.messages {
        storage.save_message(message).await?;
    }
    for transfer in messages.file_transfers {
        storage.save_file_transfer(transfer).await?;
    }
    for item in messages.file_items {
        storage.save_file_item(item).await?;
    }
    for metadata in messages.voice_message_metadata {
        storage.save_voice_message_metadata(metadata).await?;
    }
    for metadata in messages.video_note_message_metadata {
        storage.save_video_note_message_metadata(metadata).await?;
    }
    for chunk in messages.file_chunks {
        storage.save_file_chunk(chunk).await?;
    }
    for event in messages.reaction_events {
        storage.save_message_reaction_event(event).await?;
    }
    for event in messages.edit_events {
        storage.save_message_edit_event(event).await?;
    }
    for event in messages.delete_events {
        storage.save_message_delete_event(event).await?;
    }
    for event in messages.receipt_events {
        storage.save_message_receipt_event(event).await?;
    }
    for hidden in messages.local_hidden_messages {
        storage
            .hide_message_locally(&hidden.message_id, hidden.hidden_at, &hidden.reason)
            .await?;
    }
    for read_state in messages.conversation_read_states {
        storage
            .mark_conversation_read(&read_state.contact_user_id, read_state.last_read_at)
            .await?;
    }

    Ok(())
}

pub fn messages_restore_snapshot(messages: BackupMessagesV1) -> BackupRestoreMessagesSnapshot {
    BackupRestoreMessagesSnapshot {
        messages: messages.messages,
        reaction_events: messages.reaction_events,
        edit_events: messages.edit_events,
        delete_events: messages.delete_events,
        receipt_events: messages.receipt_events,
        local_hidden_messages: messages.local_hidden_messages,
        conversation_read_states: messages.conversation_read_states,
        file_transfers: messages.file_transfers,
        file_items: messages.file_items,
        voice_message_metadata: messages.voice_message_metadata,
        video_note_message_metadata: messages.video_note_message_metadata,
        file_chunks: messages.file_chunks,
    }
}

fn safe_media_relative_path(file_id: &str, file_name: &str) -> String {
    let clean_name = sanitize_media_file_name(file_name);
    let digest = Sha256::digest(file_id.as_bytes());

    format!("{}-{clean_name}", &hex::encode(digest)[..16])
}

fn sanitize_media_file_name(file_name: &str) -> String {
    let clean_name = file_name
        .chars()
        .map(|ch| match ch {
            '/' | '\\' | ':' | '\0' => '_',
            ch if ch.is_control() => '_',
            ch => ch,
        })
        .collect::<String>();
    let clean_name = clean_name.trim_matches(['.', ' ']).to_owned();

    if clean_name.is_empty() {
        "file".to_owned()
    } else {
        clean_name
    }
}

fn is_safe_media_relative_path(path: &str) -> bool {
    let mut components = Path::new(path).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

pub fn validate_core(core: &BackupCoreV1, identity: &LocalIdentity) -> Result<(), HognetSdkError> {
    if core
        .local_profile
        .as_ref()
        .is_some_and(|profile| profile.local_user_id != identity.user_id)
    {
        return Err(HognetSdkError::InvalidBackup);
    }

    if core
        .local_presence_settings
        .iter()
        .any(|settings| settings.local_user_id != identity.user_id)
    {
        return Err(HognetSdkError::InvalidBackup);
    }

    if core
        .local_route_policies
        .iter()
        .any(|policy| policy.local_user_id != identity.user_id)
    {
        return Err(HognetSdkError::InvalidBackup);
    }

    validate_relays(&core.relay_descriptors)?;
    validate_nodes(&core.node_descriptors)?;
    validate_node_descriptor_sources(&core.node_descriptors, &core.node_descriptor_sources)?;
    validate_route_advertisements(identity, &core.contacts, &core.user_route_advertisements)?;

    Ok(())
}

fn validate_kdf_params(kdf: &PassphraseKdfParams) -> Result<(), HognetSdkError> {
    if kdf.memory_cost_kib != BACKUP_KDF_MEMORY_COST_KIB
        || kdf.time_cost != BACKUP_KDF_TIME_COST
        || kdf.parallelism != BACKUP_KDF_PARALLELISM
    {
        return Err(HognetSdkError::InvalidBackup);
    }

    Ok(())
}

fn validate_payload(payload: &BackupPayloadV1) -> Result<(), HognetSdkError> {
    if payload.manifest.version != BACKUP_VERSION {
        return Err(HognetSdkError::InvalidBackup);
    }
    if payload.manifest.includes_media && !payload.manifest.includes_messages {
        return Err(HognetSdkError::InvalidBackup);
    }
    if !payload.manifest.includes_messages && payload.messages.is_some() {
        return Err(HognetSdkError::InvalidBackup);
    }
    if payload.manifest.includes_messages && payload.messages.is_none() {
        return Err(HognetSdkError::InvalidBackup);
    }
    if !payload.manifest.includes_media && !payload.media.is_empty() {
        return Err(HognetSdkError::InvalidBackup);
    }

    Ok(())
}

fn validate_relays(relays: &[RelayDescriptor]) -> Result<(), HognetSdkError> {
    for relay in relays {
        validate_relay_descriptor_for_backup(relay)?;
    }

    Ok(())
}

fn validate_relay_descriptor_for_backup(relay: &RelayDescriptor) -> Result<(), HognetSdkError> {
    const REQUIRED_CAPABILITIES: [&str; 3] = ["relay-forward", "rendezvous", "mailbox"];

    if relay.relay_id.0.is_empty()
        || relay.endpoints.is_empty()
        || !REQUIRED_CAPABILITIES
            .iter()
            .all(|capability| relay.capabilities.iter().any(|stored| stored == capability))
    {
        return Err(HognetSdkError::InvalidBackup);
    }

    verify_signature(&relay.public_key, &relay.signing_bytes(), &relay.signature)
}

fn validate_nodes(nodes: &[NodeDescriptor]) -> Result<(), HognetSdkError> {
    for node in nodes {
        validate_node_descriptor_for_backup(node)?;
    }

    Ok(())
}

fn validate_node_descriptor_for_backup(node: &NodeDescriptor) -> Result<(), HognetSdkError> {
    node.validate_bounds()
        .map_err(|_| HognetSdkError::InvalidBackup)?;

    if node.node_id != derive_node_id(&node.public_key) {
        return Err(HognetSdkError::InvalidBackup);
    }

    let mut endpoint_ids = HashSet::new();
    for endpoint in &node.endpoints {
        if !endpoint_ids.insert(&endpoint.endpoint_id) {
            return Err(HognetSdkError::InvalidBackup);
        }
    }

    if verify_signature(&node.public_key, &node.signing_bytes(), &node.signature).is_ok() {
        return Ok(());
    }

    if node.services == NodeServices::default()
        && verify_signature(
            &node.public_key,
            &node.legacy_signing_bytes_without_services(),
            &node.signature,
        )
        .is_ok()
    {
        return Ok(());
    }

    Err(HognetSdkError::InvalidBackup)
}

fn validate_node_descriptor_sources(
    nodes: &[NodeDescriptor],
    sources: &[StoredNodeDescriptorSource],
) -> Result<(), HognetSdkError> {
    let included_hashes = node_descriptor_hashes_for_backup_sources(nodes);

    for source in sources {
        if !included_hashes.contains(&(source.node_id.0.clone(), source.descriptor_hash.clone())) {
            return Err(HognetSdkError::InvalidBackup);
        }
    }

    Ok(())
}

fn node_descriptor_hashes_for_backup_sources(
    nodes: &[NodeDescriptor],
) -> HashSet<(String, Vec<u8>)> {
    let mut hashes = HashSet::new();

    for node in nodes {
        hashes.insert((node.node_id.0.clone(), node.descriptor_hash().to_vec()));
        if node.services == NodeServices::default() {
            hashes.insert((
                node.node_id.0.clone(),
                node.legacy_descriptor_hash_without_services().to_vec(),
            ));
        }
    }

    hashes
}

fn validate_route_advertisements(
    identity: &LocalIdentity,
    contacts: &[Contact],
    advertisements: &[StoredUserRouteAdvertisement],
) -> Result<(), HognetSdkError> {
    let mut public_keys: HashMap<&UserId, &[u8]> = HashMap::new();
    public_keys.insert(&identity.user_id, &identity.public_key);
    for contact in contacts {
        public_keys.insert(&contact.user_id, &contact.public_key);
    }

    for stored in advertisements {
        let public_key = public_keys
            .get(&stored.advertisement.user_id)
            .ok_or(HognetSdkError::InvalidBackup)?;
        validate_route_advertisement_for_backup(&stored.advertisement, public_key)?;
    }

    Ok(())
}

fn validate_route_advertisement_for_backup(
    advertisement: &hognet_protocol::UserRouteAdvertisement,
    signing_public_key: &[u8],
) -> Result<(), HognetSdkError> {
    advertisement
        .validate_bounds()
        .map_err(|_| HognetSdkError::InvalidBackup)?;

    if advertisement.sequence > i64::MAX as u64
        || advertisement.user_id != derive_user_id(signing_public_key)
    {
        return Err(HognetSdkError::InvalidBackup);
    }

    verify_signature(
        signing_public_key,
        &advertisement.signing_bytes(),
        &advertisement.signature,
    )
}

fn verify_signature(
    public_key: &[u8],
    signing_bytes: &[u8],
    signature: &[u8],
) -> Result<(), HognetSdkError> {
    let public_key: [u8; 32] = public_key
        .try_into()
        .map_err(|_| HognetSdkError::InvalidBackup)?;
    let signature: [u8; 64] = signature
        .try_into()
        .map_err(|_| HognetSdkError::InvalidBackup)?;

    verify(
        &Ed25519PublicKey(public_key),
        signing_bytes,
        &SignatureBytes(signature),
    )
    .map_err(|_| HognetSdkError::InvalidBackup)
}
