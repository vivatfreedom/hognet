use hognet_crypto::{Ed25519PublicKey, SignatureBytes, verify};
use hognet_identity::derive_user_id;
use hognet_protocol::UserRouteAdvertisement;

use crate::HognetSdkError;

const MAX_FUTURE_ISSUED_AT_MILLIS: i64 = 5 * 60 * 1_000;

pub(crate) fn validate_user_route_advertisement(
    advertisement: &UserRouteAdvertisement,
    signing_public_key: &[u8],
    now_millis: i64,
) -> Result<(), HognetSdkError> {
    advertisement
        .validate_bounds()
        .map_err(|_| HognetSdkError::InvalidRouteAdvertisement)?;

    if advertisement.sequence > i64::MAX as u64 {
        return Err(HognetSdkError::InvalidRouteAdvertisement);
    }

    if advertisement.user_id != derive_user_id(signing_public_key) {
        return Err(HognetSdkError::InvalidRouteAdvertisement);
    }

    if advertisement.expires_at.0 <= now_millis {
        return Err(HognetSdkError::InvalidRouteAdvertisement);
    }

    if advertisement.issued_at.0 > now_millis.saturating_add(MAX_FUTURE_ISSUED_AT_MILLIS) {
        return Err(HognetSdkError::InvalidRouteAdvertisement);
    }

    let public_key: [u8; 32] = signing_public_key
        .try_into()
        .map_err(|_| HognetSdkError::InvalidRouteAdvertisement)?;
    let signature: [u8; 64] = advertisement
        .signature
        .as_slice()
        .try_into()
        .map_err(|_| HognetSdkError::InvalidRouteAdvertisement)?;

    verify(
        &Ed25519PublicKey(public_key),
        &advertisement.signing_bytes(),
        &SignatureBytes(signature),
    )
    .map_err(|_| HognetSdkError::InvalidRouteAdvertisement)
}

pub(crate) fn advertisements_conflict_at_equal_sequence(
    stored: &UserRouteAdvertisement,
    incoming: &UserRouteAdvertisement,
) -> bool {
    stored.user_id == incoming.user_id && stored.sequence == incoming.sequence && stored != incoming
}
