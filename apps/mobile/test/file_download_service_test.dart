import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/file_download_service.dart';

void main() {
  test(
    'Android saveFileAs uses downloadsfolder instead of app storage',
    () async {
      final client = _FakeDownloadFolderClient(
        directory: Directory('/storage/emulated/0/Download'),
      );
      final service = PathProviderFileDownloadService(
        platform: const _FakeFileDownloadHostPlatform(android: true),
        downloadFolderClient: client,
      );

      final savedPath = await service.saveFileAs(
        sourcePath: '/data/user/0/hognet/photo.jpg',
        suggestedName: 'photo.jpg',
        mimeType: 'image/jpeg',
      );

      expect(savedPath, '/storage/emulated/0/Download/photo.jpg');
      expect(client.copiedFilePath, '/data/user/0/hognet/photo.jpg');
      expect(client.copiedFileName, 'photo.jpg');
    },
  );

  test(
    'Linux showFileInFolder asks the file manager to select the file',
    () async {
      final runner = _FakeFileDownloadProcessRunner();
      final service = PathProviderFileDownloadService(
        platform: const _FakeFileDownloadHostPlatform(linux: true),
        processRunner: runner,
      );

      await service.showFileInFolder('/home/alice/Downloads/photo 1.jpg');

      expect(runner.commands, [
        _ProcessCommand('dbus-send', [
          '--session',
          '--dest=org.freedesktop.FileManager1',
          '--type=method_call',
          '/org/freedesktop/FileManager1',
          'org.freedesktop.FileManager1.ShowItems',
          'array:string:file:///home/alice/Downloads/photo%201.jpg',
          'string:',
        ]),
      ]);
    },
  );

  test(
    'Linux showFileInFolder falls back to opening the parent folder',
    () async {
      final runner = _FakeFileDownloadProcessRunner(
        results: [
          ProcessResult(1, 1, '', 'dbus unavailable'),
          ProcessResult(2, 0, '', ''),
        ],
      );
      final service = PathProviderFileDownloadService(
        platform: const _FakeFileDownloadHostPlatform(linux: true),
        processRunner: runner,
      );

      await service.showFileInFolder('/home/alice/Downloads/photo.jpg');

      expect(runner.commands, [
        _ProcessCommand('dbus-send', [
          '--session',
          '--dest=org.freedesktop.FileManager1',
          '--type=method_call',
          '/org/freedesktop/FileManager1',
          'org.freedesktop.FileManager1.ShowItems',
          'array:string:file:///home/alice/Downloads/photo.jpg',
          'string:',
        ]),
        _ProcessCommand('xdg-open', ['/home/alice/Downloads']),
      ]);
    },
  );

  test(
    'Windows showFileInFolder passes selector and path as separate arguments',
    () async {
      final runner = _FakeFileDownloadProcessRunner();
      final service = PathProviderFileDownloadService(
        platform: const _FakeFileDownloadHostPlatform(
          windows: true,
          pathSeparator: r'\',
        ),
        processRunner: runner,
      );

      await service.showFileInFolder(r'C:\Users\Alice\Downloads\photo 1.jpg');

      expect(runner.commands, [
        _ProcessCommand('explorer.exe', [
          '/select,',
          r'C:\Users\Alice\Downloads\photo 1.jpg',
        ]),
      ]);
    },
  );
}

class _FakeDownloadFolderClient implements DownloadFolderClient {
  _FakeDownloadFolderClient({required this.directory});

  final Directory directory;
  String? copiedFilePath;
  String? copiedFileName;

  @override
  Future<bool?> copyFileIntoDownloadFolder(
    String filePath,
    String fileName,
  ) async {
    copiedFilePath = filePath;
    copiedFileName = fileName;

    return true;
  }

  @override
  Future<Directory> getDownloadDirectory() async => directory;
}

class _FakeFileDownloadHostPlatform implements FileDownloadHostPlatform {
  const _FakeFileDownloadHostPlatform({
    this.android = false,
    this.linux = false,
    this.windows = false,
    this.pathSeparator = '/',
  });

  final bool android;
  final bool linux;
  final bool windows;

  @override
  final String pathSeparator;

  @override
  bool get isAndroid => android;

  @override
  bool get isLinux => linux;

  @override
  bool get isMacOS => false;

  @override
  bool get isWindows => windows;
}

class _FakeFileDownloadProcessRunner implements FileDownloadProcessRunner {
  _FakeFileDownloadProcessRunner({List<ProcessResult>? results})
    : _results = List.of(results ?? [ProcessResult(0, 0, '', '')]);

  final List<ProcessResult> _results;
  final List<_ProcessCommand> commands = [];

  @override
  Future<ProcessResult> run(String executable, List<String> arguments) async {
    commands.add(_ProcessCommand(executable, arguments));

    return _results.isEmpty
        ? ProcessResult(commands.length, 0, '', '')
        : _results.removeAt(0);
  }
}

class _ProcessCommand {
  const _ProcessCommand(this.executable, this.arguments);

  final String executable;
  final List<String> arguments;

  @override
  bool operator ==(Object other) {
    return other is _ProcessCommand &&
        other.executable == executable &&
        _sameArguments(other.arguments, arguments);
  }

  @override
  int get hashCode => Object.hash(executable, Object.hashAll(arguments));

  @override
  String toString() => '$executable ${arguments.join(' ')}';
}

bool _sameArguments(List<String> left, List<String> right) {
  if (left.length != right.length) {
    return false;
  }

  for (var index = 0; index < left.length; index += 1) {
    if (left[index] != right[index]) {
      return false;
    }
  }

  return true;
}
