import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'emoji_text.dart';
import 'swipe_reply_row.dart';

class MessageContextMenuAction {
  const MessageContextMenuAction({
    required this.key,
    required this.icon,
    required this.label,
    required this.onSelected,
  });

  final Key key;
  final IconData icon;
  final String label;
  final Future<void> Function() onSelected;
}

class MessageContextMenuReaction {
  const MessageContextMenuReaction({
    required this.key,
    required this.reactionKey,
    required this.emoji,
    required this.selected,
    required this.onSelected,
  });

  final Key key;
  final String reactionKey;
  final String emoji;
  final bool selected;
  final Future<void> Function() onSelected;
}

class MessageContextTapShield extends StatelessWidget {
  const MessageContextTapShield({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    final scope = _MessageContextMenuScope.maybeOf(context);
    if (scope == null) {
      return child;
    }

    return Listener(
      behavior: HitTestBehavior.deferToChild,
      onPointerDown: (event) => scope.suppressPrimaryTapPointer(event.pointer),
      child: child,
    );
  }
}

class MessageContextMenu extends StatefulWidget {
  const MessageContextMenu({
    super.key,
    required this.messageText,
    required this.copyLabel,
    required this.copiedLabel,
    this.actions = const [],
    this.reactions = const [],
    this.openOnPrimaryTap = false,
    this.onDoubleTap,
    required this.child,
  });

  final String messageText;
  final String copyLabel;
  final String copiedLabel;
  final List<MessageContextMenuAction> actions;
  final List<MessageContextMenuReaction> reactions;
  final bool openOnPrimaryTap;
  final VoidCallback? onDoubleTap;
  final Widget child;

  @override
  State<MessageContextMenu> createState() => _MessageContextMenuState();
}

class _MessageContextMenuState extends State<MessageContextMenu> {
  int? _primaryPointer;
  Duration? _primaryDownTime;
  Offset? _primaryDownPosition;
  bool _primaryTapCanceled = false;
  Duration? _lastPrimaryTapTime;
  Offset? _lastPrimaryTapPosition;
  Timer? _pendingPrimaryTapTimer;
  Offset? _pendingPrimaryTapPosition;
  final Set<int> _suppressedPrimaryTapPointers = {};

  @override
  Widget build(BuildContext context) {
    return _MessageContextMenuScope(
      suppressPrimaryTapPointer: _suppressPrimaryTapPointer,
      child: Listener(
        behavior: HitTestBehavior.translucent,
        onPointerDown: _handlePointerDown,
        onPointerMove: _handlePointerMove,
        onPointerUp: _handlePointerUp,
        onPointerCancel: _handlePointerCancel,
        child: GestureDetector(
          behavior: HitTestBehavior.translucent,
          onLongPressEnd: (details) =>
              _showContextMenuFromExplicitGesture(
                context,
                details.globalPosition,
              ),
          onSecondaryTapDown: (details) =>
              _showContextMenuFromExplicitGesture(
                context,
                details.globalPosition,
              ),
          child: widget.child,
        ),
      ),
    );
  }

  @override
  void dispose() {
    _cancelPendingPrimaryTap();
    super.dispose();
  }

  void _suppressPrimaryTapPointer(int pointer) {
    _suppressedPrimaryTapPointers.add(pointer);
  }

  void _handlePointerDown(PointerDownEvent event) {
    if (event.buttons != kPrimaryButton ||
        (!widget.openOnPrimaryTap && widget.onDoubleTap == null)) {
      _clearPrimaryTapCandidate(clearLastTap: true);
      return;
    }

    _primaryPointer = event.pointer;
    _primaryDownTime = event.timeStamp;
    _primaryDownPosition = event.position;
    _primaryTapCanceled = false;
  }

  void _handlePointerMove(PointerMoveEvent event) {
    if (event.pointer != _primaryPointer) {
      return;
    }

    final downPosition = _primaryDownPosition;
    if (downPosition == null) {
      return;
    }

    if ((event.position - downPosition).distance > kTouchSlop) {
      _primaryTapCanceled = true;
    }
  }

