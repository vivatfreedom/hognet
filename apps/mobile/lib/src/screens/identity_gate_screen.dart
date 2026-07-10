import 'package:flutter/material.dart';

import '../i18n/strings.g.dart';
import '../widgets/form_header.dart';

class IdentityGateScreen extends StatefulWidget {
  const IdentityGateScreen({
    super.key,
    required this.hasIdentityVault,
    required this.hasSelectedImportFile,
    this.hasSelectedImportBackup = false,
    required this.quickUnlockAvailable,
    required this.quickUnlockEnabled,
    required this.onCreateIdentity,
    required this.onChooseImportFile,
    this.onChooseBackupFile,
    required this.onImportIdentity,
    required this.onUnlockIdentity,
    required this.onQuickUnlock,
  });

  final bool hasIdentityVault;
  final bool hasSelectedImportFile;
  final bool hasSelectedImportBackup;
  final bool quickUnlockAvailable;
  final bool quickUnlockEnabled;
  final Future<void> Function(String displayName, String passphrase)
  onCreateIdentity;
  final Future<void> Function() onChooseImportFile;
  final Future<void> Function()? onChooseBackupFile;
  final Future<void> Function(String passphrase) onImportIdentity;
  final Future<void> Function(String passphrase) onUnlockIdentity;
  final Future<void> Function() onQuickUnlock;

  @override
  State<IdentityGateScreen> createState() => _IdentityGateScreenState();
}

class _IdentityGateScreenState extends State<IdentityGateScreen> {
  final TextEditingController _displayNameController = TextEditingController();
  final TextEditingController _createPassphraseController =
      TextEditingController();
  final TextEditingController _createPassphraseConfirmController =
      TextEditingController();
  final TextEditingController _unlockPassphraseController =
      TextEditingController();
  final TextEditingController _importPassphraseController =
      TextEditingController();
  _IdentityMode _mode = _IdentityMode.create;
  bool _autoQuickUnlockAttempted = false;
  bool _quickUnlockInProgress = false;

  bool get _canCreateIdentity {
    final displayName = _displayNameController.text.trim();
    final passphrase = _createPassphraseController.text;
    final confirm = _createPassphraseConfirmController.text;

    return displayName.isNotEmpty &&
        passphrase.isNotEmpty &&
        confirm.isNotEmpty &&
        passphrase == confirm;
  }

  bool get _createPassphrasesMismatch {
    final passphrase = _createPassphraseController.text;
    final confirm = _createPassphraseConfirmController.text;
    return passphrase.isNotEmpty && confirm.isNotEmpty && passphrase != confirm;
  }

  bool get _canImportIdentity =>
      (widget.hasSelectedImportFile || widget.hasSelectedImportBackup) &&
      _importPassphraseController.text.isNotEmpty;

  bool get _canUnlockIdentity => _unlockPassphraseController.text.isNotEmpty;

  @override
  void initState() {
    super.initState();
    _displayNameController.addListener(_refresh);
    _createPassphraseController.addListener(_refresh);
    _createPassphraseConfirmController.addListener(_refresh);
    _unlockPassphraseController.addListener(_refresh);
    _importPassphraseController.addListener(_refresh);
  }

  @override
  void dispose() {
    _displayNameController.dispose();
    _createPassphraseController.dispose();
    _createPassphraseConfirmController.dispose();
    _unlockPassphraseController.dispose();
    _importPassphraseController.dispose();
    super.dispose();
  }

  void _refresh() {
    if (mounted) {
      setState(() {});
    }
  }

