import 'package:open_filex/open_filex.dart';

abstract interface class FileOpenService {
  Future<void> openFile(String path, {String? mimeType});
}

class OpenFilexFileOpenService implements FileOpenService {
  const OpenFilexFileOpenService();

  @override
  Future<void> openFile(String path, {String? mimeType}) async {
    final result = await OpenFilex.open(path, type: mimeType);

    if (result.type != ResultType.done) {
      throw StateError(result.message);
    }
  }
}