  void _handlePointerUp(PointerUpEvent event) {
    if (event.pointer != _primaryPointer) {
      _clearPrimaryTapCandidate(clearLastTap: false);
      return;
    }

    final suppressed = _suppressedPrimaryTapPointers.remove(event.pointer);
    final downTime = _primaryDownTime;
    final downPosition = _primaryDownPosition;
    if (_primaryTapCanceled ||
        suppressed ||
        downTime == null ||
        downPosition == null ||
        event.timeStamp - downTime >= kLongPressTimeout ||
        (event.position - downPosition).distance > kTouchSlop) {
      _clearPrimaryTapCandidate(clearLastTap: suppressed);
      return;
    }

    final previousTime = _lastPrimaryTapTime;
    final previousPosition = _lastPrimaryTapPosition;
    _primaryPointer = null;
    _primaryDownTime = null;
    _primaryDownPosition = null;
    _primaryTapCanceled = false;
    _lastPrimaryTapTime = event.timeStamp;
    _lastPrimaryTapPosition = event.position;

    final closeEnough =
        previousPosition != null &&
        (event.position - previousPosition).distance <= kDoubleTapSlop;
    final fastEnough =
        previousTime != null &&
        event.timeStamp - previousTime <= kDoubleTapTimeout;
    if (closeEnough && fastEnough) {
      _cancelPendingPrimaryTap();
      _clearPrimaryTapCandidate(clearLastTap: true);
      widget.onDoubleTap?.call();
      return;
    }

    if (widget.openOnPrimaryTap) {
      _schedulePrimaryTapMenu(event.position);
    }
  }

  void _handlePointerCancel(PointerCancelEvent event) {
    _suppressedPrimaryTapPointers.remove(event.pointer);
    if (event.pointer == _primaryPointer) {
      _clearPrimaryTapCandidate(clearLastTap: true);
    }
  }

  void _clearPrimaryTapCandidate({required bool clearLastTap}) {
    _primaryPointer = null;
    _primaryDownTime = null;
    _primaryDownPosition = null;
    _primaryTapCanceled = false;
    if (clearLastTap) {
      _lastPrimaryTapTime = null;
      _lastPrimaryTapPosition = null;
      _cancelPendingPrimaryTap();
    }
  }

  void _schedulePrimaryTapMenu(Offset position) {
    _cancelPendingPrimaryTap();
    _pendingPrimaryTapPosition = position;
    _pendingPrimaryTapTimer = Timer(kDoubleTapTimeout, () {
      _pendingPrimaryTapTimer = null;
      _lastPrimaryTapTime = null;
      _lastPrimaryTapPosition = null;
      if (!mounted) {
        return;
      }

      _showContextMenu(
        context,
        _pendingPrimaryTapPosition ?? _fallbackMenuPosition(context),
      );
      _pendingPrimaryTapPosition = null;
    });
  }

  void _cancelPendingPrimaryTap() {
    _pendingPrimaryTapTimer?.cancel();
    _pendingPrimaryTapTimer = null;
    _pendingPrimaryTapPosition = null;
  }

  void _showContextMenuFromExplicitGesture(
    BuildContext context,
    Offset position,
  ) {
    _cancelPendingPrimaryTap();
    _lastPrimaryTapTime = null;
    _lastPrimaryTapPosition = null;
    _showContextMenu(context, position);
  }

