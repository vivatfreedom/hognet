use hognet_types::{MessageId, Timestamp, UserId};
use serde::{Deserialize, Serialize};

use crate::string_enum::StringEnum;
use crate::{NodeDescriptor, RoutePurpose, UserRouteAdvertisement};

pub const ROUTE_HINT_DEFAULT_HOPS: u8 = 3;
pub const ROUTE_HINT_HARD_MAX_HOPS: u8 = 6;
pub const ROUTE_HINT_QUERY_TTL_MILLIS: i64 = 2 * 60 * 1_000;
pub const ROUTE_HINT_MIN_FANOUT: usize = 3;
pub const ROUTE_HINT_MAX_FANOUT: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteHintQuery {
    pub query_id: MessageId,
    pub target_user_id: UserId,
    pub wanted_purposes: Vec<RoutePurpose>,
    pub requester_user_id: UserId,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
    pub remaining_hops: u8,
    pub signature: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct RouteHintQuerySigningPayload<'a> {
    domain: &'static str,
    query_id: &'a MessageId,
    target_user_id: &'a UserId,
    wanted_purposes: &'a [RoutePurpose],
    requester_user_id: &'a UserId,
    created_at: Timestamp,
    expires_at: Timestamp,
}

impl RouteHintQuery {
    pub fn signing_bytes(&self) -> Vec<u8> {
        let mut wanted_purposes = self.wanted_purposes.clone();
        wanted_purposes.sort_by(|left, right| left.as_str().cmp(right.as_str()));

        let payload = RouteHintQuerySigningPayload {
            domain: "hognet-route-hint-query-v1",
            query_id: &self.query_id,
            target_user_id: &self.target_user_id,
            wanted_purposes: &wanted_purposes,
            requester_user_id: &self.requester_user_id,
            created_at: self.created_at,
            expires_at: self.expires_at,
        };

        serde_json::to_vec(&payload).expect("route hint query signing payload is serializable")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteHintResponse {
    pub query_id: MessageId,
    pub target_user_id: UserId,
    pub advertisement: UserRouteAdvertisement,
    pub node_descriptors: Vec<NodeDescriptor>,
    pub found_at: Timestamp,
}
