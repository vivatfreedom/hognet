import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

import 'media_viewport_visibility.dart';

class VideoNotePreviewVisibilityScope extends InheritedWidget {
  const VideoNotePreviewVisibilityScope({
    super.key,
    required this.revision,
    this.scrolling,
    required super.child,
  });

  final Listenable revision;
  final ValueListenable<bool>? scrolling;

  static Listenable? maybeRevisionOf(BuildContext context) {
    return context
        .dependOnInheritedWidgetOfExactType<VideoNotePreviewVisibilityScope>()
        ?.revision;
  }

  static ValueListenable<bool>? maybeScrollingOf(BuildContext context) {
    return context
        .dependOnInheritedWidgetOfExactType<VideoNotePreviewVisibilityScope>()
        ?.scrolling;
  }

  @override
  bool updateShouldNotify(VideoNotePreviewVisibilityScope oldWidget) {
    return oldWidget.revision != revision || oldWidget.scrolling != scrolling;
  }
}

class VideoNotePreviewVisibilityBuilder extends StatefulWidget {
  const VideoNotePreviewVisibilityBuilder({
    super.key,
    required this.builder,
    this.enabled = true,
  });

  final bool enabled;
  final Widget Function(BuildContext context, bool visible) builder;

  @override
  State<VideoNotePreviewVisibilityBuilder> createState() =>
      _VideoNotePreviewVisibilityBuilderState();
}

class _VideoNotePreviewVisibilityBuilderState
    extends State<VideoNotePreviewVisibilityBuilder> {
  Listenable? _revision;
  ValueListenable<bool>? _scrolling;
  bool _visible = false;
  bool _checkScheduled = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final nextRevision = VideoNotePreviewVisibilityScope.maybeRevisionOf(
      context,
    );
    if (!identical(_revision, nextRevision)) {
      _revision?.removeListener(_scheduleVisibilityCheck);
      _revision = nextRevision;
      _revision?.addListener(_scheduleVisibilityCheck);
    }
    final nextScrolling = VideoNotePreviewVisibilityScope.maybeScrollingOf(
      context,
    );
    if (!identical(_scrolling, nextScrolling)) {
      _scrolling?.removeListener(_handleScrollingChanged);
      _scrolling = nextScrolling;
      _scrolling?.addListener(_handleScrollingChanged);
    }
    _scheduleVisibilityCheck();
  }

  @override
  void didUpdateWidget(covariant VideoNotePreviewVisibilityBuilder oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.enabled != widget.enabled) {
      if (!widget.enabled) {
        _setVisible(false);
      }
      _scheduleVisibilityCheck();
    }
  }

  @override
  Widget build(BuildContext context) {
    _scheduleVisibilityCheck();
    return widget.builder(
      context,
      widget.enabled && _visible && !(_scrolling?.value ?? false),
    );
  }

  void _handleScrollingChanged() {
    if (!mounted) {
      return;
    }
    setState(() {});
    if (!(_scrolling?.value ?? false)) {
      _scheduleVisibilityCheck();
    }
  }

  void _scheduleVisibilityCheck() {
    if (_checkScheduled) {
      return;
    }
    _checkScheduled = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _checkScheduled = false;
      if (!mounted) {
        return;
      }
      _updateVisibility();
    });
  }

  void _updateVisibility() {
    if (!widget.enabled) {
      _setVisible(false);
      return;
    }

    final renderObject = context.findRenderObject();
    if (renderObject is! RenderBox || !renderObject.attached) {
      _setVisible(false);
      return;
    }

    final mediaQuery = MediaQuery.maybeOf(context);
    if (mediaQuery == null) {
      _setVisible(false);
      return;
    }

    final topLeft = renderObject.localToGlobal(Offset.zero);
    final rect = topLeft & renderObject.size;
    final viewport = Offset.zero & mediaQuery.size;
    _setVisible(isMediaRectVisibleInViewport(rect, viewport));
  }

  void _setVisible(bool visible) {
    if (_visible == visible) {
      return;
    }
    setState(() {
      _visible = visible;
    });
  }

  @override
  void dispose() {
    _revision?.removeListener(_scheduleVisibilityCheck);
    _scrolling?.removeListener(_handleScrollingChanged);
    super.dispose();
  }
}
