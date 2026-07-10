use hognet_identity::{LocalIdentity, derive_user_id, verify_identity_signature};
use hognet_protocol::{
    CURRENT_PROTOCOL_VERSION, InviteBundle, InviteIssuer, ProtocolMessage, RelayDescriptor,
    Versioned,
};
use hognet_relay_discovery::RelayPool;
use hognet_types::{InviteId, MessageId, RelayId, Timestamp, UserId};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Debug, Default)]
pub struct HognetCore {
    contacts: Vec<ContactRecord>,
    invites: Vec<InviteRecord>,
    relay_pool: RelayPool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactRecord {
    pub user_id: UserId,
    pub display_name: String,
    pub public_key: Vec<u8>,
    pub encryption_public_key: Vec<u8>,
    pub trusted_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteRecord {
    pub invite_id: InviteId,
    pub created_at: Timestamp,
    pub accepted_by: Option<UserId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoreEvent {
    Noop,
    RelayAdded {
        relay_id: RelayId,
    },
    RelayRemoved {
        relay_id: RelayId,
    },
    RelayPoolMerged {
        relay_count: usize,
    },
    MessageReceived {
        message_id: MessageId,
    },
    MessageAcknowledged {
        message_id: MessageId,
    },
    InviteAccepted {
        invite_id: InviteId,
        user_id: UserId,
    },
    InviteImported {
        invite_id: InviteId,
        inviter: UserId,
        relay_count: usize,
    },
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum InviteImportError {
    #[error("unsupported invite protocol version {0}")]
    UnsupportedVersion(u16),
    #[error("invite has expired")]
    Expired,
    #[error("invite signature is invalid")]
    InvalidSignature,
    #[error("invite issuer identity does not match public key")]
    InvalidIssuerIdentity,
}

impl HognetCore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_contact(&mut self, contact: ContactRecord) {
        self.contacts.push(contact);
    }

    pub fn contacts(&self) -> &[ContactRecord] {
        &self.contacts
    }

    pub fn create_invite(&mut self, invite_id: InviteId, created_at: Timestamp) {
        self.invites.push(InviteRecord {
            invite_id,
            created_at,
            accepted_by: None,
        });
    }

    pub fn create_invite_bundle(
        &mut self,
        identity: &LocalIdentity,
        invite_id: InviteId,
        bootstrap_relays: Vec<RelayDescriptor>,
        created_at: Timestamp,
        expires_at: Timestamp,
    ) -> Versioned<InviteBundle> {
        self.create_invite(invite_id.clone(), created_at);

        let mut bundle = InviteBundle {
            invite_id,
            issuer: InviteIssuer {
                user_id: identity.user_id.clone(),
                display_name: identity.display_name.clone(),
                public_key: identity.public_key.clone(),
                encryption_public_key: identity.encryption_public_key.clone(),
            },
            bootstrap_relays,
            created_at,
            expires_at,
            signature: Vec::new(),
        };
        bundle.signature = identity.sign(&bundle.signing_bytes());

        Versioned::current(bundle)
    }

    pub fn import_invite_bundle(
        &mut self,
        invite: Versioned<InviteBundle>,
        imported_at: Timestamp,
    ) -> Result<CoreEvent, InviteImportError> {
        if invite.version != CURRENT_PROTOCOL_VERSION {
            return Err(InviteImportError::UnsupportedVersion(invite.version));
        }

        if imported_at > invite.payload.expires_at {
            return Err(InviteImportError::Expired);
        }

        verify_identity_signature(
            &invite.payload.issuer.public_key,
            &invite.payload.signing_bytes(),
            &invite.payload.signature,
        )
        .map_err(|_| InviteImportError::InvalidSignature)?;

        if derive_user_id(&invite.payload.issuer.public_key) != invite.payload.issuer.user_id {
            return Err(InviteImportError::InvalidIssuerIdentity);
        }

        let relay_count = invite.payload.bootstrap_relays.len();
        for relay in invite.payload.bootstrap_relays.clone() {
            self.relay_pool.add(relay);
        }

        self.add_contact(ContactRecord {
            user_id: invite.payload.issuer.user_id.clone(),
            display_name: invite.payload.issuer.display_name.clone(),
            public_key: invite.payload.issuer.public_key.clone(),
            encryption_public_key: invite.payload.issuer.encryption_public_key.clone(),
            trusted_at: imported_at,
        });

        Ok(CoreEvent::InviteImported {
            invite_id: invite.payload.invite_id,
            inviter: invite.payload.issuer.user_id,
            relay_count,
        })
    }

    pub fn invites(&self) -> &[InviteRecord] {
        &self.invites
    }

    pub fn add_relay(&mut self, relay: RelayDescriptor) {
        self.relay_pool.add(relay);
    }

    pub fn relay_pool(&self) -> &RelayPool {
        &self.relay_pool
    }

    pub fn handle_protocol_message(&mut self, message: ProtocolMessage) -> CoreEvent {
        match message {
            ProtocolMessage::RelayAnnounce(message) => {
                let relay_id = message.payload.descriptor.relay_id.clone();
                self.relay_pool.add(message.payload.descriptor);
                CoreEvent::RelayAdded { relay_id }
            }
            ProtocolMessage::RelayRemove(message) => {
                let relay_id = message.payload.relay_id;
                self.relay_pool.remove(&relay_id);
                CoreEvent::RelayRemoved { relay_id }
            }
            ProtocolMessage::RelayPoolSync(message) => {
                self.relay_pool.apply_sync(message);
                CoreEvent::RelayPoolMerged {
                    relay_count: self.relay_pool.len(),
                }
            }
            ProtocolMessage::MessageSend(message) => CoreEvent::MessageReceived {
                message_id: message.payload.message_id,
            },
            ProtocolMessage::MessageAck(message) => CoreEvent::MessageAcknowledged {
                message_id: message.payload.message_id,
            },
            ProtocolMessage::InviteAccept(message) => CoreEvent::InviteAccepted {
                invite_id: message.payload.invite_id,
                user_id: message.payload.user_id,
            },
            ProtocolMessage::Hello(_) => CoreEvent::Noop,
        }
    }
}
