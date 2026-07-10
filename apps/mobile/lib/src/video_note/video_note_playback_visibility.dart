import '../hognet_api.dart';

bool visibleMessagesContainFileId(
  Iterable<ChatMessageSummary> messages,
  String fileId,
) {
  return messages.any((message) {
    final transfer = message.fileTransfer;
    if (transfer == null) {
      return false;
    }
    return transfer.files.any((file) => file.fileId == fileId);
  });
}
