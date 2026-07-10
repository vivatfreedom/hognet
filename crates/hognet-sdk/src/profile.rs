use hognet_identity::LocalIdentity;
use hognet_protocol::{
    DirectMessageMetadata, DirectMessagePayload, MessageSend, ProfileUpdate, ProfileUpdateAck,
    PublicProfile,
};
use hognet_storage::{
    SqliteStorage, StoredContactProfile, StoredLocalProfile, StoredProfileDeliveryState,
    StoredProfileUpdateDelivery,
};
use hognet_types::{Timestamp, UserId};
use sha2::{Digest, Sha256};

use crate::HognetSdkError;

mod avatar_blob;

pub const MAX_AVATAR_BYTES: usize = 128 * 1024;
const MAX_PROFILE_FUTURE_SKEW_MILLIS: i64 = 5 * 60 * 1000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AvatarInput {
    pub mime_type: String,
    pub bytes: Vec<u8>,
    pub width: u16,
    pub height: u16,
}

pub(crate) async fn update_avatar(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    input: AvatarInput,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    validate_avatar_input(&input)?;
    let avatar_hash = Sha256::digest(&input.bytes).to_vec();

    storage
        .save_local_profile_and_enqueue_deliveries(StoredLocalProfile {
            local_user_id: identity.user_id.clone(),
            profile_version: 0,
            display_name: identity.display_name.clone(),
            avatar_hash: Some(avatar_hash.clone()),
            avatar_mime_type: Some(input.mime_type),
            avatar_bytes: Some(input.bytes),
            avatar_width: Some(input.width),
            avatar_height: Some(input.height),
            updated_at: Timestamp(now_millis),
        })
        .await?;

    Ok(())
}

pub(crate) async fn remove_avatar(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    storage
        .save_local_profile_and_enqueue_deliveries(StoredLocalProfile {
            local_user_id: identity.user_id.clone(),
            profile_version: 0,
            display_name: identity.display_name.clone(),
            avatar_hash: None,
            avatar_mime_type: None,
            avatar_bytes: None,
            avatar_width: None,
            avatar_height: None,
            updated_at: Timestamp(now_millis),
        })
        .await?;

    Ok(())
}

pub(crate) async fn drain_profile_updates(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    now_millis: i64,
    limit: usize,
) -> Result<(), HognetSdkError> {
    let Some(profile) = storage.get_local_profile(&identity.user_id).await? else {
        return Ok(());
    };
    if storage.list_relay_descriptors().await?.is_empty()
        && storage.list_node_descriptors().await?.is_empty()
    {
        return Ok(());
    }
    let deliveries = storage
        .list_due_profile_update_deliveries(Timestamp(now_millis), limit)
        .await?;

    for delivery in deliveries {
        if delivery.profile_version != profile.profile_version {
            continue;
        }

        let reusable_avatar_ref = avatar_blob::reusable_avatar_ref(&delivery, &profile, now_millis);
        let mut avatar_ref_json_for_retry = if reusable_avatar_ref.is_some() {
            delivery.avatar_ref_json.clone()
        } else {
            None
        };
        let mut fresh_avatar_ref = false;

        let contact = match crate::find_contact(storage, &delivery.contact_user_id).await {
            Ok(contact) => contact,
            Err(_) => {
                record_profile_delivery_failure(
                    storage,
                    &delivery,
                    profile.avatar_hash.clone(),
                    avatar_ref_json_for_retry,
                    now_millis,
                )
                .await?;
                continue;
            }
        };

        let avatar_ref = match reusable_avatar_ref {
            Some(avatar_ref) => Some(avatar_ref),
            None => match avatar_blob::upload_avatar_blob(
                storage, identity, &contact, &profile, now_millis,
            )
            .await
            {
                Ok(avatar_ref) => {
                    fresh_avatar_ref = avatar_ref.is_some();
                    avatar_ref_json_for_retry = match avatar_ref.as_ref().map(serde_json::to_string)
                    {
                        Some(Ok(json)) => Some(json),
                        Some(Err(_)) => {
                            if let Some(avatar_ref) = avatar_ref.as_ref() {
                                avatar_blob::cancel_avatar_ref(identity, avatar_ref).await;
                            }
                            record_profile_delivery_failure(
                                storage,
                                &delivery,
                                profile.avatar_hash.clone(),
                                None,
                                now_millis,
                            )
                            .await?;
                            continue;
                        }
                        None => None,
                    };
                    avatar_ref
                }
                Err(_) => {
                    record_profile_delivery_failure(
                        storage,
                        &delivery,
                        profile.avatar_hash.clone(),
                        avatar_ref_json_for_retry,
                        now_millis,
                    )
                    .await?;
                    continue;
                }
            },
        };
        let message = match crate::encrypt_direct_message_for_identity(
            storage,
            identity,
            &contact,
            DirectMessagePayload::ProfileUpdate(ProfileUpdate {
                profile_version: profile.profile_version,
                display_name: profile.display_name.clone(),
                avatar_ref: avatar_ref.clone(),
                updated_at: profile.updated_at,
            }),
            Timestamp(now_millis),
        )
        .await
        {
            Ok(message) => message,
            Err(_) => {
                if fresh_avatar_ref {
                    if let Some(avatar_ref) = avatar_ref.as_ref() {
                        avatar_blob::cancel_avatar_ref(identity, avatar_ref).await;
                    }
                    avatar_ref_json_for_retry = None;
                }
                record_profile_delivery_failure(
                    storage,
                    &delivery,
                    profile.avatar_hash.clone(),
                    avatar_ref_json_for_retry,
                    now_millis,
                )
                .await?;
                continue;
            }
        };

        if crate::send_direct_message_via_any_relay(
            storage,
            identity,
            &message,
            crate::current_time_millis(),
        )
        .await
        .is_err()
        {
            if fresh_avatar_ref {
                if let Some(avatar_ref) = avatar_ref.as_ref() {
                    avatar_blob::cancel_avatar_ref(identity, avatar_ref).await;
                }
                avatar_ref_json_for_retry = None;
            }
            record_profile_delivery_failure(
                storage,
                &delivery,
                profile.avatar_hash.clone(),
                avatar_ref_json_for_retry,
                now_millis,
            )
            .await?;
            continue;
        }

        record_profile_delivery_sent(
            storage,
            &delivery,
            profile.avatar_hash.clone(),
            avatar_ref_json_for_retry,
            now_millis,
        )
        .await?;
    }

    Ok(())
}

