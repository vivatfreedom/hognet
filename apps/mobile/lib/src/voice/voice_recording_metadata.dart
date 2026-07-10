part of 'voice_recording_service.dart';

const _voiceMimeType = 'audio/mp4';
const _voiceWaveformSamples = 48;
const _voiceElapsedTick = Duration(milliseconds: 100);

class _BoundedVoiceWaveform {
  final List<int> _samples = [];

  void addDbfs(double value) {
    if (value.isNaN || value.isInfinite) {
      return;
    }
    final normalized = ((value + 60) / 60).clamp(0, 1).toDouble();
    _samples.add((normalized * 255).round().clamp(0, 255));
    if (_samples.length > _voiceWaveformSamples) {
      _samples.removeAt(0);
    }
  }

  List<int> snapshot() {
    return _normalizeVoiceWaveform(_samples);
  }
}

Future<RecordedVoiceMessage?> _buildRecordedVoiceMessage({
  required String path,
  String mimeType = _voiceMimeType,
  required int durationMillis,
  required List<int> waveform,
}) async {
  final file = File(path);
  if (!await file.exists()) {
    return null;
  }
  final sizeBytes = await file.length();
  if (sizeBytes <= 0) {
    return null;
  }
  if (durationMillis > maxVoiceDurationMillis) {
    return null;
  }

  return RecordedVoiceMessage(
    path: path,
    fileName: _fileName(path),
    mimeType: mimeType,
    sizeBytes: sizeBytes,
    durationMillis: math.max(0, durationMillis),
    waveform: _normalizeVoiceWaveform(waveform),
  );
}

String _voiceTempPath(Directory directory, {String extension = 'm4a'}) {
  final separator = directory.path.endsWith(Platform.pathSeparator)
      ? ''
      : Platform.pathSeparator;
  final timestamp = DateTime.now().microsecondsSinceEpoch;
  return '${directory.path}${separator}hognet-voice-$timestamp.$extension';
}

String _fileName(String path) => Uri.file(path).pathSegments.last;

List<int> _fallbackVoiceWaveform() => List<int>.unmodifiable(
  List<int>.generate(_voiceWaveformSamples, (index) => index.isEven ? 24 : 32),
);

List<int> _normalizeVoiceWaveform(List<int> samples) {
  if (samples.isEmpty) {
    return _fallbackVoiceWaveform();
  }
  if (samples.length == _voiceWaveformSamples) {
    return List<int>.unmodifiable(samples.map(_clampVoiceSample));
  }
  if (samples.length == 1) {
    final sample = _clampVoiceSample(samples.single);
    return List<int>.unmodifiable(
      List<int>.filled(_voiceWaveformSamples, sample),
    );
  }

  final lastSourceIndex = samples.length - 1;
  final lastTargetIndex = _voiceWaveformSamples - 1;
  return List<int>.unmodifiable(
    List<int>.generate(_voiceWaveformSamples, (index) {
      final sourceIndex = (index * lastSourceIndex / lastTargetIndex).round();
      return _clampVoiceSample(samples[sourceIndex]);
    }),
  );
}

int _clampVoiceSample(int sample) => sample.clamp(0, 255).toInt();

Future<void> _deleteFileIfPresent(String path) async {
  final file = File(path);
  if (await file.exists()) {
    await file.delete();
  }
}
