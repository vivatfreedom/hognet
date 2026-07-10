use hognet_types::{CallEventId, CallId, DeviceId, NodeId, Timestamp};
use serde::{Deserialize, Serialize};
use std::fmt;

pub const MAX_SDP_BYTES: usize = 64 * 1024;
pub const MAX_ICE_CANDIDATE_BYTES: usize = 4 * 1024;
pub const MAX_ICE_CANDIDATES_PER_CALL_PER_DEVICE: usize = 256;
pub const MAX_CALL_SIGNAL_EVENT_BYTES: usize = 96 * 1024;
pub const MAX_INVITE_LIFETIME_MILLIS: i64 = 60_000;
pub const DEFAULT_INVITE_LIFETIME_MILLIS: i64 = 45_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallMediaKind {
    Audio,
    AudioVideo,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallSignalEnvelope {
    pub event_id: CallEventId,
    pub call_id: CallId,
    pub sender_device_id: DeviceId,
    pub sequence: u64,
    pub sent_at: Timestamp,
    pub payload: CallSignalPayload,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CallSignalPayload {
    Invite(CallInvite),
    Ringing(CallRinging),
    Offer(CallOffer),
    Answer(CallAnswer),
    IceCandidate(CallIceCandidate),
    Decline(CallDecline),
    Hangup(CallHangup),
    AnsweredElsewhere(CallAnsweredElsewhere),
    DeclinedElsewhere(CallDeclinedElsewhere),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallInvite {
    pub media: CallMediaKind,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallRinging {
    pub ringing_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallOffer {
    pub sdp_offer: String,
    pub revision: u64,
    pub created_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallAnswer {
    pub sdp_answer: String,
    pub revision: u64,
    pub answered_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallIceCandidate {
    pub candidate: String,
    pub sdp_mid: Option<String>,
    pub sdp_mline_index: Option<u16>,
    pub revision: u64,
    pub gathered_at: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallEndReason {
    Completed,
    Declined,
    Busy,
    Timeout,
    Failed,
    NetworkLost,
    Unsupported,
    Superseded,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallDecline {
    pub reason: CallEndReason,
    pub declined_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallHangup {
    pub reason: CallEndReason,
    pub ended_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallAnsweredElsewhere {
    pub answering_device_id: DeviceId,
    pub answered_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallDeclinedElsewhere {
    pub declining_device_id: DeviceId,
    pub declined_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallRelayCredentialRequest {
    pub call_id: CallId,
    pub media: CallMediaKind,
    pub requested_ttl_seconds: u32,
    pub requested_at: Timestamp,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallRelayCredentials {
    pub node_id: NodeId,
    pub urls: Vec<String>,
    pub username: String,
    pub credential: String,
    pub realm: String,
    pub expires_at: Timestamp,
}

impl fmt::Debug for CallRelayCredentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CallRelayCredentials")
            .field("node_id", &self.node_id)
            .field("urls", &self.urls)
            .field("username", &"[redacted]")
            .field("credential", &"[redacted]")
            .field("realm", &self.realm)
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallSignalValidationError {
    SdpTooLarge {
        actual: usize,
        max: usize,
    },
    IceCandidateTooLarge {
        actual: usize,
        max: usize,
    },
    EventTooLarge {
        actual: usize,
        max: usize,
    },
    InviteLifetimeTooLong {
        actual_millis: i64,
        max_millis: i64,
    },
    InviteExpiresBeforeCreated {
        created_at: Timestamp,
        expires_at: Timestamp,
    },
}

impl CallSignalEnvelope {
    pub fn validate_bounds(&self) -> Result<(), CallSignalValidationError> {
        match &self.payload {
            CallSignalPayload::Invite(invite) => {
                if invite.expires_at < invite.created_at {
                    return Err(CallSignalValidationError::InviteExpiresBeforeCreated {
                        created_at: invite.created_at,
                        expires_at: invite.expires_at,
                    });
                }

                let actual_millis = invite.expires_at.0.saturating_sub(invite.created_at.0);
                if actual_millis > MAX_INVITE_LIFETIME_MILLIS {
                    return Err(CallSignalValidationError::InviteLifetimeTooLong {
                        actual_millis,
                        max_millis: MAX_INVITE_LIFETIME_MILLIS,
                    });
                }
            }
            CallSignalPayload::Offer(offer) => {
                if offer.sdp_offer.len() > MAX_SDP_BYTES {
                    return Err(CallSignalValidationError::SdpTooLarge {
                        actual: offer.sdp_offer.len(),
                        max: MAX_SDP_BYTES,
                    });
                }
            }
            CallSignalPayload::Answer(answer) => {
                if answer.sdp_answer.len() > MAX_SDP_BYTES {
                    return Err(CallSignalValidationError::SdpTooLarge {
                        actual: answer.sdp_answer.len(),
                        max: MAX_SDP_BYTES,
                    });
                }
            }
            CallSignalPayload::IceCandidate(candidate) => {
                if candidate.candidate.len() > MAX_ICE_CANDIDATE_BYTES {
                    return Err(CallSignalValidationError::IceCandidateTooLarge {
                        actual: candidate.candidate.len(),
                        max: MAX_ICE_CANDIDATE_BYTES,
                    });
                }
            }
            CallSignalPayload::Ringing(_)
            | CallSignalPayload::Decline(_)
            | CallSignalPayload::Hangup(_)
            | CallSignalPayload::AnsweredElsewhere(_)
            | CallSignalPayload::DeclinedElsewhere(_) => {}
        }

        let encoded_len = serde_json::to_vec(self)
            .expect("call signal envelope is serializable")
            .len();
        if encoded_len > MAX_CALL_SIGNAL_EVENT_BYTES {
            return Err(CallSignalValidationError::EventTooLarge {
                actual: encoded_len,
                max: MAX_CALL_SIGNAL_EVENT_BYTES,
            });
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use hognet_types::{CallId, NodeId, Timestamp};

    use super::{CallMediaKind, CallRelayCredentialRequest, CallRelayCredentials};

    #[test]
    fn call_relay_credentials_request_omits_peer_user_id() {
        let request = CallRelayCredentialRequest {
            call_id: CallId("call:1".to_owned()),
            media: CallMediaKind::Audio,
            requested_ttl_seconds: 600,
            requested_at: Timestamp(42),
        };

        let json = serde_json::to_value(&request).expect("request json");

        assert_eq!(json["call_id"], "call:1");
        assert!(json.get("peer_user_id").is_none());
    }

    #[test]
    fn call_relay_credentials_redact_sensitive_debug_fields() {
        let credentials = CallRelayCredentials {
            node_id: NodeId("node:1".to_owned()),
            urls: vec!["turn:relay.example:3478?transport=udp".to_owned()],
            username: "hognet-turn:1800000600:secret-user".to_owned(),
            credential: "secret-password".to_owned(),
            realm: "relay.example".to_owned(),
            expires_at: Timestamp(1_800_000_600_000),
        };

        let debug = format!("{credentials:?}");

        assert!(!debug.contains("secret-user"));
        assert!(!debug.contains("secret-password"));
        assert!(debug.contains("[redacted]"));
    }
}
