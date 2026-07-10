use hognet_types::{EndpointId, NodeId, Timestamp};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeReachability {
    Unknown,
    Reachable,
    Unreachable,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EndpointEffectiveCost(pub u32);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndpointScore {
    pub node_id: NodeId,
    pub endpoint_id: EndpointId,
    pub reachability: NodeReachability,
    pub success_count: u64,
    pub failure_count: u64,
    pub last_success_at: Option<Timestamp>,
    pub last_failure_at: Option<Timestamp>,
    pub last_latency_millis: Option<u64>,
    pub last_effective_cost: Option<EndpointEffectiveCost>,
    pub last_checked_at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeScore {
    pub node_id: NodeId,
    pub reachability: NodeReachability,
    pub score: u32,
    pub success_count: u64,
    pub failure_count: u64,
    pub last_success_at: Option<Timestamp>,
    pub last_failure_at: Option<Timestamp>,
    pub last_latency_millis: Option<u64>,
    pub last_checked_at: Option<Timestamp>,
}

impl EndpointScore {
    pub fn new(node_id: NodeId, endpoint_id: EndpointId) -> Self {
        Self {
            node_id,
            endpoint_id,
            reachability: NodeReachability::Unknown,
            success_count: 0,
            failure_count: 0,
            last_success_at: None,
            last_failure_at: None,
            last_latency_millis: None,
            last_effective_cost: None,
            last_checked_at: None,
        }
    }

    pub fn record_success(
        &mut self,
        latency_millis: u64,
        effective_cost: EndpointEffectiveCost,
        checked_at: Timestamp,
    ) {
        self.reachability = NodeReachability::Reachable;
        self.success_count = self.success_count.saturating_add(1);
        self.last_success_at = Some(checked_at);
        self.last_latency_millis = Some(latency_millis);
        self.last_effective_cost = Some(effective_cost);
        self.last_checked_at = Some(checked_at);
    }

    pub fn record_failure(&mut self, checked_at: Timestamp) {
        self.reachability = NodeReachability::Unreachable;
        self.failure_count = self.failure_count.saturating_add(1);
        self.last_failure_at = Some(checked_at);
        self.last_checked_at = Some(checked_at);
    }

    pub fn quality_score(&self, now: Timestamp) -> u32 {
        let base: u32 = match self.reachability {
            NodeReachability::Reachable => 100,
            NodeReachability::Unknown => 45,
            NodeReachability::Unreachable => 0,
        };
        let latency_penalty = self
            .last_latency_millis
            .map(|latency| latency.saturating_div(10).min(40) as u32)
            .unwrap_or(15);
        let cost_penalty = self
            .last_effective_cost
            .map(|cost| cost.0.min(40))
            .unwrap_or(10);
        let failure_penalty = self.failure_count.saturating_mul(8).min(40) as u32;
        let stale_penalty = stale_penalty(self.last_checked_at, now);

        base.saturating_sub(latency_penalty)
            .saturating_sub(cost_penalty)
            .saturating_sub(failure_penalty)
            .saturating_sub(stale_penalty)
    }
}

impl NodeScore {
    pub fn from_endpoint_scores(
        descriptor_valid: bool,
        endpoint_scores: &[EndpointScore],
        now: Timestamp,
    ) -> Self {
        let node_id = endpoint_scores
            .first()
            .map(|score| score.node_id.clone())
            .unwrap_or_else(|| NodeId(String::new()));
        let success_count = endpoint_scores
            .iter()
            .map(|score| score.success_count)
            .fold(0u64, u64::saturating_add);
        let failure_count = endpoint_scores
            .iter()
            .map(|score| score.failure_count)
            .fold(0u64, u64::saturating_add);
        let last_success_at = endpoint_scores
            .iter()
            .filter_map(|score| score.last_success_at)
            .max();
        let last_failure_at = endpoint_scores
            .iter()
            .filter_map(|score| score.last_failure_at)
            .max();
        let last_checked_at = endpoint_scores
            .iter()
            .filter_map(|score| score.last_checked_at)
            .max();
        let last_latency_millis = endpoint_scores
            .iter()
            .filter(|score| score.reachability == NodeReachability::Reachable)
            .filter_map(|score| score.last_latency_millis)
            .min()
            .or_else(|| {
                endpoint_scores
                    .iter()
                    .filter_map(|score| score.last_latency_millis)
                    .min()
            });
        let reachable_count = endpoint_scores
            .iter()
            .filter(|score| score.reachability == NodeReachability::Reachable)
            .count();
        let reachability = if reachable_count > 0 {
            NodeReachability::Reachable
        } else if endpoint_scores.is_empty()
            || endpoint_scores
                .iter()
                .any(|score| score.reachability == NodeReachability::Unknown)
        {
            NodeReachability::Unknown
        } else {
            NodeReachability::Unreachable
        };

        let score = if !descriptor_valid {
            0
        } else if reachable_count > 0 {
            let sum = endpoint_scores
                .iter()
                .filter(|score| score.reachability == NodeReachability::Reachable)
                .map(|score| score.quality_score(now))
                .fold(0u64, |total, score| total.saturating_add(u64::from(score)));

            u32::try_from(sum / reachable_count as u64).unwrap_or(u32::MAX)
        } else {
            let history = success_count.saturating_mul(12);
            let failures = failure_count.saturating_mul(5);
            u32::try_from(history.saturating_sub(failures).min(30)).unwrap_or(0)
        };

        Self {
            node_id,
            reachability,
            score,
            success_count,
            failure_count,
            last_success_at,
            last_failure_at,
            last_latency_millis,
            last_checked_at,
        }
    }

    pub fn default_for_node(node_id: NodeId) -> Self {
        Self {
            node_id,
            reachability: NodeReachability::Unknown,
            score: 50,
            success_count: 0,
            failure_count: 0,
            last_success_at: None,
            last_failure_at: None,
            last_latency_millis: None,
            last_checked_at: None,
        }
    }
}

fn stale_penalty(last_checked_at: Option<Timestamp>, now: Timestamp) -> u32 {
    let Some(last_checked_at) = last_checked_at else {
        return 20;
    };
    let age = now.0.saturating_sub(last_checked_at.0);

    if age > 86_400_000 {
        20
    } else if age > 3_600_000 {
        10
    } else {
        0
    }
}
