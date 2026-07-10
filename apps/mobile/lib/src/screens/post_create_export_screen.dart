import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../i18n/strings.g.dart';
import '../widgets/form_header.dart';
import '../widgets/identity_fields.dart';

class PostCreateExportScreen extends StatelessWidget {
  const PostCreateExportScreen({
    super.key,
    required this.identity,
    required this.onSaveExport,
    required this.onSkip,
  });

  final ClientIdentitySummary identity;
  final Future<void> Function() onSaveExport;
  final VoidCallback onSkip;

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;

    return Column(
      key: const Key('post-create-export-screen'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        FormHeader(
          title: l10n.identityCreated,
          helpText: l10n.postCreateExportHelp,
        ),
        const SizedBox(height: 18),
        IdentityField(label: l10n.displayName, value: identity.displayName),
        IdentityField(label: l10n.userId, value: identity.userId),
        const SizedBox(height: 18),
        FilledButton.icon(
          key: const Key('save-created-identity-export'),
          onPressed: onSaveExport,
          icon: const Icon(Icons.save_alt_outlined),
          label: Text(l10n.saveExportFile),
        ),
        const SizedBox(height: 8),
        TextButton(
          key: const Key('skip-created-identity-export'),
          onPressed: onSkip,
          child: Text(l10n.skipForNow),
        ),
      ],
    );
  }
}
