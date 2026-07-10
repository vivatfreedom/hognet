import 'package:flutter/material.dart';

import '../i18n/strings.g.dart';
import '../security/quick_unlock_service.dart';
import '../widgets/escape_pop_scope.dart';
import '../widgets/message_box.dart';

class SecuritySettingsScreen extends StatefulWidget {
  const SecuritySettingsScreen({
    super.key,
    required this.quickUnlockAvailable,
    required this.quickUnlockEnabled,
    required this.onEnableQuickUnlock,
    required this.onDisableQuickUnlock,
  });

  final bool quickUnlockAvailable;
  final bool quickUnlockEnabled;
  final Future<QuickUnlockSaveResult> Function(String passphrase)
  onEnableQuickUnlock;
  final Future<void> Function() onDisableQuickUnlock;

  @override
  State<SecuritySettingsScreen> createState() => _SecuritySettingsScreenState();
}

class _SecuritySettingsScreenState extends State<SecuritySettingsScreen> {
  late bool _quickUnlockEnabled = widget.quickUnlockEnabled;
  bool _busy = false;
  String? _status;
  String? _error;

  @override
  void didUpdateWidget(SecuritySettingsScreen oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!_busy && oldWidget.quickUnlockEnabled != widget.quickUnlockEnabled) {
      _quickUnlockEnabled = widget.quickUnlockEnabled;
    }
  }

  Future<void> _toggleQuickUnlock(bool enabled) async {
    if (_busy || !widget.quickUnlockAvailable) {
      return;
    }

    if (enabled) {
      await _enableQuickUnlock();
    } else {
      await _disableQuickUnlock();
    }
  }

  Future<void> _enableQuickUnlock() async {
    final passphrase = await _askPassphrase();
    if (!mounted || passphrase == null || passphrase.isEmpty) {
      return;
    }

    final l10n = context.t;
    final enabledMessage = l10n.quickUnlockEnabled;
    final canceledMessage = l10n.quickUnlockCanceled;
    final invalidPassphraseMessage = l10n.quickUnlockInvalidPassphrase;
    final unavailableMessage = l10n.quickUnlockUnavailable;
    QuickUnlockSaveResult result;

    setState(() {
      _busy = true;
      _status = null;
      _error = null;
    });

    try {
      result = await widget.onEnableQuickUnlock(passphrase);
    } catch (_) {
      result = QuickUnlockSaveResult.failed;
    }

    if (!mounted) {
      return;
    }

    setState(() {
      _busy = false;
      switch (result) {
        case QuickUnlockSaveResult.saved:
          _quickUnlockEnabled = true;
          _status = enabledMessage;
          _error = null;
        case QuickUnlockSaveResult.canceled:
          _status = canceledMessage;
          _error = null;
        case QuickUnlockSaveResult.invalidPassphrase:
          _status = null;
          _error = invalidPassphraseMessage;
        case QuickUnlockSaveResult.unavailable:
        case QuickUnlockSaveResult.failed:
          _status = null;
          _error = unavailableMessage;
      }
    });
  }

  Future<void> _disableQuickUnlock() async {
    final disabledMessage = context.t.quickUnlockDisabled;
    final unavailableMessage = context.t.quickUnlockUnavailable;
    var disabled = false;
    String? status;
    String? error;

    setState(() {
      _busy = true;
      _status = null;
      _error = null;
    });

    try {
      await widget.onDisableQuickUnlock();
      disabled = true;
      status = disabledMessage;
    } catch (_) {
      error = unavailableMessage;
    }

    if (!mounted) {
      return;
    }

    setState(() {
      _busy = false;
      if (disabled) {
        _quickUnlockEnabled = false;
      }
      _status = status;
      _error = error;
    });
  }

  Future<String?> _askPassphrase() {
    var passphrase = '';

    return showDialog<String>(
      context: context,
      builder: (context) {
        final l10n = context.t;

        return AlertDialog(
          key: const Key('quick-unlock-passphrase-dialog'),
          title: Text(l10n.enableQuickUnlock),
          content: TextField(
            key: const Key('quick-unlock-passphrase'),
            obscureText: true,
            autofocus: true,
            decoration: InputDecoration(
              labelText: l10n.passphrase,
              helperText: l10n.quickUnlockPassphraseRequired,
            ),
            onChanged: (value) => passphrase = value,
            onSubmitted: (value) => Navigator.of(context).pop(value),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(context).pop(),
              child: Text(l10n.cancel),
            ),
            FilledButton(
              key: const Key('confirm-enable-quick-unlock'),
              onPressed: () => Navigator.of(context).pop(passphrase),
              child: Text(l10n.enableQuickUnlock),
            ),
          ],
        );
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;
    final quickUnlockAvailable = widget.quickUnlockAvailable;

    return EscapePopScope(
      child: Scaffold(
        key: const Key('security-settings-screen'),
        appBar: AppBar(title: Text(l10n.security)),
        body: SafeArea(
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 620),
              child: ListView(
                padding: const EdgeInsets.all(20),
                children: [
                  SwitchListTile(
                    key: const Key('quick-unlock-switch'),
                    value: _quickUnlockEnabled,
                    onChanged: quickUnlockAvailable && !_busy
                        ? _toggleQuickUnlock
                        : null,
                    secondary: Icon(
                      quickUnlockAvailable
                          ? Icons.fingerprint_outlined
                          : Icons.lock_outline,
                    ),
                    title: Text(l10n.quickUnlock),
                    subtitle: Text(
                      quickUnlockAvailable
                          ? l10n.quickUnlockHelp
                          : l10n.quickUnlockUnavailable,
                    ),
                  ),
                  if (_status case final status?) ...[
                    const SizedBox(height: 12),
                    StatusMessage(message: status),
                  ],
                  if (_error case final error?) ...[
                    const SizedBox(height: 12),
                    ErrorMessage(message: error),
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
