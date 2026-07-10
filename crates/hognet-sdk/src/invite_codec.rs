use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hognet_protocol::{InviteBundle, Versioned};

use crate::{
    HognetSdkError,
    compact_code::{self, CompactCodeKind, CompactInviteBundle},
};

pub const INVITE_CODE_PREFIX: &str = "hognet-invite-v1:";
pub const INVITE_CODE_PREFIX_V2: &str = "hognet-invite-v2:";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodedInviteCode {
    Legacy(Versioned<InviteBundle>),
    Compact(Versioned<CompactInviteBundle>),
}

pub fn encode_invite_code(invite: &Versioned<InviteBundle>) -> Result<String, HognetSdkError> {
    let json = serde_json::to_vec(invite).map_err(|_| HognetSdkError::InvalidInviteCode)?;
    let encoded = URL_SAFE_NO_PAD.encode(json);

    Ok(format!("{INVITE_CODE_PREFIX}{encoded}"))
}

pub fn encode_compact_invite_code(
    invite: &Versioned<CompactInviteBundle>,
) -> Result<String, HognetSdkError> {
    compact_code::encode_versioned(INVITE_CODE_PREFIX_V2, invite, CompactCodeKind::Invite)
}

pub fn decode_invite_code(code: &str) -> Result<Versioned<InviteBundle>, HognetSdkError> {
    let encoded = code
        .strip_prefix(INVITE_CODE_PREFIX)
        .ok_or(HognetSdkError::InvalidInviteCode)?;
    let json = URL_SAFE_NO_PAD
        .decode(encoded)
        .map_err(|_| HognetSdkError::InvalidInviteCode)?;

    serde_json::from_slice(&json).map_err(|_| HognetSdkError::InvalidInviteCode)
}

pub fn decode_compact_invite_code(
    code: &str,
) -> Result<Versioned<CompactInviteBundle>, HognetSdkError> {
    compact_code::decode_versioned(INVITE_CODE_PREFIX_V2, code, CompactCodeKind::Invite)
}

pub fn decode_invite_code_any(code: &str) -> Result<DecodedInviteCode, HognetSdkError> {
    if code.starts_with(INVITE_CODE_PREFIX_V2) {
        return decode_compact_invite_code(code).map(DecodedInviteCode::Compact);
    }

    decode_invite_code(code).map(DecodedInviteCode::Legacy)
}
