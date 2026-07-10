import 'package:record/record.dart';

abstract class CallAudioPermissions {
  Future<bool> ensureMicrophonePermission();
}

abstract class DisposableCallAudioPermissions implements CallAudioPermissions {
  Future<void> dispose();
}

class RecordCallAudioPermissions implements DisposableCallAudioPermissions {
  RecordCallAudioPermissions({AudioRecorder? recorder})
    : _recorder = recorder ?? AudioRecorder();

  final AudioRecorder _recorder;

  @override
  Future<bool> ensureMicrophonePermission() {
    return _recorder.hasPermission();
  }

  @override
  Future<void> dispose() {
    return _recorder.dispose();
  }
}
