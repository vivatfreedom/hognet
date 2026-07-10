import 'dart:async';

import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../i18n/strings.g.dart';
import 'message_box.dart';

class ChatSearchSidebar extends StatefulWidget {
  const ChatSearchSidebar({
    super.key,
    required this.contacts,
    required this.focusNode,
    required this.selectedMessageId,
    required this.onBack,
    required this.onSearchAllMessages,
    required this.onSearchChatMessages,
    required this.onResultSelected,
    this.contactFilter,
  });

  final List<ContactSummary> contacts;
  final FocusNode focusNode;
  final String? selectedMessageId;
  final VoidCallback onBack;
  final Future<List<ChatMessageSearchResult>> Function(String query)
  onSearchAllMessages;
  final Future<List<ChatMessageSearchResult>> Function(
    ContactSummary contact,
    String query,
  )
  onSearchChatMessages;
  final void Function(ChatMessageSearchResult result) onResultSelected;
  final ContactSummary? contactFilter;

  @override
  State<ChatSearchSidebar> createState() => _ChatSearchSidebarState();
}

class _ChatSearchSidebarState extends State<ChatSearchSidebar> {
  final _controller = TextEditingController();
  var _results = const <ChatMessageSearchResult>[];
  var _searchRequest = 0;
  var _isSearching = false;
  String? _error;

  @override
  void didUpdateWidget(covariant ChatSearchSidebar oldWidget) {
    super.didUpdateWidget(oldWidget);

    if (oldWidget.contactFilter?.userId != widget.contactFilter?.userId) {
      unawaited(_search(_controller.text));
    }
  }

  @override
  void dispose() {
    _searchRequest += 1;
    _controller.dispose();
    super.dispose();
  }

  Future<void> _search(String query) async {
    final trimmed = query.trim();
    final request = ++_searchRequest;

    if (trimmed.isEmpty) {
      setState(() {
        _results = const [];
        _isSearching = false;
        _error = null;
      });
      return;
    }

    setState(() {
      _isSearching = true;
      _error = null;
    });

    try {
      final filter = widget.contactFilter;
      final results = filter == null
          ? await widget.onSearchAllMessages(trimmed)
          : await widget.onSearchChatMessages(filter, trimmed);
      if (!mounted || request != _searchRequest) {
        return;
      }

      setState(() {
        _results = results;
        _isSearching = false;
      });
    } catch (error) {
      if (!mounted || request != _searchRequest) {
        return;
      }

      setState(() {
        _results = const [];
        _isSearching = false;
        _error = error.toString();
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;
    final filter = widget.contactFilter;

    return Material(
      key: const Key('sidebar-chat-search'),
      color: Theme.of(context).colorScheme.surface,
      child: Column(
        children: [
          Padding(
            padding: const EdgeInsets.all(12),
            child: Row(
              children: [
                IconButton(
                  key: const Key('close-sidebar-chat-search'),
                  tooltip: l10n.back,
                  onPressed: widget.onBack,
                  icon: const Icon(Icons.arrow_back),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: TextField(
                    key: const Key('sidebar-chat-search-field'),
                    controller: _controller,
                    focusNode: widget.focusNode,
                    autofocus: true,
                    textInputAction: TextInputAction.search,
                    decoration: InputDecoration(
                      hintText: l10n.typeToSearch,
                      prefixIcon: const Icon(Icons.search),
                    ),
                    onChanged: (query) => unawaited(_search(query)),
                    onSubmitted: (query) => unawaited(_search(query)),
                  ),
                ),
              ],
            ),
          ),
          if (filter != null)
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
              child: Align(
                alignment: Alignment.centerLeft,
                child: Chip(
                  key: const Key('sidebar-chat-search-filter'),
                  avatar: const Icon(Icons.forum_outlined, size: 18),
                  label: Text(_contactLabel(filter)),
                ),
              ),
            ),
          const Divider(height: 1),
          Expanded(child: _buildResultList(context)),
        ],
      ),
    );
  }

  Widget _buildResultList(BuildContext context) {
    final l10n = context.t;

    if (_isSearching) {
      return const Center(child: CircularProgressIndicator());
    }

    if (_error case final error?) {
      return Center(child: ErrorMessage(message: error));
    }

    if (_results.isEmpty) {
      return Center(child: Text(l10n.noSearchResults));
    }

    final contactsByUserId = {
      for (final contact in widget.contacts) contact.userId: contact,
    };

    return ListView.separated(
      itemCount: _results.length,
      separatorBuilder: (context, index) => const Divider(height: 1),
      itemBuilder: (context, index) {
        final result = _results[index];
        final contact = contactsByUserId[result.contactUserId];
        final title = widget.contactFilter == null
            ? _contactLabelOrId(contact, result.contactUserId)
            : result.previewText;
        final subtitle = widget.contactFilter == null
            ? result.previewText
            : result.matchedFileName;

        return ListTile(
          key: Key('sidebar-chat-search-result-${result.messageId}'),
          selected: widget.selectedMessageId == result.messageId,
          title: Text(
            title,
            maxLines: widget.contactFilter == null ? 1 : 2,
            overflow: TextOverflow.ellipsis,
          ),
          subtitle: subtitle == null
              ? null
              : Text(subtitle, maxLines: 2, overflow: TextOverflow.ellipsis),
          trailing: Text(_formatSearchTime(context, result.createdAtMillis)),
          onTap: () => widget.onResultSelected(result),
        );
      },
    );
  }
}

String _contactLabelOrId(ContactSummary? contact, String userId) {
  return contact == null ? userId : _contactLabel(contact);
}

String _contactLabel(ContactSummary contact) {
  return contact.displayName.isEmpty ? contact.userId : contact.displayName;
}

String _formatSearchTime(BuildContext context, int createdAtMillis) {
  final createdAt = DateTime.fromMillisecondsSinceEpoch(createdAtMillis);
  final localizations = MaterialLocalizations.of(context);
  return '${localizations.formatShortDate(createdAt)} '
      '${localizations.formatTimeOfDay(TimeOfDay.fromDateTime(createdAt))}';
}
