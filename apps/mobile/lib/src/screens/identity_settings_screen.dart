import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../i18n/strings.g.dart';
import '../widgets/contact_avatar.dart';
import '../widgets/escape_pop_scope.dart';
import '../widgets/identity_fields.dart';
import '../widgets/message_box.dart';

class IdentitySettingsScreen extends StatefulWidget {
  const IdentitySettingsScreen({
    super.key,
    required this.identity,
    required this.onExportIdentity,
    this.onExportBackup,
    required this.onRenameIdentity,
    required this.onSetAvatar,
    required this.onRemoveAvatar,
  });

  final ClientIdentitySummary identity;
  final Future<void> Function(String passphrase) onExportIdentity;
  final Future<void> Function(
    String passphrase, {
    required bool includeMessages,
    required bool includeMedia,
  })?
  onExportBackup;
  final Future<ClientIdentitySummary> Function(
    String displayName,
    String passphrase,
  )
  onRenameIdentity;
  final Future<ClientIdentitySummary> Function() onSetAvatar;
  final Future<ClientIdentitySummary> Function() onRemoveAvatar;

  @override
  State<IdentitySettingsScreen> createState() => _IdentitySettingsScreenState();
}

class _IdentitySettingsScreenState extends State<IdentitySettingsScreen> {
  late ClientIdentitySummary _identity = widget.identity;
  late final TextEditingController _displayNameController =
      TextEditingController(text: widget.identity.displayName);
  final TextEditingController _exportPassphraseController =
      TextEditingController();
  final TextEditingController _renamePassphraseController =
      TextEditingController();
  bool _backupIncludeMessages = true;
  bool _backupIncludeMedia = false;
  String? _error;

  bool get _canExport => _exportPassphraseController.text.isNotEmpty;

  bool get _canRename =>
      _displayNameController.text.trim().isNotEmpty &&
      _renamePassphraseController.text.isNotEmpty;

  @override
  void initState() {
    super.initState();
    _displayNameController.addListener(_refresh);
    _exportPassphraseController.addListener(_refresh);
    _renamePassphraseController.addListener(_refresh);
  }

  @override
  void dispose() {
    _displayNameController.dispose();
    _exportPassphraseController.dispose();
    _renamePassphraseController.dispose();
    super.dispose();
  }

  void _refresh() {
    if (mounted) {
      setState(() {});
    }
  }

  Future<void> _rename() async {
    if (!_canRename) {
      return;
    }

    try {
      final identity = await widget.onRenameIdentity(
        _displayNameController.text.trim(),
        _renamePassphraseController.text,
      );

      if (!mounted) {
        return;
      }

      setState(() {
        _identity = identity;
        _displayNameController.text = identity.displayName;
        _renamePassphraseController.clear();
        _error = null;
      });
    } catch (error) {
      if (mounted) {
        setState(() => _error = error.toString());
      }
    }
  }

  Future<void> _export() async {
    if (!_canExport) {
      return;
    }

    try {
      await widget.onExportIdentity(_exportPassphraseController.text);
      if (mounted) {
        setState(() => _error = null);
      }
    } catch (error) {
      if (mounted) {
        setState(() => _error = error.toString());
      }
    }
  }

  Future<void> _exportBackup() async {
    final onExportBackup = widget.onExportBackup;
    if (!_canExport || onExportBackup == null) {
      return;
    }

    try {
      await onExportBackup(
        _exportPassphraseController.text,
        includeMessages: _backupIncludeMessages,
        includeMedia: _backupIncludeMessages && _backupIncludeMedia,
      );
      if (mounted) {
        setState(() => _error = null);
      }
    } catch (error) {
      if (mounted) {
        setState(() => _error = error.toString());
      }
    }
  }

  Future<void> _setAvatar() async {
    try {
      final identity = await widget.onSetAvatar();
      if (mounted) {
        setState(() {
          _identity = identity;
          _error = null;
        });
      }
    } catch (error) {
      if (mounted) {
        setState(() => _error = error.toString());
      }
    }
  }

