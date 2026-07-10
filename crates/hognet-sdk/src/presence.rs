use hognet_identity::LocalIdentity;
use hognet_protocol::{DirectMessageMetadata, PresenceUpdate};
use hognet_storage::{SqliteStorage, StoredContactPresenceDevice, StoredPresencePolicy};
use hognet_types::{DeviceId, MessageId, Timestamp, UserId};

use crate::HognetSdkError;

const FIVE_MINUTES_MILLIS: i64 = 5 * 60 * 1000;
const ONE_HOUR_MILLIS: i64 = 60 * 60 * 1000;
const MAX_LAST_SEEN_FUTURE_SKEW_MILLIS: i64 = 5 * 60 * 1000;
const MAX_ONLINE_LEASE_MILLIS: i64 = 5 * 60 * 1000;

pub(crate) async fn metadata_for_identity_send(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    activity_seen_at: Timestamp,
) -> Result<DirectMessageMetadata, HognetSdkError> {
    let Some(device) = identity.devices.first() else {
        return Ok(DirectMessageMetadata::default());
    };
    let policy = storage
        .get_local_presence_settings(&identity.user_id)
        .await?
        .map(|settings| settings.presence_policy)
        .unwrap_or(StoredPresencePolicy::Exact);

    Ok(metadata_for_send(
        device.device_id.clone(),
        activity_seen_at,
        policy,
    ))
}

pub(crate) fn metadata_for_send(
    device_id: DeviceId,
    activity_seen_at: Timestamp,
    policy: StoredPresencePolicy,
) -> DirectMessageMetadata {
    DirectMessageMetadata {
        sender_device_id: Some(device_id),
        sender_activity_seen_at: shape_last_seen(activity_seen_at, policy),
        route_advertisement: None,
    }
}

pub(crate) fn shape_last_seen(
    seen_at: Timestamp,
    policy: StoredPresencePolicy,
) -> Option<Timestamp> {
    match policy {
        StoredPresencePolicy::Exact => Some(seen_at),
        StoredPresencePolicy::Coarse5Min => Some(round_down(seen_at, FIVE_MINUTES_MILLIS)),
        StoredPresencePolicy::Coarse1H => Some(round_down(seen_at, ONE_HOUR_MILLIS)),
        StoredPresencePolicy::Disabled => None,
    }
}

pub(crate) async fn apply_direct_metadata(
    storage: &SqliteStorage,
    contact_user_id: &UserId,
    metadata: DirectMessageMetadata,
    source_event_message_id: &MessageId,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let (Some(device_id), Some(last_seen_at)) =
        (metadata.sender_device_id, metadata.sender_activity_seen_at)
    else {
        return Ok(());
    };

    let last_seen_at = bound_last_seen(last_seen_at, now_millis);
    let presence_seq = last_seen_at.0.max(0) as u64;
    storage
        .save_contact_presence_device(StoredContactPresenceDevice {
            contact_user_id: contact_user_id.clone(),
            device_id,
            presence_seq,
            last_seen_at: Some(last_seen_at),
            online_until: None,
            updated_at: Timestamp(now_millis),
            source_event_message_id: source_event_message_id.clone(),
        })
        .await?;

    Ok(())
}

pub(crate) async fn apply_presence_update(
    storage: &SqliteStorage,
    contact_user_id: &UserId,
    source_event_message_id: &MessageId,
    update: PresenceUpdate,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    validate_presence_update(&update)?;

    let last_seen_at = update
        .last_seen_at
        .map(|last_seen_at| bound_last_seen(last_seen_at, now_millis));
    let online_until = update.online_until.filter(|online_until| {
        online_until.0 <= now_millis.saturating_add(MAX_ONLINE_LEASE_MILLIS)
    });

    storage
        .save_contact_presence_device(StoredContactPresenceDevice {
            contact_user_id: contact_user_id.clone(),
            device_id: update.device_id,
            presence_seq: update.presence_seq,
            last_seen_at,
            online_until,
            updated_at: Timestamp(now_millis),
            source_event_message_id: source_event_message_id.clone(),
        })
        .await?;

    Ok(())
}

