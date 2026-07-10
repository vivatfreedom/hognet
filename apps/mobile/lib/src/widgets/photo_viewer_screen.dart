import 'dart:async';
import 'dart:io';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../hognet_api.dart';

class PhotoViewerScreen extends StatefulWidget {
  const PhotoViewerScreen({
    super.key,
    required this.files,
    required this.initialIndex,
  });

  final List<FileItemSummary> files;
  final int initialIndex;

  @override
  State<PhotoViewerScreen> createState() => _PhotoViewerScreenState();
}

class _PhotoViewerScreenState extends State<PhotoViewerScreen> {
  static const double _minScale = 0.8;
  static const double _maxScale = 4;
  static final SystemUiOverlayStyle _visibleHeaderOverlayStyle =
      SystemUiOverlayStyle.light.copyWith(
        statusBarColor: Colors.transparent,
        statusBarBrightness: Brightness.dark,
        statusBarIconBrightness: Brightness.light,
        systemStatusBarContrastEnforced: false,
      );

  late final PageController _pageController;
  late final FocusNode _focusNode;
  late final TransformationController _transformationController;
  late int _currentIndex;
  Offset? _doubleTapLocalPosition;
  bool _headerVisible = true;
  bool _isZoomed = false;
  final Map<int, Offset> _activePhotoPointers = <int, Offset>{};
  int? _dismissDragPointer;
  Offset? _dismissDragStartPosition;
  double _verticalDragOffset = 0;
  double? _rawPinchStartDistance;
  double? _rawPinchStartScale;

  @override
  void initState() {
    super.initState();
    _currentIndex = widget.initialIndex.clamp(0, widget.files.length - 1);
    _pageController = PageController(initialPage: _currentIndex);
    _focusNode = FocusNode(debugLabel: 'PhotoViewer');
    _transformationController = TransformationController();
    _transformationController.addListener(_handleTransformationChanged);
  }

  @override
  void dispose() {
    if (!_headerVisible) {
      unawaited(SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge));
    }
    _transformationController.removeListener(_handleTransformationChanged);
    _transformationController.dispose();
    _focusNode.dispose();
    _pageController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final currentFile = widget.files[_currentIndex];

