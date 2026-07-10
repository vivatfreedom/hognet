# Invite a Contact

HOGNET is invite-first. Contacts are added through signed invite or contact-share bundles, usually
represented as text or QR codes.

## Invite Someone

1. Open **Invite**.
2. Create a new invite.
3. Share it as text, QR, or through the platform share sheet.
4. The other user opens the invite in HOGNET.

Current clients generate compact v2 invite codes:

```text
hognet-invite-v2:<base64url-no-pad-compact-envelope>
```

## Accept An Invite

When you accept an invite, the client verifies:

- the invite signature;
- the issuer identity data;
- expiration;
- included node hints and descriptors.

If the invite is valid, the inviter becomes a local trusted contact.

## Contact Shares

Contact share codes use the same text-first approach:

```text
hognet-contact-v2:<base64url-no-pad-compact-envelope>
```

Legacy `hognet-invite-v1:` and `hognet-contact-v1:` codes are still accepted for compatibility, but
new clients should prefer v2.
