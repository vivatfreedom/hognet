import 'package:file_selector/file_selector.dart';

class PickedAvatarImage {
  const PickedAvatarImage({
    required this.bytes,
    required this.mimeType,
    required this.width,
    required this.height,
  });

  final List<int> bytes;
  final String mimeType;
  final int width;
  final int height;
}

abstract class AvatarImageService {
  Future<PickedAvatarImage?> pickAvatar();
}

class FileSelectorAvatarImageService implements AvatarImageService {
  const FileSelectorAvatarImageService();

  @override
  Future<PickedAvatarImage?> pickAvatar() async {
    final files = await openFiles(
      acceptedTypeGroups: const [
        XTypeGroup(
          label: 'Avatar',
          mimeTypes: ['image/png', 'image/jpeg', 'image/webp'],
          extensions: ['png', 'jpg', 'jpeg', 'webp'],
        ),
      ],
    );
    if (files.isEmpty) {
      return null;
    }

    final file = files.first;
    return PickedAvatarImage(
      bytes: await file.readAsBytes(),
      mimeType: _mimeType(file),
      width: 256,
      height: 256,
    );
  }
}

String _mimeType(XFile file) {
  final mimeType = file.mimeType;
  if (mimeType != null && mimeType.isNotEmpty) {
    return mimeType;
  }

  final name = file.name.toLowerCase();
  if (name.endsWith('.jpg') || name.endsWith('.jpeg')) {
    return 'image/jpeg';
  }
  if (name.endsWith('.webp')) {
    return 'image/webp';
  }
  return 'image/png';
}
