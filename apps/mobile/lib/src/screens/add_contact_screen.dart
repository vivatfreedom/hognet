import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../i18n/strings.g.dart';
import '../widgets/contact_code_card.dart';
import '../widgets/message_box.dart';

class AddContactScreen extends StatefulWidget {
  const AddContactScreen({
    super.key,
    required this.onPreviewContactCode,
    required this.onAddContactCode,
  });

  final Future<ContactCodePreview> Function(String code) onPreviewContactCode;
  final Future<ContactSummary> Function(String code) onAddContactCode;

  @override
  State<AddContactScreen> createState() => _AddContactScreenState();
}

class _AddContactScreenState extends State<AddContactScreen> {
  final TextEditingController _codeController = TextEditingController();
  ContactCodePreview? _preview;
  String? _previewCode;
  String? _error;
  bool _isLoading = false;

  bool get _canPreview => _codeController.text.trim().isNotEmpty && !_isLoading;

  @override
  void initState() {
    super.initState();
    _codeController.addListener(_refresh);
  }

  @override
  void dispose() {
    _codeController.dispose();
    super.dispose();
  }

  void _refresh() {
    if (mounted) {
      setState(() {});
    }
  }

  Future<void> _previewContact() async {
    final code = _codeController.text.trim();

    if (code.isEmpty) {
      return;
    }

    setState(() {
      _isLoading = true;
      _error = null;
    });

    try {
      final preview = await widget.onPreviewContactCode(code);

      if (!mounted) {
        return;
      }

      setState(() {
        _preview = preview;
        _previewCode = code;
      });
    } catch (error) {
      if (mounted) {
        setState(() => _error = error.toString());
      }
    } finally {
      if (mounted) {
        setState(() => _isLoading = false);
      }
    }
  }

  Future<void> _addContact(String code) async {
    setState(() {
      _isLoading = true;
      _error = null;
    });

    try {
      await widget.onAddContactCode(code);

      if (mounted) {
        Navigator.of(context).pop();
      }
    } catch (error) {
      if (mounted) {
        setState(() => _error = error.toString());
      }
    } finally {
      if (mounted) {
        setState(() => _isLoading = false);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final preview = _preview;
    final previewCode = _previewCode;
    final l10n = context.t;

    return Scaffold(
      key: const Key('add-contact-screen'),
      appBar: AppBar(title: Text(l10n.addContact)),
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(20),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 560),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    l10n.addContact,
                    style: Theme.of(context).textTheme.headlineSmall?.copyWith(
                      fontWeight: FontWeight.w800,
                    ),
                  ),
                  const SizedBox(height: 8),
                  Text(l10n.addContactHelp),
                  const SizedBox(height: 18),
                  TextField(
                    key: const Key('add-contact-code'),
                    controller: _codeController,
                    minLines: 3,
                    maxLines: 6,
                    textInputAction: TextInputAction.done,
                    onSubmitted: (_) {
                      if (_canPreview) {
                        _previewContact();
                      }
                    },
                    decoration: InputDecoration(
                      labelText: l10n.inviteOrContactCode,
                      prefixIcon: const Icon(Icons.person_add_alt_1_outlined),
                    ),
                  ),
                  const SizedBox(height: 12),
                  FilledButton.icon(
                    key: const Key('preview-contact-code'),
                    onPressed: _canPreview ? _previewContact : null,
                    icon: const Icon(Icons.manage_search_outlined),
                    label: Text(l10n.preview),
                  ),
                  if (_isLoading) ...[
                    const SizedBox(height: 16),
                    const Center(child: CircularProgressIndicator()),
                  ],
                  if (_error case final error?) ...[
                    const SizedBox(height: 16),
                    ErrorMessage(message: error),
                  ],
                  if (preview != null && previewCode != null) ...[
                    const SizedBox(height: 18),
                    ContactCodeCard(
                      preview: preview,
                      code: previewCode,
                      onAdd: _addContact,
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