    return AnnotatedRegion<SystemUiOverlayStyle>(
      value: _visibleHeaderOverlayStyle,
      child: Scaffold(
        key: const Key('photo-viewer'),
        backgroundColor: Colors.black,
        body: KeyboardListener(
          focusNode: _focusNode,
          autofocus: true,
          onKeyEvent: _handleKeyEvent,
          child: Listener(
            onPointerSignal: _handlePointerSignal,
            child: Stack(
              children: [
                PageView.builder(
                  key: const Key('photo-viewer-page-view'),
                  controller: _pageController,
                  physics: _isZoomed
                      ? const NeverScrollableScrollPhysics()
                      : null,
                  itemCount: widget.files.length,
                  onPageChanged: (index) {
                    _resetPointerTracking();
                    _transformationController.value = Matrix4.identity();
                    setState(() => _currentIndex = index);
                  },
                  itemBuilder: (context, index) {
                    final file = widget.files[index];

                    return _DismissGestureLayer(
                      onBackdropTap: _dismiss,
                      child: Listener(
                        behavior: HitTestBehavior.opaque,
                        onPointerDown: _handlePhotoPointerDown,
                        onPointerMove: _handlePhotoPointerMove,
                        onPointerUp: _handlePhotoPointerUp,
                        onPointerCancel: _handlePhotoPointerCancel,
                        child: InteractiveViewer(
                          transformationController: _transformationController,
                          minScale: _minScale,
                          maxScale: _maxScale,
                          scaleEnabled: false,
                          scaleFactor: double.infinity,
                          child: Center(
                            child: _PhotoContent(
                              file: file,
                              onTap: _toggleHeader,
                              onDoubleTapDown: _handlePhotoDoubleTapDown,
                              onDoubleTap: _handlePhotoDoubleTap,
                            ),
                          ),
                        ),
                      ),
                    );
                  },
                ),
                if (_headerVisible)
                  Positioned(
                    left: 0,
                    right: 0,
                    top: 0,
                    child: DecoratedBox(
                      decoration: BoxDecoration(
                        color: Colors.black.withValues(alpha: 0.58),
                      ),
                      child: SafeArea(
                        bottom: false,
                        child: SizedBox(
                          height: 56,
                          child: Row(
                            children: [
                              IconButton(
                                key: const Key('photo-viewer-close'),
                                onPressed: _dismiss,
                                color: Colors.white,
                                icon: const Icon(Icons.close),
                              ),
                              Expanded(
                                child: Text(
                                  currentFile.fileName,
                                  key: const Key('photo-viewer-title'),
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: Theme.of(context).textTheme.titleMedium
                                      ?.copyWith(
                                        color: Colors.white,
                                        fontWeight: FontWeight.w700,
                                      ),
                                ),
                              ),
                              Padding(
                                padding: const EdgeInsetsDirectional.only(
                                  start: 12,
                                  end: 16,
                                ),
                                child: Text(
                                  '${_currentIndex + 1} / ${widget.files.length}',
                                  key: const Key('photo-viewer-counter'),
                                  style: Theme.of(context).textTheme.bodyMedium
                                      ?.copyWith(color: Colors.white70),
                                ),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  void _handleKeyEvent(KeyEvent event) {
    if (event is KeyDownEvent &&
        event.logicalKey == LogicalKeyboardKey.escape) {
      _dismiss();
    }
  }

  void _handlePointerSignal(PointerSignalEvent event) {
    if (event is! PointerScrollEvent) {
      return;
    }

    if (HardwareKeyboard.instance.isControlPressed) {
      _zoomWithWheel(event);
      return;
    }

    final delta = event.scrollDelta.dx.abs() > event.scrollDelta.dy.abs()
        ? event.scrollDelta.dx
        : event.scrollDelta.dy;
    if (delta == 0) {
      return;
    }

    _goTo(_currentIndex + (delta > 0 ? 1 : -1));
  }

  void _zoomWithWheel(PointerScrollEvent event) {
    final verticalDelta = event.scrollDelta.dy;
    if (verticalDelta == 0) {
      return;
    }

    final matrix = _transformationController.value;
    final currentScale = matrix.getMaxScaleOnAxis();
    final scaleChange = math.exp(
      -verticalDelta / kDefaultMouseScrollToScaleFactor,
    );
    final totalScale = (currentScale * scaleChange)
        .clamp(_minScale, _maxScale)
        .toDouble();
    final clampedScaleChange = totalScale / currentScale;
    if (clampedScaleChange == 1) {
      return;
    }

    _zoomToScaleAt(event.localPosition, totalScale);
  }

  void _zoomToScaleAt(Offset localPosition, double targetScale) {
    final focalPointScene = _transformationController.toScene(localPosition);
    final matrix = _transformationController.value;
    final currentScale = matrix.getMaxScaleOnAxis();
    final totalScale = targetScale.clamp(_minScale, _maxScale).toDouble();
    final clampedScaleChange = totalScale / currentScale;
    if (clampedScaleChange == 1) {
      return;
    }

    final scaledMatrix = matrix.clone()
      ..scaleByDouble(
        clampedScaleChange,
        clampedScaleChange,
        clampedScaleChange,
        1,
      );
    _transformationController.value = scaledMatrix;

    final focalPointSceneScaled = _transformationController.toScene(
      localPosition,
    );
    final focalPointCorrection = focalPointSceneScaled - focalPointScene;
    _transformationController.value = scaledMatrix.clone()
      ..translateByDouble(
        focalPointCorrection.dx,
        focalPointCorrection.dy,
        0,
        1,
      );
  }

  void _goTo(int index) {
    if (index < 0 || index >= widget.files.length || index == _currentIndex) {
      return;
    }

    _pageController.animateToPage(
      index,
      duration: const Duration(milliseconds: 180),
      curve: Curves.easeOutCubic,
    );
  }

  void _handleTransformationChanged() {
    final isZoomed = _transformationController.value.getMaxScaleOnAxis() > 1.01;
    if (_isZoomed == isZoomed || !mounted) {
      return;
    }

    setState(() => _isZoomed = isZoomed);
  }

  void _toggleHeader() {
    final nextHeaderVisible = !_headerVisible;
    setState(() => _headerVisible = nextHeaderVisible);
    unawaited(
      SystemChrome.setEnabledSystemUIMode(
        nextHeaderVisible
            ? SystemUiMode.edgeToEdge
            : SystemUiMode.immersiveSticky,
      ),
    );
  }

  void _handlePhotoDoubleTapDown(TapDownDetails details) {
    final renderObject = context.findRenderObject();
    if (renderObject is! RenderBox) {
      _doubleTapLocalPosition = null;
      return;
    }

    _doubleTapLocalPosition = renderObject.globalToLocal(
      details.globalPosition,
    );
  }

  void _handlePhotoDoubleTap() {
    final scale = _transformationController.value.getMaxScaleOnAxis();
    if (scale > 1.01) {
      _transformationController.value = Matrix4.identity();
      return;
    }

    final renderObject = context.findRenderObject();
    final localPosition = _doubleTapLocalPosition;
    if (localPosition != null) {
      _zoomToScaleAt(localPosition, 2);
      return;
    }

    if (renderObject is RenderBox) {
      _zoomToScaleAt(renderObject.size.center(Offset.zero), 2);
    }
  }

  void _handlePhotoPointerDown(PointerDownEvent event) {
    _activePhotoPointers[event.pointer] = event.position;

    if (_activePhotoPointers.length == 1 && !_isZoomed) {
      _dismissDragPointer = event.pointer;
      _dismissDragStartPosition = event.position;
      _verticalDragOffset = 0;
      return;
    }

    _resetDismissDrag();
    if (_activePhotoPointers.length == 2) {
      _startRawPinchZoom();
    }
  }

  void _handlePhotoPointerMove(PointerMoveEvent event) {
    if (!_activePhotoPointers.containsKey(event.pointer)) {
      return;
    }

    _activePhotoPointers[event.pointer] = event.position;

    if (_activePhotoPointers.length == 2) {
      _resetDismissDrag();
      _updateRawPinchZoom();
      return;
    }

    if (_activePhotoPointers.length > 2) {
      _resetDismissDrag();
      _resetRawPinchZoom();
      return;
    }

    final dragStartPosition = _dismissDragStartPosition;
    if (_dismissDragPointer == event.pointer &&
        dragStartPosition != null &&
        !_isZoomed) {
      _verticalDragOffset = event.position.dy - dragStartPosition.dy;
    }
  }

  void _handlePhotoPointerUp(PointerUpEvent event) {
    final shouldDismiss =
        _dismissDragPointer == event.pointer &&
        _activePhotoPointers.length == 1 &&
        !_isZoomed &&
        _verticalDragOffset > 120;

    _activePhotoPointers.remove(event.pointer);
    if (_activePhotoPointers.length < 2) {
      _resetRawPinchZoom();
      _snapUnderscaledImageBack();
    }
    if (_dismissDragPointer == event.pointer) {
      _resetDismissDrag();
    }

    if (shouldDismiss) {
      _dismiss();
    }
  }

  void _handlePhotoPointerCancel(PointerCancelEvent event) {
    _activePhotoPointers.remove(event.pointer);
    if (_activePhotoPointers.length < 2) {
      _resetRawPinchZoom();
      _snapUnderscaledImageBack();
    }
    if (_dismissDragPointer == event.pointer) {
      _resetDismissDrag();
    }
  }

  void _startRawPinchZoom() {
    final positions = _activePhotoPointers.values.toList(growable: false);
    if (positions.length != 2) {
      _resetRawPinchZoom();
      return;
    }

    final first = _viewerLocalPosition(positions[0]);
    final second = _viewerLocalPosition(positions[1]);
    final distance = (first - second).distance;
    if (distance == 0) {
      _resetRawPinchZoom();
      return;
    }

    _rawPinchStartDistance = distance;
    _rawPinchStartScale = _transformationController.value.getMaxScaleOnAxis();
  }

  void _updateRawPinchZoom() {
    final startDistance = _rawPinchStartDistance;
    final startScale = _rawPinchStartScale;
    if (startDistance == null || startScale == null || startDistance == 0) {
      _startRawPinchZoom();
      return;
    }

    final positions = _activePhotoPointers.values.toList(growable: false);
    if (positions.length != 2) {
      _resetRawPinchZoom();
      return;
    }

    final first = _viewerLocalPosition(positions[0]);
    final second = _viewerLocalPosition(positions[1]);
    final distance = (first - second).distance;
    if (distance == 0) {
      return;
    }

    _zoomToScaleAt(
      Offset.lerp(first, second, 0.5)!,
      startScale * distance / startDistance,
    );
  }

  Offset _viewerLocalPosition(Offset globalPosition) {
    final renderObject = context.findRenderObject();
    if (renderObject is! RenderBox) {
      return globalPosition;
    }

    return renderObject.globalToLocal(globalPosition);
  }

  void _resetPointerTracking() {
    _activePhotoPointers.clear();
    _resetDismissDrag();
    _resetRawPinchZoom();
  }

  void _resetDismissDrag() {
    _dismissDragPointer = null;
    _dismissDragStartPosition = null;
    _verticalDragOffset = 0;
  }

  void _resetRawPinchZoom() {
    _rawPinchStartDistance = null;
    _rawPinchStartScale = null;
  }

  void _snapUnderscaledImageBack() {
    if (_transformationController.value.getMaxScaleOnAxis() >= 1) {
      return;
    }

    _transformationController.value = Matrix4.identity();
  }

  void _dismiss() {
    if (!mounted) {
      return;
    }

    Navigator.of(context).maybePop();
  }
}

class _DismissGestureLayer extends StatelessWidget {
  const _DismissGestureLayer({
    required this.child,
    required this.onBackdropTap,
  });

  final Widget child;
  final VoidCallback onBackdropTap;

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: onBackdropTap,
      child: child,
    );
  }
}

class _PhotoContent extends StatefulWidget {
  const _PhotoContent({
    required this.file,
    required this.onTap,
    required this.onDoubleTapDown,
    required this.onDoubleTap,
  });

  final FileItemSummary file;
  final VoidCallback onTap;
  final GestureTapDownCallback onDoubleTapDown;
  final VoidCallback onDoubleTap;

  @override
  State<_PhotoContent> createState() => _PhotoContentState();
}

class _PhotoContentState extends State<_PhotoContent> {
  ImageStream? _imageStream;
  ImageStreamListener? _imageListener;
  double? _aspectRatio;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _resolveImage();
  }

  @override
  void didUpdateWidget(_PhotoContent oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.file.localPath != widget.file.localPath) {
      _aspectRatio = null;
      _resolveImage();
    }
  }

  @override
  void dispose() {
    _removeImageListener();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final localPath = widget.file.localPath;

    return LayoutBuilder(
      builder: (context, constraints) {
        final maxWidth = constraints.maxWidth.isFinite
            ? constraints.maxWidth
            : MediaQuery.sizeOf(context).width;
        final maxHeight = constraints.maxHeight.isFinite
            ? constraints.maxHeight
            : MediaQuery.sizeOf(context).height;
        final aspectRatio = _aspectRatio ?? 1;
        final viewportRatio = maxWidth / maxHeight;
        final width = viewportRatio > aspectRatio
            ? maxHeight * aspectRatio
            : maxWidth;
        final height = viewportRatio > aspectRatio
            ? maxHeight
            : maxWidth / aspectRatio;

        return SizedBox(
          width: width,
          height: height,
          child: _ImageGestureShield(
            onTap: widget.onTap,
            onDoubleTapDown: widget.onDoubleTapDown,
            onDoubleTap: widget.onDoubleTap,
            child: localPath == null
                ? const Icon(
                    Icons.broken_image_outlined,
                    color: Colors.white70,
                    size: 64,
                  )
                : Image.file(
                    File(localPath),
                    key: Key('photo-viewer-image-${widget.file.fileId}'),
                    fit: BoxFit.contain,
                    errorBuilder: (context, error, stackTrace) => const Icon(
                      Icons.broken_image_outlined,
                      color: Colors.white70,
                      size: 64,
                    ),
                  ),
          ),
        );
      },
    );
  }

  void _resolveImage() {
    final localPath = widget.file.localPath;
    if (localPath == null || localPath.isEmpty) {
      _removeImageListener();
      return;
    }

    final provider = FileImage(File(localPath));
    final stream = provider.resolve(createLocalImageConfiguration(context));
    if (_imageStream?.key == stream.key) {
      return;
    }

    _removeImageListener();
    final listener = ImageStreamListener((imageInfo, synchronousCall) {
      final image = imageInfo.image;
      if (!mounted || image.height == 0) {
        return;
      }

      setState(() => _aspectRatio = image.width / image.height);
    });
    _imageStream = stream;
    _imageListener = listener;
    stream.addListener(listener);
  }

  void _removeImageListener() {
    final listener = _imageListener;
    if (listener != null) {
      _imageStream?.removeListener(listener);
    }
    _imageStream = null;
    _imageListener = null;
  }
}

class _ImageGestureShield extends StatelessWidget {
  const _ImageGestureShield({
    required this.child,
    required this.onTap,
    required this.onDoubleTapDown,
    required this.onDoubleTap,
  });

  final Widget child;
  final VoidCallback onTap;
  final GestureTapDownCallback onDoubleTapDown;
  final VoidCallback onDoubleTap;

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      behavior: HitTestBehavior.deferToChild,
      onTap: onTap,
      onDoubleTapDown: onDoubleTapDown,
      onDoubleTap: onDoubleTap,
      child: child,
    );
  }
}
