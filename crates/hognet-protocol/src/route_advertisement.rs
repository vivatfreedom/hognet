use std::cmp::Ordering;

use hognet_types::{NodeId, Timestamp, UserId};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::string_enum::{self, StringEnum};

pub const MAX_ROUTE_ADVERTISEMENT_CANDIDATES: usize = 8;
pub const MAX_ROUTE_ADVERTISEMENT_BYTES: usize = 16 * 1024;
pub const MAX_ROUTE_CANDIDATE_HINT_BYTES: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoutePurpose {
    MessageDelivery,
    MailboxSync,
    Rendezvous,
    BlobTransfer,
    Presence,
    CallMediaRelay,
    Unknown(String),
}

impl StringEnum for RoutePurpose {
    fn as_str(&self) -> &str {
        match self {
            Self::MessageDelivery => "message_delivery",
            Self::MailboxSync => "mailbox_sync",
            Self::Rendezvous => "rendezvous",
            Self::BlobTransfer => "blob_transfer",
            Self::Presence => "presence",
            Self::CallMediaRelay => "call_media_relay",
            Self::Unknown(value) => value,
        }
    }

    fn from_string(value: String) -> Self {
        match value.as_str() {
            "message_delivery" => Self::MessageDelivery,
            "mailbox_sync" => Self::MailboxSync,
            "rendezvous" => Self::Rendezvous,
            "blob_transfer" => Self::BlobTransfer,
            "presence" => Self::Presence,
            "call_media_relay" => Self::CallMediaRelay,
            _ => Self::Unknown(value),
        }
    }
}

impl Serialize for RoutePurpose {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        string_enum::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for RoutePurpose {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        string_enum::deserialize(deserializer)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "target_kind", rename_all = "snake_case")]
pub enum RouteCandidateTarget {
    Node { node_id: NodeId },
    Direct { encrypted_hint: Vec<u8> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteCandidate {
    pub purpose: RoutePurpose,
    pub target: RouteCandidateTarget,
    pub priority: u16,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserRouteAdvertisement {
    pub user_id: UserId,
    pub sequence: u64,
    pub issued_at: Timestamp,
    pub expires_at: Timestamp,
    pub candidates: Vec<RouteCandidate>,
    pub signature: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RouteCandidateValidationError {
    DirectHintTooLarge { actual: usize, max: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RouteAdvertisementValidationError {
    TooManyCandidates {
        actual: usize,
        max: usize,
    },
    Candidate {
        index: usize,
        source: RouteCandidateValidationError,
    },
    EncodedPayloadTooLarge {
        actual: usize,
        max: usize,
    },
}

#[derive(Clone, Debug, Serialize)]
struct UserRouteAdvertisementSigningPayload<'a> {
    domain: &'static str,
    user_id: &'a UserId,
    sequence: u64,
    issued_at: Timestamp,
    expires_at: Timestamp,
    candidates: &'a [RouteCandidate],
}

impl RouteCandidate {
    pub fn validate_bounds(&self) -> Result<(), RouteCandidateValidationError> {
        if let RouteCandidateTarget::Direct { encrypted_hint } = &self.target
            && encrypted_hint.len() > MAX_ROUTE_CANDIDATE_HINT_BYTES
        {
            return Err(RouteCandidateValidationError::DirectHintTooLarge {
                actual: encrypted_hint.len(),
                max: MAX_ROUTE_CANDIDATE_HINT_BYTES,
            });
        }

        Ok(())
    }
}

impl UserRouteAdvertisement {
    pub fn validate_bounds(&self) -> Result<(), RouteAdvertisementValidationError> {
        if self.candidates.len() > MAX_ROUTE_ADVERTISEMENT_CANDIDATES {
            return Err(RouteAdvertisementValidationError::TooManyCandidates {
                actual: self.candidates.len(),
                max: MAX_ROUTE_ADVERTISEMENT_CANDIDATES,
            });
        }

        for (index, candidate) in self.candidates.iter().enumerate() {
            candidate
                .validate_bounds()
                .map_err(|source| RouteAdvertisementValidationError::Candidate { index, source })?;
        }

        let encoded_len = serde_json::to_vec(self)
            .expect("route advertisement is serializable")
            .len();
        if encoded_len > MAX_ROUTE_ADVERTISEMENT_BYTES {
            return Err(RouteAdvertisementValidationError::EncodedPayloadTooLarge {
                actual: encoded_len,
                max: MAX_ROUTE_ADVERTISEMENT_BYTES,
            });
        }

        Ok(())
    }

    pub fn signing_bytes(&self) -> Vec<u8> {
        let mut candidates = self.candidates.clone();
        candidates.sort_by(|left, right| {
            left.purpose
                .as_str()
                .cmp(right.purpose.as_str())
                .then(compare_targets(&left.target, &right.target))
                .then(left.priority.cmp(&right.priority))
                .then(left.expires_at.cmp(&right.expires_at))
        });

        let payload = UserRouteAdvertisementSigningPayload {
            domain: "hognet-user-route-advertisement-v1",
            user_id: &self.user_id,
            sequence: self.sequence,
            issued_at: self.issued_at,
            expires_at: self.expires_at,
            candidates: &candidates,
        };

        serde_json::to_vec(&payload).expect("route advertisement signing payload is serializable")
    }
}

fn compare_targets(left: &RouteCandidateTarget, right: &RouteCandidateTarget) -> Ordering {
    match (left, right) {
        (
            RouteCandidateTarget::Node {
                node_id: left_node_id,
            },
            RouteCandidateTarget::Node {
                node_id: right_node_id,
            },
        ) => left_node_id.0.cmp(&right_node_id.0),
        (
            RouteCandidateTarget::Direct {
                encrypted_hint: left_hint,
            },
            RouteCandidateTarget::Direct {
                encrypted_hint: right_hint,
            },
        ) => left_hint.cmp(right_hint),
        (RouteCandidateTarget::Node { .. }, RouteCandidateTarget::Direct { .. }) => Ordering::Less,
        (RouteCandidateTarget::Direct { .. }, RouteCandidateTarget::Node { .. }) => {
            Ordering::Greater
        }
    }
}
