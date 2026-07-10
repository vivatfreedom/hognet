use hognet_types::{DeviceId, InviteId, MessageId, RelayId, Timestamp, UserId};

#[test]
fn identifiers_are_serializable_newtypes() {
    let user_id = UserId("user-key-fingerprint".to_owned());
    let encoded = serde_json::to_string(&user_id).expect("serialize user id");
    let decoded: UserId = serde_json::from_str(&encoded).expect("deserialize user id");

    assert_eq!(decoded, user_id);
}

#[test]
fn timestamp_keeps_milliseconds_since_epoch() {
    assert_eq!(Timestamp(1_700_000_000_000).0, 1_700_000_000_000);
}

#[test]
fn all_id_types_are_distinct() {
    let _user = UserId("user".to_owned());
    let _device = DeviceId("device".to_owned());
    let _relay = RelayId("relay".to_owned());
    let _invite = InviteId("invite".to_owned());
    let _message = MessageId("message".to_owned());
}