pub(crate) async fn handle_incoming_profile_update(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    message: &MessageSend,
    sender_profile: &PublicProfile,
    update: ProfileUpdate,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let existing = storage.get_contact_profile(&sender_profile.user_id).await?;

    if let Some(existing) = existing.as_ref() {
        if existing.profile_version > update.profile_version {
            let _ = send_profile_update_ack(
                storage,
                identity,
                &sender_profile.user_id,
                update.profile_version,
                update
                    .avatar_ref
                    .as_ref()
                    .map(|avatar_ref| avatar_ref.hash.clone()),
                now_millis,
            )
            .await;
            return Ok(());
        }

        if existing.profile_version == update.profile_version {
            if validate_profile_update(&update, now_millis).is_err()
                || !same_version_profile_matches(existing, &update)
            {
                return Ok(());
            }

            if let Some(avatar_ref) = update.avatar_ref.as_ref() {
                if avatar_blob::validate_incoming_avatar_ref(avatar_ref, now_millis).is_err() {
                    return Ok(());
                }
                if existing.avatar_cache_bytes.is_none() {
                    let avatar_cache_bytes = match avatar_blob::download_avatar_blob(
                        storage,
                        identity,
                        &sender_profile.user_id,
                        avatar_ref,
                        now_millis,
                    )
                    .await
                    {
                        Ok(bytes) => bytes,
                        Err(_) => return Ok(()),
                    };
                    storage
                        .save_contact_profile_avatar_cache(
                            &sender_profile.user_id,
                            update.profile_version,
                            avatar_cache_bytes,
                            Timestamp(now_millis),
                            &message.message_id,
                        )
                        .await?;
                }
            }

            let _ = send_profile_update_ack(
                storage,
                identity,
                &sender_profile.user_id,
                update.profile_version,
                existing.avatar_hash.clone(),
                now_millis,
            )
            .await;
            return Ok(());
        }
    }

    validate_profile_update(&update, now_millis)?;

    if let Some(avatar_ref) = update.avatar_ref.as_ref() {
        avatar_blob::validate_incoming_avatar_ref(avatar_ref, now_millis)?;
    }

    let avatar_ref_json = update
        .avatar_ref
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|_| HognetSdkError::InvalidContactProfile)?;
    let avatar_hash = update
        .avatar_ref
        .as_ref()
        .map(|avatar_ref| avatar_ref.hash.clone());
    let avatar_mime_type = update
        .avatar_ref
        .as_ref()
        .map(|avatar_ref| avatar_ref.mime_type.clone());
    let avatar_width = update
        .avatar_ref
        .as_ref()
        .map(|avatar_ref| avatar_ref.width);
    let avatar_height = update
        .avatar_ref
        .as_ref()
        .map(|avatar_ref| avatar_ref.height);

    storage
        .save_contact_profile(StoredContactProfile {
            contact_user_id: sender_profile.user_id.clone(),
            profile_version: update.profile_version,
            display_name: update.display_name.clone(),
            avatar_hash: avatar_hash.clone(),
            avatar_mime_type,
            avatar_width,
            avatar_height,
            avatar_ref_json,
            avatar_cache_bytes: None,
            avatar_cached_at: None,
            updated_at: update.updated_at,
            source_event_message_id: message.message_id.clone(),
        })
        .await?;

    let Some(avatar_ref) = update.avatar_ref.as_ref() else {
        let _ = send_profile_update_ack(
            storage,
            identity,
            &sender_profile.user_id,
            update.profile_version,
            None,
            now_millis,
        )
        .await;
        return Ok(());
    };

    let avatar_cache_bytes = match avatar_blob::download_avatar_blob(
        storage,
        identity,
        &sender_profile.user_id,
        avatar_ref,
        now_millis,
    )
    .await
    {
        Ok(bytes) => bytes,
        Err(_) => return Ok(()),
    };
    storage
        .save_contact_profile_avatar_cache(
            &sender_profile.user_id,
            update.profile_version,
            avatar_cache_bytes,
            Timestamp(now_millis),
            &message.message_id,
        )
        .await?;

    let _ = send_profile_update_ack(
        storage,
        identity,
        &sender_profile.user_id,
        update.profile_version,
        update
            .avatar_ref
            .as_ref()
            .map(|avatar_ref| avatar_ref.hash.clone()),
        now_millis,
    )
    .await;

    Ok(())
}