  Future<void> _showContextMenu(BuildContext context, Offset position) async {
    final selected = await showMenu<Object>(
      context: context,
      position: RelativeRect.fromLTRB(
        position.dx,
        position.dy,
        position.dx,
        position.dy,
      ),
      items: [
        if (widget.reactions.isNotEmpty) ...[
          _ReactionRowMenuEntry(reactions: widget.reactions),
          const PopupMenuDivider(height: 1),
        ],
        PopupMenuItem(
          value: _MessageAction.copy,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Icon(Icons.copy_outlined, size: 18),
              const SizedBox(width: 10),
              Text(widget.copyLabel),
            ],
          ),
        ),
        for (final action in widget.actions)
          PopupMenuItem(
            key: action.key,
            value: action,
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(action.icon, size: 18),
                const SizedBox(width: 10),
                Text(action.label),
              ],
            ),
          ),
      ],
    );

    if (selected is MessageContextMenuAction) {
      await selected.onSelected();
      return;
    }

    if (selected is MessageContextMenuReaction) {
      await selected.onSelected();
      return;
    }

    if (selected != _MessageAction.copy) {
      return;
    }

    await Clipboard.setData(ClipboardData(text: widget.messageText));

    if (!context.mounted) {
      return;
    }

    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(
          content: Text(widget.copiedLabel),
          duration: const Duration(seconds: 2),
        ),
      );
  }

  Offset _fallbackMenuPosition(BuildContext context) {
    final renderBox = context.findRenderObject() as RenderBox?;
    if (renderBox == null) {
      return Offset.zero;
    }

    return renderBox.localToGlobal(renderBox.size.center(Offset.zero));
  }
}

class _MessageContextMenuScope extends InheritedWidget {
  const _MessageContextMenuScope({
    required this.suppressPrimaryTapPointer,
    required super.child,
  });

  final ValueChanged<int> suppressPrimaryTapPointer;

  static _MessageContextMenuScope? maybeOf(BuildContext context) {
    return context
        .dependOnInheritedWidgetOfExactType<_MessageContextMenuScope>();
  }

  @override
  bool updateShouldNotify(_MessageContextMenuScope oldWidget) {
    return suppressPrimaryTapPointer != oldWidget.suppressPrimaryTapPointer;
  }
}

class MessageContextMenuRow extends StatelessWidget {
  const MessageContextMenuRow({
    super.key,
    required this.messageText,
    required this.copyLabel,
    required this.copiedLabel,
    required this.isSentByMe,
    this.actions = const [],
    this.reactions = const [],
    this.onDoubleTap,
    this.onSwipeReply,
    this.swipeReplyIndicatorKey,
    required this.child,
  });

  final String messageText;
  final String copyLabel;
  final String copiedLabel;
  final bool isSentByMe;
  final List<MessageContextMenuAction> actions;
  final List<MessageContextMenuReaction> reactions;
  final VoidCallback? onDoubleTap;
  final VoidCallback? onSwipeReply;
  final Key? swipeReplyIndicatorKey;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final openOnPrimaryTap = switch (Theme.of(context).platform) {
      TargetPlatform.android || TargetPlatform.iOS => true,
      _ => false,
    };

    return MessageContextMenu(
      messageText: messageText,
      copyLabel: copyLabel,
      copiedLabel: copiedLabel,
      actions: actions,
      reactions: reactions,
      openOnPrimaryTap: openOnPrimaryTap,
      onDoubleTap: onDoubleTap,
      child: SizedBox(
        width: double.infinity,
        child: SwipeReplyRow(
          alignment: isSentByMe ? Alignment.centerRight : Alignment.centerLeft,
          onReply: onSwipeReply,
          indicatorKey: swipeReplyIndicatorKey,
          child: child,
        ),
      ),
    );
  }
}

enum _MessageAction { copy }

class _ReactionRowMenuEntry extends PopupMenuEntry<Object> {
  const _ReactionRowMenuEntry({required this.reactions});

  final List<MessageContextMenuReaction> reactions;

  @override
  double get height => 48;

  @override
  bool represents(Object? value) => reactions.contains(value);

  @override
  State<_ReactionRowMenuEntry> createState() => _ReactionRowMenuEntryState();
}

class _ReactionRowMenuEntryState extends State<_ReactionRowMenuEntry> {
  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (final reaction in widget.reactions)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 1),
              child: InkResponse(
                key: reaction.key,
                radius: 20,
                onTap: () => Navigator.pop<Object>(context, reaction),
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    color: reaction.selected
                        ? Theme.of(context).colorScheme.primaryContainer
                        : Colors.transparent,
                    borderRadius: BorderRadius.circular(999),
                  ),
                  child: Padding(
                    padding: const EdgeInsets.all(6),
                    child: EmojiText(reaction.emoji, fontSize: 20),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}
