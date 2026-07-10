import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:file_selector/file_selector.dart';
import 'package:path_provider/path_provider.dart';
import 'package:share_plus/share_plus.dart' as share_plus;

abstract class IdentityFileService {
  Future<String?> openIdentityBundle();

  Future<List<int>?> openBackupBytes();

  Future<String?> saveIdentityBundle({
    required String suggestedName,
    required String bundleJson,
  });

  Future<String?> saveBackupBytes({
    required String suggestedName,
    required List<int> bytes,
  });
}

class FileSelectorIdentityFileService implements IdentityFileService {
  const FileSelectorIdentityFileService();

  static const List<XTypeGroup> _typeGroups = [
    XTypeGroup(
      label: 'HOGNET profile backup',
      extensions: ['json', 'hognet'],
      mimeTypes: ['application/json'],
    ),
  ];
  static const List<XTypeGroup> _backupTypeGroups = [
    XTypeGroup(
      label: 'HOGNET full backup',
      extensions: ['hognet-backup'],
      mimeTypes: ['application/octet-stream'],
    ),
  ];

  @override
  Future<String?> openIdentityBundle() async {
    final file = await openFile(
      acceptedTypeGroups: _typeGroups,
      confirmButtonText: 'Import',
    );

    return file?.readAsString();
  }

  @override
  Future<List<int>?> openBackupBytes() async {
    final file = await openFile(
      acceptedTypeGroups: _backupTypeGroups,
      confirmButtonText: 'Import',
    );

    return file?.readAsBytes();
  }

  @override
  Future<String?> saveIdentityBundle({
    required String suggestedName,
    required String bundleJson,
  }) async {
    final FileSaveLocation? location;

    try {
      location = await getSaveLocation(
        acceptedTypeGroups: _typeGroups,
        suggestedName: suggestedName,
        confirmButtonText: 'Save',
        canCreateDirectories: true,
      );
    } on UnimplementedError {
      return _shareIdentityBundle(
        suggestedName: suggestedName,
        bundleJson: bundleJson,
      );
    }

    if (location == null) {
      return null;
    }

    final file = XFile.fromData(
      utf8.encode(bundleJson),
      name: suggestedName,
      mimeType: 'application/json',
    );
    await file.saveTo(location.path);

    return location.path;
  }

  @override
  Future<String?> saveBackupBytes({
    required String suggestedName,
    required List<int> bytes,
  }) async {
    final FileSaveLocation? location;

    try {
      location = await getSaveLocation(
        acceptedTypeGroups: _backupTypeGroups,
        suggestedName: suggestedName,
        confirmButtonText: 'Save',
        canCreateDirectories: true,
      );
    } on UnimplementedError {
      return _shareBackupBytes(suggestedName: suggestedName, bytes: bytes);
    }

    if (location == null) {
      return null;
    }

    final file = XFile.fromData(
      Uint8List.fromList(bytes),
      name: suggestedName,
      mimeType: 'application/octet-stream',
    );
    await file.saveTo(location.path);

    return location.path;
  }

  Future<String?> _shareIdentityBundle({
    required String suggestedName,
    required String bundleJson,
  }) async {
    final directory = await getTemporaryDirectory();
    final file = File(
      '${directory.path}${Platform.pathSeparator}$suggestedName',
    );

    await file.writeAsString(bundleJson);
    final result = await share_plus.SharePlus.instance.share(
      share_plus.ShareParams(
        files: [
          share_plus.XFile(
            file.path,
            mimeType: 'application/json',
            name: suggestedName,
          ),
        ],
        subject: 'HOGNET profile export',
      ),
    );

    return result.status == share_plus.ShareResultStatus.dismissed
        ? null
        : file.path;
  }

  Future<String?> _shareBackupBytes({
    required String suggestedName,
    required List<int> bytes,
  }) async {
    final directory = await getTemporaryDirectory();
    final file = File(
      '${directory.path}${Platform.pathSeparator}$suggestedName',
    );

    await file.writeAsBytes(bytes);
    final result = await share_plus.SharePlus.instance.share(
      share_plus.ShareParams(
        files: [
          share_plus.XFile(
            file.path,
            mimeType: 'application/octet-stream',
            name: suggestedName,
          ),
        ],
        subject: 'HOGNET backup export',
      ),
    );

    return result.status == share_plus.ShareResultStatus.dismissed
        ? null
        : file.path;
  }
}
