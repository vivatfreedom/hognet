import 'dart:async';
import 'dart:io';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:camera/camera.dart' as camera;
import 'package:easy_video_editor/easy_video_editor.dart';
import 'package:flutter/material.dart';
import 'package:image/image.dart' as image;

import '../hognet_api.dart';

const minVideoNoteDurationMillis = 700;
const maxVideoNoteDurationMillis = 60 * 1000;
const maxVideoNoteTransferBytes = 32 * 1024 * 1024;
const videoNoteThumbnailDimension = 128;
const maxVideoNoteThumbnailBytes = 64 * 1024;
const videoNoteMimeType = 'video/mp4';
const videoNoteThumbnailJpegMimeType = 'image/jpeg';

const _videoNoteElapsedTick = Duration(milliseconds: 100);

class RecordedVideoNoteMessage {
  const RecordedVideoNoteMessage({
    required this.path,
    required this.fileName,
    required this.mimeType,
    required this.sizeBytes,
    required this.durationMillis,
    required this.width,
    required this.height,
    required this.thumbnailMimeType,
    required this.thumbnailBytes,
  });

  final String path;
  final String fileName;
  final String mimeType;
  final int sizeBytes;
  final int durationMillis;
  final int width;
  final int height;
  final String thumbnailMimeType;
  final Uint8List thumbnailBytes;

  FileTransferInput toFileTransferInput() {
    return FileTransferInput(
      path: path,
      fileName: fileName,
      mimeType: videoNoteMimeType,
      presentation: 'video_note',
      videoNote: VideoNoteMessageMetadata(
        durationMillis: durationMillis,
        width: width,
        height: height,
      ),
      videoNoteThumbnail: FileTransferThumbnailInput(
        mimeType: thumbnailMimeType,
        width: videoNoteThumbnailDimension,
        height: videoNoteThumbnailDimension,
        bytes: thumbnailBytes,
      ),
    );
  }
}

abstract class VideoNoteRecordingSession {
  Stream<int> get elapsedMillis;
  Future<RecordedVideoNoteMessage?> get finished;
  Widget get preview;
  double get previewAspectRatio;
  bool get canSwitchCamera;
  Future<void> switchCamera();
  Future<void> setScreenLightEnabled(bool enabled);
  Future<RecordedVideoNoteMessage?> stop();
  Future<void> cancel();
}

abstract class VideoNoteRecordingService {
  Future<bool> isAvailable();
  Future<VideoNoteRecordingSession> start();
}

abstract class VideoNoteTimer {
  void cancel();
}

typedef VideoNoteTimerFactory =
    VideoNoteTimer Function(Duration duration, void Function() callback);

class _DefaultVideoNoteTimer implements VideoNoteTimer {
  _DefaultVideoNoteTimer(Duration duration, void Function() callback)
    : _timer = Timer(duration, callback);

  final Timer _timer;

  @override
  void cancel() => _timer.cancel();
}

class AutoStoppingVideoNoteRecordingSession
    implements VideoNoteRecordingSession {
  AutoStoppingVideoNoteRecordingSession({
    required this.delegate,
    Duration maxDuration = const Duration(
      milliseconds: maxVideoNoteDurationMillis,
    ),
    VideoNoteTimerFactory? timerFactory,
  }) {
    final createTimer =
        timerFactory ??
        (duration, callback) => _DefaultVideoNoteTimer(duration, callback);
    _autoStopTimer = createTimer(maxDuration, () {
      unawaited(stop().catchError((_) => null));
    });
  }

  final VideoNoteRecordingSession delegate;
  final _finishedCompleter = Completer<RecordedVideoNoteMessage?>();
  late final VideoNoteTimer _autoStopTimer;

  Future<RecordedVideoNoteMessage?>? _stopFuture;
  bool _invalidated = false;

  @override
  Stream<int> get elapsedMillis => delegate.elapsedMillis;

  @override
  Future<RecordedVideoNoteMessage?> get finished => _finishedCompleter.future;

  @override
  Widget get preview => delegate.preview;

  @override
  double get previewAspectRatio => delegate.previewAspectRatio;

  @override
  bool get canSwitchCamera => delegate.canSwitchCamera;

  @override
  Future<void> switchCamera() => delegate.switchCamera();

  @override
  Future<void> setScreenLightEnabled(bool enabled) {
    return delegate.setScreenLightEnabled(enabled);
  }

  @override
  Future<RecordedVideoNoteMessage?> stop() {
    final existing = _stopFuture;
    if (existing != null) {
      return existing;
    }

    _autoStopTimer.cancel();
    final future = _stopAndComplete();
    _stopFuture = future;
    return future;
  }

  Future<RecordedVideoNoteMessage?> _stopAndComplete() async {
    try {
      final recorded = await delegate.stop();
      if (_invalidated) {
        if (recorded != null) {
          await deleteRecordedVideoNoteFile(recorded);
        }
        _completeFinished(null);
        return null;
      }
      _completeFinished(recorded);
      return recorded;
    } catch (error, stackTrace) {
      _completeFinishedError(error, stackTrace);
      Error.throwWithStackTrace(error, stackTrace);
    }
  }

  @override
  Future<void> cancel() async {
    _invalidated = true;
    _autoStopTimer.cancel();
    final stopFuture = _stopFuture;
    if (stopFuture != null) {
      try {
        await stopFuture;
      } finally {
        _completeFinished(null);
      }
      return;
    }

    try {
      await delegate.cancel();
    } finally {
      _completeFinished(null);
    }
  }

  void _completeFinished(RecordedVideoNoteMessage? recorded) {
    if (!_finishedCompleter.isCompleted) {
      _finishedCompleter.complete(recorded);
    }
  }

  void _completeFinishedError(Object error, StackTrace stackTrace) {
    if (!_finishedCompleter.isCompleted) {
      _finishedCompleter.completeError(error, stackTrace);
    }
  }
}

