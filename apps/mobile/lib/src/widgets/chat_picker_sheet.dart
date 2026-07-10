import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../i18n/strings.g.dart';

class ChatPickerSheet extends StatefulWidget {
  const ChatPickerSheet({
    super.key,
    required this.title,
    required this.contacts,
    required this.onSelected,
    required this.onCancel,
  });

  final String title;
  final List<ContactSummary> contacts;
  final ValueChanged<ContactSummary> onSelected;
  final VoidCallback onCancel;

  @override
  State<ChatPickerSheet> createState() => _ChatPickerSheetState();
}

class _ChatPickerSheetState extends State<ChatPickerSheet> {
  final TextEditingController _searchController = TextEditingController();
  String _query = '';

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final contacts = _visibleContacts();

    return Material(
      color: Theme.of(context).colorScheme.surface,
      child: SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 12, 12, 8),
              child: Row(
                children: [
                  IconButton(
                    tooltip: t.cancel,
                    onPressed: widget.onCancel,
                    icon: const Icon(Icons.close),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      widget.title,
                      style: Theme.of(context).textTheme.titleLarge?.copyWith(
                        fontWeight: FontWeight.w800,
                      ),
                    ),
                  ),
                ],
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
              child: TextField(
                key: const Key('chat-picker-search'),
                controller: _searchController,
                textInputAction: TextInputAction.search,
                decoration: InputDecoration(
                  hintText: t.chatPickerSearch,
                  prefixIcon: const Icon(Icons.search),
                ),
                onChanged: (value) {
                  setState(() => _query = value);
                },
              ),
            ),
            const Divider(height: 1),
            Flexible(
              child: ListView.separated(
                shrinkWrap: true,
                itemCount: contacts.length,
                separatorBuilder: (context, index) => const Divider(height: 1),
                itemBuilder: (context, index) {
                  final contact = contacts[index];
                  final messageAt = contact.lastMessageAtMillis;

                  return ListTile(
                    key: ValueKey(
                      'chat-picker-contact-row-${contact.userId}',
                    ),
                    leading: const CircleAvatar(
                      child: Icon(Icons.person_outline),
                    ),
                    title: Text(
                      _contactLabel(contact),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                    subtitle: Text(
                      _contactPreview(contact),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                    trailing: messageAt == null
                        ? null
                        : Text(_formatTime(messageAt)),
                    onTap: () => widget.onSelected(contact),
                  );
                },
              ),
            ),
          ],
        ),
      ),
    );
  }

  List<ContactSummary> _visibleContacts() {
    final query = _query.trim().toLowerCase();
    final contacts = widget.contacts
        .where((contact) {
          if (query.isEmpty) {
            return true;
          }

          return contact.displayName.toLowerCase().contains(query) ||
              contact.userId.toLowerCase().contains(query);
        })
        .toList(growable: false);

    return contacts..sort(_compareContacts);
  }
}

int _compareContacts(ContactSummary a, ContactSummary b) {
  final aLastMessageAt = a.lastMessageAtMillis;
  final bLastMessageAt = b.lastMessageAtMillis;

  if (aLastMessageAt != null && bLastMessageAt != null) {
    final latestMessageOrder = bLastMessageAt.compareTo(aLastMessageAt);
    if (latestMessageOrder != 0) {
      return latestMessageOrder;
    }
  } else if (aLastMessageAt != null) {
    return -1;
  } else if (bLastMessageAt != null) {
    return 1;
  }

  final labelOrder = _contactLabel(
    a,
  ).toLowerCase().compareTo(_contactLabel(b).toLowerCase());
  if (labelOrder != 0) {
    return labelOrder;
  }

  return a.userId.toLowerCase().compareTo(b.userId.toLowerCase());
}

String _contactLabel(ContactSummary contact) {
  return contact.displayName.isEmpty ? contact.userId : contact.displayName;
}

String _contactPreview(ContactSummary contact) {
  final lastMessage = contact.lastMessageText;
  if (lastMessage != null && lastMessage.isNotEmpty) {
    return lastMessage;
  }

  return contact.userId;
}

String _formatTime(int millis) {
  final dateTime = DateTime.fromMillisecondsSinceEpoch(millis);
  final hour = dateTime.hour.toString().padLeft(2, '0');
  final minute = dateTime.minute.toString().padLeft(2, '0');
  return '$hour:$minute';
}