pub(crate) async fn handle_incoming_profile_update_ack(
    storage: &SqliteStorage,
    sender_user_id: &UserId,
    ack: ProfileUpdateAck,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    validate_profile_update_ack(&ack)?;

    storage
        .mark_profile_update_delivery_acked(
            sender_user_id,
            ack.profile_version,
            ack.avatar_hash.as_ref(),
            Timestamp(now_millis),
        )
        .await?;

    Ok(())
}

pub(crate) async fn enqueue_current_profile_for_contact(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact_user_id: UserId,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    if contact_user_id == identity.user_id {
        return Ok(());
    }

    let Some(profile) = storage.get_local_profile(&identity.user_id).await? else {
        return Ok(());
    };
    if let Some(existing) = storage
        .get_profile_update_delivery(&contact_user_id)
        .await?
        && existing.profile_version == profile.profile_version
        && existing.avatar_hash == profile.avatar_hash
    {
        return Ok(());
    }

    storage
        .upsert_profile_update_delivery(StoredProfileUpdateDelivery {
            contact_user_id,
            profile_version: profile.profile_version,
            avatar_hash: profile.avatar_hash,
            avatar_ref_json: None,
            state: StoredProfileDeliveryState::Pending,
            attempt_count: 0,
            last_sent_at: None,
            next_retry_at: Some(Timestamp(now_millis)),
            acked_at: None,
        })
        .await?;

    Ok(())
}

fn validate_avatar_input(input: &AvatarInput) -> Result<(), HognetSdkError> {
    if input.bytes.is_empty() || input.bytes.len() > MAX_AVATAR_BYTES {
        return Err(HognetSdkError::InvalidAvatarInput);
    }
    if input.width == 0 || input.height == 0 || input.width > 512 || input.height > 512 {
        return Err(HognetSdkError::InvalidAvatarInput);
    }
    match input.mime_type.as_str() {
        "image/png" | "image/jpeg" | "image/webp" => Ok(()),
        _ => Err(HognetSdkError::InvalidAvatarInput),
    }
}

fn validate_profile_update(update: &ProfileUpdate, now_millis: i64) -> Result<(), HognetSdkError> {
    validate_profile_version(update.profile_version)?;
    if update.display_name.trim().is_empty() {
        return Err(HognetSdkError::InvalidContactProfile);
    }
    if update.updated_at.0 > now_millis.saturating_add(MAX_PROFILE_FUTURE_SKEW_MILLIS) {
        return Err(HognetSdkError::InvalidContactProfile);
    }

    Ok(())
}

fn validate_profile_update_ack(ack: &ProfileUpdateAck) -> Result<(), HognetSdkError> {
    validate_profile_version(ack.profile_version)?;
    if ack
        .avatar_hash
        .as_ref()
        .is_some_and(|avatar_hash| avatar_hash.len() != 32)
    {
        return Err(HognetSdkError::InvalidContactProfile);
    }

    Ok(())
}

fn validate_profile_version(profile_version: u64) -> Result<(), HognetSdkError> {
    if profile_version == 0 || profile_version > i64::MAX as u64 {
        return Err(HognetSdkError::InvalidContactProfile);
    }

    Ok(())
}

