import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../i18n/strings.g.dart';
import '../widgets/form_header.dart';

class BootstrapScreen extends StatefulWidget {
  const BootstrapScreen({
    super.key,
    required this.identity,
    required this.onAcceptInvite,
    required this.onAddNode,
  });

  final ClientIdentitySummary identity;
  final Future<void> Function(String inviteCode) onAcceptInvite;
  final Future<void> Function(String endpoint) onAddNode;

  @override
  State<BootstrapScreen> createState() => _BootstrapScreenState();
}

class _BootstrapScreenState extends State<BootstrapScreen> {
  final TextEditingController _inviteCodeController = TextEditingController();
  final TextEditingController _nodeEndpointController = TextEditingController();

  bool get _canAcceptInvite => _inviteCodeController.text.trim().isNotEmpty;

  bool get _canAddNode => _nodeEndpointController.text.trim().isNotEmpty;

  @override
  void initState() {
    super.initState();
    _inviteCodeController.addListener(_refresh);
    _nodeEndpointController.addListener(_refresh);
  }

  @override
  void dispose() {
    _inviteCodeController.dispose();
    _nodeEndpointController.dispose();
    super.dispose();
  }

  void _refresh() {
    if (mounted) {
      setState(() {});
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;

    return Column(
      key: const Key('bootstrap-screen'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        FormHeader(
          title: l10n.joinHognet,
          helpText: l10n.bootstrapHelp(
            displayName: widget.identity.displayName,
          ),
        ),
        const SizedBox(height: 16),
        TextField(
          key: const Key('bootstrap-invite-code'),
          controller: _inviteCodeController,
          minLines: 1,
          maxLines: 3,
          textInputAction: TextInputAction.done,
          onSubmitted: (_) {
            if (_canAcceptInvite) {
              widget.onAcceptInvite(_inviteCodeController.text.trim());
            }
          },
          decoration: InputDecoration(
            labelText: l10n.inviteCode,
            prefixIcon: const Icon(Icons.mark_email_read_outlined),
          ),
        ),
        const SizedBox(height: 10),
        FilledButton.icon(
          key: const Key('bootstrap-accept-invite'),
          onPressed: _canAcceptInvite
              ? () => widget.onAcceptInvite(_inviteCodeController.text.trim())
              : null,
          icon: const Icon(Icons.mark_email_read_outlined),
          label: Text(l10n.iHaveInvite),
        ),
        const SizedBox(height: 18),
        TextField(
          key: const Key('bootstrap-node-endpoint'),
          controller: _nodeEndpointController,
          textInputAction: TextInputAction.done,
          onSubmitted: (_) {
            if (_canAddNode) {
              widget.onAddNode(_nodeEndpointController.text.trim());
            }
          },
          decoration: InputDecoration(
            labelText: l10n.networkNodeEndpoint,
            hintText: 'https://node.example',
            prefixIcon: const Icon(Icons.dns_outlined),
          ),
        ),
        const SizedBox(height: 10),
        OutlinedButton.icon(
          key: const Key('bootstrap-add-own-node'),
          onPressed: _canAddNode
              ? () => widget.onAddNode(_nodeEndpointController.text.trim())
              : null,
          icon: const Icon(Icons.add_link_outlined),
          label: Text(l10n.iHaveNetworkNode),
        ),
      ],
    );
  }
}
