# Create a Profile

A HOGNET profile is a local encrypted identity vault. It contains your private identity material,
device state, contacts, routing state, and local settings.

## Create a New Profile

1. Open HOGNET.
2. Choose **Create profile**.
3. Pick a display name.
4. Choose a strong passphrase.
5. Save the initial encrypted profile export when prompted.

Your display name is a visible label. Your user ID is derived from your public key and cannot be
chosen manually.

## Import an Existing Profile

Use **Import profile** or **Import full backup** when moving to a new device. You need the encrypted
backup file and the passphrase used when it was exported.

## Quick Unlock

On Android and iOS, HOGNET can store the local profile passphrase in platform secure storage
protected by biometrics or the device passcode. Passphrase entry remains the fallback.

Linux desktop currently uses passphrase unlock.

## Backup Advice

Keep at least one encrypted backup outside the device. Without the profile export or full backup,
there is no central account service that can recover your identity.
