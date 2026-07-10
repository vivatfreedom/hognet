import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../i18n/strings.g.dart';
import '../widgets/contact_avatar.dart';
import '../widgets/escape_pop_scope.dart';

class ContactDetailScreen extends StatelessWidget {
  const ContactDetailScreen({
    super.key,
    required this.contact,
    required this.onShareContact,
    required this.onStartVoiceCall,
  });

  final ContactSummary contact;
  final Future<void> Function(ContactSummary contact) onShareContact;
  final VoidCallback? onStartVoiceCall;

  @override
  Widget build(BuildContext context) {
    final label = contact.displayName.isEmpty
        ? contact.userId
        : contact.displayName;
    final l10n = context.t;

    return EscapePopScope(
      child: Scaffold(
        key: const Key('contact-detail-screen'),
        appBar: AppBar(title: Text(label)),
        body: SafeArea(
          child: Center(
            child: SingleChildScrollView(
              padding: const EdgeInsets.all(20),
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 560),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Row(
                      children: [
                        ContactAvatar(
                          label: label,
                          avatarBytes: contact.avatarBytes,
                          isOnline: _isOnline(contact),
                          radius: 28,
                        ),
                        const SizedBox(width: 14),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                label,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: Theme.of(context).textTheme.headlineSmall
                                    ?.copyWith(fontWeight: FontWeight.w800),
                              ),
                              const SizedBox(height: 4),
                              Text(_shortUserId(contact.userId)),
                            ],
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: 24),
                    _InfoRow(label: l10n.userId, value: contact.userId),
                    if (_presenceText(context, contact)
                        case final presence?) ...[
                      const SizedBox(height: 12),
                      _PresenceText(value: presence),
                    ],
                    const SizedBox(height: 12),
                    _InfoRow(
                      label: l10n.publicKey,
                      value: _hexPrefix(contact.publicKey),
                    ),
                    const SizedBox(height: 12),
                    _InfoRow(
                      label: l10n.encryptionKey,
                      value: _hexPrefix(contact.encryptionPublicKey),
                    ),
                    const SizedBox(height: 24),
                    FilledButton.icon(
                      key: const Key('contact-start-voice-call-button'),
                      onPressed: onStartVoiceCall,
                      icon: const Icon(Icons.call_outlined),
                      label: Text(l10n.voiceCall),
                    ),
                    const SizedBox(height: 12),
                    FilledButton.icon(
                      key: const Key('share-contact'),
                      onPressed: () => onShareContact(contact),
                      icon: const Icon(Icons.ios_share_outlined),
                      label: Text(l10n.shareContact),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _PresenceText extends StatelessWidget {
  const _PresenceText({required this.value});

  final String value;

  @override
  Widget build(BuildContext context) {
    return SelectableText(
      value,
      style: Theme.of(context).textTheme.bodyMedium?.copyWith(
        color: Theme.of(context).colorScheme.onSurfaceVariant,
      ),
    );
  }
}

class _InfoRow extends StatelessWidget {
  const _InfoRow({required this.label, required this.value});

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          label,
          style: Theme.of(
            context,
          ).textTheme.labelLarge?.copyWith(color: const Color(0xFF63706B)),
        ),
        const SizedBox(height: 4),
        SelectableText(value),
      ],
    );
  }
}

String _shortUserId(String userId) {
  if (userId.length <= 18) {
    return userId;
  }

  return '${userId.substring(0, 10)}...${userId.substring(userId.length - 6)}';
}

String _hexPrefix(List<int> bytes) {
  final hex = bytes
      .map((byte) => byte.toRadixString(16).padLeft(2, '0'))
      .join();

  if (hex.length <= 32) {
    return hex;
  }

  return '${hex.substring(0, 32)}...';
}

bool _isOnline(ContactSummary contact) {
  final onlineUntil = contact.onlineUntilMillis;
  return onlineUntil != null &&
      onlineUntil > DateTime.now().millisecondsSinceEpoch;
}

String? _presenceText(BuildContext context, ContactSummary contact) {
  if (_isOnline(contact)) {
    return context.t.online;
  }

  final lastSeenAt = contact.lastSeenAtMillis;
  if (lastSeenAt == null) {
    return null;
  }

  final time = TimeOfDay.fromDateTime(
    DateTime.fromMillisecondsSinceEpoch(lastSeenAt),
  ).format(context);
  return context.t.lastSeenAt(time: time);
}
