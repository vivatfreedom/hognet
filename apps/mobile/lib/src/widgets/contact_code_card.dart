import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../i18n/strings.g.dart';

class ContactCodeCard extends StatelessWidget {
  const ContactCodeCard({
    super.key,
    this.preview,
    this.code,
    this.onPreview,
    this.onAdd,
  });

  final ContactCodePreview? preview;
  final String? code;
  final Future<ContactCodePreview> Function(String code)? onPreview;
  final Future<void> Function(String code)? onAdd;

  @override
  Widget build(BuildContext context) {
    final currentPreview = preview;

    if (currentPreview != null) {
      return _ContactCodePreviewCard(
        preview: currentPreview,
        onAdd: code == null || onAdd == null ? null : () => onAdd!(code!),
      );
    }

    final currentCode = code;

    if (currentCode == null || onPreview == null) {
      return const SizedBox.shrink();
    }

    final l10n = context.t;

    return FutureBuilder<ContactCodePreview>(
      future: onPreview!(currentCode),
      builder: (context, snapshot) {
        final loadedPreview = snapshot.data;

        if (loadedPreview == null) {
          return _Shell(
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                const SizedBox.square(
                  dimension: 18,
                  child: CircularProgressIndicator(strokeWidth: 2),
                ),
                const SizedBox(width: 10),
                Text(l10n.loadingContact),
              ],
            ),
          );
        }

        return _ContactCodePreviewCard(
          preview: loadedPreview,
          onAdd: onAdd == null || loadedPreview.alreadyContact
              ? null
              : () => onAdd!(currentCode),
        );
      },
    );
  }
}

class _ContactCodePreviewCard extends StatelessWidget {
  const _ContactCodePreviewCard({required this.preview, this.onAdd});

  final ContactCodePreview preview;
  final VoidCallback? onAdd;

  @override
  Widget build(BuildContext context) {
    final introducer = preview.introducerDisplayName;
    final l10n = context.t;

    return _Shell(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              const CircleAvatar(child: Icon(Icons.person_add_alt_1_outlined)),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      preview.displayName.isEmpty
                          ? preview.userId
                          : preview.displayName,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.titleMedium?.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                    const SizedBox(height: 2),
                    Text(
                      _shortUserId(preview.userId),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ],
                ),
              ),
            ],
          ),
          if (introducer != null) ...[
            const SizedBox(height: 8),
            Text(l10n.sharedBy(introducer: introducer)),
          ],
          const SizedBox(height: 4),
          Text(l10n.relayHints(n: preview.relayCount)),
          const SizedBox(height: 12),
          FilledButton.icon(
            key: const Key('contact-card-add'),
            onPressed: onAdd,
            icon: Icon(
              preview.alreadyContact
                  ? Icons.check_circle_outline
                  : Icons.person_add_alt_1_outlined,
            ),
            label: Text(
              preview.alreadyContact ? l10n.alreadyAdded : l10n.addContact,
            ),
          ),
        ],
      ),
    );
  }
}

class _Shell extends StatelessWidget {
  const _Shell({required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;

    return ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 340),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: colorScheme.surface,
          border: Border.all(color: Theme.of(context).dividerColor),
          borderRadius: BorderRadius.circular(8),
        ),
        child: Padding(padding: const EdgeInsets.all(14), child: child),
      ),
    );
  }
}

String _shortUserId(String userId) {
  if (userId.length <= 18) {
    return userId;
  }

  return '${userId.substring(0, 10)}...${userId.substring(userId.length - 6)}';
}