class VideoNotePreviewWidget extends StatelessWidget {
  const VideoNotePreviewWidget({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) => child;
}

class DisabledVideoNoteRecordingService implements VideoNoteRecordingService {
  const DisabledVideoNoteRecordingService();

  @override
  Future<bool> isAvailable() async => false;

  @override
  Future<VideoNoteRecordingSession> start() {
    throw StateError('video note recording is unavailable');
  }
}

class CameraVideoNoteRecordingService implements VideoNoteRecordingService {
  CameraVideoNoteRecordingService({
    required this.temporaryDirectory,
    VideoNoteCameraProvider? cameraProvider,
    VideoNoteRecordingNormalizer? normalizer,
  }) : _cameraProvider =
           cameraProvider ?? const DefaultVideoNoteCameraProvider(),
       _normalizer = normalizer ?? EasyVideoEditorVideoNoteNormalizer();

  final Directory temporaryDirectory;
  final VideoNoteCameraProvider _cameraProvider;
  final VideoNoteRecordingNormalizer _normalizer;

  @override
  Future<bool> isAvailable() async {
    try {
      final cameras = await _cameraProvider.availableCameras();
      return cameras.isNotEmpty;
    } catch (_) {
      return false;
    }
  }

  @override
  Future<VideoNoteRecordingSession> start() async {
    final cameras = await _cameraProvider.availableCameras();
    if (cameras.isEmpty) {
      throw StateError('video note recording is unavailable');
    }

    await temporaryDirectory.create(recursive: true);
    final camera = _preferredVideoNoteCamera(cameras);
    final controller = _cameraProvider.createController(camera);
    try {
      await controller.initialize();
      await controller.prepareForVideoRecording();
      await controller.startVideoRecording();
      final session = CameraVideoNoteRecordingSession(
        controller,
        cameras,
        temporaryDirectory,
        _normalizer,
      )..begin();
      return AutoStoppingVideoNoteRecordingSession(delegate: session);
    } catch (error, stackTrace) {
      await _disposeRecordingControllerIgnoringError(controller);
      Error.throwWithStackTrace(error, stackTrace);
    }
  }
}

abstract class VideoNoteCameraProvider {
  Future<List<camera.CameraDescription>> availableCameras();
  VideoNoteRecordingController createController(
    camera.CameraDescription camera,
  );
}

class DefaultVideoNoteCameraProvider implements VideoNoteCameraProvider {
  const DefaultVideoNoteCameraProvider();

  @override
  Future<List<camera.CameraDescription>> availableCameras() {
    return camera.availableCameras();
  }

  @override
  VideoNoteRecordingController createController(
    camera.CameraDescription description,
  ) {
    return CameraPackageVideoNoteRecordingController(
      camera.CameraController(
        description,
        camera.ResolutionPreset.medium,
        enableAudio: true,
        imageFormatGroup: camera.ImageFormatGroup.yuv420,
      ),
    );
  }
}

class VideoNoteRecordingFile {
  const VideoNoteRecordingFile({required this.path});

