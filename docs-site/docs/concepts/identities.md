# Identities

HOGNET identities are cryptographic. A user is identified by keys, not by an account on a central
service.

## Local Profile

The local profile stores private identity material in an encrypted vault. The vault is protected by a
passphrase and lives on the device.

## User ID

The user ID is derived from the public identity key. It is not a username, phone number, or email
address.

## Device State

The client stores device-local data such as contacts, routes, message history, file transfer state,
and settings. Full backups can include this logical state so the profile can move between devices.

## Recovery

There is no central recovery authority. If you lose the profile and do not have an encrypted backup,
you lose that identity.
