use std::collections::BTreeMap;

use hognet_protocol::{RelayDescriptor, RelayPoolSync, Versioned};
use hognet_types::RelayId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelayReachability {
    Unknown,
    Reachable,
    Unreachable,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayRating {
    pub success_count: u32,
    pub failure_count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayPool {
    relays: BTreeMap<RelayId, RelayDescriptor>,
    reachability: BTreeMap<RelayId, RelayReachability>,
    ratings: BTreeMap<RelayId, RelayRating>,
}

impl RelayPool {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, relay: RelayDescriptor) {
        self.reachability
            .entry(relay.relay_id.clone())
            .or_insert(RelayReachability::Unknown);
        self.ratings.entry(relay.relay_id.clone()).or_default();
        self.relays.insert(relay.relay_id.clone(), relay);
    }

    pub fn remove(&mut self, relay_id: &RelayId) {
        self.relays.remove(relay_id);
        self.reachability.remove(relay_id);
        self.ratings.remove(relay_id);
    }

    pub fn apply_sync(&mut self, sync: Versioned<RelayPoolSync>) {
        for relay in sync.payload.relays {
            self.add(relay);
        }
    }

    pub fn get(&self, relay_id: &RelayId) -> Option<&RelayDescriptor> {
        self.relays.get(relay_id)
    }

    pub fn list(&self) -> Vec<&RelayDescriptor> {
        self.relays.values().collect()
    }

    pub fn len(&self) -> usize {
        self.relays.len()
    }

    pub fn is_empty(&self) -> bool {
        self.relays.is_empty()
    }

    pub fn record_reachability(&mut self, relay_id: RelayId, reachability: RelayReachability) {
        self.reachability.insert(relay_id, reachability);
    }

    pub fn reachability(&self, relay_id: &RelayId) -> Option<RelayReachability> {
        self.reachability.get(relay_id).copied()
    }

    pub fn record_delivery_result(&mut self, relay_id: RelayId, delivered: bool) {
        let rating = self.ratings.entry(relay_id).or_default();

        if delivered {
            rating.success_count += 1;
        } else {
            rating.failure_count += 1;
        }
    }

    pub fn rating(&self, relay_id: &RelayId) -> Option<RelayRating> {
        self.ratings.get(relay_id).copied()
    }
}