fn same_version_profile_matches(existing: &StoredContactProfile, update: &ProfileUpdate) -> bool {
    let incoming_avatar = update.avatar_ref.as_ref();

    existing.display_name == update.display_name
        && existing.updated_at == update.updated_at
        && existing.avatar_hash == incoming_avatar.map(|avatar_ref| avatar_ref.hash.clone())
        && existing.avatar_mime_type
            == incoming_avatar.map(|avatar_ref| avatar_ref.mime_type.clone())
        && existing.avatar_width == incoming_avatar.map(|avatar_ref| avatar_ref.width)
        && existing.avatar_height == incoming_avatar.map(|avatar_ref| avatar_ref.height)
}

fn next_profile_retry_at(now_millis: i64, attempt_count: u32) -> Timestamp {
    let delay_millis = match attempt_count {
        0 => 6 * 60 * 60 * 1000,
        1 => 24 * 60 * 60 * 1000,
        _ => 72 * 60 * 60 * 1000,
    };

    Timestamp(now_millis.saturating_add(delay_millis))
}

async fn record_profile_delivery_failure(
    storage: &SqliteStorage,
    delivery: &StoredProfileUpdateDelivery,
    avatar_hash: Option<Vec<u8>>,
    avatar_ref_json: Option<String>,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    storage
        .upsert_profile_update_delivery(StoredProfileUpdateDelivery {
            contact_user_id: delivery.contact_user_id.clone(),
            profile_version: delivery.profile_version,
            avatar_hash,
            avatar_ref_json,
            state: StoredProfileDeliveryState::Pending,
            attempt_count: delivery.attempt_count.saturating_add(1),
            last_sent_at: delivery.last_sent_at,
            next_retry_at: Some(next_profile_retry_at(now_millis, delivery.attempt_count)),
            acked_at: None,
        })
        .await?;

    Ok(())
}

async fn record_profile_delivery_sent(
    storage: &SqliteStorage,
    delivery: &StoredProfileUpdateDelivery,
    avatar_hash: Option<Vec<u8>>,
    avatar_ref_json: Option<String>,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    storage
        .upsert_profile_update_delivery(StoredProfileUpdateDelivery {
            contact_user_id: delivery.contact_user_id.clone(),
            profile_version: delivery.profile_version,
            avatar_hash,
            avatar_ref_json,
            state: StoredProfileDeliveryState::Sent,
            attempt_count: delivery.attempt_count.saturating_add(1),
            last_sent_at: Some(Timestamp(now_millis)),
            next_retry_at: Some(next_profile_retry_at(now_millis, delivery.attempt_count)),
            acked_at: None,
        })
        .await?;

    Ok(())
}

async fn send_profile_update_ack(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact_user_id: &UserId,
    profile_version: u64,
    avatar_hash: Option<Vec<u8>>,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let contact = crate::find_contact(storage, contact_user_id).await?;
    let message = crate::encrypt_direct_message_for_identity_with_metadata(
        storage,
        identity,
        &contact,
        DirectMessageMetadata::default(),
        DirectMessagePayload::ProfileUpdateAck(ProfileUpdateAck {
            profile_version,
            avatar_hash,
            acknowledged_at: Timestamp(now_millis),
        }),
        Timestamp(now_millis),
    )
    .await?;

    crate::send_direct_message_via_any_relay(
        storage,
        identity,
        &message,
        crate::current_time_millis(),
    )
    .await
}

#[cfg(test)]
mod tests {
    use hognet_protocol::{AvatarRef, BlobRelayTarget, ProfileUpdate};
    use hognet_storage::{Contact, SqliteStorage, StoredContactProfile, StoredLocalProfile};
    use hognet_types::{BlobId, BlobSessionId, FileTransferId, MessageId, RelayId};

    use super::*;

