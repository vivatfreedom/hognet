import 'dart:async';

import 'package:flutter/material.dart';
import 'package:qr_flutter/qr_flutter.dart';

import '../i18n/strings.g.dart';
import '../widgets/message_box.dart';

class InviteShareScreen extends StatefulWidget {
  const InviteShareScreen({
    super.key,
    required this.onCreateInvite,
    required this.onCopyInvite,
    required this.onShareInvite,
    this.title,
    this.heading,
    this.helpText,
    this.copiedText,
    this.sharedText,
  });

  final Future<String> Function() onCreateInvite;
  final Future<void> Function(String inviteCode) onCopyInvite;
  final Future<void> Function(String inviteCode) onShareInvite;
  final String? title;
  final String? heading;
  final String? helpText;
  final String? copiedText;
  final String? sharedText;

  @override
  State<InviteShareScreen> createState() => _InviteShareScreenState();
}

class _InviteShareScreenState extends State<InviteShareScreen> {
  String? _invite;
  String? _error;
  String? _actionStatus;
  Timer? _actionStatusTimer;
  bool _isCreating = true;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        _createInvite();
      }
    });
  }

  Future<void> _createInvite() async {
    setState(() {
      _isCreating = true;
      _error = null;
    });

    try {
      final invite = await widget.onCreateInvite();

      if (!mounted) {
        return;
      }

      setState(() {
        _invite = invite;
        _isCreating = false;
      });
    } catch (error) {
      if (!mounted) {
        return;
      }

      setState(() {
        _invite = null;
        _error = error.toString();
        _isCreating = false;
      });
    }
  }

  Future<void> _copyInvite() async {
    final invite = _invite;

    if (invite == null) {
      return;
    }

    unawaited(widget.onCopyInvite(invite));

    if (!mounted) {
      return;
    }

    _showActionStatus(widget.copiedText ?? context.t.inviteCopied);
  }

  Future<void> _shareInvite() async {
    final invite = _invite;

    if (invite == null) {
      return;
    }

    await widget.onShareInvite(invite);

    if (!mounted) {
      return;
    }

    _showActionStatus(widget.sharedText ?? context.t.inviteShared);
  }

  void _showActionStatus(String message) {
    _actionStatusTimer?.cancel();

    setState(() => _actionStatus = message);

    _actionStatusTimer = Timer(const Duration(seconds: 2), () {
      if (mounted) {
        setState(() => _actionStatus = null);
      }
    });
  }

  @override
  void dispose() {
    _actionStatusTimer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final invite = _invite;
    final l10n = context.t;

    return Scaffold(
      key: const Key('invite-share-screen'),
      appBar: AppBar(title: Text(widget.title ?? l10n.invite)),
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(20),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 520),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    widget.heading ?? l10n.inviteSomeone,
                    style: Theme.of(context).textTheme.headlineSmall?.copyWith(
                      fontWeight: FontWeight.w800,
                    ),
                  ),
                  const SizedBox(height: 8),
                  Text(widget.helpText ?? l10n.inviteShareHelp),
                  const SizedBox(height: 18),
                  if (_isCreating)
                    const Center(child: CircularProgressIndicator())
                  else if (_error case final error?) ...[
                    ErrorMessage(message: error),
                    const SizedBox(height: 10),
                    OutlinedButton.icon(
                      key: const Key('retry-create-invite'),
                      onPressed: _createInvite,
                      icon: const Icon(Icons.refresh_outlined),
                      label: Text(l10n.retry),
                    ),
                  ] else if (invite != null) ...[
                    Center(
                      child: QrImageView(
                        key: const Key('invite-share-qr'),
                        data: invite,
                        version: QrVersions.auto,
                        size: 220,
                        backgroundColor: Colors.white,
                      ),
                    ),
                    const SizedBox(height: 16),
                    SelectableText(invite),
                    const SizedBox(height: 12),
                    Row(
                      children: [
                        Expanded(
                          child: OutlinedButton.icon(
                            key: const Key('copy-invite'),
                            onPressed: _copyInvite,
                            icon: const Icon(Icons.copy_outlined),
                            label: Text(l10n.copy),
                          ),
                        ),
                        const SizedBox(width: 10),
                        Expanded(
                          child: FilledButton.icon(
                            key: const Key('share-invite'),
                            onPressed: _shareInvite,
                            icon: const Icon(Icons.ios_share_outlined),
                            label: Text(l10n.share),
                          ),
                        ),
                      ],
                    ),
                    if (_actionStatus case final status?) ...[
                      const SizedBox(height: 12),
                      StatusMessage(message: status),
                    ],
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
