import 'dart:async';

import 'package:flutter/services.dart';

import 'attachment_file_service.dart';

const maxFileTransferBytes = 100 * 1024 * 1024;
const maxFilesPerTransfer = 10;

class PendingSystemShare {
  const PendingSystemShare({this.text, this.uris = const []});

  factory PendingSystemShare.fromMap(Map<Object?, Object?> map) {
    final uris = (map['uris'] as List<Object?>? ?? const [])
        .whereType<Map<Object?, Object?>>()
        .map(SharedContentUri.fromMap)
        .where((uri) => uri.isContentUri)
        .toList(growable: false);
    return PendingSystemShare(text: map['text'] as String?, uris: uris);
  }

  final String? text;
  final List<SharedContentUri> uris;

  bool get isEmpty => (text == null || text!.trim().isEmpty) && uris.isEmpty;
}

class SharedContentUri {
  const SharedContentUri({
    required this.uri,
    this.displayName,
    this.mimeType,
    this.sizeBytes,
  });

  factory SharedContentUri.fromMap(Map<Object?, Object?> map) {
    return SharedContentUri(
      uri: map['uri'] as String,
      displayName: map['displayName'] as String?,
      mimeType: map['mimeType'] as String?,
      sizeBytes: (map['sizeBytes'] as num?)?.toInt(),
    );
  }

  final String uri;
  final String? displayName;
  final String? mimeType;
  final int? sizeBytes;

  bool get isContentUri => Uri.tryParse(uri)?.scheme == 'content';
}

class AndroidShareIntentService {
  factory AndroidShareIntentService({
    MethodChannel channel = const MethodChannel('hognet/share_intent'),
  }) {
    return AndroidShareIntentService._(channel, true);
  }

  AndroidShareIntentService.disabled()
    : this._(const MethodChannel('hognet/share_intent'), false);

  AndroidShareIntentService._(this._channel, this._enabled) {
    if (!_enabled) {
      return;
    }

    _channel.setMethodCallHandler((call) async {
      if (_disposed || call.method != 'shareReceived') {
        return;
      }
      final arguments = call.arguments;
      if (arguments is Map<Object?, Object?>) {
        final share = PendingSystemShare.fromMap(arguments);
        if (!_disposed && !share.isEmpty) {
          _incoming.add(share);
        }
      }
    });
  }

  final MethodChannel _channel;
  final bool _enabled;
  final StreamController<PendingSystemShare> _incoming =
      StreamController<PendingSystemShare>.broadcast();
  bool _disposed = false;

  Stream<PendingSystemShare> get incomingShares => _incoming.stream;

  Future<PendingSystemShare?> takeInitialShare() async {
    if (!_enabled) {
      return null;
    }

    final value = await _channel.invokeMapMethod<Object?, Object?>(
      'takeInitialShare',
    );
    if (value == null) {
      return null;
    }
    final share = PendingSystemShare.fromMap(value);
    return share.isEmpty ? null : share;
  }

  Future<PickedAttachment> copySharedUriToAttachment(
    SharedContentUri uri, {
    int? maxBytes,
  }) async {
    if (!_enabled) {
      throw UnsupportedError(
        'Android share intents are only available on Android',
      );
    }

    if (!uri.isContentUri) {
      throw UnsupportedError('Only content:// shared file URIs are supported');
    }

    final arguments = <String, Object?>{
      'uri': uri.uri,
      'displayName': uri.displayName,
      'mimeType': uri.mimeType,
    };
    if (maxBytes != null) {
      arguments['maxBytes'] = maxBytes;
    }

    final copied = await _channel.invokeMapMethod<Object?, Object?>(
      'copySharedUriToCache',
      arguments,
    );
    if (copied == null) {
      throw StateError('shared file could not be copied');
    }

    return pickedAttachmentFromSharedFile(
      path: copied['path'] as String,
      fileName: copied['displayName'] as String,
      mimeType: copied['mimeType'] as String,
      sizeBytes: (copied['sizeBytes'] as num?)?.toInt(),
    );
  }

  Future<void> dispose() async {
    if (_disposed) {
      return;
    }
    _disposed = true;
    if (_enabled) {
      _channel.setMethodCallHandler(null);
    }
    await _incoming.close();
  }
}
