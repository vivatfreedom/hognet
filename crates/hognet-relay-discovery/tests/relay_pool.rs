use hognet_protocol::{RelayDescriptor, Versioned};
use hognet_relay_discovery::{RelayPool, RelayReachability};
use hognet_types::{RelayId, Timestamp};

#[test]
fn relay_pool_adds_and_removes_relays() {
    let relay = RelayDescriptor {
        relay_id: RelayId("relay-a".to_owned()),
        public_key: vec![1, 2, 3],
        endpoints: vec!["https://relay-a.example".to_owned()],
        capabilities: vec!["mailbox".to_owned()],
        expires_at: Timestamp(1_800_000_000_000),
        signature: vec![9, 9, 9],
    };
    let mut pool = RelayPool::new();

    pool.add(relay.clone());
    assert_eq!(pool.len(), 1);
    assert_eq!(pool.get(&relay.relay_id), Some(&relay));

    pool.remove(&relay.relay_id);
    assert!(pool.is_empty());
}

#[test]
fn relay_pool_applies_gossip_sync() {
    let relay = RelayDescriptor {
        relay_id: RelayId("relay-b".to_owned()),
        public_key: vec![4, 5, 6],
        endpoints: vec!["https://relay-b.example".to_owned()],
        capabilities: vec!["forward".to_owned()],
        expires_at: Timestamp(1_800_000_000_000),
        signature: vec![8, 8, 8],
    };
    let mut pool = RelayPool::new();

    pool.apply_sync(Versioned::current(hognet_protocol::RelayPoolSync {
        relays: vec![relay.clone()],
        generated_at: Timestamp(10),
    }));

    assert_eq!(pool.get(&relay.relay_id), Some(&relay));
}

#[test]
fn relay_pool_tracks_reachability_without_network_io() {
    let relay_id = RelayId("relay-c".to_owned());
    let mut pool = RelayPool::new();

    pool.record_reachability(relay_id.clone(), RelayReachability::Unreachable);

    assert_eq!(
        pool.reachability(&relay_id),
        Some(RelayReachability::Unreachable)
    );
}