  final String path;
}

abstract class VideoNoteRecordingController {
  Widget get preview;
  double get previewAspectRatio;
  camera.CameraLensDirection get cameraLensDirection;
  bool get isRecordingVideo;
  Future<void> initialize();
  Future<void> prepareForVideoRecording();
  Future<void> startVideoRecording();
  Future<void> setDescription(camera.CameraDescription description);
  Future<VideoNoteRecordingFile> stopVideoRecording();
  Future<void> dispose();
}

class CameraPackageVideoNoteRecordingController
    implements VideoNoteRecordingController {
  CameraPackageVideoNoteRecordingController(this._controller);

  final camera.CameraController _controller;

  @override
  Widget get preview => camera.CameraPreview(_controller);

  @override
  double get previewAspectRatio {
    final ratio = _controller.value.aspectRatio;
    if (!ratio.isFinite || ratio <= 0) {
      return 1;
    }
    return ratio;
  }

  @override
  camera.CameraLensDirection get cameraLensDirection =>
      _controller.description.lensDirection;

  @override
  bool get isRecordingVideo => _controller.value.isRecordingVideo;

  @override
  Future<void> initialize() => _controller.initialize();

  @override
  Future<void> prepareForVideoRecording() {
    return _controller.prepareForVideoRecording();
  }

  @override
  Future<void> startVideoRecording() =>
      _controller.startVideoRecording(enablePersistentRecording: true);

  @override
  Future<void> setDescription(camera.CameraDescription description) {
    return _controller.setDescription(description);
  }

  @override
  Future<VideoNoteRecordingFile> stopVideoRecording() async {
    final file = await _controller.stopVideoRecording();
    return VideoNoteRecordingFile(path: file.path);
  }

  @override
  Future<void> dispose() => _controller.dispose();
}

class CameraVideoNoteRecordingSession implements VideoNoteRecordingSession {
  CameraVideoNoteRecordingSession(
    this._controller,
    List<camera.CameraDescription> cameras,
    this._temporaryDirectory,
    this._normalizer,
  ) : _cameras = List<camera.CameraDescription>.unmodifiable(cameras),
      super();

  final VideoNoteRecordingController _controller;
  final List<camera.CameraDescription> _cameras;
  final Directory _temporaryDirectory;
  final VideoNoteRecordingNormalizer _normalizer;
  final Stopwatch _stopwatch = Stopwatch();
  final _finishedCompleter = Completer<RecordedVideoNoteMessage?>();
  final StreamController<int> _elapsedMillisController =
      StreamController<int>.broadcast();
  late final bool _recordingStartedWithFrontCamera =
      _controller.cameraLensDirection == camera.CameraLensDirection.front;

  Timer? _elapsedTimer;
  Future<RecordedVideoNoteMessage?>? _stopFuture;
  bool _closed = false;
  bool _screenLightEnabled = false;

  void begin() {
    _stopwatch.start();
    _elapsedMillisController.add(0);
    _elapsedTimer = Timer.periodic(_videoNoteElapsedTick, (_) {
      if (_elapsedMillisController.isClosed) {
        return;
      }
      final elapsed = math.min(
        _stopwatch.elapsedMilliseconds,
        maxVideoNoteDurationMillis,
      );
      _elapsedMillisController.add(elapsed);
    });
  }

  @override
  Stream<int> get elapsedMillis => _elapsedMillisController.stream;

  @override
  Future<RecordedVideoNoteMessage?> get finished => _finishedCompleter.future;

  @override
  Widget get preview => VideoNotePreviewWidget(child: _controller.preview);

  @override
  double get previewAspectRatio => _controller.previewAspectRatio;

  @override
  bool get canSwitchCamera => _cameras.length > 1;

  @override
  Future<void> switchCamera() async {
    if (_closed || _cameras.length < 2) {
      return;
    }
    final currentIndex = _cameras.indexWhere(
      (description) =>
          description.lensDirection == _controller.cameraLensDirection,
    );
    final nextIndex = currentIndex < 0
        ? 0
        : (currentIndex + 1) % _cameras.length;
    try {
      await _controller.setDescription(_cameras[nextIndex]);
    } catch (_) {
      // Some platform/camera combinations cannot hot-switch while recording.
    }
  }

  @override
  Future<void> setScreenLightEnabled(bool enabled) async {
    _screenLightEnabled = enabled;
  }

  bool get screenLightEnabledForTest => _screenLightEnabled;

  @override
  Future<RecordedVideoNoteMessage?> stop() async {
    final existing = _stopFuture;
    if (existing != null) {
      return existing;
    }
    final future = _stopOnce();
    _stopFuture = future;
    return future;
  }

