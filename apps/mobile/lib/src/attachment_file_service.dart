import 'package:file_selector/file_selector.dart';

enum AttachmentPickKind { photoVideo, document }

class PickedAttachment {
  const PickedAttachment({
    required this.path,
    required this.fileName,
    required this.mimeType,
    required this.presentation,
    this.sizeBytes,
  });

  final String path;
  final String fileName;
  final String mimeType;
  final String presentation;
  final int? sizeBytes;
}

abstract class AttachmentFileService {
  Future<List<PickedAttachment>> pickAttachments(AttachmentPickKind kind);
}

class FileSelectorAttachmentFileService implements AttachmentFileService {
  const FileSelectorAttachmentFileService();

  @override
  Future<List<PickedAttachment>> pickAttachments(
    AttachmentPickKind kind,
  ) async {
    final files = await openFiles(acceptedTypeGroups: _typeGroups(kind));

    return pickedAttachmentsFromXFiles(files, fallbackKind: kind);
  }
}

List<PickedAttachment> pickedAttachmentsFromXFiles(
  List<XFile> files, {
  AttachmentPickKind fallbackKind = AttachmentPickKind.document,
}) {
  return files
      .map(
        (file) => PickedAttachment(
          path: file.path,
          fileName: file.name,
          mimeType: _mimeType(file, fallbackKind),
          presentation: _presentationFromMimeOrName(file, fallbackKind),
        ),
      )
      .toList(growable: false);
}

PickedAttachment pickedAttachmentFromSharedFile({
  required String path,
  required String fileName,
  required String mimeType,
  int? sizeBytes,
}) {
  return PickedAttachment(
    path: path,
    fileName: fileName,
    mimeType: mimeType,
    presentation: presentationFromMimeOrName(
      mimeType: mimeType,
      name: fileName,
    ),
    sizeBytes: sizeBytes,
  );
}

String presentationFromMimeOrName({
  required String mimeType,
  required String name,
}) {
  if (mimeType.startsWith('image/')) {
    return 'image';
  }
  if (mimeType.startsWith('video/')) {
    return 'video';
  }
  if (mimeType.startsWith('audio/')) {
    return 'audio';
  }
  if (_isVideoName(name)) {
    return 'video';
  }
  if (_isImageName(name)) {
    return 'image';
  }
  return 'file';
}

List<XTypeGroup> _typeGroups(AttachmentPickKind kind) {
  return switch (kind) {
    AttachmentPickKind.photoVideo => const [
      XTypeGroup(
        label: 'Photo or video',
        mimeTypes: ['image/*', 'video/*'],
        extensions: ['jpg', 'jpeg', 'png', 'gif', 'webp', 'mp4', 'mov', 'webm'],
      ),
    ],
    AttachmentPickKind.document => const [XTypeGroup(label: 'Document')],
  };
}

String _mimeType(XFile file, AttachmentPickKind kind) {
  final mimeType = file.mimeType;
  if (mimeType != null && mimeType.isNotEmpty) {
    return mimeType;
  }

  return switch (kind) {
    AttachmentPickKind.photoVideo when _isVideoName(file.name) => 'video/*',
    AttachmentPickKind.photoVideo => 'image/*',
    AttachmentPickKind.document => 'application/octet-stream',
  };
}

String _presentationFromMimeOrName(
  XFile file,
  AttachmentPickKind fallbackKind,
) {
  final presentation = presentationFromMimeOrName(
    mimeType: file.mimeType ?? '',
    name: file.name,
  );

  if (presentation != 'file') {
    return presentation;
  }

  return switch (fallbackKind) {
    AttachmentPickKind.photoVideo => 'image',
    AttachmentPickKind.document => 'file',
  };
}

bool _isVideoName(String name) {
  final lower = name.toLowerCase();
  return lower.endsWith('.mp4') ||
      lower.endsWith('.mov') ||
      lower.endsWith('.webm') ||
      lower.endsWith('.mkv');
}

bool _isImageName(String name) {
  final lower = name.toLowerCase();
  return lower.endsWith('.jpg') ||
      lower.endsWith('.jpeg') ||
      lower.endsWith('.png') ||
      lower.endsWith('.gif') ||
      lower.endsWith('.webp') ||
      lower.endsWith('.heic');
}
