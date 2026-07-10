use hognet_identity::LocalIdentity;
use hognet_protocol::{
    CallDecline, CallEndReason, CallIceCandidate, CallInvite, CallMediaKind, CallOffer,
    CallSignalEnvelope, CallSignalPayload,
};
use hognet_storage::{
    SqliteStorage, StoredCallDirection, StoredCallEndReason, StoredCallSession,
    StoredCallSignalEvent, StoredCallStatus,
};
use hognet_types::{CallEventId, CallId, DeviceId, Timestamp, UserId};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::{Mutex, OnceLock},
};

use crate::{
    HognetSdkError,
    calls::{
        locks::try_acquire_call_transition,
        session::{
            CallSessionSummary, CallSignalSendRequest, call_session_summary, is_active,
            is_terminal, local_device_id, send_call_signal_best_effort, stored_end_reason,
            stored_media_kind,
        },
    },
};

const SIGNAL_BUFFER_TTL_MILLIS: i64 = 5_000;
const SIGNAL_BUFFER_MAX_PER_LOCAL_USER: usize = 512;
const GLARE_WINDOW_MILLIS: i64 = 10_000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallSignalApplySummary {
    pub changed: bool,
    pub buffered: bool,
    pub applied_buffered_events: usize,
    pub ignored_reason: Option<String>,
    pub session: Option<CallSessionSummary>,
    pub signals: Vec<AppliedCallSignalSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppliedCallSignalSummary {
    pub kind: String,
    pub call_id: String,
    pub contact_user_id: Option<String>,
    pub media_kind: Option<String>,
    pub started_at_millis: Option<i64>,
    pub sdp: Option<String>,
    pub candidate: Option<String>,
    pub sdp_mid: Option<String>,
    pub sdp_mline_index: Option<u16>,
    pub revision: Option<u64>,
}

#[derive(Clone, Debug)]
struct BufferedSignal {
    local_user_id: UserId,
    event_id: CallEventId,
    call_id: CallId,
    sender_user_id: UserId,
    sender_device_id: DeviceId,
    sequence: u64,
    revision: Option<u64>,
    buffered_at: Timestamp,
    signal: AppliedCallSignalSummary,
}

struct BufferedSignalInput {
    local_user_id: UserId,
    event_id: CallEventId,
    call_id: CallId,
    sender_user_id: UserId,
    sender_device_id: DeviceId,
    sequence: u64,
    revision: u64,
    received_at: Timestamp,
    signal: AppliedCallSignalSummary,
}

struct AppliedBufferedSignal {
    event: StoredCallSignalEvent,
    signal: AppliedCallSignalSummary,
}

#[derive(Default)]
struct SignalMemory {
    offers: Vec<BufferedSignal>,
    candidates: Vec<BufferedSignal>,
    buffered_event_ids: HashSet<(UserId, CallEventId)>,
    latest_revisions: HashMap<(String, String, String, &'static str), u64>,
}

pub async fn apply_call_signal(
    storage: &SqliteStorage,
    local_identity: &LocalIdentity,
    sender_user_id: UserId,
    envelope: CallSignalEnvelope,
    received_at: Timestamp,
) -> Result<CallSignalApplySummary, HognetSdkError> {
    let trusted = sender_user_id == local_identity.user_id
        || contact_is_trusted(storage, &sender_user_id).await?;

    apply_call_signal_with_trust_policy(
        storage,
        local_identity,
        sender_user_id,
        envelope,
        received_at,
        trusted,
    )
    .await
}

pub(crate) async fn apply_call_signal_with_trust_policy(
    storage: &SqliteStorage,
    local_identity: &LocalIdentity,
    sender_user_id: UserId,
    envelope: CallSignalEnvelope,
    received_at: Timestamp,
    sender_was_trusted: bool,
) -> Result<CallSignalApplySummary, HognetSdkError> {
    if envelope.validate_bounds().is_err() || envelope_has_empty_identity(&envelope) {
        return Ok(ignored("invalid_envelope"));
    }

    let sender_is_local_user = sender_user_id == local_identity.user_id;
    if !sender_was_trusted && !sender_is_local_user {
        return Ok(ignored("untrusted_sender"));
    }

    let _transition_guard = if payload_can_mutate_session(&envelope.payload) {
        let local_device_id = local_device_id(local_identity)?;
        Some(try_acquire_call_transition(
            &local_identity.user_id,
            &local_device_id,
        )?)
    } else {
        None
    };

    let call_id = envelope.call_id.clone();
    let sender_device_id = envelope.sender_device_id.clone();
    let existing = storage.get_call_session(&call_id).await?;

    if existing.is_none() {
        match &envelope.payload {
            CallSignalPayload::Offer(offer) => {
                if !buffer_offer(BufferedSignalInput {
                    local_user_id: local_identity.user_id.clone(),
                    event_id: envelope.event_id.clone(),
                    call_id: call_id.clone(),
                    sender_user_id,
                    sender_device_id,
                    sequence: envelope.sequence,
                    revision: offer.revision,
                    received_at,
                    signal: offer_signal(&call_id, offer),
                }) {
                    return Ok(ignored("duplicate_event"));
                }
                return Ok(buffered_summary());
            }
            CallSignalPayload::IceCandidate(candidate) => {
                if !buffer_candidate(BufferedSignalInput {
                    local_user_id: local_identity.user_id.clone(),
                    event_id: envelope.event_id.clone(),
                    call_id: call_id.clone(),
                    sender_user_id,
                    sender_device_id,
                    sequence: envelope.sequence,
                    revision: candidate.revision,
                    received_at,
                    signal: ice_candidate_signal(&call_id, candidate),
                }) {
                    return Ok(ignored("duplicate_event"));
                }
                return Ok(buffered_summary());
            }
            _ => {}
        }
    }

    let event_was_new = storage
        .save_call_signal_event_if_new(StoredCallSignalEvent {
            event_id: envelope.event_id.clone(),
            call_id: envelope.call_id.clone(),
            sender_user_id: sender_user_id.clone(),
            sender_device_id: envelope.sender_device_id.clone(),
            sequence: envelope.sequence,
            received_at,
        })
        .await?;

    if !event_was_new {
        return Ok(ignored("duplicate_event"));
    }

    let payload = envelope.payload;

    if same_user_sync_only(&payload) && !sender_is_local_user {
        return Ok(ignored("same_user_sync_only"));
    }

    if existing
        .as_ref()
        .is_some_and(|session| is_terminal(session.status))
    {
        return Ok(ignored("terminal_state_final"));
    }

    match payload {
        CallSignalPayload::Invite(invite) => {
            if let Some(session) = existing {
                return Ok(unchanged_session(session, "existing_session"));
            }

            handle_invite(
                storage,
                local_identity,
                sender_user_id,
                sender_device_id,
                call_id,
                invite,
                received_at,
            )
            .await
        }
        CallSignalPayload::Offer(offer) => {
            if existing.is_none() {
                return Ok(ignored("unknown_call"));
            }

            if !record_revision(
                &local_identity.user_id,
                &call_id,
                &sender_user_id,
                "offer",
                offer.revision,
            ) {
                return Ok(ignored("stale_revision"));
            }

            Ok(applied_existing(
                existing,
                None,
                vec![offer_signal(&call_id, &offer)],
            ))
        }
        CallSignalPayload::Answer(answer) => {
            if existing.is_none() {
                return Ok(ignored("unknown_call"));
            }

            if !record_revision(
                &local_identity.user_id,
                &call_id,
                &sender_user_id,
                "answer",
                answer.revision,
            ) {
                return Ok(ignored("stale_revision"));
            }

            let mut session = existing.expect("checked session");
            if session.direction == StoredCallDirection::Outgoing
                && matches!(
                    session.status,
                    StoredCallStatus::OutgoingInviting | StoredCallStatus::Connecting
                )
                && session.answered_at.is_none()
            {
                session.status = StoredCallStatus::Connecting;
                session.answered_at = Some(answer.answered_at);
                storage.save_call_session(session.clone()).await?;
            }

            Ok(applied_session_with_signals(
                session,
                vec![AppliedCallSignalSummary {
                    kind: "answer".to_owned(),
                    call_id: call_id.0,
                    contact_user_id: None,
                    media_kind: None,
                    started_at_millis: None,
                    sdp: Some(answer.sdp_answer),
                    candidate: None,
                    sdp_mid: None,
                    sdp_mline_index: None,
                    revision: Some(answer.revision),
                }],
            ))
        }
        CallSignalPayload::IceCandidate(candidate) => {
            if existing.is_none() {
                return Ok(ignored("unknown_call"));
            }

            Ok(applied_existing(
                existing,
                None,
                vec![ice_candidate_signal(&call_id, &candidate)],
            ))
        }
        CallSignalPayload::Ringing(_ringing) => {
            let Some(mut session) = existing else {
                return Ok(ignored("unknown_call"));
            };

            if session.status == StoredCallStatus::OutgoingInviting {
                session.status = StoredCallStatus::Connecting;
                storage.save_call_session(session.clone()).await?;
            }

            Ok(applied_session(session))
        }
        CallSignalPayload::Decline(decline) => {
            let Some(session) = existing else {
                return Ok(ignored("unknown_call"));
            };

            let mut summary = end_session(
                storage,
                session,
                stored_end_reason(decline.reason),
                decline.declined_at,
            )
            .await?;
            summary.signals.push(terminal_signal(&call_id, "decline"));
            Ok(summary)
        }
        CallSignalPayload::Hangup(hangup) => {
            let Some(session) = existing else {
                return Ok(ignored("unknown_call"));
            };

            let mut summary = end_session(
                storage,
                session,
                stored_end_reason(hangup.reason),
                hangup.ended_at,
            )
            .await?;
            summary.signals.push(terminal_signal(&call_id, "hangup"));
            Ok(summary)
        }
        CallSignalPayload::AnsweredElsewhere(answered) => {
            if !sender_is_local_user {
                return Ok(ignored("same_user_sync_only"));
            }

            let Some(mut session) = existing else {
                return Ok(ignored("unknown_call"));
            };
            session.status = StoredCallStatus::Connecting;
            session.answered_at = Some(answered.answered_at);
            storage.save_call_session(session.clone()).await?;
            Ok(applied_session(session))
        }
        CallSignalPayload::DeclinedElsewhere(declined) => {
            if !sender_is_local_user {
                return Ok(ignored("same_user_sync_only"));
            }

            let Some(session) = existing else {
                return Ok(ignored("unknown_call"));
            };
            end_session(
                storage,
                session,
                StoredCallEndReason::Declined,
                declined.declined_at,
            )
            .await
        }
    }
}

async fn handle_invite(
    storage: &SqliteStorage,
    local_identity: &LocalIdentity,
    sender_user_id: UserId,
    sender_device_id: DeviceId,
    call_id: CallId,
    invite: CallInvite,
    received_at: Timestamp,
) -> Result<CallSignalApplySummary, HognetSdkError> {
    let local_device_id = local_device_id(local_identity)?;
    let terminal_reason = if invite.media == CallMediaKind::AudioVideo {
        Some(StoredCallEndReason::Unsupported)
    } else if received_at >= invite.expires_at {
        Some(stored_end_reason(CallEndReason::Timeout))
    } else {
        None
    };

    if let Some(reason) = terminal_reason {
        let session = incoming_session(
            call_id,
            sender_user_id,
            sender_device_id,
            local_device_id,
            invite.media,
            invite.created_at,
            Some((reason, received_at)),
        );
        storage.save_call_session(session.clone()).await?;
        return Ok(applied_session(session));
    }

    let active_sessions = active_sessions_for_device(storage, &local_device_id).await?;
    if let Some(outgoing) = active_sessions.iter().find(|session| {
        session.contact_user_id == sender_user_id
            && session.direction == StoredCallDirection::Outgoing
            && invite.created_at.0.abs_diff(session.started_at.0) <= GLARE_WINDOW_MILLIS as u64
    }) {
        if call_id < outgoing.call_id {
            end_session(
                storage,
                outgoing.clone(),
                StoredCallEndReason::Superseded,
                received_at,
            )
            .await?;
        } else {
            let session = incoming_session(
                call_id,
                sender_user_id,
                sender_device_id,
                local_device_id,
                invite.media,
                invite.created_at,
                Some((StoredCallEndReason::Superseded, received_at)),
            );
            storage.save_call_session(session.clone()).await?;
            return Ok(applied_session(session));
        }
    } else if active_sessions
        .iter()
        .any(|session| is_active(session.status))
    {
        let local_device_id_for_signal = local_device_id.clone();
        let session = incoming_session(
            call_id,
            sender_user_id,
            sender_device_id,
            local_device_id,
            invite.media,
            invite.created_at,
            Some((StoredCallEndReason::Busy, received_at)),
        );
        storage.save_call_session(session.clone()).await?;
        send_call_signal_best_effort(
            storage,
            local_identity,
            CallSignalSendRequest {
                session: &session,
                local_device_id: &local_device_id_for_signal,
                sequence: 1,
                kind: "busy",
                payload: CallSignalPayload::Decline(CallDecline {
                    reason: CallEndReason::Busy,
                    declined_at: received_at,
                }),
                sent_at: received_at,
            },
        )
        .await?;
        return Ok(applied_session(session));
    }

    let applied_buffered_events = apply_buffered_signals(
        &local_identity.user_id,
        &call_id,
        &sender_user_id,
        &sender_device_id,
        received_at,
    );
    for event in &applied_buffered_events {
        storage
            .save_call_signal_event_if_new(event.event.clone())
            .await?;
    }
    let session = incoming_session(
        call_id,
        sender_user_id,
        sender_device_id,
        local_device_id,
        invite.media,
        invite.created_at,
        None,
    );
    storage.save_call_session(session.clone()).await?;

    let mut signals = vec![invite_signal(&session)];
    signals.extend(
        applied_buffered_events
            .iter()
            .map(|event| event.signal.clone()),
    );

    Ok(CallSignalApplySummary {
        changed: true,
        buffered: false,
        applied_buffered_events: applied_buffered_events.len(),
        ignored_reason: None,
        session: Some(call_session_summary(session)),
        signals,
    })
}

fn incoming_session(
    call_id: CallId,
    contact_user_id: UserId,
    remote_device_id: DeviceId,
    local_device_id: DeviceId,
    media: CallMediaKind,
    started_at: Timestamp,
    terminal: Option<(StoredCallEndReason, Timestamp)>,
) -> StoredCallSession {
    let (status, ended_at, end_reason) = match terminal {
        Some((reason, ended_at)) => (StoredCallStatus::Ended, Some(ended_at), Some(reason)),
        None => (StoredCallStatus::IncomingRinging, None, None),
    };

    StoredCallSession {
        call_id,
        contact_user_id,
        direction: StoredCallDirection::Incoming,
        media_kind: stored_media_kind(media),
        status,
        local_device_id,
        remote_device_id: Some(remote_device_id),
        started_at,
        answered_at: None,
        ended_at,
        end_reason,
        selected_candidate_type: None,
        used_relay_node_id: None,
        used_turn_transport: None,
        setup_time_ms: None,
        ice_connected_time_ms: None,
        packet_loss_ppm: None,
        rtt_ms: None,
        jitter_ms: None,
    }
}

async fn end_session(
    storage: &SqliteStorage,
    mut session: StoredCallSession,
    reason: StoredCallEndReason,
    ended_at: Timestamp,
) -> Result<CallSignalApplySummary, HognetSdkError> {
    if session.status != StoredCallStatus::Ended {
        session.status = StoredCallStatus::Ended;
        session.ended_at = Some(ended_at);
        session.end_reason = Some(reason);
        storage.save_call_session(session.clone()).await?;
    }

    Ok(applied_session(session))
}

async fn active_sessions_for_device(
    storage: &SqliteStorage,
    local_device_id: &DeviceId,
) -> Result<Vec<StoredCallSession>, HognetSdkError> {
    Ok(storage
        .list_active_call_sessions_for_device(local_device_id)
        .await?)
}

async fn contact_is_trusted(
    storage: &SqliteStorage,
    sender_user_id: &UserId,
) -> Result<bool, HognetSdkError> {
    Ok(storage
        .list_contacts()
        .await?
        .into_iter()
        .any(|contact| contact.user_id == *sender_user_id))
}

fn envelope_has_empty_identity(envelope: &CallSignalEnvelope) -> bool {
    envelope.event_id.0.trim().is_empty()
        || envelope.call_id.0.trim().is_empty()
        || envelope.sender_device_id.0.trim().is_empty()
}

fn same_user_sync_only(payload: &CallSignalPayload) -> bool {
    matches!(
        payload,
        CallSignalPayload::AnsweredElsewhere(_) | CallSignalPayload::DeclinedElsewhere(_)
    )
}

fn payload_can_mutate_session(payload: &CallSignalPayload) -> bool {
    matches!(
        payload,
        CallSignalPayload::Invite(_)
            | CallSignalPayload::Answer(_)
            | CallSignalPayload::Ringing(_)
            | CallSignalPayload::Decline(_)
            | CallSignalPayload::Hangup(_)
            | CallSignalPayload::AnsweredElsewhere(_)
            | CallSignalPayload::DeclinedElsewhere(_)
    )
}

fn applied_existing(
    existing: Option<StoredCallSession>,
    ignored_reason: Option<&str>,
    signals: Vec<AppliedCallSignalSummary>,
) -> CallSignalApplySummary {
    match existing {
        Some(session) => CallSignalApplySummary {
            changed: true,
            buffered: false,
            applied_buffered_events: 0,
            ignored_reason: ignored_reason.map(str::to_owned),
            session: Some(call_session_summary(session)),
            signals,
        },
        None => ignored("unknown_call"),
    }
}

fn applied_session(session: StoredCallSession) -> CallSignalApplySummary {
    applied_session_with_signals(session, Vec::new())
}

fn applied_session_with_signals(
    session: StoredCallSession,
    signals: Vec<AppliedCallSignalSummary>,
) -> CallSignalApplySummary {
    CallSignalApplySummary {
        changed: true,
        buffered: false,
        applied_buffered_events: 0,
        ignored_reason: None,
        session: Some(call_session_summary(session)),
        signals,
    }
}

fn unchanged_session(session: StoredCallSession, reason: &str) -> CallSignalApplySummary {
    CallSignalApplySummary {
        changed: false,
        buffered: false,
        applied_buffered_events: 0,
        ignored_reason: Some(reason.to_owned()),
        session: Some(call_session_summary(session)),
        signals: Vec::new(),
    }
}

fn buffered_summary() -> CallSignalApplySummary {
    CallSignalApplySummary {
        changed: false,
        buffered: true,
        applied_buffered_events: 0,
        ignored_reason: None,
        session: None,
        signals: Vec::new(),
    }
}

fn ignored(reason: &str) -> CallSignalApplySummary {
    CallSignalApplySummary {
        changed: false,
        buffered: false,
        applied_buffered_events: 0,
        ignored_reason: Some(reason.to_owned()),
        session: None,
        signals: Vec::new(),
    }
}

fn invite_signal(session: &StoredCallSession) -> AppliedCallSignalSummary {
    AppliedCallSignalSummary {
        kind: "invite".to_owned(),
        call_id: session.call_id.0.clone(),
        contact_user_id: Some(session.contact_user_id.0.clone()),
        media_kind: Some(match session.media_kind {
            hognet_storage::StoredCallMediaKind::Audio => "audio".to_owned(),
            hognet_storage::StoredCallMediaKind::AudioVideo => "audio_video".to_owned(),
        }),
        started_at_millis: Some(session.started_at.0),
        sdp: None,
        candidate: None,
        sdp_mid: None,
        sdp_mline_index: None,
        revision: None,
    }
}

fn offer_signal(call_id: &CallId, offer: &CallOffer) -> AppliedCallSignalSummary {
    AppliedCallSignalSummary {
        kind: "offer".to_owned(),
        call_id: call_id.0.clone(),
        contact_user_id: None,
        media_kind: None,
        started_at_millis: None,
        sdp: Some(offer.sdp_offer.clone()),
        candidate: None,
        sdp_mid: None,
        sdp_mline_index: None,
        revision: Some(offer.revision),
    }
}

fn ice_candidate_signal(
    call_id: &CallId,
    candidate: &CallIceCandidate,
) -> AppliedCallSignalSummary {
    AppliedCallSignalSummary {
        kind: "ice_candidate".to_owned(),
        call_id: call_id.0.clone(),
        contact_user_id: None,
        media_kind: None,
        started_at_millis: None,
        sdp: None,
        candidate: Some(candidate.candidate.clone()),
        sdp_mid: candidate.sdp_mid.clone(),
        sdp_mline_index: candidate.sdp_mline_index,
        revision: Some(candidate.revision),
    }
}

fn terminal_signal(call_id: &CallId, kind: &str) -> AppliedCallSignalSummary {
    AppliedCallSignalSummary {
        kind: kind.to_owned(),
        call_id: call_id.0.clone(),
        contact_user_id: None,
        media_kind: None,
        started_at_millis: None,
        sdp: None,
        candidate: None,
        sdp_mid: None,
        sdp_mline_index: None,
        revision: None,
    }
}

fn buffer_offer(input: BufferedSignalInput) -> bool {
    let mut memory = signal_memory().lock().expect("call signal memory poisoned");
    prune_expired_buffered_signals(&mut memory, &input.local_user_id, input.received_at);
    let local_user_id = input.local_user_id.clone();
    if !memory
        .buffered_event_ids
        .insert((input.local_user_id.clone(), input.event_id.clone()))
    {
        return false;
    }

    memory.offers.push(BufferedSignal {
        local_user_id: input.local_user_id,
        event_id: input.event_id,
        call_id: input.call_id,
        sender_user_id: input.sender_user_id,
        sender_device_id: input.sender_device_id,
        sequence: input.sequence,
        revision: Some(input.revision),
        buffered_at: input.received_at,
        signal: input.signal,
    });
    enforce_buffer_cap(&mut memory, &local_user_id);
    true
}

fn buffer_candidate(input: BufferedSignalInput) -> bool {
    let mut memory = signal_memory().lock().expect("call signal memory poisoned");
    prune_expired_buffered_signals(&mut memory, &input.local_user_id, input.received_at);
    let local_user_id = input.local_user_id.clone();
    if !memory
        .buffered_event_ids
        .insert((input.local_user_id.clone(), input.event_id.clone()))
    {
        return false;
    }

    memory.candidates.push(BufferedSignal {
        local_user_id: input.local_user_id,
        event_id: input.event_id,
        call_id: input.call_id,
        sender_user_id: input.sender_user_id,
        sender_device_id: input.sender_device_id,
        sequence: input.sequence,
        revision: Some(input.revision),
        buffered_at: input.received_at,
        signal: input.signal,
    });
    enforce_buffer_cap(&mut memory, &local_user_id);
    true
}

fn prune_expired_buffered_signals(
    memory: &mut SignalMemory,
    local_user_id: &UserId,
    received_at: Timestamp,
) {
    let mut expired_event_ids = Vec::new();

    memory.offers.retain(|offer| {
        if offer.local_user_id == *local_user_id && buffered_signal_expired(offer, received_at) {
            expired_event_ids.push((offer.local_user_id.clone(), offer.event_id.clone()));
            false
        } else {
            true
        }
    });
    memory.candidates.retain(|candidate| {
        if candidate.local_user_id == *local_user_id
            && buffered_signal_expired(candidate, received_at)
        {
            expired_event_ids.push((candidate.local_user_id.clone(), candidate.event_id.clone()));
            false
        } else {
            true
        }
    });

    for event_id in expired_event_ids {
        memory.buffered_event_ids.remove(&event_id);
    }
}

fn enforce_buffer_cap(memory: &mut SignalMemory, local_user_id: &UserId) {
    while buffered_signal_count(memory, local_user_id) > SIGNAL_BUFFER_MAX_PER_LOCAL_USER {
        let oldest_offer = oldest_buffered_signal(&memory.offers, local_user_id);
        let oldest_candidate = oldest_buffered_signal(&memory.candidates, local_user_id);
        let remove_offer = match (oldest_offer.as_ref(), oldest_candidate.as_ref()) {
            (Some(offer), Some(candidate)) => {
                (offer.1, &offer.2, 0_u8) <= (candidate.1, &candidate.2, 1_u8)
            }
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => break,
        };

        let removed = if remove_offer {
            let (index, _, _) = oldest_offer.expect("oldest offer exists");
            memory.offers.remove(index)
        } else {
            let (index, _, _) = oldest_candidate.expect("oldest candidate exists");
            memory.candidates.remove(index)
        };
        memory
            .buffered_event_ids
            .remove(&(removed.local_user_id, removed.event_id));
    }
}

fn buffered_signal_count(memory: &SignalMemory, local_user_id: &UserId) -> usize {
    memory
        .offers
        .iter()
        .filter(|signal| signal.local_user_id == *local_user_id)
        .count()
        + memory
            .candidates
            .iter()
            .filter(|signal| signal.local_user_id == *local_user_id)
            .count()
}

fn oldest_buffered_signal(
    signals: &[BufferedSignal],
    local_user_id: &UserId,
) -> Option<(usize, i64, String)> {
    signals
        .iter()
        .enumerate()
        .filter(|(_, signal)| signal.local_user_id == *local_user_id)
        .map(|(index, signal)| (index, signal.buffered_at.0, signal.event_id.0.clone()))
        .min_by(|left, right| (left.1, &left.2).cmp(&(right.1, &right.2)))
}

fn apply_buffered_signals(
    local_user_id: &UserId,
    call_id: &CallId,
    sender_user_id: &UserId,
    sender_device_id: &DeviceId,
    received_at: Timestamp,
) -> Vec<AppliedBufferedSignal> {
    let mut memory = signal_memory().lock().expect("call signal memory poisoned");
    let mut applied_events = Vec::new();
    let mut expired_event_ids = Vec::new();
    let mut applied_event_ids = Vec::new();
    let mut retained_offers = Vec::new();
    let mut applied_offer_revisions = Vec::new();

    for offer in memory.offers.drain(..) {
        if offer.local_user_id != *local_user_id {
            retained_offers.push(offer);
            continue;
        }

        if buffered_signal_expired(&offer, received_at) {
            expired_event_ids.push((offer.local_user_id, offer.event_id));
            continue;
        }

        if offer.call_id == *call_id
            && offer.sender_user_id == *sender_user_id
            && offer.sender_device_id == *sender_device_id
        {
            applied_event_ids.push((offer.local_user_id.clone(), offer.event_id.clone()));
            let event = StoredCallSignalEvent {
                event_id: offer.event_id.clone(),
                call_id: offer.call_id.clone(),
                sender_user_id: offer.sender_user_id.clone(),
                sender_device_id: offer.sender_device_id.clone(),
                sequence: offer.sequence,
                received_at: offer.buffered_at,
            };
            applied_events.push(AppliedBufferedSignal {
                event,
                signal: offer.signal,
            });
            if let Some(revision) = offer.revision {
                applied_offer_revisions.push((
                    offer.local_user_id.clone(),
                    offer.call_id.clone(),
                    offer.sender_user_id.clone(),
                    revision,
                ));
            }
        } else {
            retained_offers.push(offer);
        }
    }
    memory.offers = retained_offers;

    let mut retained_candidates = Vec::new();
    for candidate in memory.candidates.drain(..) {
        if candidate.local_user_id != *local_user_id {
            retained_candidates.push(candidate);
            continue;
        }

        if buffered_signal_expired(&candidate, received_at) {
            expired_event_ids.push((candidate.local_user_id, candidate.event_id));
            continue;
        }

        if candidate.call_id == *call_id
            && candidate.sender_user_id == *sender_user_id
            && candidate.sender_device_id == *sender_device_id
        {
            applied_event_ids.push((candidate.local_user_id.clone(), candidate.event_id.clone()));
            let event = StoredCallSignalEvent {
                event_id: candidate.event_id.clone(),
                call_id: candidate.call_id.clone(),
                sender_user_id: candidate.sender_user_id.clone(),
                sender_device_id: candidate.sender_device_id.clone(),
                sequence: candidate.sequence,
                received_at: candidate.buffered_at,
            };
            applied_events.push(AppliedBufferedSignal {
                event,
                signal: candidate.signal,
            });
        } else {
            retained_candidates.push(candidate);
        }
    }
    memory.candidates = retained_candidates;

    for event_id in expired_event_ids {
        memory.buffered_event_ids.remove(&event_id);
    }
    for event_id in applied_event_ids {
        memory.buffered_event_ids.remove(&event_id);
    }

    for (local_user_id, call_id, sender_user_id, revision) in applied_offer_revisions {
        let key = revision_key(&local_user_id, &call_id, &sender_user_id, "offer");
        let latest = memory.latest_revisions.entry(key).or_insert(0);
        *latest = (*latest).max(revision);
    }

    applied_events
}

fn buffered_signal_expired(signal: &BufferedSignal, received_at: Timestamp) -> bool {
    received_at.0.saturating_sub(signal.buffered_at.0) > SIGNAL_BUFFER_TTL_MILLIS
}

fn record_revision(
    local_user_id: &UserId,
    call_id: &CallId,
    sender_user_id: &UserId,
    kind: &'static str,
    revision: u64,
) -> bool {
    let mut memory = signal_memory().lock().expect("call signal memory poisoned");
    let key = revision_key(local_user_id, call_id, sender_user_id, kind);
    let latest = memory.latest_revisions.entry(key).or_insert(0);

    if revision <= *latest {
        return false;
    }

    *latest = revision;
    true
}

fn revision_key(
    local_user_id: &UserId,
    call_id: &CallId,
    sender_user_id: &UserId,
    kind: &'static str,
) -> (String, String, String, &'static str) {
    (
        local_user_id.0.clone(),
        call_id.0.clone(),
        sender_user_id.0.clone(),
        kind,
    )
}

fn signal_memory() -> &'static Mutex<SignalMemory> {
    static SIGNAL_MEMORY: OnceLock<Mutex<SignalMemory>> = OnceLock::new();

    SIGNAL_MEMORY.get_or_init(|| Mutex::new(SignalMemory::default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_cap_drops_oldest_signal_for_local_user() {
        let local_user_id = UserId("user:buffer-cap-local".to_owned());
        let sender_user_id = UserId("user:buffer-cap-sender".to_owned());
        let sender_device_id = DeviceId("device:buffer-cap-sender".to_owned());

        for index in 0..=SIGNAL_BUFFER_MAX_PER_LOCAL_USER {
            assert!(buffer_candidate(BufferedSignalInput {
                local_user_id: local_user_id.clone(),
                event_id: CallEventId(format!("call-event:buffer-cap-{index}")),
                call_id: CallId(format!("call:buffer-cap-{index}")),
                sender_user_id: sender_user_id.clone(),
                sender_device_id: sender_device_id.clone(),
                sequence: 2,
                revision: 1,
                received_at: Timestamp(index as i64),
                signal: AppliedCallSignalSummary {
                    kind: "ice_candidate".to_owned(),
                    call_id: format!("call:buffer-cap-{index}"),
                    contact_user_id: None,
                    media_kind: None,
                    started_at_millis: None,
                    sdp: None,
                    candidate: Some("candidate".to_owned()),
                    sdp_mid: None,
                    sdp_mline_index: None,
                    revision: Some(1),
                },
            }));
        }

        let memory = signal_memory().lock().expect("signal memory");
        assert_eq!(
            buffered_signal_count(&memory, &local_user_id),
            SIGNAL_BUFFER_MAX_PER_LOCAL_USER
        );
        assert!(!memory.buffered_event_ids.contains(&(
            local_user_id.clone(),
            CallEventId("call-event:buffer-cap-0".to_owned()),
        )));
        assert!(memory.buffered_event_ids.contains(&(
            local_user_id.clone(),
            CallEventId("call-event:buffer-cap-1".to_owned()),
        )));
        drop(memory);

        let mut memory = signal_memory().lock().expect("signal memory");
        memory
            .offers
            .retain(|signal| signal.local_user_id != local_user_id);
        memory
            .candidates
            .retain(|signal| signal.local_user_id != local_user_id);
        memory
            .buffered_event_ids
            .retain(|(user_id, _)| *user_id != local_user_id);
    }
}
