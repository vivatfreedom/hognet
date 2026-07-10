use hognet_core::{CoreEvent, HognetCore, InviteImportError};
use hognet_identity::LocalIdentity;
use hognet_protocol::{RelayAnnounce, RelayDescriptor, Versioned};
use hognet_types::{InviteId, RelayId, Timestamp, UserId};

#[test]
fn handles_relay_announcement_protocol_message() {
    let descriptor = RelayDescriptor {
        relay_id: RelayId("relay-a".to_owned()),
        public_key: vec![1, 2, 3],
        endpoints: vec!["https://relay-a.example".to_owned()],
        capabilities: vec!["forward".to_owned()],
        expires_at: Timestamp(1_800_000_000_000),
        signature: vec![9, 9, 9],
    };
    let message =
        hognet_protocol::ProtocolMessage::RelayAnnounce(Versioned::current(RelayAnnounce {
            descriptor: descriptor.clone(),
            announced_by: UserId("trusted-contact".to_owned()),
            announced_at: Timestamp(1),
        }));
    let mut core = HognetCore::new();

    let event = core.handle_protocol_message(message);

    assert_eq!(
        event,
        CoreEvent::RelayAdded {
            relay_id: descriptor.relay_id.clone()
        }
    );
    assert_eq!(
        core.relay_pool().get(&descriptor.relay_id),
        Some(&descriptor)
    );
}

#[test]
fn imports_invite_bundle_as_contact_and_bootstrap_relay_pool() {
    let inviter = LocalIdentity::generate("kit".to_owned(), Timestamp(1));
    let relay = relay_descriptor("relay-bootstrap");
    let mut issuer_core = HognetCore::new();
    let invite_id = InviteId("invite-alpha".to_owned());
    let invite = issuer_core.create_invite_bundle(
        &inviter,
        invite_id.clone(),
        vec![relay.clone()],
        Timestamp(10),
        Timestamp(100),
    );
    let mut joiner_core = HognetCore::new();

    let event = joiner_core
        .import_invite_bundle(invite, Timestamp(20))
        .expect("valid invite");

    assert_eq!(
        event,
        CoreEvent::InviteImported {
            invite_id,
            inviter: inviter.user_id.clone(),
            relay_count: 1,
        }
    );
    assert_eq!(joiner_core.contacts()[0].user_id, inviter.user_id);
    assert_eq!(joiner_core.relay_pool().get(&relay.relay_id), Some(&relay));
}

#[test]
fn rejects_expired_invite_bundle() {
    let inviter = LocalIdentity::generate("kit".to_owned(), Timestamp(1));
    let mut issuer_core = HognetCore::new();
    let invite = issuer_core.create_invite_bundle(
        &inviter,
        InviteId("invite-expired".to_owned()),
        vec![relay_descriptor("relay-bootstrap")],
        Timestamp(10),
        Timestamp(100),
    );
    let mut joiner_core = HognetCore::new();

    let error = joiner_core
        .import_invite_bundle(invite, Timestamp(101))
        .expect_err("expired invite");

    assert_eq!(error, InviteImportError::Expired);
}

#[test]
fn rejects_invite_bundle_with_user_id_not_derived_from_public_key() {
    let inviter = LocalIdentity::generate("kit".to_owned(), Timestamp(1));
    let mut issuer_core = HognetCore::new();
    let mut invite = issuer_core.create_invite_bundle(
        &inviter,
        InviteId("invite-spoofed-user".to_owned()),
        vec![relay_descriptor("relay-bootstrap")],
        Timestamp(10),
        Timestamp(100),
    );
    invite.payload.issuer.user_id = UserId("user:not-derived-from-public-key".to_owned());
    invite.payload.signature = inviter.sign(&invite.payload.signing_bytes());
    let mut joiner_core = HognetCore::new();

    let error = joiner_core
        .import_invite_bundle(invite, Timestamp(20))
        .expect_err("spoofed issuer user id should fail");

    assert_eq!(error, InviteImportError::InvalidIssuerIdentity);
}

fn relay_descriptor(id: &str) -> RelayDescriptor {
    RelayDescriptor {
        relay_id: RelayId(id.to_owned()),
        public_key: vec![1, 2, 3],
        endpoints: vec!["https://relay.example".to_owned()],
        capabilities: vec![
            "relay-forward".to_owned(),
            "rendezvous".to_owned(),
            "mailbox".to_owned(),
        ],
        expires_at: Timestamp(1_800_000_000_000),
        signature: vec![9, 9, 9],
    }
}
