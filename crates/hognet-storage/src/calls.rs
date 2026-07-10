use hognet_types::{CallEventId, CallId, DeviceId, NodeId, Timestamp, UserId};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{SqliteStorage, StorageError, StorageResult, int_error, sqlx_error};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredCallDirection {
    Incoming,
    Outgoing,
}

impl StoredCallDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Incoming => "incoming",
            Self::Outgoing => "outgoing",
        }
    }

    pub(crate) fn from_str(value: &str) -> StorageResult<Self> {
        match value {
            "incoming" => Ok(Self::Incoming),
            "outgoing" => Ok(Self::Outgoing),
            _ => Err(StorageError::Backend(format!(
                "unknown call direction: {value}"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredCallStatus {
    OutgoingInviting,
    IncomingRinging,
    Connecting,
    Connected,
    Reconnecting,
    Ended,
}

impl StoredCallStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OutgoingInviting => "outgoing_inviting",
            Self::IncomingRinging => "incoming_ringing",
            Self::Connecting => "connecting",
            Self::Connected => "connected",
            Self::Reconnecting => "reconnecting",
            Self::Ended => "ended",
        }
    }

    pub(crate) fn from_str(value: &str) -> StorageResult<Self> {
        match value {
            "outgoing_inviting" => Ok(Self::OutgoingInviting),
            "incoming_ringing" => Ok(Self::IncomingRinging),
            "connecting" => Ok(Self::Connecting),
            "connected" => Ok(Self::Connected),
            "reconnecting" => Ok(Self::Reconnecting),
            "ended" => Ok(Self::Ended),
            _ => Err(StorageError::Backend(format!(
                "unknown call status: {value}"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredCallMediaKind {
    Audio,
    AudioVideo,
}

impl StoredCallMediaKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::AudioVideo => "audio_video",
        }
    }

    pub(crate) fn from_str(value: &str) -> StorageResult<Self> {
        match value {
            "audio" => Ok(Self::Audio),
            "audio_video" => Ok(Self::AudioVideo),
            _ => Err(StorageError::Backend(format!(
                "unknown call media kind: {value}"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredCallEndReason {
    Completed,
    Declined,
    Busy,
    Timeout,
    Failed,
    NetworkLost,
    Unsupported,
    Superseded,
}

impl StoredCallEndReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Declined => "declined",
            Self::Busy => "busy",
            Self::Timeout => "timeout",
            Self::Failed => "failed",
            Self::NetworkLost => "network_lost",
            Self::Unsupported => "unsupported",
            Self::Superseded => "superseded",
        }
    }

    pub(crate) fn from_str(value: &str) -> StorageResult<Self> {
        match value {
            "completed" => Ok(Self::Completed),
            "declined" => Ok(Self::Declined),
            "busy" => Ok(Self::Busy),
            "timeout" => Ok(Self::Timeout),
            "failed" => Ok(Self::Failed),
            "network_lost" => Ok(Self::NetworkLost),
            "unsupported" => Ok(Self::Unsupported),
            "superseded" => Ok(Self::Superseded),
            _ => Err(StorageError::Backend(format!(
                "unknown call end reason: {value}"
            ))),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredCallSession {
    pub call_id: CallId,
    pub contact_user_id: UserId,
    pub direction: StoredCallDirection,
    pub media_kind: StoredCallMediaKind,
    pub status: StoredCallStatus,
    pub local_device_id: DeviceId,
    pub remote_device_id: Option<DeviceId>,
    pub started_at: Timestamp,
    pub answered_at: Option<Timestamp>,
    pub ended_at: Option<Timestamp>,
    pub end_reason: Option<StoredCallEndReason>,
    pub selected_candidate_type: Option<String>,
    pub used_relay_node_id: Option<NodeId>,
    pub used_turn_transport: Option<String>,
    pub setup_time_ms: Option<u64>,
    pub ice_connected_time_ms: Option<u64>,
    pub packet_loss_ppm: Option<u32>,
    pub rtt_ms: Option<u32>,
    pub jitter_ms: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredCallSignalEvent {
    pub event_id: CallEventId,
    pub call_id: CallId,
    pub sender_user_id: UserId,
    pub sender_device_id: DeviceId,
    pub sequence: u64,
    pub received_at: Timestamp,
}

impl SqliteStorage {
    pub(super) async fn migrate_call_tables(&self) -> StorageResult<()> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS call_sessions (
                call_id TEXT PRIMARY KEY,
                contact_user_id TEXT NOT NULL,
                direction TEXT NOT NULL,
                media_kind TEXT NOT NULL,
                status TEXT NOT NULL,
                local_device_id TEXT NOT NULL,
                remote_device_id TEXT,
                started_at_millis INTEGER NOT NULL,
                answered_at_millis INTEGER,
                ended_at_millis INTEGER,
                end_reason TEXT,
                selected_candidate_type TEXT,
                used_relay_node_id TEXT,
                used_turn_transport TEXT,
                setup_time_ms INTEGER,
                ice_connected_time_ms INTEGER,
                packet_loss_ppm INTEGER,
                rtt_ms INTEGER,
                jitter_ms INTEGER
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS idx_call_sessions_contact_started
            ON call_sessions(contact_user_id, started_at_millis DESC)
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS idx_call_sessions_device_status_started
            ON call_sessions(local_device_id, status, started_at_millis DESC)
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS call_signal_events (
                event_id TEXT PRIMARY KEY,
                call_id TEXT NOT NULL,
                sender_user_id TEXT NOT NULL,
                sender_device_id TEXT NOT NULL,
                sequence INTEGER NOT NULL,
                received_at_millis INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS idx_call_signal_events_call_sender_sequence
            ON call_signal_events(call_id, sender_user_id, sender_device_id, sequence)
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn save_call_session(&self, session: StoredCallSession) -> StorageResult<()> {
        sqlx::query(
            r#"
            INSERT INTO call_sessions (
                call_id,
                contact_user_id,
                direction,
                media_kind,
                status,
                local_device_id,
                remote_device_id,
                started_at_millis,
                answered_at_millis,
                ended_at_millis,
                end_reason,
                selected_candidate_type,
                used_relay_node_id,
                used_turn_transport,
                setup_time_ms,
                ice_connected_time_ms,
                packet_loss_ppm,
                rtt_ms,
                jitter_ms
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(call_id) DO UPDATE SET
                contact_user_id = excluded.contact_user_id,
                direction = excluded.direction,
                media_kind = excluded.media_kind,
                status = excluded.status,
                local_device_id = excluded.local_device_id,
                remote_device_id = excluded.remote_device_id,
                started_at_millis = excluded.started_at_millis,
                answered_at_millis = excluded.answered_at_millis,
                ended_at_millis = excluded.ended_at_millis,
                end_reason = excluded.end_reason,
                selected_candidate_type = excluded.selected_candidate_type,
                used_relay_node_id = excluded.used_relay_node_id,
                used_turn_transport = excluded.used_turn_transport,
                setup_time_ms = excluded.setup_time_ms,
                ice_connected_time_ms = excluded.ice_connected_time_ms,
                packet_loss_ppm = excluded.packet_loss_ppm,
                rtt_ms = excluded.rtt_ms,
                jitter_ms = excluded.jitter_ms
            "#,
        )
        .bind(&session.call_id.0)
        .bind(&session.contact_user_id.0)
        .bind(session.direction.as_str())
        .bind(session.media_kind.as_str())
        .bind(session.status.as_str())
        .bind(&session.local_device_id.0)
        .bind(session.remote_device_id.as_ref().map(|id| id.0.as_str()))
        .bind(session.started_at.0)
        .bind(session.answered_at.map(|timestamp| timestamp.0))
        .bind(session.ended_at.map(|timestamp| timestamp.0))
        .bind(session.end_reason.map(|reason| reason.as_str()))
        .bind(session.selected_candidate_type.as_deref())
        .bind(session.used_relay_node_id.as_ref().map(|id| id.0.as_str()))
        .bind(session.used_turn_transport.as_deref())
        .bind(option_i64_from_u64(session.setup_time_ms)?)
        .bind(option_i64_from_u64(session.ice_connected_time_ms)?)
        .bind(session.packet_loss_ppm.map(i64::from))
        .bind(session.rtt_ms.map(i64::from))
        .bind(session.jitter_ms.map(i64::from))
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(())
    }

    pub async fn get_call_session(
        &self,
        call_id: &CallId,
    ) -> StorageResult<Option<StoredCallSession>> {
        sqlx::query(
            r#"
            SELECT call_id, contact_user_id, direction, media_kind, status, local_device_id,
                   remote_device_id, started_at_millis, answered_at_millis, ended_at_millis,
                   end_reason, selected_candidate_type, used_relay_node_id, used_turn_transport,
                   setup_time_ms, ice_connected_time_ms, packet_loss_ppm, rtt_ms, jitter_ms
            FROM call_sessions
            WHERE call_id = ?
            "#,
        )
        .bind(&call_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(sqlx_error)?
        .map(stored_call_session_from_row)
        .transpose()
    }

    pub async fn list_call_sessions_for_contact(
        &self,
        contact_user_id: &UserId,
        limit: u32,
    ) -> StorageResult<Vec<StoredCallSession>> {
        let rows = sqlx::query(
            r#"
            SELECT call_id, contact_user_id, direction, media_kind, status, local_device_id,
                   remote_device_id, started_at_millis, answered_at_millis, ended_at_millis,
                   end_reason, selected_candidate_type, used_relay_node_id, used_turn_transport,
                   setup_time_ms, ice_connected_time_ms, packet_loss_ppm, rtt_ms, jitter_ms
            FROM call_sessions
            WHERE contact_user_id = ?
            ORDER BY started_at_millis DESC, call_id DESC
            LIMIT ?
            "#,
        )
        .bind(&contact_user_id.0)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(stored_call_session_from_row).collect()
    }

    pub async fn list_active_call_sessions_for_device(
        &self,
        local_device_id: &DeviceId,
    ) -> StorageResult<Vec<StoredCallSession>> {
        let rows = sqlx::query(
            r#"
            SELECT call_id, contact_user_id, direction, media_kind, status, local_device_id,
                   remote_device_id, started_at_millis, answered_at_millis, ended_at_millis,
                   end_reason, selected_candidate_type, used_relay_node_id, used_turn_transport,
                   setup_time_ms, ice_connected_time_ms, packet_loss_ppm, rtt_ms, jitter_ms
            FROM call_sessions
            WHERE local_device_id = ?
              AND status != ?
            ORDER BY started_at_millis DESC, call_id DESC
            "#,
        )
        .bind(&local_device_id.0)
        .bind(StoredCallStatus::Ended.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(sqlx_error)?;

        rows.into_iter().map(stored_call_session_from_row).collect()
    }

    pub async fn save_call_signal_event_if_new(
        &self,
        event: StoredCallSignalEvent,
    ) -> StorageResult<bool> {
        let result = sqlx::query(
            r#"
            INSERT OR IGNORE INTO call_signal_events (
                event_id,
                call_id,
                sender_user_id,
                sender_device_id,
                sequence,
                received_at_millis
            )
            VALUES (?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&event.event_id.0)
        .bind(&event.call_id.0)
        .bind(&event.sender_user_id.0)
        .bind(&event.sender_device_id.0)
        .bind(i64::try_from(event.sequence).map_err(int_error)?)
        .bind(event.received_at.0)
        .execute(&self.pool)
        .await
        .map_err(sqlx_error)?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn latest_call_signal_sequence(
        &self,
        call_id: &CallId,
        sender_user_id: &UserId,
        sender_device_id: &DeviceId,
    ) -> StorageResult<Option<u64>> {
        let sequence = sqlx::query_scalar::<_, Option<i64>>(
            r#"
            SELECT MAX(sequence)
            FROM call_signal_events
            WHERE call_id = ?
              AND sender_user_id = ?
              AND sender_device_id = ?
            "#,
        )
        .bind(&call_id.0)
        .bind(&sender_user_id.0)
        .bind(&sender_device_id.0)
        .fetch_one(&self.pool)
        .await
        .map_err(sqlx_error)?;

        sequence
            .map(|sequence| u64::try_from(sequence).map_err(int_error))
            .transpose()
    }
}

fn stored_call_session_from_row(row: sqlx::sqlite::SqliteRow) -> StorageResult<StoredCallSession> {
    let direction: String = row.try_get("direction").map_err(sqlx_error)?;
    let media_kind: String = row.try_get("media_kind").map_err(sqlx_error)?;
    let status: String = row.try_get("status").map_err(sqlx_error)?;
    let end_reason = row
        .try_get::<Option<String>, _>("end_reason")
        .map_err(sqlx_error)?
        .map(|value| StoredCallEndReason::from_str(&value))
        .transpose()?;
    let remote_device_id = row
        .try_get::<Option<String>, _>("remote_device_id")
        .map_err(sqlx_error)?
        .map(DeviceId);
    let used_relay_node_id = row
        .try_get::<Option<String>, _>("used_relay_node_id")
        .map_err(sqlx_error)?
        .map(NodeId);
    let setup_time_ms = row
        .try_get::<Option<i64>, _>("setup_time_ms")
        .map_err(sqlx_error)?
        .map(|value| u64::try_from(value).map_err(int_error))
        .transpose()?;
    let ice_connected_time_ms = row
        .try_get::<Option<i64>, _>("ice_connected_time_ms")
        .map_err(sqlx_error)?
        .map(|value| u64::try_from(value).map_err(int_error))
        .transpose()?;
    let packet_loss_ppm = row
        .try_get::<Option<i64>, _>("packet_loss_ppm")
        .map_err(sqlx_error)?
        .map(|value| u32::try_from(value).map_err(int_error))
        .transpose()?;
    let rtt_ms = row
        .try_get::<Option<i64>, _>("rtt_ms")
        .map_err(sqlx_error)?
        .map(|value| u32::try_from(value).map_err(int_error))
        .transpose()?;
    let jitter_ms = row
        .try_get::<Option<i64>, _>("jitter_ms")
        .map_err(sqlx_error)?
        .map(|value| u32::try_from(value).map_err(int_error))
        .transpose()?;

    Ok(StoredCallSession {
        call_id: CallId(row.try_get("call_id").map_err(sqlx_error)?),
        contact_user_id: UserId(row.try_get("contact_user_id").map_err(sqlx_error)?),
        direction: StoredCallDirection::from_str(&direction)?,
        media_kind: StoredCallMediaKind::from_str(&media_kind)?,
        status: StoredCallStatus::from_str(&status)?,
        local_device_id: DeviceId(row.try_get("local_device_id").map_err(sqlx_error)?),
        remote_device_id,
        started_at: Timestamp(row.try_get("started_at_millis").map_err(sqlx_error)?),
        answered_at: row
            .try_get::<Option<i64>, _>("answered_at_millis")
            .map_err(sqlx_error)?
            .map(Timestamp),
        ended_at: row
            .try_get::<Option<i64>, _>("ended_at_millis")
            .map_err(sqlx_error)?
            .map(Timestamp),
        end_reason,
        selected_candidate_type: row.try_get("selected_candidate_type").map_err(sqlx_error)?,
        used_relay_node_id,
        used_turn_transport: row.try_get("used_turn_transport").map_err(sqlx_error)?,
        setup_time_ms,
        ice_connected_time_ms,
        packet_loss_ppm,
        rtt_ms,
        jitter_ms,
    })
}

fn option_i64_from_u64(value: Option<u64>) -> StorageResult<Option<i64>> {
    value
        .map(|value| i64::try_from(value).map_err(int_error))
        .transpose()
}