  Future<RecordedVideoNoteMessage?> _stopOnce() async {
    if (_closed) {
      _completeFinished(null);
      return null;
    }
    _closed = true;
    _stopElapsed();
    final durationMillis = math.min(
      _stopwatch.elapsedMilliseconds,
      maxVideoNoteDurationMillis,
    );
    VideoNoteRecordingFile recordedFile;
    try {
      recordedFile = await _controller.stopVideoRecording();
    } catch (error, stackTrace) {
      await _disposeRecordingControllerIgnoringError(_controller);
      await _closeElapsedControllerIgnoringError();
      _completeFinishedError(error, stackTrace);
      Error.throwWithStackTrace(error, stackTrace);
    }
    await _disposeRecordingControllerIgnoringError(_controller);

    final recordedPath = recordedFile.path;
    try {
      if (durationMillis < minVideoNoteDurationMillis) {
        _completeFinished(null);
        return null;
      }
      final normalized = await _normalizer.normalize(
        sourcePath: recordedPath,
        outputPath: _videoNoteTempPath(_temporaryDirectory),
        durationMillis: durationMillis,
        mirrorHorizontally: _recordingStartedWithFrontCamera,
      );
      if (normalized == null) {
        _completeFinished(null);
        return null;
      }
      if (normalized.sizeBytes > maxVideoNoteTransferBytes) {
        await _deleteFileIfPresent(normalized.path);
        _completeFinished(null);
        return null;
      }
      _completeFinished(normalized);
      return normalized;
    } catch (error, stackTrace) {
      _completeFinishedError(error, stackTrace);
      Error.throwWithStackTrace(error, stackTrace);
    } finally {
      await _deleteFileIfPresent(recordedPath);
      await _closeElapsedControllerIgnoringError();
    }
  }

  @override
  Future<void> cancel() async {
    if (_closed) {
      return;
    }
    _closed = true;
    _stopElapsed();
    try {
      if (_controller.isRecordingVideo) {
        final file = await _controller.stopVideoRecording();
        await _deleteFileIfPresent(file.path);
      }
    } finally {
      await _disposeRecordingControllerIgnoringError(_controller);
      await _closeElapsedControllerIgnoringError();
      _completeFinished(null);
    }
  }

  void _stopElapsed() {
    _elapsedTimer?.cancel();
    _elapsedTimer = null;
    _stopwatch.stop();
  }

  Future<void> _closeElapsedControllerIgnoringError() async {
    try {
      await _elapsedMillisController.close();
    } catch (_) {}
  }

  void _completeFinished(RecordedVideoNoteMessage? recorded) {
    if (!_finishedCompleter.isCompleted) {
      _finishedCompleter.complete(recorded);
    }
  }