    #[tokio::test]
    async fn enqueue_current_profile_for_contact_enqueues_one_delivery() {
        let storage = SqliteStorage::connect_in_memory().await.expect("storage");
        let mut identity = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));
        identity.user_id = UserId("user:alice".to_owned());
        let bob_user_id = UserId("user:bob".to_owned());
        let carol_user_id = UserId("user:carol".to_owned());

        storage
            .save_contact(Contact {
                user_id: bob_user_id.clone(),
                display_name: "Bob".to_owned(),
                public_key: vec![1; 32],
                encryption_public_key: vec![2; 32],
                trusted_at: Timestamp(10),
            })
            .await
            .expect("save bob");
        storage
            .save_contact(Contact {
                user_id: carol_user_id,
                display_name: "Carol".to_owned(),
                public_key: vec![3; 32],
                encryption_public_key: vec![4; 32],
                trusted_at: Timestamp(11),
            })
            .await
            .expect("save carol");
        storage
            .save_local_profile(StoredLocalProfile {
                local_user_id: identity.user_id.clone(),
                profile_version: 7,
                display_name: identity.display_name.clone(),
                avatar_hash: Some(vec![9; 32]),
                avatar_mime_type: Some("image/png".to_owned()),
                avatar_bytes: Some(vec![1, 2, 3]),
                avatar_width: Some(1),
                avatar_height: Some(1),
                updated_at: Timestamp(12),
            })
            .await
            .expect("save local profile");

        enqueue_current_profile_for_contact(&storage, &identity, bob_user_id.clone(), 20)
            .await
            .expect("enqueue profile");

        let due = storage
            .list_due_profile_update_deliveries(Timestamp(20), 10)
            .await
            .expect("due deliveries");

        assert_eq!(due.len(), 1);
        assert_eq!(due[0].contact_user_id, bob_user_id);
        assert_eq!(due[0].profile_version, 7);
        assert_eq!(due[0].avatar_hash, Some(vec![9; 32]));
        assert_eq!(due[0].avatar_ref_json, None);
        assert_eq!(due[0].state, StoredProfileDeliveryState::Pending);
        assert_eq!(due[0].attempt_count, 0);
        assert_eq!(due[0].last_sent_at, None);
        assert_eq!(due[0].next_retry_at, Some(Timestamp(20)));
        assert_eq!(due[0].acked_at, None);
    }

    #[tokio::test]
    async fn enqueue_current_profile_for_contact_preserves_current_acked_delivery() {
        let storage = SqliteStorage::connect_in_memory().await.expect("storage");
        let mut identity = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));
        identity.user_id = UserId("user:alice".to_owned());
        let bob_user_id = UserId("user:bob".to_owned());

        storage
            .save_contact(Contact {
                user_id: bob_user_id.clone(),
                display_name: "Bob".to_owned(),
                public_key: vec![1; 32],
                encryption_public_key: vec![2; 32],
                trusted_at: Timestamp(10),
            })
            .await
            .expect("save bob");
        storage
            .save_local_profile(StoredLocalProfile {
                local_user_id: identity.user_id.clone(),
                profile_version: 7,
                display_name: identity.display_name.clone(),
                avatar_hash: Some(vec![9; 32]),
                avatar_mime_type: Some("image/png".to_owned()),
                avatar_bytes: Some(vec![1, 2, 3]),
                avatar_width: Some(1),
                avatar_height: Some(1),
                updated_at: Timestamp(12),
            })
            .await
            .expect("save local profile");
        storage
            .upsert_profile_update_delivery(StoredProfileUpdateDelivery {
                contact_user_id: bob_user_id.clone(),
                profile_version: 7,
                avatar_hash: Some(vec![9; 32]),
                avatar_ref_json: None,
                state: StoredProfileDeliveryState::Acked,
                attempt_count: 3,
                last_sent_at: Some(Timestamp(14)),
                next_retry_at: None,
                acked_at: Some(Timestamp(15)),
            })
            .await
            .expect("save acked delivery");

        enqueue_current_profile_for_contact(&storage, &identity, bob_user_id.clone(), 20)
            .await
            .expect("enqueue profile");

        let delivery = storage
            .get_profile_update_delivery(&bob_user_id)
            .await
            .expect("get delivery")
            .expect("delivery exists");
        assert_eq!(delivery.state, StoredProfileDeliveryState::Acked);
        assert_eq!(delivery.attempt_count, 3);
        assert_eq!(delivery.next_retry_at, None);
        assert_eq!(delivery.acked_at, Some(Timestamp(15)));
    }

    #[tokio::test]
    async fn remove_avatar_clears_local_avatar_and_enqueues_profile_delivery() {
        let storage = SqliteStorage::connect_in_memory().await.expect("storage");
        let mut identity = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));
        identity.user_id = UserId("user:alice".to_owned());
        let bob_user_id = UserId("user:bob".to_owned());

        storage
            .save_contact(Contact {
                user_id: bob_user_id.clone(),
                display_name: "Bob".to_owned(),
                public_key: vec![1; 32],
                encryption_public_key: vec![2; 32],
                trusted_at: Timestamp(10),
            })
            .await
            .expect("save bob");
        storage
            .save_local_profile(StoredLocalProfile {
                local_user_id: identity.user_id.clone(),
                profile_version: 7,
                display_name: identity.display_name.clone(),
                avatar_hash: Some(vec![9; 32]),
                avatar_mime_type: Some("image/png".to_owned()),
                avatar_bytes: Some(vec![1, 2, 3]),
                avatar_width: Some(1),
                avatar_height: Some(1),
                updated_at: Timestamp(12),
            })
            .await
            .expect("save local profile");

        remove_avatar(&storage, &identity, 20)
            .await
            .expect("remove avatar");

        let profile = storage
            .get_local_profile(&identity.user_id)
            .await
            .expect("get local profile")
            .expect("local profile");
        assert_eq!(profile.profile_version, 8);
        assert_eq!(profile.display_name, identity.display_name);
        assert_eq!(profile.avatar_hash, None);
        assert_eq!(profile.avatar_mime_type, None);
        assert_eq!(profile.avatar_bytes, None);
        assert_eq!(profile.avatar_width, None);
        assert_eq!(profile.avatar_height, None);
        assert_eq!(profile.updated_at, Timestamp(20));

        let due = storage
            .list_due_profile_update_deliveries(Timestamp(20), 10)
            .await
            .expect("due deliveries");

        assert_eq!(due.len(), 1);
        assert_eq!(due[0].contact_user_id, bob_user_id);
        assert_eq!(due[0].profile_version, 8);
        assert_eq!(due[0].avatar_hash, None);
        assert_eq!(due[0].avatar_ref_json, None);
        assert_eq!(due[0].state, StoredProfileDeliveryState::Pending);
        assert_eq!(due[0].attempt_count, 0);
        assert_eq!(due[0].last_sent_at, None);
        assert_eq!(due[0].next_retry_at, Some(Timestamp(20)));
        assert_eq!(due[0].acked_at, None);
    }

    #[test]
    fn profile_retry_caps_at_72_hours() {
        assert_eq!(
            next_profile_retry_at(1_000, 0),
            Timestamp(1_000 + 6 * 60 * 60 * 1000)
        );
        assert_eq!(
            next_profile_retry_at(1_000, 1),
            Timestamp(1_000 + 24 * 60 * 60 * 1000)
        );
        assert_eq!(
            next_profile_retry_at(1_000, 2),
            Timestamp(1_000 + 72 * 60 * 60 * 1000)
        );
        assert_eq!(
            next_profile_retry_at(1_000, 50),
            Timestamp(1_000 + 72 * 60 * 60 * 1000)
        );
    }

    #[test]
    fn avatar_ref_validation_rejects_invalid_metadata() {
        let valid = valid_avatar_ref();

        for invalid in [
            AvatarRef {
                transfer_id: FileTransferId(String::new()),
                ..valid.clone()
            },
            AvatarRef {
                blob_id: BlobId(String::new()),
                ..valid.clone()
            },
            AvatarRef {
                expires_at: Timestamp(99),
                ..valid.clone()
            },
            AvatarRef {
                size: (MAX_AVATAR_BYTES as u64) + 1,
                ..valid.clone()
            },
            AvatarRef {
                size: 0,
                ..valid.clone()
            },
            AvatarRef {
                encrypted_size: 0,
                ..valid.clone()
            },
            AvatarRef {
                encrypted_size: (MAX_AVATAR_BYTES as u64) + 17,
                ..valid.clone()
            },
            AvatarRef {
                mime_type: "image/gif".to_owned(),
                ..valid.clone()
            },
            AvatarRef {
                width: 0,
                ..valid.clone()
            },
            AvatarRef {
                height: 513,
                ..valid.clone()
            },
            AvatarRef {
                hash: vec![1; 31],
                ..valid.clone()
            },
            AvatarRef {
                ciphertext_hash: vec![2; 31],
                ..valid.clone()
            },
            AvatarRef {
                encrypted_key: vec![3; 31],
                ..valid.clone()
            },
            AvatarRef {
                nonce: vec![4; 23],
                ..valid.clone()
            },
            AvatarRef {
                relay_targets: Vec::new(),
                ..valid.clone()
            },
            AvatarRef {
                relay_targets: vec![BlobRelayTarget {
                    relay_id: RelayId("relay:empty".to_owned()),
                    endpoints: Vec::new(),
                    session_id: BlobSessionId("blob-session:empty".to_owned()),
                }],
                ..valid.clone()
            },
            AvatarRef {
                relay_targets: vec![BlobRelayTarget {
                    relay_id: RelayId(String::new()),
                    endpoints: vec!["http://127.0.0.1:1".to_owned()],
                    session_id: BlobSessionId("blob-session:empty-relay".to_owned()),
                }],
                ..valid.clone()
            },
            AvatarRef {
                relay_targets: vec![BlobRelayTarget {
                    relay_id: RelayId("relay:empty-session".to_owned()),
                    endpoints: vec!["http://127.0.0.1:1".to_owned()],
                    session_id: BlobSessionId(String::new()),
                }],
                ..valid.clone()
            },
            AvatarRef {
                relay_targets: vec![BlobRelayTarget {
                    relay_id: RelayId("relay:bad-scheme".to_owned()),
                    endpoints: vec!["ftp://127.0.0.1/blob".to_owned()],
                    session_id: BlobSessionId("blob-session:bad-scheme".to_owned()),
                }],
                ..valid.clone()
            },
            AvatarRef {
                relay_targets: vec![BlobRelayTarget {
                    relay_id: RelayId("relay:missing-host".to_owned()),
                    endpoints: vec!["http://".to_owned()],
                    session_id: BlobSessionId("blob-session:missing-host".to_owned()),
                }],
                ..valid.clone()
            },
        ] {
            assert_eq!(
                avatar_blob::validate_incoming_avatar_ref(&invalid, 100),
                Err(HognetSdkError::InvalidContactProfile)
            );
        }
    }

    #[test]
    fn avatar_ref_encrypted_size_mismatch_is_rejected() {
        let avatar_ref = valid_avatar_ref();

        assert_eq!(
            avatar_blob::validate_encrypted_avatar_bytes(&avatar_ref, &[1, 2, 3]),
            Err(HognetSdkError::InvalidContactProfile)
        );
    }

    #[test]
    fn profile_update_validation_rejects_invalid_fields() {
        for update in [
            ProfileUpdate {
                profile_version: 0,
                ..valid_profile_update()
            },
            ProfileUpdate {
                profile_version: u64::MAX,
                ..valid_profile_update()
            },
            ProfileUpdate {
                display_name: "   ".to_owned(),
                ..valid_profile_update()
            },
            ProfileUpdate {
                updated_at: Timestamp(100 + MAX_PROFILE_FUTURE_SKEW_MILLIS + 1),
                ..valid_profile_update()
            },
        ] {
            assert_eq!(
                validate_profile_update(&update, 100),
                Err(HognetSdkError::InvalidContactProfile)
            );
        }
    }

    #[test]
    fn profile_update_ack_validation_rejects_invalid_fields() {
        for ack in [
            ProfileUpdateAck {
                profile_version: 0,
                avatar_hash: None,
                acknowledged_at: Timestamp(100),
            },
            ProfileUpdateAck {
                profile_version: u64::MAX,
                avatar_hash: None,
                acknowledged_at: Timestamp(100),
            },
            ProfileUpdateAck {
                profile_version: 1,
                avatar_hash: Some(vec![7; 31]),
                acknowledged_at: Timestamp(100),
            },
        ] {
            assert_eq!(
                validate_profile_update_ack(&ack),
                Err(HognetSdkError::InvalidContactProfile)
            );
        }
    }

    #[tokio::test]
    async fn profile_drain_waits_without_burning_retry_when_no_relay_is_available() {
        let storage = SqliteStorage::connect_in_memory().await.expect("storage");
        let identity = LocalIdentity::generate("Alice".to_owned(), Timestamp(1));
        let bob = LocalIdentity::generate("Bob".to_owned(), Timestamp(2));
        let carol = LocalIdentity::generate("Carol".to_owned(), Timestamp(3));

        storage
            .save_local_profile(StoredLocalProfile {
                local_user_id: identity.user_id.clone(),
                profile_version: 1,
                display_name: identity.display_name.clone(),
                avatar_hash: Some(vec![9; 32]),
                avatar_mime_type: Some("image/png".to_owned()),
                avatar_bytes: Some(vec![1, 2, 3]),
                avatar_width: Some(1),
                avatar_height: Some(1),
                updated_at: Timestamp(10),
            })
            .await
            .expect("save local profile");

        for contact in [&bob, &carol] {
            storage
                .save_contact(Contact {
                    user_id: contact.user_id.clone(),
                    display_name: contact.display_name.clone(),
                    public_key: contact.public_key.clone(),
                    encryption_public_key: contact.encryption_public_key.clone(),
                    trusted_at: Timestamp(4),
                })
                .await
                .expect("save contact");
            storage
                .upsert_profile_update_delivery(StoredProfileUpdateDelivery {
                    contact_user_id: contact.user_id.clone(),
                    profile_version: 1,
                    avatar_hash: Some(vec![9; 32]),
                    avatar_ref_json: None,
                    state: StoredProfileDeliveryState::Pending,
                    attempt_count: 0,
                    last_sent_at: None,
                    next_retry_at: Some(Timestamp(20)),
                    acked_at: None,
                })
                .await
                .expect("save delivery");
        }

        drain_profile_updates(&storage, &identity, 20, 10)
            .await
            .expect("drain profile updates");

        let still_due = storage
            .list_due_profile_update_deliveries(Timestamp(20), 10)
            .await
            .expect("due now");
        assert_eq!(still_due.len(), 2);
        assert!(still_due.iter().all(|delivery| {
            delivery.state == StoredProfileDeliveryState::Pending
                && delivery.attempt_count == 0
                && delivery.last_sent_at.is_none()
                && delivery.next_retry_at == Some(Timestamp(20))
        }));
    }

    #[tokio::test]
    async fn stale_profile_update_with_invalid_avatar_ref_is_acked_without_mutating() {
        let storage = SqliteStorage::connect_in_memory().await.expect("storage");
        let recipient = LocalIdentity::generate("Bob".to_owned(), Timestamp(1));
        let sender = LocalIdentity::generate("Alice".to_owned(), Timestamp(2));
        let existing = stored_contact_profile(&sender.user_id, 2, "Alice v2");

        storage
            .save_contact_profile(existing.clone())
            .await
            .expect("save existing");

        handle_incoming_profile_update(
            &storage,
            &recipient,
            &message_send(&sender.user_id, &recipient.user_id),
            &public_profile(&sender),
            ProfileUpdate {
                profile_version: 1,
                display_name: "Alice stale".to_owned(),
                avatar_ref: Some(AvatarRef {
                    expires_at: Timestamp(5),
                    relay_targets: Vec::new(),
                    ..valid_avatar_ref()
                }),
                updated_at: Timestamp(30),
            },
            20,
        )
        .await
        .expect("stale update should not poison sync");

        let stored = storage
            .get_contact_profile(&sender.user_id)
            .await
            .expect("get profile")
            .expect("profile");
        assert_eq!(stored, existing);
    }

    #[tokio::test]
    async fn same_version_profile_update_does_not_overwrite_existing_profile() {
        let storage = SqliteStorage::connect_in_memory().await.expect("storage");
        let recipient = LocalIdentity::generate("Bob".to_owned(), Timestamp(1));
        let sender = LocalIdentity::generate("Alice".to_owned(), Timestamp(2));
        let existing = stored_contact_profile(&sender.user_id, 2, "Alice v2");

        storage
            .save_contact_profile(existing.clone())
            .await
            .expect("save existing");

        handle_incoming_profile_update(
            &storage,
            &recipient,
            &message_send(&sender.user_id, &recipient.user_id),
            &public_profile(&sender),
            ProfileUpdate {
                profile_version: 2,
                display_name: "Mallory conflict".to_owned(),
                avatar_ref: None,
                updated_at: Timestamp(40),
            },
            40,
        )
        .await
        .expect("same-version conflict should be ack-only");

        let stored = storage
            .get_contact_profile(&sender.user_id)
            .await
            .expect("get profile")
            .expect("profile");
        assert_eq!(stored, existing);
    }

    fn valid_avatar_ref() -> AvatarRef {
        AvatarRef {
            transfer_id: FileTransferId("transfer:avatar".to_owned()),
            relay_targets: vec![BlobRelayTarget {
                relay_id: RelayId("relay:one".to_owned()),
                endpoints: vec!["http://127.0.0.1:1".to_owned()],
                session_id: BlobSessionId("blob-session:avatar".to_owned()),
            }],
            blob_id: BlobId("blob:avatar".to_owned()),
            hash: vec![1; 32],
            ciphertext_hash: vec![2; 32],
            mime_type: "image/png".to_owned(),
            size: 4,
            encrypted_size: 5,
            width: 1,
            height: 1,
            encrypted_key: vec![3; 32],
            nonce: vec![4; 24],
            expires_at: Timestamp(1_000),
        }
    }

    fn valid_profile_update() -> ProfileUpdate {
        ProfileUpdate {
            profile_version: 1,
            display_name: "Alice".to_owned(),
            avatar_ref: None,
            updated_at: Timestamp(100),
        }
    }

    fn stored_contact_profile(
        contact_user_id: &UserId,
        profile_version: u64,
        display_name: &str,
    ) -> StoredContactProfile {
        StoredContactProfile {
            contact_user_id: contact_user_id.clone(),
            profile_version,
            display_name: display_name.to_owned(),
            avatar_hash: Some(vec![7; 32]),
            avatar_mime_type: Some("image/png".to_owned()),
            avatar_width: Some(1),
            avatar_height: Some(1),
            avatar_ref_json: None,
            avatar_cache_bytes: Some(vec![8]),
            avatar_cached_at: Some(Timestamp(11)),
            updated_at: Timestamp(12),
            source_event_message_id: MessageId("message:existing".to_owned()),
        }
    }

    fn message_send(sender: &UserId, recipient: &UserId) -> MessageSend {
        MessageSend {
            message_id: MessageId("message:profile".to_owned()),
            sender: sender.clone(),
            recipient: recipient.clone(),
            relay_hint: None,
            ciphertext: Vec::new(),
            created_at: Timestamp(20),
        }
    }

    fn public_profile(identity: &LocalIdentity) -> PublicProfile {
        let mut profile = PublicProfile {
            user_id: identity.user_id.clone(),
            display_name: identity.display_name.clone(),
            public_key: identity.public_key.clone(),
            encryption_public_key: identity.encryption_public_key.clone(),
            signature: Vec::new(),
        };
        profile.signature = identity.sign(&profile.signing_bytes());
        profile
    }
}
