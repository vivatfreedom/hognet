import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import 'attachment_file_service.dart';

abstract class ClipboardAttachmentService {
  Future<List<PickedAttachment>> pasteAttachments({String? outputDirectory});
}

class MethodChannelClipboardAttachmentService
    implements ClipboardAttachmentService {
  const MethodChannelClipboardAttachmentService({
    this._channel = const MethodChannel('hognet/clipboard_attachments'),
  });

  final MethodChannel _channel;

  @override
  Future<List<PickedAttachment>> pasteAttachments({
    String? outputDirectory,
  }) async {
    final result = await _channel.invokeMethod<List<dynamic>>(
      'takeClipboardAttachments',
      outputDirectory == null ? null : {'outputDirectory': outputDirectory},
    );
    if (result == null || result.isEmpty) {
      return const [];
    }

    return result
        .whereType<Map<dynamic, dynamic>>()
        .map(
          (item) => pickedAttachmentFromSharedFile(
            path: item['path'] as String,
            fileName: item['fileName'] as String,
            mimeType: item['mimeType'] as String,
            sizeBytes: (item['sizeBytes'] as num?)?.toInt(),
          ),
        )
        .toList(growable: false);
  }
}

class DisabledClipboardAttachmentService implements ClipboardAttachmentService {
  const DisabledClipboardAttachmentService();

  @override
  Future<List<PickedAttachment>> pasteAttachments({
    String? outputDirectory,
  }) async => const [];
}

ClipboardAttachmentService defaultClipboardAttachmentService() {
  if (defaultTargetPlatform == TargetPlatform.linux) {
    return const MethodChannelClipboardAttachmentService();
  }

  return const DisabledClipboardAttachmentService();
}
