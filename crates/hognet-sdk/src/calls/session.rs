use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hognet_identity::LocalIdentity;
use hognet_protocol::{
    CallAnswer, CallDecline, CallEndReason, CallHangup, CallIceCandidate, CallInvite,
    CallMediaKind, CallOffer, CallRinging, CallSignalEnvelope, CallSignalPayload,
    DEFAULT_INVITE_LIFETIME_MILLIS, DirectMessagePayload,
};
use hognet_storage::{
    SqliteStorage, StoredCallDirection, StoredCallEndReason, StoredCallMediaKind,
    StoredCallSession, StoredCallSignalEvent, StoredCallStatus,
};
use hognet_types::{CallEventId, CallId, DeviceId, Timestamp, UserId};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    HognetSdkError,
    calls::locks::{acquire_outgoing_call_signal, try_acquire_call_transition},
    encrypt_direct_message_for_identity, find_contact, send_direct_message_via_any_relay,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallDirection {
    Incoming,
    Outgoing,
}

impl CallDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Incoming => "incoming",
            Self::Outgoing => "outgoing",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallStatus {
    OutgoingInviting,
    IncomingRinging,
    Connecting,
    Connected,
    Reconnecting,
    Ended,
}

impl CallStatus {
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
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallSessionSummary {
    pub call_id: String,
    pub contact_user_id: String,
    pub direction: String,
    pub media_kind: String,
    pub status: String,
    pub started_at_millis: i64,
    pub answered_at_millis: Option<i64>,
    pub ended_at_millis: Option<i64>,
    pub end_reason: Option<String>,
    pub selected_candidate_type: Option<String>,
    pub used_relay_node_id: Option<String>,
    pub used_turn_transport: Option<String>,
    pub setup_time_ms: Option<u64>,
    pub ice_connected_time_ms: Option<u64>,
    pub packet_loss_ppm: Option<u32>,
    pub rtt_ms: Option<u32>,
    pub jitter_ms: Option<u32>,
}

pub(crate) async fn start_call_for_identity(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    contact_user_id: UserId,
    media: CallMediaKind,
    now_millis: i64,
) -> Result<CallSessionSummary, HognetSdkError> {
    if media == CallMediaKind::AudioVideo {
        return Err(HognetSdkError::Storage(
            "video calls are not supported in phase one".to_owned(),
        ));
    }

    let local_device_id = local_device_id(identity)?;
    let _transition_guard = try_acquire_call_transition(&identity.user_id, &local_device_id)?;
    let contact = find_contact(storage, &contact_user_id).await?;
    if local_device_has_active_call(storage, &local_device_id).await? {
        return Err(HognetSdkError::Storage(
            "local device already has an active call".to_owned(),
        ));
    }

    let call_id = generate_call_id();
    let session = StoredCallSession {
        call_id: call_id.clone(),
        contact_user_id: contact.user_id.clone(),
        direction: StoredCallDirection::Outgoing,
        media_kind: stored_media_kind(media),
        status: StoredCallStatus::OutgoingInviting,
        local_device_id: local_device_id.clone(),
        remote_device_id: None,
        started_at: Timestamp(now_millis),
        answered_at: None,
        ended_at: None,
        end_reason: None,
        selected_candidate_type: None,
        used_relay_node_id: None,
        used_turn_transport: None,
        setup_time_ms: None,
        ice_connected_time_ms: None,
        packet_loss_ppm: None,
        rtt_ms: None,
        jitter_ms: None,
    };

    let envelope = CallSignalEnvelope {
        event_id: derive_event_id(&call_id, &local_device_id, 1, "invite", now_millis),
        call_id: call_id.clone(),
        sender_device_id: local_device_id,
        sequence: 1,
        sent_at: Timestamp(now_millis),
        payload: CallSignalPayload::Invite(CallInvite {
            media,
            created_at: Timestamp(now_millis),
            expires_at: Timestamp(now_millis + DEFAULT_INVITE_LIFETIME_MILLIS),
        }),
    };
    let message = encrypt_direct_message_for_identity(
        storage,
        identity,
        &contact,
        DirectMessagePayload::CallSignal(envelope.clone()),
        Timestamp(now_millis),
    )
    .await?;

    storage.save_call_session(session.clone()).await?;
    storage
        .save_call_signal_event_if_new(StoredCallSignalEvent {
            event_id: envelope.event_id.clone(),
            call_id: envelope.call_id.clone(),
            sender_user_id: identity.user_id.clone(),
            sender_device_id: envelope.sender_device_id.clone(),
            sequence: envelope.sequence,
            received_at: envelope.sent_at,
        })
        .await?;

    match send_direct_message_via_any_relay(storage, identity, &message, now_millis).await {
        Ok(())
        | Err(HognetSdkError::InvalidRelayDescriptor | HognetSdkError::RelayDeliveryFailed) => {}
        Err(error) => return Err(error),
    }

    Ok(call_session_summary(session))
}

pub(crate) async fn accept_call_for_identity(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    call_id: CallId,
    now_millis: i64,
) -> Result<CallSessionSummary, HognetSdkError> {
    let local_device_id = local_device_id(identity)?;
    let _transition_guard = try_acquire_call_transition(&identity.user_id, &local_device_id)?;
    let mut session = load_call_session(storage, &call_id).await?;

    if session.status != StoredCallStatus::Ended {
        session.status = StoredCallStatus::Connecting;
        session.answered_at = Some(Timestamp(now_millis));
        storage.save_call_session(session.clone()).await?;
        let _signal_guard =
            acquire_outgoing_call_signal(&session.call_id, &identity.user_id, &local_device_id)
                .await?;
        send_call_signal_best_effort(
            storage,
            identity,
            CallSignalSendRequest {
                session: &session,
                local_device_id: &local_device_id,
                sequence: next_local_call_signal_sequence(
                    storage,
                    &session.call_id,
                    &identity.user_id,
                    &local_device_id,
                )
                .await?,
                kind: "ringing",
                payload: CallSignalPayload::Ringing(CallRinging {
                    ringing_at: Timestamp(now_millis),
                }),
                sent_at: Timestamp(now_millis),
            },
        )
        .await?;
    }

    Ok(call_session_summary(session))
}

pub(crate) async fn decline_call_for_identity(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    call_id: CallId,
    reason: Option<CallEndReason>,
    now_millis: i64,
) -> Result<CallSessionSummary, HognetSdkError> {
    let local_device_id = local_device_id(identity)?;
    let _transition_guard = try_acquire_call_transition(&identity.user_id, &local_device_id)?;
    let mut session = load_call_session(storage, &call_id).await?;

    if session.status != StoredCallStatus::Ended {
        let reason = reason.unwrap_or(CallEndReason::Declined);
        let delivery = if reason == CallEndReason::Timeout {
            CallSignalDelivery::BestEffort
        } else {
            CallSignalDelivery::Required
        };
        session.status = StoredCallStatus::Ended;
        session.ended_at = Some(Timestamp(now_millis));
        session.end_reason = Some(stored_end_reason(reason));
        storage.save_call_session(session.clone()).await?;
        let _signal_guard =
            acquire_outgoing_call_signal(&session.call_id, &identity.user_id, &local_device_id)
                .await?;
        send_call_signal_with_delivery(
            storage,
            identity,
            CallSignalSendRequest {
                session: &session,
                local_device_id: &local_device_id,
                sequence: next_local_call_signal_sequence(
                    storage,
                    &session.call_id,
                    &identity.user_id,
                    &local_device_id,
                )
                .await?,
                kind: "decline",
                payload: CallSignalPayload::Decline(CallDecline {
                    reason,
                    declined_at: Timestamp(now_millis),
                }),
                sent_at: Timestamp(now_millis),
            },
            delivery,
        )
        .await?;
    }

    Ok(call_session_summary(session))
}

pub(crate) async fn hang_up_call_for_identity(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    call_id: CallId,
    now_millis: i64,
) -> Result<CallSessionSummary, HognetSdkError> {
    let local_device_id = local_device_id(identity)?;
    let _transition_guard = try_acquire_call_transition(&identity.user_id, &local_device_id)?;
    let mut session = load_call_session(storage, &call_id).await?;

    if session.status != StoredCallStatus::Ended {
        session.status = StoredCallStatus::Ended;
        session.ended_at = Some(Timestamp(now_millis));
        session.end_reason = Some(StoredCallEndReason::Completed);
        storage.save_call_session(session.clone()).await?;
        let _signal_guard =
            acquire_outgoing_call_signal(&session.call_id, &identity.user_id, &local_device_id)
                .await?;
        send_call_signal_required(
            storage,
            identity,
            CallSignalSendRequest {
                session: &session,
                local_device_id: &local_device_id,
                sequence: next_local_call_signal_sequence(
                    storage,
                    &session.call_id,
                    &identity.user_id,
                    &local_device_id,
                )
                .await?,
                kind: "hangup",
                payload: CallSignalPayload::Hangup(CallHangup {
                    reason: CallEndReason::Completed,
                    ended_at: Timestamp(now_millis),
                }),
                sent_at: Timestamp(now_millis),
            },
        )
        .await?;
    }

    Ok(call_session_summary(session))
}

pub(crate) async fn send_call_offer_for_identity(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    call_id: CallId,
    sdp: String,
    revision: u64,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let local_device_id = local_device_id(identity)?;
    let _signal_guard =
        acquire_outgoing_call_signal(&call_id, &identity.user_id, &local_device_id).await?;
    let session = load_call_session(storage, &call_id).await?;
    if session.status == StoredCallStatus::Ended {
        return Ok(());
    }

    send_call_signal_required(
        storage,
        identity,
        CallSignalSendRequest {
            sequence: next_local_call_signal_sequence(
                storage,
                &session.call_id,
                &identity.user_id,
                &local_device_id,
            )
            .await?,
            session: &session,
            local_device_id: &local_device_id,
            kind: "offer",
            payload: CallSignalPayload::Offer(CallOffer {
                sdp_offer: sdp,
                revision,
                created_at: Timestamp(now_millis),
            }),
            sent_at: Timestamp(now_millis),
        },
    )
    .await
}

pub(crate) async fn send_call_answer_for_identity(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    call_id: CallId,
    sdp: String,
    revision: u64,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let local_device_id = local_device_id(identity)?;
    let _signal_guard =
        acquire_outgoing_call_signal(&call_id, &identity.user_id, &local_device_id).await?;
    let session = load_call_session(storage, &call_id).await?;
    if session.status == StoredCallStatus::Ended {
        return Ok(());
    }

    send_call_signal_required(
        storage,
        identity,
        CallSignalSendRequest {
            sequence: next_local_call_signal_sequence(
                storage,
                &session.call_id,
                &identity.user_id,
                &local_device_id,
            )
            .await?,
            session: &session,
            local_device_id: &local_device_id,
            kind: "answer",
            payload: CallSignalPayload::Answer(CallAnswer {
                sdp_answer: sdp,
                revision,
                answered_at: Timestamp(now_millis),
            }),
            sent_at: Timestamp(now_millis),
        },
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn send_call_ice_candidate_for_identity(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    call_id: CallId,
    candidate: String,
    sdp_mid: Option<String>,
    sdp_mline_index: Option<u16>,
    revision: u64,
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    let local_device_id = local_device_id(identity)?;
    let _signal_guard =
        acquire_outgoing_call_signal(&call_id, &identity.user_id, &local_device_id).await?;
    let session = load_call_session(storage, &call_id).await?;
    if session.status == StoredCallStatus::Ended {
        return Ok(());
    }

    send_call_signal_best_effort(
        storage,
        identity,
        CallSignalSendRequest {
            sequence: next_local_call_signal_sequence(
                storage,
                &session.call_id,
                &identity.user_id,
                &local_device_id,
            )
            .await?,
            session: &session,
            local_device_id: &local_device_id,
            kind: "ice_candidate",
            payload: CallSignalPayload::IceCandidate(CallIceCandidate {
                candidate,
                sdp_mid,
                sdp_mline_index,
                revision,
                gathered_at: Timestamp(now_millis),
            }),
            sent_at: Timestamp(now_millis),
        },
    )
    .await
}

async fn load_call_session(
    storage: &SqliteStorage,
    call_id: &CallId,
) -> Result<StoredCallSession, HognetSdkError> {
    storage
        .get_call_session(call_id)
        .await?
        .ok_or_else(|| HognetSdkError::Storage("call session not found".to_owned()))
}

pub(crate) fn local_device_id(identity: &LocalIdentity) -> Result<DeviceId, HognetSdkError> {
    identity
        .devices
        .first()
        .map(|device| device.device_id.clone())
        .ok_or_else(|| HognetSdkError::Storage("local identity has no devices".to_owned()))
}

pub(crate) async fn send_call_signal_best_effort(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    request: CallSignalSendRequest<'_>,
) -> Result<(), HognetSdkError> {
    send_call_signal_with_delivery(storage, identity, request, CallSignalDelivery::BestEffort).await
}

async fn send_call_signal_required(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    request: CallSignalSendRequest<'_>,
) -> Result<(), HognetSdkError> {
    send_call_signal_with_delivery(storage, identity, request, CallSignalDelivery::Required).await
}

enum CallSignalDelivery {
    BestEffort,
    Required,
}

async fn send_call_signal_with_delivery(
    storage: &SqliteStorage,
    identity: &LocalIdentity,
    request: CallSignalSendRequest<'_>,
    delivery: CallSignalDelivery,
) -> Result<(), HognetSdkError> {
    let contact = find_contact(storage, &request.session.contact_user_id).await?;
    let envelope = CallSignalEnvelope {
        event_id: derive_event_id(
            &request.session.call_id,
            request.local_device_id,
            request.sequence,
            request.kind,
            request.sent_at.0,
        ),
        call_id: request.session.call_id.clone(),
        sender_device_id: request.local_device_id.clone(),
        sequence: request.sequence,
        sent_at: request.sent_at,
        payload: request.payload,
    };
    envelope
        .validate_bounds()
        .map_err(|error| HognetSdkError::Storage(format!("invalid call signal: {error:?}")))?;
    let message = encrypt_direct_message_for_identity(
        storage,
        identity,
        &contact,
        DirectMessagePayload::CallSignal(envelope.clone()),
        request.sent_at,
    )
    .await?;
    storage
        .save_call_signal_event_if_new(StoredCallSignalEvent {
            event_id: envelope.event_id.clone(),
            call_id: envelope.call_id.clone(),
            sender_user_id: identity.user_id.clone(),
            sender_device_id: envelope.sender_device_id.clone(),
            sequence: envelope.sequence,
            received_at: envelope.sent_at,
        })
        .await?;

    let result =
        send_direct_message_via_any_relay(storage, identity, &message, request.sent_at.0).await;
    match (delivery, result) {
        (_, Ok(())) => {}
        (
            CallSignalDelivery::BestEffort,
            Err(HognetSdkError::InvalidRelayDescriptor | HognetSdkError::RelayDeliveryFailed),
        ) => {}
        (_, Err(error)) => return Err(error),
    }

    Ok(())
}

async fn next_local_call_signal_sequence(
    storage: &SqliteStorage,
    call_id: &CallId,
    local_user_id: &UserId,
    local_device_id: &DeviceId,
) -> Result<u64, HognetSdkError> {
    let latest = storage
        .latest_call_signal_sequence(call_id, local_user_id, local_device_id)
        .await?;
    Ok(latest.unwrap_or(0).saturating_add(1))
}

pub(crate) struct CallSignalSendRequest<'a> {
    pub session: &'a StoredCallSession,
    pub local_device_id: &'a DeviceId,
    pub sequence: u64,
    pub kind: &'static str,
    pub payload: CallSignalPayload,
    pub sent_at: Timestamp,
}

pub(crate) fn call_session_summary(session: StoredCallSession) -> CallSessionSummary {
    CallSessionSummary {
        call_id: session.call_id.0,
        contact_user_id: session.contact_user_id.0,
        direction: direction_str(session.direction).to_owned(),
        media_kind: media_kind_str(session.media_kind).to_owned(),
        status: status_str(session.status).to_owned(),
        started_at_millis: session.started_at.0,
        answered_at_millis: session.answered_at.map(|timestamp| timestamp.0),
        ended_at_millis: session.ended_at.map(|timestamp| timestamp.0),
        end_reason: session
            .end_reason
            .map(|reason| end_reason_str(reason).to_owned()),
        selected_candidate_type: session.selected_candidate_type,
        used_relay_node_id: session.used_relay_node_id.map(|node_id| node_id.0),
        used_turn_transport: session.used_turn_transport,
        setup_time_ms: session.setup_time_ms,
        ice_connected_time_ms: session.ice_connected_time_ms,
        packet_loss_ppm: session.packet_loss_ppm,
        rtt_ms: session.rtt_ms,
        jitter_ms: session.jitter_ms,
    }
}

pub(crate) fn stored_media_kind(media: CallMediaKind) -> StoredCallMediaKind {
    match media {
        CallMediaKind::Audio => StoredCallMediaKind::Audio,
        CallMediaKind::AudioVideo => StoredCallMediaKind::AudioVideo,
    }
}

pub(crate) fn stored_end_reason(reason: CallEndReason) -> StoredCallEndReason {
    match reason {
        CallEndReason::Completed => StoredCallEndReason::Completed,
        CallEndReason::Declined => StoredCallEndReason::Declined,
        CallEndReason::Busy => StoredCallEndReason::Busy,
        CallEndReason::Timeout => StoredCallEndReason::Timeout,
        CallEndReason::Failed => StoredCallEndReason::Failed,
        CallEndReason::NetworkLost => StoredCallEndReason::NetworkLost,
        CallEndReason::Unsupported => StoredCallEndReason::Unsupported,
        CallEndReason::Superseded => StoredCallEndReason::Superseded,
    }
}

pub(crate) fn is_terminal(status: StoredCallStatus) -> bool {
    status == StoredCallStatus::Ended
}

pub(crate) fn is_active(status: StoredCallStatus) -> bool {
    !is_terminal(status)
}

pub(crate) async fn local_device_has_active_call(
    storage: &SqliteStorage,
    local_device_id: &DeviceId,
) -> Result<bool, HognetSdkError> {
    Ok(!storage
        .list_active_call_sessions_for_device(local_device_id)
        .await?
        .is_empty())
}

fn direction_str(direction: StoredCallDirection) -> &'static str {
    match direction {
        StoredCallDirection::Incoming => CallDirection::Incoming.as_str(),
        StoredCallDirection::Outgoing => CallDirection::Outgoing.as_str(),
    }
}

fn media_kind_str(media_kind: StoredCallMediaKind) -> &'static str {
    match media_kind {
        StoredCallMediaKind::Audio => "audio",
        StoredCallMediaKind::AudioVideo => "audio_video",
    }
}

