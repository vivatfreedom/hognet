import 'dart:async';

import 'package:desktop_drop/desktop_drop.dart';
import 'package:flutter/material.dart';

import '../attachment_file_service.dart';

typedef DroppedAttachmentHandler =
    FutureOr<void> Function(List<PickedAttachment> files);

class ChatDropRegion extends StatefulWidget {
  const ChatDropRegion({
    super.key,
    required this.onDropAttachments,
    required this.child,
  });

  final DroppedAttachmentHandler onDropAttachments;
  final Widget child;

  @override
  State<ChatDropRegion> createState() => _ChatDropRegionState();
}

class _ChatDropRegionState extends State<ChatDropRegion> {
  bool _dragging = false;

  @override
  Widget build(BuildContext context) {
    return DropTarget(
      onDragEntered: (_) => setState(() => _dragging = true),
      onDragExited: (_) => setState(() => _dragging = false),
      onDragDone: (details) {
        setState(() => _dragging = false);
        widget.onDropAttachments(pickedAttachmentsFromXFiles(details.files));
      },
      child: Stack(
        children: [widget.child, if (_dragging) const _DropOverlay()],
      ),
    );
  }
}

class _DropOverlay extends StatelessWidget {
  const _DropOverlay();

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;

    return Positioned.fill(
      child: IgnorePointer(
        child: DecoratedBox(
          decoration: BoxDecoration(
            color: colorScheme.primary.withValues(alpha: 0.10),
            border: Border.all(color: colorScheme.primary, width: 2),
          ),
        ),
      ),
    );
  }
}
