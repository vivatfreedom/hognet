import 'dart:io';

import 'package:downloadsfolder/downloadsfolder.dart' as downloads_folder;
import 'package:file_selector/file_selector.dart';
import 'package:path_provider/path_provider.dart';

abstract interface class FileDownloadService {
  bool get supportsShowInFolder;

  Future<String> defaultDownloadDirectory();

  Future<String?> chooseDownloadDirectory();

  Future<String?> saveFileAs({
    required String sourcePath,
    required String suggestedName,
    required String mimeType,
  });

  Future<void> showFileInFolder(String path);
}

abstract interface class DownloadFolderClient {
  Future<Directory> getDownloadDirectory();

  Future<bool?> copyFileIntoDownloadFolder(String filePath, String fileName);
}

abstract interface class FileDownloadProcessRunner {
  Future<ProcessResult> run(String executable, List<String> arguments);
}

class PackageDownloadFolderClient implements DownloadFolderClient {
  const PackageDownloadFolderClient();

  @override
  Future<Directory> getDownloadDirectory() =>
      downloads_folder.getDownloadDirectory();

  @override
  Future<bool?> copyFileIntoDownloadFolder(String filePath, String fileName) =>
      downloads_folder.copyFileIntoDownloadFolder(filePath, fileName);
}

class IoFileDownloadProcessRunner implements FileDownloadProcessRunner {
  const IoFileDownloadProcessRunner();

  @override
  Future<ProcessResult> run(String executable, List<String> arguments) {
    return Process.run(executable, arguments);
  }
}

abstract interface class FileDownloadHostPlatform {
  bool get isAndroid;

  bool get isLinux;

  bool get isMacOS;

  bool get isWindows;

  String get pathSeparator;
}

class IoFileDownloadHostPlatform implements FileDownloadHostPlatform {
  const IoFileDownloadHostPlatform();

  @override
  bool get isAndroid => Platform.isAndroid;

  @override
  bool get isLinux => Platform.isLinux;

  @override
  bool get isMacOS => Platform.isMacOS;

  @override
  bool get isWindows => Platform.isWindows;

  @override
  String get pathSeparator => Platform.pathSeparator;
}

class PathProviderFileDownloadService implements FileDownloadService {
  const PathProviderFileDownloadService({
    FileDownloadHostPlatform? platform,
    DownloadFolderClient? downloadFolderClient,
    FileDownloadProcessRunner? processRunner,
  }) : _platform = platform ?? const IoFileDownloadHostPlatform(),
       _downloadFolderClient =
           downloadFolderClient ?? const PackageDownloadFolderClient(),
       _processRunner = processRunner ?? const IoFileDownloadProcessRunner();

  final FileDownloadHostPlatform _platform;
  final DownloadFolderClient _downloadFolderClient;
  final FileDownloadProcessRunner _processRunner;

  @override
  bool get supportsShowInFolder =>
      _platform.isLinux || _platform.isMacOS || _platform.isWindows;

  @override
  Future<String> defaultDownloadDirectory() async {
    if (_platform.isLinux || _platform.isMacOS || _platform.isWindows) {
      final downloads = await getDownloadsDirectory();
      final base = downloads ?? await getApplicationDocumentsDirectory();

      return '${base.path}${_platform.pathSeparator}Hognet Desktop';
    }

    final directory = await getApplicationDocumentsDirectory();

    return '${directory.path}${_platform.pathSeparator}files';
  }

  @override
  Future<String?> chooseDownloadDirectory() async {
    if (_platform.isLinux || _platform.isMacOS || _platform.isWindows) {
      return getDirectoryPath();
    }

    return null;
  }