fn status_str(status: StoredCallStatus) -> &'static str {
    match status {
        StoredCallStatus::OutgoingInviting => CallStatus::OutgoingInviting.as_str(),
        StoredCallStatus::IncomingRinging => CallStatus::IncomingRinging.as_str(),
        StoredCallStatus::Connecting => CallStatus::Connecting.as_str(),
        StoredCallStatus::Connected => CallStatus::Connected.as_str(),
        StoredCallStatus::Reconnecting => CallStatus::Reconnecting.as_str(),
        StoredCallStatus::Ended => CallStatus::Ended.as_str(),
    }
}

pub(crate) fn end_reason_str(reason: StoredCallEndReason) -> &'static str {
    match reason {
        StoredCallEndReason::Completed => "completed",
        StoredCallEndReason::Declined => "declined",
        StoredCallEndReason::Busy => "busy",
        StoredCallEndReason::Timeout => "timeout",
        StoredCallEndReason::Failed => "failed",
        StoredCallEndReason::NetworkLost => "network_lost",
        StoredCallEndReason::Unsupported => "unsupported",
        StoredCallEndReason::Superseded => "superseded",
    }
}

fn generate_call_id() -> CallId {
    let mut random = [0_u8; 32];
    OsRng.fill_bytes(&mut random);

    CallId(format!("call:{}", URL_SAFE_NO_PAD.encode(random)))
}

pub(crate) fn derive_event_id(
    call_id: &CallId,
    local_device_id: &DeviceId,
    sequence: u64,
    kind: &str,
    now_millis: i64,
) -> CallEventId {
    let mut hasher = Sha256::new();
    hasher.update(call_id.0.as_bytes());
    hasher.update([0]);
    hasher.update(local_device_id.0.as_bytes());
    hasher.update([0]);
    hasher.update(sequence.to_be_bytes());
    hasher.update([0]);
    hasher.update(kind.as_bytes());
    hasher.update([0]);
    hasher.update(now_millis.to_be_bytes());

    CallEventId(format!(
        "call-event:{}",
        URL_SAFE_NO_PAD.encode(hasher.finalize())
    ))
}
