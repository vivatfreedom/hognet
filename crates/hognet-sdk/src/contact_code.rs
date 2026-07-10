use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hognet_protocol::{ContactShareBundle, InviteBundle, Versioned};

use crate::{
    HognetSdkError,
    compact_code::{self, CompactCodeKind, CompactContactShareBundle, CompactInviteBundle},
    invite_codec,
};

pub const CONTACT_CODE_PREFIX: &str = "hognet-contact-v1:";
pub const CONTACT_CODE_PREFIX_V2: &str = "hognet-contact-v2:";

pub enum DecodedContactCode {
    Invite(Versioned<InviteBundle>),
    CompactInvite(Versioned<CompactInviteBundle>),
    ContactShare(Versioned<ContactShareBundle>),
    CompactContactShare(Versioned<CompactContactShareBundle>),
}

pub fn encode_contact_share_code(
    share: &Versioned<ContactShareBundle>,
) -> Result<String, HognetSdkError> {
    let json = serde_json::to_vec(share).map_err(|_| HognetSdkError::InvalidContactCode)?;
    let encoded = URL_SAFE_NO_PAD.encode(json);

    Ok(format!("{CONTACT_CODE_PREFIX}{encoded}"))
}

pub fn encode_compact_contact_share_code(
    share: &Versioned<CompactContactShareBundle>,
) -> Result<String, HognetSdkError> {
    compact_code::encode_versioned(CONTACT_CODE_PREFIX_V2, share, CompactCodeKind::Contact)
}

pub fn decode_contact_code(code: &str) -> Result<DecodedContactCode, HognetSdkError> {
    if code.starts_with(invite_codec::INVITE_CODE_PREFIX_V2) {
        return invite_codec::decode_compact_invite_code(code)
            .map(DecodedContactCode::CompactInvite)
            .map_err(|_| HognetSdkError::InvalidContactCode);
    }

    if code.starts_with(invite_codec::INVITE_CODE_PREFIX) {
        return invite_codec::decode_invite_code(code).map(DecodedContactCode::Invite);
    }

    if code.starts_with(CONTACT_CODE_PREFIX_V2) {
        return compact_code::decode_versioned(
            CONTACT_CODE_PREFIX_V2,
            code,
            CompactCodeKind::Contact,
        )
        .map(DecodedContactCode::CompactContactShare);
    }

    let encoded = code
        .strip_prefix(CONTACT_CODE_PREFIX)
        .ok_or(HognetSdkError::InvalidContactCode)?;
    let json = URL_SAFE_NO_PAD
        .decode(encoded)
        .map_err(|_| HognetSdkError::InvalidContactCode)?;
    let share = serde_json::from_slice(&json).map_err(|_| HognetSdkError::InvalidContactCode)?;

    Ok(DecodedContactCode::ContactShare(share))
}