  Future<void> _removeAvatar() async {
    try {
      final identity = await widget.onRemoveAvatar();
      if (mounted) {
        setState(() {
          _identity = identity;
          _error = null;
        });
      }
    } catch (error) {
      if (mounted) {
        setState(() => _error = error.toString());
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;

    return EscapePopScope(
      child: Scaffold(
        key: const Key('identity-settings-screen'),
        appBar: AppBar(title: Text(l10n.identity)),
        body: SafeArea(
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 620),
              child: ListView(
                key: const Key('identity-settings-list'),
                padding: const EdgeInsets.all(20),
                children: [
                  Align(
                    alignment: Alignment.centerLeft,
                    child: _IdentityAvatarAction(
                      identity: _identity,
                      onSetAvatar: _setAvatar,
                      onRemoveAvatar: _removeAvatar,
                    ),
                  ),
                  const SizedBox(height: 14),
                  Text(
                    _identity.displayName,
                    style: Theme.of(context).textTheme.headlineSmall?.copyWith(
                      fontWeight: FontWeight.w800,
                    ),
                  ),
                  const SizedBox(height: 16),
                  IdentityField(label: l10n.userId, value: _identity.userId),
                  IdentityField(
                    label: l10n.publicKey,
                    value: hexBytes(_identity.publicKey),
                  ),
                  const SizedBox(height: 18),
                  if (_error case final error?) ...[
                    ErrorMessage(message: error),
                    const SizedBox(height: 12),
                  ],
                  TextField(
                    key: const Key('settings-display-name'),
                    controller: _displayNameController,
                    textInputAction: TextInputAction.next,
                    decoration: InputDecoration(
                      labelText: l10n.displayName,
                      prefixIcon: const Icon(Icons.badge_outlined),
                    ),
                  ),
                  const SizedBox(height: 10),
                  TextField(
                    key: const Key('settings-rename-passphrase'),
                    controller: _renamePassphraseController,
                    obscureText: true,
                    textInputAction: TextInputAction.done,
                    onSubmitted: (_) {
                      if (_canRename) {
                        _rename();
                      }
                    },
                    decoration: InputDecoration(
                      labelText: l10n.passphrase,
                      prefixIcon: const Icon(Icons.password_outlined),
                    ),
                  ),
                  const SizedBox(height: 10),
                  FilledButton.icon(
                    key: const Key('settings-save-display-name'),
                    onPressed: _canRename ? _rename : null,
                    icon: const Icon(Icons.save_outlined),
                    label: Text(l10n.saveDisplayName),
                  ),
                  const SizedBox(height: 24),
                  TextField(
                    key: const Key('settings-export-passphrase'),
                    controller: _exportPassphraseController,
                    obscureText: true,
                    textInputAction: TextInputAction.done,
                    onSubmitted: (_) {
                      if (_canExport) {
                        _export();
                      }
                    },
                    decoration: InputDecoration(
                      labelText: l10n.passphraseForExport,
                      prefixIcon: const Icon(Icons.password_outlined),
                    ),
                  ),
                  const SizedBox(height: 10),
                  OutlinedButton.icon(
                    key: const Key('settings-export-identity'),
                    onPressed: _canExport ? _export : null,
                    icon: const Icon(Icons.save_alt_outlined),
                    label: Text(l10n.exportIdentity),
                  ),
                  if (widget.onExportBackup != null) ...[
                    const SizedBox(height: 16),
                    _BackupPassphraseHint(
                      icon: Icons.enhanced_encryption_outlined,
                      text: l10n.backupPassphraseHelp,
                    ),
                    const SizedBox(height: 6),
                    CheckboxListTile(
                      key: const Key('settings-backup-include-messages'),
                      value: _backupIncludeMessages,
                      onChanged: (value) {
                        setState(() {
                          _backupIncludeMessages = value ?? false;
                          if (!_backupIncludeMessages) {
                            _backupIncludeMedia = false;
                          }
                        });
                      },
                      title: Text(l10n.backupIncludeMessages),
                      controlAffinity: ListTileControlAffinity.leading,
                      contentPadding: EdgeInsets.zero,
                    ),
                    CheckboxListTile(
                      key: const Key('settings-backup-include-media'),
                      value: _backupIncludeMessages && _backupIncludeMedia,
                      onChanged: _backupIncludeMessages
                          ? (value) => setState(
                              () => _backupIncludeMedia = value ?? false,
                            )
                          : null,
                      title: Text(l10n.backupIncludeMedia),
                      controlAffinity: ListTileControlAffinity.leading,
                      contentPadding: EdgeInsets.zero,
                    ),
                    const SizedBox(height: 6),
                    FilledButton.icon(
                      key: const Key('settings-backup-profile'),
                      onPressed: _canExport ? _exportBackup : null,
                      icon: const Icon(Icons.backup_outlined),
                      label: Text(l10n.backupProfile),
                    ),
                  ],
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

enum _AvatarMenuAction { update, clear }

class _IdentityAvatarAction extends StatelessWidget {
  const _IdentityAvatarAction({
    required this.identity,
    required this.onSetAvatar,
    required this.onRemoveAvatar,
  });

  final ClientIdentitySummary identity;
  final VoidCallback onSetAvatar;
  final VoidCallback onRemoveAvatar;

  bool get _hasAvatar => identity.avatarBytes?.isNotEmpty == true;

  @override
  Widget build(BuildContext context) {
    final avatar = ContactAvatar(
      label: identity.displayName,
      avatarBytes: identity.avatarBytes,
      radius: 42,
    );

    if (!_hasAvatar) {
      return Tooltip(
        message: context.t.setAvatar,
        child: InkWell(
          key: const Key('settings-avatar-action'),
          borderRadius: BorderRadius.circular(999),
          onTap: onSetAvatar,
          child: avatar,
        ),
      );
    }

    return PopupMenuButton<_AvatarMenuAction>(
      key: const Key('settings-avatar-action'),
      tooltip: context.t.setAvatar,
      onSelected: (action) {
        switch (action) {
          case _AvatarMenuAction.update:
            onSetAvatar();
            break;
          case _AvatarMenuAction.clear:
            onRemoveAvatar();
            break;
        }
      },
      itemBuilder: (context) => [
        PopupMenuItem(
          key: const Key('settings-update-avatar'),
          value: _AvatarMenuAction.update,
          child: _AvatarMenuItem(
            icon: Icons.image_outlined,
            label: context.t.updateAvatar,
          ),
        ),
        PopupMenuItem(
          key: const Key('settings-clear-avatar'),
          value: _AvatarMenuAction.clear,
          child: _AvatarMenuItem(
            icon: Icons.delete_outline,
            label: context.t.clearAvatar,
          ),
        ),
      ],
      child: avatar,
    );
  }
}

class _AvatarMenuItem extends StatelessWidget {
  const _AvatarMenuItem({required this.icon, required this.label});

  final IconData icon;
  final String label;

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [Icon(icon), const SizedBox(width: 12), Text(label)],
    );
  }
}

class _BackupPassphraseHint extends StatelessWidget {
  const _BackupPassphraseHint({required this.icon, required this.text});

  final IconData icon;
  final String text;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Icon(icon, size: 18, color: theme.colorScheme.primary),
        const SizedBox(width: 8),
        Expanded(child: Text(text, style: theme.textTheme.bodySmall)),
      ],
    );
  }
}
