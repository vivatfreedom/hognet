import 'dart:async';

import 'package:flutter/material.dart';

import '../attachment_file_service.dart';
import '../i18n/strings.g.dart';

typedef AttachmentPickHandler =
    FutureOr<void> Function(AttachmentPickKind kind);

class ChatAttachmentMenu extends StatefulWidget {
  const ChatAttachmentMenu({
    super.key,
    required this.onPick,
    required this.onShareContact,
    this.enabled = true,
  });

  final AttachmentPickHandler onPick;
  final VoidCallback onShareContact;
  final bool enabled;

  @override
  State<ChatAttachmentMenu> createState() => _ChatAttachmentMenuState();
}

class _ChatAttachmentMenuState extends State<ChatAttachmentMenu> {
  final MenuController _controller = MenuController();

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;

    return MouseRegion(
      onEnter: (_) {
        if (widget.enabled) {
          _controller.open();
        }
      },
      child: MenuAnchor(
        controller: _controller,
        alignmentOffset: const Offset(0, -8),
        menuChildren: [
          _AttachmentMenuItem(
            key: const Key('chat-attachment-photo-video'),
            icon: Icons.image_outlined,
            label: l10n.photoOrVideo,
            onPressed: widget.enabled
                ? () => _pick(AttachmentPickKind.photoVideo)
                : null,
          ),
          _AttachmentMenuItem(
            key: const Key('chat-attachment-document'),
            icon: Icons.insert_drive_file_outlined,
            label: l10n.document,
            onPressed: widget.enabled
                ? () => _pick(AttachmentPickKind.document)
                : null,
          ),
          _AttachmentMenuItem(
            key: const Key('chat-attachment-contact'),
            icon: Icons.person_outline,
            label: l10n.contact,
            onPressed: widget.enabled ? _shareContact : null,
          ),
        ],
        child: IconButton(
          key: const Key('chat-attachment-button'),
          onPressed: widget.enabled
              ? () {
                  if (_controller.isOpen) {
                    _controller.close();
                  } else {
                    _controller.open();
                  }
                }
              : null,
          padding: EdgeInsets.zero,
          constraints: const BoxConstraints.tightFor(width: 40, height: 48),
          icon: const Icon(Icons.attach_file),
        ),
      ),
    );
  }

  void _pick(AttachmentPickKind kind) {
    _controller.close();
    widget.onPick(kind);
  }

  void _shareContact() {
    _controller.close();
    widget.onShareContact();
  }
}

class _AttachmentMenuItem extends StatelessWidget {
  const _AttachmentMenuItem({
    super.key,
    required this.icon,
    required this.label,
    required this.onPressed,
  });

  final IconData icon;
  final String label;
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    return MenuItemButton(
      onPressed: onPressed,
      leadingIcon: Icon(icon),
      child: Text(label),
    );
  }
}