  void _scheduleAutoQuickUnlock() {
    if (_autoQuickUnlockAttempted ||
        !widget.hasIdentityVault ||
        !widget.quickUnlockAvailable ||
        !widget.quickUnlockEnabled) {
      return;
    }

    _autoQuickUnlockAttempted = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        _runQuickUnlock();
      }
    });
  }

  Future<void> _runQuickUnlock() async {
    if (_quickUnlockInProgress) {
      return;
    }

    setState(() => _quickUnlockInProgress = true);
    try {
      await widget.onQuickUnlock();
    } finally {
      if (mounted) {
        setState(() => _quickUnlockInProgress = false);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    _scheduleAutoQuickUnlock();

    Widget child;

    if (widget.hasIdentityVault) {
      child = _UnlockIdentityForm(
        passphraseController: _unlockPassphraseController,
        canSubmit: _canUnlockIdentity,
        quickUnlockAvailable: widget.quickUnlockAvailable,
        quickUnlockEnabled: widget.quickUnlockEnabled,
        quickUnlockBusy: _quickUnlockInProgress,
        onUnlock: () =>
            widget.onUnlockIdentity(_unlockPassphraseController.text),
        onQuickUnlock: _runQuickUnlock,
      );
    } else if (_mode == _IdentityMode.import) {
      child = _ImportIdentityForm(
        hasSelectedFile: widget.hasSelectedImportFile,
        hasSelectedBackup: widget.hasSelectedImportBackup,
        passphraseController: _importPassphraseController,
        canSubmit: _canImportIdentity,
        onChooseFile: widget.onChooseImportFile,
        onChooseBackupFile: widget.onChooseBackupFile,
        onImport: () =>
            widget.onImportIdentity(_importPassphraseController.text),
        onCreateSelected: () => setState(() => _mode = _IdentityMode.create),
      );
    } else {
      child = _CreateIdentityForm(
        displayNameController: _displayNameController,
        passphraseController: _createPassphraseController,
        passphraseConfirmController: _createPassphraseConfirmController,
        canSubmit: _canCreateIdentity,
        passphraseMismatch: _createPassphrasesMismatch,
        onCreate: () => widget.onCreateIdentity(
          _displayNameController.text.trim(),
          _createPassphraseController.text,
        ),
        onImportSelected: () => setState(() => _mode = _IdentityMode.import),
      );
    }

    return KeyedSubtree(key: const Key('identity-gate-screen'), child: child);
  }
}

enum _IdentityMode { create, import }

class _CreateIdentityForm extends StatelessWidget {
  const _CreateIdentityForm({
    required this.displayNameController,
    required this.passphraseController,
    required this.passphraseConfirmController,
    required this.canSubmit,
    required this.passphraseMismatch,
    required this.onCreate,
    required this.onImportSelected,
  });

  final TextEditingController displayNameController;
  final TextEditingController passphraseController;
  final TextEditingController passphraseConfirmController;
  final bool canSubmit;
  final bool passphraseMismatch;
  final VoidCallback onCreate;
  final VoidCallback onImportSelected;

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        FormHeader(
          title: l10n.createIdentity,
          helpText: l10n.createIdentityHelp,
        ),
        const SizedBox(height: 16),
        TextField(
          key: const Key('create-display-name'),
          controller: displayNameController,
          textInputAction: TextInputAction.next,
          decoration: InputDecoration(
            labelText: l10n.displayName,
            prefixIcon: const Icon(Icons.badge_outlined),
          ),
        ),
        const SizedBox(height: 10),
        TextField(
          key: const Key('create-passphrase'),
          controller: passphraseController,
          obscureText: true,
          textInputAction: TextInputAction.next,
          decoration: InputDecoration(
            labelText: l10n.passphrase,
            prefixIcon: const Icon(Icons.password_outlined),
          ),
        ),
        const SizedBox(height: 10),
        TextField(
          key: const Key('create-passphrase-confirm'),
          controller: passphraseConfirmController,
          obscureText: true,
          textInputAction: TextInputAction.done,
          onSubmitted: (_) {
            if (canSubmit) {
              onCreate();
            }
          },
          decoration: InputDecoration(
            labelText: l10n.confirmPassphrase,
            errorText: passphraseMismatch ? l10n.passphrasesDoNotMatch : null,
            prefixIcon: const Icon(Icons.check_circle_outline),
          ),
        ),
        const SizedBox(height: 12),
        FilledButton.icon(
          key: const Key('create-identity'),
          onPressed: canSubmit ? onCreate : null,
          icon: const Icon(Icons.vpn_key_outlined),
          label: Text(l10n.createIdentity),
        ),
        const SizedBox(height: 6),
        OutlinedButton.icon(
          key: const Key('show-import'),
          onPressed: onImportSelected,
          icon: const Icon(Icons.file_open_outlined),
          label: Text(l10n.importFromFile),
        ),
      ],
    );
  }
}

class _ImportIdentityForm extends StatelessWidget {
  const _ImportIdentityForm({
    required this.hasSelectedFile,
    required this.hasSelectedBackup,
    required this.passphraseController,
    required this.canSubmit,
    required this.onChooseFile,
    required this.onChooseBackupFile,
    required this.onImport,
    required this.onCreateSelected,
  });