  void _completeFinishedError(Object error, StackTrace stackTrace) {
    if (!_finishedCompleter.isCompleted) {
      _finishedCompleter.completeError(error, stackTrace);
    }
  }
}

abstract class VideoNoteRecordingNormalizer {
  Future<RecordedVideoNoteMessage?> normalize({
    required String sourcePath,
    required String outputPath,
    required int durationMillis,
    required bool mirrorHorizontally,
  });
}

class EasyVideoEditorVideoNoteNormalizer
    implements VideoNoteRecordingNormalizer {
  @override
  Future<RecordedVideoNoteMessage?> normalize({
    required String sourcePath,
    required String outputPath,
    required int durationMillis,
    required bool mirrorHorizontally,
  }) async {
    String? normalizedPath;
    try {
      final builder = VideoEditorBuilder(videoPath: sourcePath);
      if (mirrorHorizontally) {
        builder.flip(flipDirection: FlipDirection.horizontal);
      }
      if (!_isMp4Path(sourcePath)) {
        builder.crop(aspectRatio: VideoAspectRatio.ratio1x1);
      }
      normalizedPath = await builder.export(outputPath: outputPath);
      if (normalizedPath == null) {
        return null;
      }

      final metadata = await VideoEditorBuilder(
        videoPath: normalizedPath,
      ).getVideoMetadata();
      final width = normalizedVideoNoteSquareDimensionForMetadata(
        metadata.width,
        metadata.height,
      );
      final height = width;
      if (width <= 0) {
        await _deleteFileIfPresent(normalizedPath);
        return null;
      }

      final thumbnailBytes = await _generateBoundedThumbnailBytes(
        normalizedPath,
      );
      if (thumbnailBytes == null ||
          thumbnailBytes.isEmpty ||
          thumbnailBytes.length > maxVideoNoteThumbnailBytes) {
        await _deleteFileIfPresent(normalizedPath);
        return null;
      }

      final file = File(normalizedPath);
      final sizeBytes = await file.length();
      if (sizeBytes <= 0) {
        await _deleteFileIfPresent(normalizedPath);
        return null;
      }

      return RecordedVideoNoteMessage(
        path: normalizedPath,
        fileName: _fileName(normalizedPath),
        mimeType: videoNoteMimeType,
        sizeBytes: sizeBytes,
        durationMillis: durationMillis,
        width: width,
        height: height,
        thumbnailMimeType: videoNoteThumbnailJpegMimeType,
        thumbnailBytes: thumbnailBytes,
      );
    } catch (error, stackTrace) {
      if (normalizedPath != null) {
        await _deleteFileIfPresent(normalizedPath);
      }
      Error.throwWithStackTrace(error, stackTrace);
    }
  }

  Future<Uint8List?> _generateBoundedThumbnailBytes(String videoPath) async {
    final frame = await VideoEditorBuilder(
      videoPath: videoPath,
    ).getFrame(positionMs: 0, exactFrame: true);
    if (frame == null) {
      return null;
    }
    for (final quality in [85, 70, 55, 40, 25]) {
      final bytes = _encodeSquareVideoNoteThumbnail(frame, quality: quality);
      if (bytes.isNotEmpty && bytes.length <= maxVideoNoteThumbnailBytes) {
        return bytes;
      }
    }
    return null;
  }
}

camera.CameraDescription _preferredVideoNoteCamera(
  List<camera.CameraDescription> cameras,
) {
  for (final description in cameras) {
    if (description.lensDirection == camera.CameraLensDirection.front) {
      return description;
    }
  }
  return cameras.first;
}

@visibleForTesting
int normalizedVideoNoteSquareDimensionForMetadata(int width, int height) {
  if (width <= 0 || height <= 0) {
    return 0;
  }
  return math.min(width, height);
}

@visibleForTesting
Uint8List encodeSquareVideoNoteThumbnailForTest(
  VideoFrame frame, {
  int quality = 85,
}) {
  return _encodeSquareVideoNoteThumbnail(frame, quality: quality);
}

Uint8List _encodeSquareVideoNoteThumbnail(
  VideoFrame frame, {
  int quality = 85,
}) {
  if (frame.width <= 0 ||
      frame.height <= 0 ||
      frame.bytes.length < frame.width * frame.height * 4) {
    return Uint8List(0);
  }

  final source = image.Image.fromBytes(
    width: frame.width,
    height: frame.height,
    bytes: frame.bytes.buffer,
    bytesOffset: frame.bytes.offsetInBytes,
    numChannels: 4,
    order: image.ChannelOrder.rgba,
  );
  final side = math.min(source.width, source.height);
  final cropped = image.copyCrop(
    source,
    x: (source.width - side) ~/ 2,
    y: (source.height - side) ~/ 2,
    width: side,
    height: side,
  );
  final resized = image.copyResize(
    cropped,
    width: videoNoteThumbnailDimension,
    height: videoNoteThumbnailDimension,
    interpolation: image.Interpolation.linear,
  );
  return Uint8List.fromList(
    image.encodeJpg(resized, quality: quality.clamp(0, 100)),
  );
}

String _videoNoteTempPath(Directory directory) {
  final separator = directory.path.endsWith(Platform.pathSeparator)
      ? ''
      : Platform.pathSeparator;
  final timestamp = DateTime.now().microsecondsSinceEpoch;
  return '${directory.path}${separator}hognet-video-note-$timestamp.mp4';
}

String _fileName(String path) => Uri.file(path).pathSegments.last;

bool _isMp4Path(String path) => path.toLowerCase().endsWith('.mp4');

Future<void> _deleteFileIfPresent(String path) async {
  final file = File(path);
  if (await file.exists()) {
    await file.delete();
  }
}

Future<void> deleteRecordedVideoNoteFile(
  RecordedVideoNoteMessage recorded,
) async {
  await _deleteFileIfPresent(recorded.path);
}

Future<T?> transferRecordedVideoNoteOwnership<T>({
  required RecordedVideoNoteMessage recorded,
  required Future<T?> Function() transfer,
}) async {
  var ownershipTransferred = false;
  try {
    final result = await transfer();
    ownershipTransferred = result != null;
    return result;
  } finally {
    if (!ownershipTransferred) {
      await deleteRecordedVideoNoteFile(recorded);
    }
  }
}

Future<void> _disposeRecordingControllerIgnoringError(
  VideoNoteRecordingController controller,
) async {
  try {
    await controller.dispose();
  } catch (_) {}
}