  @override
  Future<String?> saveFileAs({
    required String sourcePath,
    required String suggestedName,
    required String mimeType,
  }) async {
    if (_platform.isAndroid) {
      final copied = await _downloadFolderClient.copyFileIntoDownloadFolder(
        sourcePath,
        suggestedName,
      );
      if (copied != true) {
        throw StateError('failed to save file to Downloads');
      }

      final directory = await _downloadFolderClient.getDownloadDirectory();
      return '${directory.path}${_platform.pathSeparator}$suggestedName';
    }

    final targetPath = supportsShowInFolder
        ? await _chooseSavePath(
            suggestedName: suggestedName,
            mimeType: mimeType,
          )
        : await _downloadsSavePath(suggestedName);

    if (targetPath == null) {
      return null;
    }

    if (sourcePath == targetPath) {
      return targetPath;
    }

    await File(targetPath).parent.create(recursive: true);
    await File(sourcePath).copy(targetPath);

    return targetPath;
  }

  @override
  Future<void> showFileInFolder(String path) async {
    if (!supportsShowInFolder) {
      throw UnsupportedError('show in folder is not supported');
    }

    final result = await _showInFolder(path);
    if (result.exitCode == 0) {
      return;
    }

    final message = result.stderr.toString().trim().isNotEmpty
        ? result.stderr.toString().trim()
        : result.stdout.toString().trim();
    throw StateError(
      message.isEmpty ? 'failed to show file in folder' : message,
    );
  }

  Future<String?> _chooseSavePath({
    required String suggestedName,
    required String mimeType,
  }) async {
    final location = await getSaveLocation(
      suggestedName: suggestedName,
      acceptedTypeGroups: [
        XTypeGroup(label: 'File', mimeTypes: [mimeType]),
      ],
      confirmButtonText: 'Save',
      canCreateDirectories: true,
    );

    return location?.path;
  }

  Future<String> _downloadsSavePath(String suggestedName) async {
    Directory? base;
    try {
      base = await getDownloadsDirectory();
    } catch (_) {
      base = null;
    }
    base ??= await getApplicationDocumentsDirectory();
    final directory = Directory(
      '${base.path}${_platform.pathSeparator}Hognet Downloads',
    );
    await directory.create(recursive: true);

    return _uniquePath(directory, suggestedName);
  }

  Future<ProcessResult> _showInFolder(String path) {
    if (_platform.isMacOS) {
      return _processRunner.run('open', ['-R', path]);
    }

    if (_platform.isWindows) {
      return _processRunner.run('explorer.exe', ['/select,', path]);
    }

    if (_platform.isLinux) {
      return _showInFolderLinux(path);
    }

    return _processRunner.run('xdg-open', [File(path).parent.path]);
  }

  Future<ProcessResult> _showInFolderLinux(String path) async {
    final showItemsResult = await _tryRun(
      'dbus-send',
      _linuxShowItemsArguments(path),
    );
    if (showItemsResult?.exitCode == 0) {
      return showItemsResult!;
    }

    return _processRunner.run('xdg-open', [File(path).parent.path]);
  }

  Future<ProcessResult?> _tryRun(
    String executable,
    List<String> arguments,
  ) async {
    try {
      return await _processRunner.run(executable, arguments);
    } on ProcessException {
      return null;
    }
  }
}

List<String> _linuxShowItemsArguments(String path) {
  return [
    '--session',
    '--dest=org.freedesktop.FileManager1',
    '--type=method_call',
    '/org/freedesktop/FileManager1',
    'org.freedesktop.FileManager1.ShowItems',
    'array:string:${Uri.file(path)}',
    'string:',
  ];
}

String _uniquePath(Directory directory, String suggestedName) {
  final separator = Platform.pathSeparator;
  final firstPath = '${directory.path}$separator$suggestedName';
  if (!File(firstPath).existsSync()) {
    return firstPath;
  }

  final dotIndex = suggestedName.lastIndexOf('.');
  final stem = dotIndex <= 0
      ? suggestedName
      : suggestedName.substring(0, dotIndex);
  final extension = dotIndex <= 0 ? '' : suggestedName.substring(dotIndex);

  for (var index = 1; ; index += 1) {
    final path = '${directory.path}$separator$stem ($index)$extension';
    if (!File(path).existsSync()) {
      return path;
    }
  }
}