fn validate_presence_update(update: &PresenceUpdate) -> Result<(), HognetSdkError> {
    if update.presence_seq > i64::MAX as u64 || update.device_id.0.is_empty() {
        return Err(HognetSdkError::InvalidContactProfile);
    }

    Ok(())
}

fn round_down(timestamp: Timestamp, bucket_millis: i64) -> Timestamp {
    Timestamp(timestamp.0.div_euclid(bucket_millis) * bucket_millis)
}

fn bound_last_seen(timestamp: Timestamp, now_millis: i64) -> Timestamp {
    Timestamp(timestamp.0.clamp(
        0,
        now_millis.saturating_add(MAX_LAST_SEEN_FUTURE_SKEW_MILLIS),
    ))
}

#[cfg(test)]
mod tests {
    use hognet_protocol::{DirectMessageMetadata, PresenceUpdate};
    use hognet_storage::{SqliteStorage, StoredPresencePolicy};
    use hognet_types::{DeviceId, MessageId, Timestamp, UserId};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{apply_direct_metadata, apply_presence_update, shape_last_seen};

    #[tokio::test]
    async fn presence_update_online_until_bound_saturates_near_i64_max() {
        let database_path = temp_database_path("presence-online-bound");
        let storage = SqliteStorage::connect(&database_path)
            .await
            .expect("connect storage");
        let contact_user_id = UserId("user:contact".to_owned());
        let now_millis = i64::MAX - 10;

        apply_presence_update(
            &storage,
            &contact_user_id,
            &MessageId("message:presence".to_owned()),
            PresenceUpdate {
                device_id: DeviceId("device:near-max".to_owned()),
                presence_seq: 1,
                last_seen_at: Some(Timestamp(now_millis)),
                online_until: Some(Timestamp(i64::MAX)),
            },
            now_millis,
        )
        .await
        .expect("apply presence update near i64 max");

        let summary = storage
            .contact_presence_summary(&contact_user_id, Timestamp(now_millis))
            .await
            .expect("presence summary")
            .expect("presence stored");
        assert_eq!(summary.online_until, Some(Timestamp(i64::MAX)));

        let _ = std::fs::remove_file(database_path);
    }

    #[tokio::test]
    async fn direct_metadata_clamps_far_future_last_seen() {
        let database_path = temp_database_path("presence-metadata-future-last-seen");
        let storage = SqliteStorage::connect(&database_path)
            .await
            .expect("connect storage");
        let contact_user_id = UserId("user:contact".to_owned());
        let now_millis = 1_000;

        apply_direct_metadata(
            &storage,
            &contact_user_id,
            DirectMessageMetadata {
                sender_device_id: Some(DeviceId("device:future-clock".to_owned())),
                sender_activity_seen_at: Some(Timestamp(10_000_000)),
                route_advertisement: None,
            },
            &MessageId("message:metadata".to_owned()),
            now_millis,
        )
        .await
        .expect("apply metadata");

        let summary = storage
            .contact_presence_summary(&contact_user_id, Timestamp(now_millis))
            .await
            .expect("presence summary")
            .expect("presence stored");
        assert_eq!(
            summary.last_seen_at,
            Some(Timestamp(now_millis + 5 * 60 * 1000))
        );

        let _ = std::fs::remove_file(database_path);
    }

    fn temp_database_path(label: &str) -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();

        std::env::temp_dir()
            .join(format!("hognet-sdk-{label}-{nanos}.sqlite3"))
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn presence_policy_shapes_timestamps() {
        let seen_at = Timestamp(1_700_000_123_456);

        assert_eq!(
            shape_last_seen(seen_at, StoredPresencePolicy::Exact),
            Some(seen_at)
        );
        assert_eq!(
            shape_last_seen(seen_at, StoredPresencePolicy::Coarse5Min),
            Some(Timestamp(1_700_000_100_000))
        );
        assert_eq!(
            shape_last_seen(seen_at, StoredPresencePolicy::Coarse1H),
            Some(Timestamp(1_699_999_200_000))
        );
        assert_eq!(
            shape_last_seen(seen_at, StoredPresencePolicy::Disabled),
            None
        );
    }
}