  final bool hasSelectedFile;
  final bool hasSelectedBackup;
  final TextEditingController passphraseController;
  final bool canSubmit;
  final VoidCallback onChooseFile;
  final VoidCallback? onChooseBackupFile;
  final VoidCallback onImport;
  final VoidCallback onCreateSelected;

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        FormHeader(
          title: l10n.importIdentity,
          helpText: l10n.importIdentityHelp,
        ),
        const SizedBox(height: 16),
        OutlinedButton.icon(
          key: const Key('choose-identity-file'),
          onPressed: onChooseFile,
          icon: const Icon(Icons.file_open_outlined),
          label: Text(
            hasSelectedFile ? l10n.chooseAnotherFile : l10n.chooseIdentityFile,
          ),
        ),
        if (hasSelectedFile) ...[
          const SizedBox(height: 10),
          InlineHint(
            icon: Icons.task_alt_outlined,
            text: l10n.identityFileSelected,
          ),
        ],
        if (onChooseBackupFile != null) ...[
          const SizedBox(height: 8),
          OutlinedButton.icon(
            key: const Key('import-backup-button'),
            onPressed: onChooseBackupFile,
            icon: const Icon(Icons.backup_outlined),
            label: Text(l10n.importBackup),
          ),
          if (hasSelectedBackup) ...[
            const SizedBox(height: 10),
            InlineHint(icon: Icons.task_alt_outlined, text: l10n.importBackup),
          ],
        ],
        const SizedBox(height: 10),
        TextField(
          key: const Key('import-passphrase'),
          controller: passphraseController,
          obscureText: true,
          textInputAction: TextInputAction.done,
          onSubmitted: (_) {
            if (canSubmit) {
              onImport();
            }
          },
          decoration: InputDecoration(
            labelText: l10n.passphrase,
            prefixIcon: const Icon(Icons.password_outlined),
          ),
        ),
        const SizedBox(height: 12),
        FilledButton.icon(
          key: const Key('import-identity'),
          onPressed: canSubmit ? onImport : null,
          icon: const Icon(Icons.file_download_outlined),
          label: Text(l10n.importIdentity),
        ),
        const SizedBox(height: 6),
        TextButton.icon(
          key: const Key('show-create'),
          onPressed: onCreateSelected,
          icon: const Icon(Icons.person_add_alt_1_outlined),
          label: Text(l10n.createNewIdentity),
        ),
      ],
    );
  }
}

class _UnlockIdentityForm extends StatelessWidget {
  const _UnlockIdentityForm({
    required this.passphraseController,
    required this.canSubmit,
    required this.quickUnlockAvailable,
    required this.quickUnlockEnabled,
    required this.quickUnlockBusy,
    required this.onUnlock,
    required this.onQuickUnlock,
  });

  final TextEditingController passphraseController;
  final bool canSubmit;
  final bool quickUnlockAvailable;
  final bool quickUnlockEnabled;
  final bool quickUnlockBusy;
  final VoidCallback onUnlock;
  final VoidCallback onQuickUnlock;

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        FormHeader(
          title: l10n.unlockIdentity,
          helpText: l10n.unlockIdentityHelp,
        ),
        const SizedBox(height: 16),
        if (quickUnlockAvailable && quickUnlockEnabled) ...[
          FilledButton.icon(
            key: const Key('quick-unlock-identity'),
            onPressed: quickUnlockBusy ? null : onQuickUnlock,
            icon: const Icon(Icons.fingerprint_outlined),
            label: Text(l10n.openWithQuickUnlock),
          ),
          const SizedBox(height: 10),
        ],
        TextField(
          key: const Key('unlock-passphrase'),
          controller: passphraseController,
          autofocus: !(quickUnlockAvailable && quickUnlockEnabled),
          obscureText: true,
          textInputAction: TextInputAction.done,
          onSubmitted: (_) {
            if (canSubmit) {
              onUnlock();
            }
          },
          decoration: InputDecoration(
            labelText: l10n.passphrase,
            prefixIcon: const Icon(Icons.lock_open_outlined),
          ),
        ),
        const SizedBox(height: 12),
        FilledButton.icon(
          key: const Key('unlock-identity'),
          onPressed: canSubmit ? onUnlock : null,
          icon: const Icon(Icons.login_outlined),
          label: Text(l10n.unlockIdentity),
        ),
      ],
    );
  }
}
