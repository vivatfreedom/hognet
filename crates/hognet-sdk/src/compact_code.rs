use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hognet_identity::{LocalIdentity, derive_user_id};
use hognet_protocol::{CURRENT_PROTOCOL_VERSION, ContactShareProfile, Versioned};
use hognet_storage::Contact;
use hognet_types::{InviteId, Timestamp, UserId};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::HognetSdkError;

const RAW_CBOR: u8 = 0;
const ZSTD_CBOR: u8 = 1;
const ZSTD_LEVEL: i32 = 3;
const MAX_DECODED_CODE_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CompactCodeKind {
    Invite,
    Contact,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompactProfile {
    #[serde(rename = "u")]
    pub user_id: UserId,
    #[serde(rename = "n")]
    pub display_name: String,
    #[serde(rename = "p", with = "serde_bytes")]
    pub public_key: Vec<u8>,
    #[serde(rename = "e", with = "serde_bytes")]
    pub encryption_public_key: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompactInviteBundle {
    #[serde(rename = "i")]
    pub invite_id: InviteId,
    #[serde(rename = "r")]
    pub issuer: CompactProfile,
    #[serde(rename = "h")]
    pub relay_endpoints: Vec<String>,
    #[serde(rename = "c")]
    pub created_at: Timestamp,
    #[serde(rename = "x")]
    pub expires_at: Timestamp,
    #[serde(rename = "s", with = "serde_bytes")]
    pub signature: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompactContactShareBundle {
    #[serde(rename = "i")]
    pub share_id: String,
    #[serde(rename = "s")]
    pub shared: CompactProfile,
    #[serde(rename = "r")]
    pub introducer: CompactProfile,
    #[serde(rename = "h")]
    pub relay_endpoints: Vec<String>,
    #[serde(rename = "c")]
    pub created_at: Timestamp,
    #[serde(rename = "x")]
    pub expires_at: Timestamp,
    #[serde(rename = "g", with = "serde_bytes")]
    pub signature: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
struct CompactVersioned<T> {
    #[serde(rename = "v")]
    version: u16,
    #[serde(rename = "p")]
    payload: T,
}

#[derive(Serialize)]
struct CompactInviteSigningPayload<'a> {
    #[serde(rename = "d")]
    domain: &'static str,
    #[serde(rename = "i")]
    invite_id: &'a InviteId,
    #[serde(rename = "r")]
    issuer: &'a CompactProfile,
    #[serde(rename = "h")]
    relay_endpoints: &'a [String],
    #[serde(rename = "c")]
    created_at: Timestamp,
    #[serde(rename = "x")]
    expires_at: Timestamp,
}

#[derive(Serialize)]
struct CompactContactShareSigningPayload<'a> {
    #[serde(rename = "d")]
    domain: &'static str,
    #[serde(rename = "i")]
    share_id: &'a str,
    #[serde(rename = "s")]
    shared: &'a CompactProfile,
    #[serde(rename = "r")]
    introducer: &'a CompactProfile,
    #[serde(rename = "h")]
    relay_endpoints: &'a [String],
    #[serde(rename = "c")]
    created_at: Timestamp,
    #[serde(rename = "x")]
    expires_at: Timestamp,
}

impl CompactProfile {
    pub(crate) fn from_identity(identity: &LocalIdentity) -> Self {
        Self {
            user_id: identity.user_id.clone(),
            display_name: identity.display_name.clone(),
            public_key: identity.public_key.clone(),
            encryption_public_key: identity.encryption_public_key.clone(),
        }
    }

    pub(crate) fn from_contact(contact: &Contact) -> Self {
        Self {
            user_id: contact.user_id.clone(),
            display_name: contact.display_name.clone(),
            public_key: contact.public_key.clone(),
            encryption_public_key: contact.encryption_public_key.clone(),
        }
    }

    pub(crate) fn to_contact(&self, trusted_at_millis: i64) -> Contact {
        Contact {
            user_id: self.user_id.clone(),
            display_name: self.display_name.clone(),
            public_key: self.public_key.clone(),
            encryption_public_key: self.encryption_public_key.clone(),
            trusted_at: Timestamp(trusted_at_millis),
        }
    }

    pub(crate) fn validate(&self) -> bool {
        self.public_key.len() == 32
            && self.encryption_public_key.len() == 32
            && derive_user_id(&self.public_key) == self.user_id
    }
}

impl From<ContactShareProfile> for CompactProfile {
    fn from(profile: ContactShareProfile) -> Self {
        Self {
            user_id: profile.user_id,
            display_name: profile.display_name,
            public_key: profile.public_key,
            encryption_public_key: profile.encryption_public_key,
        }
    }
}

impl CompactInviteBundle {
    pub fn signing_bytes(&self) -> Vec<u8> {
        cbor_bytes(&CompactInviteSigningPayload {
            domain: "hognet-compact-invite-v2",
            invite_id: &self.invite_id,
            issuer: &self.issuer,
            relay_endpoints: &self.relay_endpoints,
            created_at: self.created_at,
            expires_at: self.expires_at,
        })
    }
}

impl CompactContactShareBundle {
    pub fn signing_bytes(&self) -> Vec<u8> {
        cbor_bytes(&CompactContactShareSigningPayload {
            domain: "hognet-compact-contact-share-v2",
            share_id: &self.share_id,
            shared: &self.shared,
            introducer: &self.introducer,
            relay_endpoints: &self.relay_endpoints,
            created_at: self.created_at,
            expires_at: self.expires_at,
        })
    }
}

pub(crate) fn encode_versioned<T>(
    prefix: &str,
    value: &Versioned<T>,
    kind: CompactCodeKind,
) -> Result<String, HognetSdkError>
where
    T: Serialize,
{
    let compact = CompactVersioned {
        version: value.version,
        payload: &value.payload,
    };
    let cbor = try_cbor_bytes(&compact, kind)?;
    let compressed = zstd::bulk::compress(&cbor, ZSTD_LEVEL).map_err(|_| invalid_code(kind))?;
    let (marker, payload) = if compressed.len() < cbor.len() {
        (ZSTD_CBOR, compressed)
    } else {
        (RAW_CBOR, cbor)
    };
    let mut envelope = Vec::with_capacity(payload.len() + 1);
    envelope.push(marker);
    envelope.extend_from_slice(&payload);

    Ok(format!("{prefix}{}", URL_SAFE_NO_PAD.encode(envelope)))
}

pub(crate) fn decode_versioned<T>(
    prefix: &str,
    code: &str,
    kind: CompactCodeKind,
) -> Result<Versioned<T>, HognetSdkError>
where
    T: DeserializeOwned,
{
    let encoded = code
        .strip_prefix(prefix)
        .ok_or_else(|| invalid_code(kind))?;
    let envelope = URL_SAFE_NO_PAD
        .decode(encoded)
        .map_err(|_| invalid_code(kind))?;
    let Some((marker, payload)) = envelope.split_first() else {
        return Err(invalid_code(kind));
    };
    let cbor = match *marker {
        RAW_CBOR => payload.to_vec(),
        ZSTD_CBOR => zstd::bulk::decompress(payload, MAX_DECODED_CODE_BYTES)
            .map_err(|_| invalid_code(kind))?,
        _ => return Err(invalid_code(kind)),
    };
    let compact: CompactVersioned<T> =
        ciborium::de::from_reader(cbor.as_slice()).map_err(|_| invalid_code(kind))?;

    Ok(Versioned {
        version: compact.version,
        payload: compact.payload,
    })
}

pub(crate) fn invalid_code(kind: CompactCodeKind) -> HognetSdkError {
    match kind {
        CompactCodeKind::Invite => HognetSdkError::InvalidInviteCode,
        CompactCodeKind::Contact => HognetSdkError::InvalidContactCode,
    }
}

pub(crate) fn is_current_version<T>(value: &Versioned<T>) -> bool {
    value.version == CURRENT_PROTOCOL_VERSION
}

fn cbor_bytes<T: Serialize>(value: &T) -> Vec<u8> {
    try_cbor_bytes(value, CompactCodeKind::Invite).expect("compact signing payload is serializable")
}

fn try_cbor_bytes<T: Serialize>(
    value: &T,
    kind: CompactCodeKind,
) -> Result<Vec<u8>, HognetSdkError> {
    let mut bytes = Vec::new();
    ciborium::ser::into_writer(value, &mut bytes).map_err(|_| invalid_code(kind))?;
    Ok(bytes)
}
