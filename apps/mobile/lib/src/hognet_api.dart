import 'dart:io';
import 'dart:typed_data';

import 'package:path_provider/path_provider.dart';

import 'rust/api.dart' as rust_api;
import 'rust/frb_generated.dart';

abstract class HognetApi {
  String? get localDatabasePath => null;

  Future<String> sdkVersion();

  Future<ClientStartupState> startupState();

  Future<BootstrapState> bootstrapState();

  Future<List<ContactSummary>> listContacts();

  Future<List<RelaySummary>> listRelays();

  Future<List<NodeSummary>> listNodes();

  Future<ContactCodePreview> previewContactCode({
    required String code,
    required int nowMillis,
  });

  Future<ContactSummary> addContactCode({
    required String code,
    required int importedAtMillis,
  });

  Future<String> createContactShare({
    required String contactUserId,
    required int createdAtMillis,
    required int expiresAtMillis,
  });

  Future<List<ChatMessageSummary>> listChatMessages({
    required String localUserId,
    required String contactUserId,
  });

  Future<List<ChatMessageSummary>> listChatMessagesByIds({
    required String localUserId,
    required String contactUserId,
    required List<String> messageIds,
  });

  Future<List<ChatMessageSummary>> listChatMessagePage({
    required String localUserId,
    required String contactUserId,
    ChatMessageCursor? before,
    ChatMessageCursor? after,
    int limit = 80,
    bool syncMailbox = true,
  });

  Future<void> markConversationRead({
    required String localUserId,
    required String contactUserId,
    required int readAtMillis,
  });

  Future<List<ChatMessageSummary>> listChatMessageWindow({
    required String localUserId,
    required String contactUserId,
    required ChatMessageCursor around,
    int beforeLimit = 40,
    int afterLimit = 40,
  });

  Future<List<ChatMessageSummary>> listChatMessageWindowById({
    required String localUserId,
    required String contactUserId,
    required String messageId,
    int beforeLimit = 40,
    int afterLimit = 40,
  });

  Future<List<ChatMessageSearchResult>> searchMessagesInConversation({
    required String localUserId,
    required String contactUserId,
    required String query,
    ChatMessageCursor? before,
    int limit = 50,
  });

  Future<List<ChatMessageSearchResult>> searchMessagesAcrossConversations({
    required String localUserId,
    required String query,
    ChatMessageSearchCursor? before,
    int limit = 50,
  });

  Future<List<FileTransferSummary>> listAutoDownloadFileTransfers({
    required String localUserId,
    required int maxTotalSize,
    int? voiceMaxTotalSize,
    int? videoNoteMaxTotalSize,
    int limit = 20,
  });

  Future<ChatMessageSummary> saveLocalChatMessage({
    required String senderUserId,
    required String recipientUserId,
    required String text,
    required int createdAtMillis,
    String? replyToMessageId,
  });

  Future<ChatMessageSummary> retryChatMessage({
    required String messageId,
    required int nowMillis,
  });

  Future<ChatMessageSummary> forwardChatMessage({
    required String sourceContactUserId,
    required String targetContactUserId,
    required String sourceMessageId,
    required int createdAtMillis,
  });

  Future<ChatMessageSummary> setMessageReaction({
    required String contactUserId,
    required String targetMessageId,
    required String reactionKey,
    required int reactedAtMillis,
  });

  Future<ChatMessageSummary> clearMessageReaction({
    required String contactUserId,
    required String targetMessageId,
    required int reactedAtMillis,
  });

  Future<ChatMessageSummary> editChatMessageText({
    required String contactUserId,
    required String targetMessageId,
    required String text,
    required int editedAtMillis,
  });

  Future<ChatMessageSummary> editFileOfferCaption({
    required String contactUserId,
    required String targetMessageId,
    required String? caption,
    required int editedAtMillis,
  });

  Future<void> hideChatMessage({
    required String localUserId,
    required String contactUserId,
    required String targetMessageId,
    required int hiddenAtMillis,
  });

  Future<void> deleteChatMessageForEveryone({
    required String contactUserId,
    required String targetMessageId,
    required int deletedAtMillis,
  });

  Future<ChatMessageSummary?> findLastEditableSentMessage({
    required String localUserId,
    required String contactUserId,
  });

  Future<FileTransferSummary> createFileOffer({
    required String recipientUserId,
    required List<FileTransferInput> files,
    required int createdAtMillis,
    required int uploadExpiresAtMillis,
    String? caption,
    String? replyToMessageId,
  });

  Future<FileTransferSummary> forwardFileOffer({
    required String sourceContactUserId,
    required String targetContactUserId,
    required String sourceMessageId,
    required int createdAtMillis,
    required int uploadExpiresAtMillis,
  });

  Future<FileTransferSummary> uploadFileTransfer({
    required String transferId,
    required int nowMillis,
  });

  Stream<FileUploadProgress> uploadFileTransferWithProgress({
    required String transferId,
    required int nowMillis,
  });

  Future<void> cancelFileTransferUpload({required String transferId});

  Future<FileTransferSummary> downloadFileTransfer({
    required String transferId,
    required String outputDir,
    required int nowMillis,
  });

  Stream<FileDownloadProgress> downloadFileTransferWithProgress({
    required String transferId,
    required String outputDir,
    required int nowMillis,
  });

  Future<void> cancelFileTransferDownload({required String transferId});

  Future<FileTransferSummary> getFileTransfer({required String transferId});

  Future<MailboxSyncSummary> syncMailbox({required int nowMillis});

  Stream<MailboxStreamEvent> watchMailboxStream({required String streamId});

  Future<void> cancelMailboxStream({required String streamId});

  Future<CallSessionSummary> startVoiceCall({
    required String contactUserId,
    required int nowMillis,
  });

  Future<CallSessionSummary> acceptCall({
    required String callId,
    required int nowMillis,
  });

  Future<CallSessionSummary> declineCall({
    required String callId,
    required int nowMillis,
    String? reason,
  });

  Future<CallSessionSummary> hangUpCall({
    required String callId,
    required int nowMillis,
  });

  Future<List<CallSessionSummary>> listCallHistory({
    required String contactUserId,
    int limit = 50,
  });

  Future<CallRelayCredentialsSummary> fetchCallRelayCredentials({
    required String callId,
    required int nowMillis,
  });

  Future<CallSignalApplySummary> applyCallSignalMessage({
    required String messageId,
    required int nowMillis,
  });

  Future<void> sendCallOffer({
    required String callId,
    required String sdp,
    int revision = 1,
    required int nowMillis,
  });

  Future<void> sendCallAnswer({
    required String callId,
    required String sdp,
    int revision = 1,
    required int nowMillis,
  });

  Future<void> sendCallIceCandidate({
    required String callId,
    required String candidate,
    String? sdpMid,
    int? sdpMLineIndex,
    int revision = 1,
    required int nowMillis,
  });

  Future<void> sendPresenceUpdate({
    required String contactUserId,
    required int lastSeenAtMillis,
    required int onlineUntilMillis,
    required int nowMillis,
  });

  Future<RelaySummary> addRelay({
    required String endpoint,
    required int nowMillis,
  });

  Future<RelayStatusSummary> checkRelayStatus({
    required String endpoint,
    required int nowMillis,
  });

  Future<RelayRefreshSummary> refreshRelays({required int nowMillis});

  Future<NodeSummary> addNode({
    required String endpoint,
    required int nowMillis,
  });

  Future<void> removeNode({required String nodeId});

  Future<NodeStatusSummary> checkNodeStatus({
    required String endpoint,
    required int nowMillis,
  });

  Future<NodeRefreshSummary> refreshNodes({required int nowMillis});

  Future<NetworkStateSummary> networkState({required int nowMillis});

  Future<ClientIdentitySummary> createIdentity({
    required String displayName,
    required String passphrase,
    required int createdAtMillis,
  });

  Future<ClientIdentitySummary> unlockIdentity({required String passphrase});

  Future<String> exportIdentity({required String passphrase});

  Future<BackupExportSummary> exportBackup({
    required String passphrase,
    required bool includeMessages,
    required bool includeMedia,
    required int createdAtMillis,
  });

  Future<BackupImportSummary> importBackup({
    required List<int> backupBytes,
    required String passphrase,
    required int importedAtMillis,
  });

  Future<BackupSummary> inspectBackup({
    required List<int> backupBytes,
    required String passphrase,
  });

  Future<ClientIdentitySummary> importIdentity({
    required String bundleJson,
    required String passphrase,
    required int importedAtMillis,
  });

  Future<ClientIdentitySummary> renameIdentity({
    required String passphrase,
    required String displayName,
    required int updatedAtMillis,
  });

  Future<ClientIdentitySummary> updateAvatar({
    required List<int> bytes,
    required String mimeType,
    required int width,
    required int height,
    required int nowMillis,
  });

  Future<ClientIdentitySummary> removeAvatar({required int nowMillis});

  Future<InviteSummary> acceptInvite({
    required String inviteCode,
    required int importedAtMillis,
  });

  Future<String> createInvite({
    required int createdAtMillis,
    required int expiresAtMillis,
  });

  Future<void> resetIdentity();
}

class NetworkNodeSettingsSnapshot {
  const NetworkNodeSettingsSnapshot({
    required this.nodes,
    required this.networkState,
  });

  final List<NodeSummary> nodes;
  final NetworkStateSummary networkState;
}

class ClientStartupState {
  const ClientStartupState({required this.hasIdentityVault});

  final bool hasIdentityVault;
}

class ClientIdentitySummary {
  const ClientIdentitySummary({
    required this.userId,
    required this.displayName,
    required this.publicKey,
    required this.deviceCount,
    this.avatarHash,
    this.avatarMimeType,
    this.avatarBytes,
  });

  final String userId;
  final String displayName;
  final List<int> publicKey;
  final int deviceCount;
  final List<int>? avatarHash;
  final String? avatarMimeType;
  final List<int>? avatarBytes;
}

class BackupExportSummary {
  const BackupExportSummary({
    required this.bytes,
    required this.sizeBytes,
    required this.includesMessages,
    required this.includesMedia,
  });

  final List<int> bytes;
  final int sizeBytes;
  final bool includesMessages;
  final bool includesMedia;
}

class BackupImportSummary {
  const BackupImportSummary({
    required this.userId,
    required this.displayName,
    required this.contactsCount,
    required this.relaysCount,
    required this.nodesCount,
    required this.messagesCount,
    required this.mediaFilesCount,
  });

  final String userId;
  final String displayName;
  final int contactsCount;
  final int relaysCount;
  final int nodesCount;
  final int messagesCount;
  final int mediaFilesCount;
}

class BackupSummary {
  const BackupSummary({
    required this.userId,
    required this.displayName,
    required this.createdAtMillis,
    required this.includesMessages,
    required this.includesMedia,
  });

  final String userId;
  final String displayName;
  final int createdAtMillis;
  final bool includesMessages;
  final bool includesMedia;
}

class BootstrapState {
  const BootstrapState({required this.relayCount, required this.contactCount});

  final int relayCount;
  final int contactCount;
}

class ContactSummary {
  const ContactSummary({
    required this.userId,
    required this.displayName,
    required this.publicKey,
    required this.encryptionPublicKey,
    this.avatarHash,
    this.avatarMimeType,
    this.avatarBytes,
    this.lastSeenAtMillis,
    this.onlineUntilMillis,
    this.unreadCount = 0,
    this.lastMessageText,
    this.lastMessageAtMillis,
    this.lastMessageId,
    this.lastMessageIsOutgoing = false,
  });

  final String userId;
  final String displayName;
  final List<int> publicKey;
  final List<int> encryptionPublicKey;
  final List<int>? avatarHash;
  final String? avatarMimeType;
  final List<int>? avatarBytes;
  final int? lastSeenAtMillis;
  final int? onlineUntilMillis;
  final int unreadCount;
  final String? lastMessageText;
  final int? lastMessageAtMillis;
  final String? lastMessageId;
  final bool lastMessageIsOutgoing;
}

ContactSummary contactSummaryFromRust(rust_api.ContactSummary contact) {
  return ContactSummary(
    userId: contact.userId,
    displayName: contact.displayName,
    publicKey: contact.publicKey,
    encryptionPublicKey: contact.encryptionPublicKey,
    avatarHash: contact.avatarHash,
    avatarMimeType: contact.avatarMimeType,
    avatarBytes: contact.avatarBytes,
    lastSeenAtMillis: contact.lastSeenAtMillis,
    onlineUntilMillis: contact.onlineUntilMillis,
    unreadCount: contact.unreadCount.toInt(),
    lastMessageText: contact.lastMessageText,
    lastMessageAtMillis: contact.lastMessageAtMillis,
    lastMessageId: contact.lastMessageId,
    lastMessageIsOutgoing: contact.lastMessageIsOutgoing,
  );
}

class ContactCodePreview {
  const ContactCodePreview({
    required this.codeKind,
    required this.userId,
    required this.displayName,
    required this.introducerDisplayName,
    required this.relayCount,
    required this.alreadyContact,
  });

  final String codeKind;
  final String userId;
  final String displayName;
  final String? introducerDisplayName;
  final int relayCount;
  final bool alreadyContact;
}

class RelaySummary {
  const RelaySummary({
    required this.relayId,
    required this.endpointCount,
    required this.endpoints,
    required this.capabilities,
    required this.expiresAtMillis,
  });

  final String relayId;
  final int endpointCount;
  final List<String> endpoints;
  final List<String> capabilities;
  final int expiresAtMillis;
}

class RelayStatusSummary {
  const RelayStatusSummary({required this.status});

  final String status;
}

class RelayRefreshSummary {
  const RelayRefreshSummary({
    required this.refreshedCount,
    required this.failedCount,
  });

  final int refreshedCount;
  final int failedCount;
}

class NodeSummary {
  const NodeSummary({
    required this.nodeId,
    required this.endpointCount,
    required this.endpoints,
    required this.capabilities,
    required this.issuedAtMillis,
    required this.expiresAtMillis,
    required this.sources,
    required this.status,
  });

  final String nodeId;
  final int endpointCount;
  final List<NodeEndpointSummary> endpoints;
  final List<String> capabilities;
  final int issuedAtMillis;
  final int expiresAtMillis;
  final List<String> sources;
  final NodeStatusSummary status;
}

class NodeEndpointSummary {
  const NodeEndpointSummary({
    required this.endpointId,
    required this.transport,
    required this.address,
    required this.priority,
    required this.declaredCost,
    required this.score,
    required this.lastEffectiveCost,
  });

  final String endpointId;
  final String transport;
  final String address;
  final int priority;
  final int declaredCost;
  final NodeStatusSummary score;
  final int? lastEffectiveCost;
}

class NodeStatusSummary {
  const NodeStatusSummary({required this.status});

  final String status;
}

class NodeRefreshSummary {
  const NodeRefreshSummary({
    required this.refreshedCount,
    required this.failedCount,
  });

  final int refreshedCount;
  final int failedCount;
}

class NetworkStateSummary {
  const NetworkStateSummary({required this.state});

  final String state;
}

class InviteSummary {
  const InviteSummary({required this.inviterUserId, required this.relayCount});

  final String inviterUserId;
  final int relayCount;
}

class ChatMessageSummary {
  const ChatMessageSummary({
    required this.messageId,
    required this.senderUserId,
    required this.recipientUserId,
    required this.text,
    required this.createdAtMillis,
    required this.isOutgoing,
    this.editedAtMillis,
    this.isEdited = false,
    this.isPendingDelete = false,
    this.deliveryStatus = 'sent',
    this.fileTransfer,
    this.reply,
    this.forwarded,
    this.reactions = const [],
  });

  final String messageId;
  final String senderUserId;
  final String recipientUserId;
  final String text;
  final int createdAtMillis;
  final bool isOutgoing;
  final int? editedAtMillis;
  final bool isEdited;
  final bool isPendingDelete;
  final String deliveryStatus;
  final FileTransferSummary? fileTransfer;
  final ChatReplySummary? reply;
  final ChatForwardSummary? forwarded;
  final List<ChatReactionSummary> reactions;
}

class ChatReplySummary {
  const ChatReplySummary({
    required this.messageId,
    required this.authorUserId,
    required this.previewText,
    this.fileName,
  });

  final String messageId;
  final String authorUserId;
  final String previewText;
  final String? fileName;
}

class ChatForwardSummary {
  const ChatForwardSummary({
    required this.sourceMessageId,
    required this.sourceAuthorUserId,
    required this.sourceAuthorName,
    required this.originalSentAtMillis,
  });

  final String sourceMessageId;
  final String sourceAuthorUserId;
  final String sourceAuthorName;
  final int originalSentAtMillis;
}

class ChatReactionSummary {
  const ChatReactionSummary({
    required this.reactionKey,
    required this.emoji,
    required this.count,
    required this.reactedByMe,
    required this.userIds,
  });

  final String reactionKey;
  final String emoji;
  final int count;
  final bool reactedByMe;
  final List<String> userIds;
}

class ChatMessageCursor {
  const ChatMessageCursor({
    required this.createdAtMillis,
    required this.messageId,
  });

  final int createdAtMillis;
  final String messageId;
}

class ChatMessageSearchCursor {
  const ChatMessageSearchCursor({
    required this.createdAtMillis,
    required this.contactUserId,
    required this.messageId,
  });

  final int createdAtMillis;
  final String contactUserId;
  final String messageId;
}

class ChatMessageSearchResult {
  const ChatMessageSearchResult({
    required this.messageId,
    required this.contactUserId,
    required this.senderUserId,
    required this.recipientUserId,
    required this.createdAtMillis,
    required this.previewText,
    this.matchedFileName,
    this.fileTransferId,
  });

  final String messageId;
  final String contactUserId;
  final String senderUserId;
  final String recipientUserId;
  final int createdAtMillis;
  final String previewText;
  final String? matchedFileName;
  final String? fileTransferId;
}

class VoiceMessageMetadata {
  const VoiceMessageMetadata({
    required this.durationMillis,
    required this.waveform,
  });

  final int durationMillis;
  final List<int> waveform;
}

class VideoNoteMessageMetadata {
  const VideoNoteMessageMetadata({
    required this.durationMillis,
    required this.width,
    required this.height,
  });

  final int durationMillis;
  final int width;
  final int height;
}

class FileTransferThumbnailInput {
  const FileTransferThumbnailInput({
    required this.mimeType,
    required this.width,
    required this.height,
    required this.bytes,
  });

  final String mimeType;
  final int width;
  final int height;
  final Uint8List bytes;
}

class FileTransferInput {
  const FileTransferInput({
    required this.path,
    required this.fileName,
    required this.mimeType,
    required this.presentation,
    this.videoNoteThumbnail,
    this.videoNote,
    this.voice,
  });

  final String path;
  final String fileName;
  final String mimeType;
  final String presentation;
  final FileTransferThumbnailInput? videoNoteThumbnail;
  final VideoNoteMessageMetadata? videoNote;
  final VoiceMessageMetadata? voice;
}

class FileTransferSummary {
  const FileTransferSummary({
    required this.transferId,
    required this.messageId,
    required this.contactUserId,
    required this.direction,
    required this.status,
    required this.presentation,
    this.caption,
    required this.totalSize,
    required this.createdAtMillis,
    required this.readyAtMillis,
    required this.expiresAtMillis,
    required this.files,
  });

  final String transferId;
  final String messageId;
  final String contactUserId;
  final String direction;
  final String status;
  final String presentation;
  final String? caption;
  final int totalSize;
  final int createdAtMillis;
  final int? readyAtMillis;
  final int? expiresAtMillis;
  final List<FileItemSummary> files;
}

class FileItemSummary {
  const FileItemSummary({
    required this.fileId,
    required this.fileName,
    required this.mimeType,
    required this.presentation,
    required this.size,
    this.localPath,
    required this.status,
    this.voiceDurationMillis,
    this.voiceWaveform,
    this.videoNoteDurationMillis,
    this.videoNoteWidth,
    this.videoNoteHeight,
    this.videoNoteThumbnailMimeType,
    this.videoNoteThumbnailWidth,
    this.videoNoteThumbnailHeight,
    this.videoNoteThumbnailBytes,
  });

  final String fileId;
  final String fileName;
  final String mimeType;
  final String presentation;
  final int size;
  final String? localPath;
  final String status;
  final int? voiceDurationMillis;
  final List<int>? voiceWaveform;
  final int? videoNoteDurationMillis;
  final int? videoNoteWidth;
  final int? videoNoteHeight;
  final String? videoNoteThumbnailMimeType;
  final int? videoNoteThumbnailWidth;
  final int? videoNoteThumbnailHeight;
  final List<int>? videoNoteThumbnailBytes;
}

class FileDownloadProgress {
  const FileDownloadProgress({
    required this.transferId,
    required this.fileId,
    required this.fileName,
    required this.downloadedBytes,
    required this.totalBytes,
    required this.status,
    required this.error,
  });

  final String transferId;
  final String? fileId;
  final String? fileName;
  final int downloadedBytes;
  final int totalBytes;
  final String status;
  final String? error;
}

class FileUploadProgress {
  const FileUploadProgress({
    required this.transferId,
    required this.fileId,
    required this.fileName,
    required this.uploadedBytes,
    required this.totalBytes,
    required this.status,
    required this.error,
  });

  final String transferId;
  final String? fileId;
  final String? fileName;
  final int uploadedBytes;
  final int totalBytes;
  final String status;
  final String? error;
}

class FileDownloadTask {
  const FileDownloadTask({required this.progress, required this.cancel});

  final Stream<FileDownloadProgress> progress;
  final Future<void> Function() cancel;
}

class FileUploadTask {
  const FileUploadTask({
    required this.transfer,
    required this.progress,
    required this.cancel,
  });

  final FileTransferSummary transfer;
  final Stream<FileUploadProgress> progress;
  final Future<void> Function() cancel;
}

class MailboxStreamEvent {
  const MailboxStreamEvent({
    required this.kind,
    required this.activeStreamCount,
    required this.totalEndpointCount,
    required this.allEndpointsStreaming,
    this.endpoint,
    this.messageId,
    this.receivedAtMillis,
  });

  final String kind;
  final int activeStreamCount;
  final int totalEndpointCount;
  final bool allEndpointsStreaming;
  final String? endpoint;
  final String? messageId;
  final int? receivedAtMillis;
}

class MailboxSyncSummary {
  const MailboxSyncSummary({
    required this.receivedMessages,
    required this.joinAcks,
    required this.acknowledgedMessages,
    this.callSignalApplications = const [],
  });

  final int receivedMessages;
  final int joinAcks;
  final int acknowledgedMessages;
  final List<CallSignalApplySummary> callSignalApplications;
}

class CallSessionSummary {
  const CallSessionSummary({
    required this.callId,
    required this.contactUserId,
    required this.direction,
    required this.mediaKind,
    required this.status,
    required this.startedAtMillis,
    this.answeredAtMillis,
    this.endedAtMillis,
    this.endReason,
    this.selectedCandidateType,
    this.usedRelayNodeId,
    this.usedTurnTransport,
    this.setupTimeMs,
    this.iceConnectedTimeMs,
    this.packetLossPpm,
    this.rttMs,
    this.jitterMs,
  });

  final String callId;
  final String contactUserId;
  final String direction;
  final String mediaKind;
  final String status;
  final int startedAtMillis;
  final int? answeredAtMillis;
  final int? endedAtMillis;
  final String? endReason;
  final String? selectedCandidateType;
  final String? usedRelayNodeId;
  final String? usedTurnTransport;
  final int? setupTimeMs;
  final int? iceConnectedTimeMs;
  final int? packetLossPpm;
  final int? rttMs;
  final int? jitterMs;
}

class IceServerSummary {
  const IceServerSummary({
    required this.urls,
    required this.username,
    required this.credential,
  });

  final List<String> urls;
  final String username;
  final String credential;
}

class CallRelayCredentialsSummary {
  const CallRelayCredentialsSummary({
    required this.nodeId,
    required this.iceServers,
    this.realm,
    required this.expiresAtMillis,
  });

  final String nodeId;
  final List<IceServerSummary> iceServers;
  final String? realm;
  final int expiresAtMillis;
}

class CallSignalApplySummary {
  const CallSignalApplySummary({
    required this.callId,
    required this.status,
    required this.changed,
    required this.buffered,
    required this.appliedBufferedEvents,
    this.ignoredReason,
    this.signals = const [],
  });

  final String? callId;
  final String status;
  final bool changed;
  final bool buffered;
  final int appliedBufferedEvents;
  final String? ignoredReason;
  final List<AppliedCallSignalSummary> signals;
}

class AppliedCallSignalSummary {
  const AppliedCallSignalSummary({
    required this.kind,
    required this.callId,
    this.contactUserId,
    this.mediaKind,
    this.startedAtMillis,
    this.sdp,
    this.candidate,
    this.sdpMid,
    this.sdpMLineIndex,
    this.revision,
  });

  final String kind;
  final String callId;
  final String? contactUserId;
  final String? mediaKind;
  final int? startedAtMillis;
  final String? sdp;
  final String? candidate;
  final String? sdpMid;
  final int? sdpMLineIndex;
  final int? revision;
}

class RustHognetApi implements HognetApi {
  const RustHognetApi._({required this.databasePath});

  final String databasePath;

  @override
  String get localDatabasePath => databasePath;

  static Future<RustHognetApi> initialize() async {
    await RustLib.init();
    final directory = await getApplicationSupportDirectory();
    await directory.create(recursive: true);
    final databasePath = [
      directory.path,
      'hognet.sqlite3',
    ].join(Platform.pathSeparator);

    return RustHognetApi._(databasePath: databasePath);
  }

  @override
  Future<String> sdkVersion() => rust_api.sdkVersion();

  @override
  Future<ClientStartupState> startupState() async {
    final state = await rust_api.startupState(databasePath: databasePath);

    return ClientStartupState(hasIdentityVault: state.hasIdentityVault);
  }

  @override
  Future<BootstrapState> bootstrapState() async {
    final state = await rust_api.bootstrapState(databasePath: databasePath);

    return BootstrapState(
      relayCount: state.relayCount.toInt(),
      contactCount: state.contactCount.toInt(),
    );
  }

  @override
  Future<List<ContactSummary>> listContacts() async {
    final contacts = await rust_api.listContacts(databasePath: databasePath);

    return contacts.map(contactSummaryFromRust).toList(growable: false);
  }

  @override
  Future<List<RelaySummary>> listRelays() async {
    final relays = await rust_api.listRelays(databasePath: databasePath);

    return relays.map(_relaySummary).toList(growable: false);
  }

  @override
  Future<List<NodeSummary>> listNodes() async {
    final nodes = await rust_api.listNodes(
      databasePath: databasePath,
      nowMillis: DateTime.now().millisecondsSinceEpoch,
    );

    return nodes.map(_nodeSummary).toList(growable: false);
  }

  @override
  Future<ContactCodePreview> previewContactCode({
    required String code,
    required int nowMillis,
  }) async {
    final preview = await rust_api.previewContactCode(
      databasePath: databasePath,
      code: code,
      nowMillis: nowMillis,
    );

    return ContactCodePreview(
      codeKind: preview.codeKind,
      userId: preview.userId,
      displayName: preview.displayName,
      introducerDisplayName: preview.introducerDisplayName,
      relayCount: preview.relayCount.toInt(),
      alreadyContact: preview.alreadyContact,
    );
  }

  @override
  Future<ContactSummary> addContactCode({
    required String code,
    required int importedAtMillis,
  }) async {
    final contact = await rust_api.addContactCode(
      databasePath: databasePath,
      code: code,
      importedAtMillis: importedAtMillis,
    );

    return contactSummaryFromRust(contact);
  }

  @override
  Future<String> createContactShare({
    required String contactUserId,
    required int createdAtMillis,
    required int expiresAtMillis,
  }) {
    return rust_api.createContactShare(
      databasePath: databasePath,
      contactUserId: contactUserId,
      createdAtMillis: createdAtMillis,
      expiresAtMillis: expiresAtMillis,
    );
  }

  @override
  Future<List<ChatMessageSummary>> listChatMessages({
    required String localUserId,
    required String contactUserId,
  }) async {
    final messages = await rust_api.listChatMessages(
      databasePath: databasePath,
      localUserId: localUserId,
      contactUserId: contactUserId,
    );

    return messages.map(_chatMessageSummary).toList(growable: false);
  }

  @override
  Future<List<ChatMessageSummary>> listChatMessagesByIds({
    required String localUserId,
    required String contactUserId,
    required List<String> messageIds,
  }) async {
    final messages = await rust_api.listChatMessagesByIds(
      databasePath: databasePath,
      localUserId: localUserId,
      contactUserId: contactUserId,
      messageIds: messageIds,
    );

    return messages.map(_chatMessageSummary).toList(growable: false);
  }

  @override
  Future<List<ChatMessageSummary>> listChatMessageWindowById({
    required String localUserId,
    required String contactUserId,
    required String messageId,
    int beforeLimit = 40,
    int afterLimit = 40,
  }) async {
    final messages = await rust_api.listChatMessageWindowById(
      databasePath: databasePath,
      localUserId: localUserId,
      contactUserId: contactUserId,
      messageId: messageId,
      beforeLimit: beforeLimit,
      afterLimit: afterLimit,
    );

    return messages.map(_chatMessageSummary).toList(growable: false);
  }

  @override
  Future<List<ChatMessageSummary>> listChatMessagePage({
    required String localUserId,
    required String contactUserId,
    ChatMessageCursor? before,
    ChatMessageCursor? after,
    int limit = 80,
    bool syncMailbox = true,
  }) async {
    final messages = await rust_api.listChatMessagePage(
      databasePath: databasePath,
      localUserId: localUserId,
      contactUserId: contactUserId,
      before: _rustChatMessageCursor(before),
      after: _rustChatMessageCursor(after),
      limit: limit,
      syncMailbox: syncMailbox,
    );

    return messages.map(_chatMessageSummary).toList(growable: false);
  }

  @override
  Future<void> markConversationRead({
    required String localUserId,
    required String contactUserId,
    required int readAtMillis,
  }) {
    return rust_api.markConversationRead(
      databasePath: databasePath,
      localUserId: localUserId,
      contactUserId: contactUserId,
      readAtMillis: readAtMillis,
    );
  }

  @override
  Future<List<ChatMessageSummary>> listChatMessageWindow({
    required String localUserId,
    required String contactUserId,
    required ChatMessageCursor around,
    int beforeLimit = 40,
    int afterLimit = 40,
  }) async {
    final messages = await rust_api.listChatMessageWindow(
      databasePath: databasePath,
      localUserId: localUserId,
      contactUserId: contactUserId,
      around: _rustChatMessageCursor(around)!,
      beforeLimit: beforeLimit,
      afterLimit: afterLimit,
    );

    return messages.map(_chatMessageSummary).toList(growable: false);
  }

  @override
  Future<List<ChatMessageSearchResult>> searchMessagesInConversation({
    required String localUserId,
    required String contactUserId,
    required String query,
    ChatMessageCursor? before,
    int limit = 50,
  }) async {
    final results = await rust_api.searchMessagesInConversation(
      databasePath: databasePath,
      localUserId: localUserId,
      contactUserId: contactUserId,
      query: query,
      before: _rustChatMessageCursor(before),
      limit: limit,
    );

    return results.map(_chatMessageSearchResult).toList(growable: false);
  }

  @override
  Future<List<ChatMessageSearchResult>> searchMessagesAcrossConversations({
    required String localUserId,
    required String query,
    ChatMessageSearchCursor? before,
    int limit = 50,
  }) async {
    final results = await rust_api.searchMessagesAcrossConversations(
      databasePath: databasePath,
      localUserId: localUserId,
      query: query,
      before: _rustChatMessageSearchCursor(before),
      limit: limit,
    );

    return results.map(_chatMessageSearchResult).toList(growable: false);
  }

  @override
  Future<List<FileTransferSummary>> listAutoDownloadFileTransfers({
    required String localUserId,
    required int maxTotalSize,
    int? voiceMaxTotalSize,
    int? videoNoteMaxTotalSize,
    int limit = 20,
  }) async {
    final transfers = await rust_api.listAutoDownloadFileTransfers(
      databasePath: databasePath,
      localUserId: localUserId,
      maxTotalSize: BigInt.from(maxTotalSize),
      voiceMaxTotalSize: BigInt.from(voiceMaxTotalSize ?? maxTotalSize),
      videoNoteMaxTotalSize: BigInt.from(videoNoteMaxTotalSize ?? maxTotalSize),
      limit: limit,
    );

    return transfers.map(_fileTransferSummary).toList(growable: false);
  }

  @override
  Future<ChatMessageSummary> saveLocalChatMessage({
    required String senderUserId,
    required String recipientUserId,
    required String text,
    required int createdAtMillis,
    String? replyToMessageId,
  }) async {
    final message = await rust_api.saveLocalChatMessage(
      databasePath: databasePath,
      senderUserId: senderUserId,
      recipientUserId: recipientUserId,
      text: text,
      createdAtMillis: createdAtMillis,
      replyToMessageId: replyToMessageId,
    );

    return _chatMessageSummary(message);
  }

  @override
  Future<ChatMessageSummary> retryChatMessage({
    required String messageId,
    required int nowMillis,
  }) async {
    final message = await rust_api.retryChatMessage(
      databasePath: databasePath,
      messageId: messageId,
      nowMillis: nowMillis,
    );

    return _chatMessageSummary(message);
  }

  @override
  Future<ChatMessageSummary> forwardChatMessage({
    required String sourceContactUserId,
    required String targetContactUserId,
    required String sourceMessageId,
    required int createdAtMillis,
  }) async {
    final message = await rust_api.forwardChatMessage(
      databasePath: databasePath,
      sourceContactUserId: sourceContactUserId,
      targetContactUserId: targetContactUserId,
      sourceMessageId: sourceMessageId,
      createdAtMillis: createdAtMillis,
    );

    return _chatMessageSummary(message);
  }

  @override
  Future<ChatMessageSummary> setMessageReaction({
    required String contactUserId,
    required String targetMessageId,
    required String reactionKey,
    required int reactedAtMillis,
  }) async {
    final message = await rust_api.setMessageReaction(
      databasePath: databasePath,
      contactUserId: contactUserId,
      targetMessageId: targetMessageId,
      reactionKey: reactionKey,
      reactedAtMillis: reactedAtMillis,
    );

    return _chatMessageSummary(message);
  }

  @override
  Future<ChatMessageSummary> clearMessageReaction({
    required String contactUserId,
    required String targetMessageId,
    required int reactedAtMillis,
  }) async {
    final message = await rust_api.clearMessageReaction(
      databasePath: databasePath,
      contactUserId: contactUserId,
      targetMessageId: targetMessageId,
      reactedAtMillis: reactedAtMillis,
    );

    return _chatMessageSummary(message);
  }

  @override
  Future<ChatMessageSummary> editChatMessageText({
    required String contactUserId,
    required String targetMessageId,
    required String text,
    required int editedAtMillis,
  }) async {
    final message = await rust_api.editChatMessageText(
      databasePath: databasePath,
      contactUserId: contactUserId,
      targetMessageId: targetMessageId,
      text: text,
      editedAtMillis: editedAtMillis,
    );

    return _chatMessageSummary(message);
  }

  @override
  Future<ChatMessageSummary> editFileOfferCaption({
    required String contactUserId,
    required String targetMessageId,
    required String? caption,
    required int editedAtMillis,
  }) async {
    final message = await rust_api.editFileOfferCaption(
      databasePath: databasePath,
      contactUserId: contactUserId,
      targetMessageId: targetMessageId,
      caption: caption,
      editedAtMillis: editedAtMillis,
    );

    return _chatMessageSummary(message);
  }

  @override
  Future<void> hideChatMessage({
    required String localUserId,
    required String contactUserId,
    required String targetMessageId,
    required int hiddenAtMillis,
  }) async {
    await rust_api.hideChatMessage(
      databasePath: databasePath,
      localUserId: localUserId,
      contactUserId: contactUserId,
      targetMessageId: targetMessageId,
      hiddenAtMillis: hiddenAtMillis,
    );
  }

  @override
  Future<void> deleteChatMessageForEveryone({
    required String contactUserId,
    required String targetMessageId,
    required int deletedAtMillis,
  }) async {
    await rust_api.deleteChatMessageForEveryone(
      databasePath: databasePath,
      contactUserId: contactUserId,
      targetMessageId: targetMessageId,
      deletedAtMillis: deletedAtMillis,
    );
  }

  @override
  Future<ChatMessageSummary?> findLastEditableSentMessage({
    required String localUserId,
    required String contactUserId,
  }) async {
    final message = await rust_api.findLastEditableSentMessage(
      databasePath: databasePath,
      localUserId: localUserId,
      contactUserId: contactUserId,
    );

    return message == null ? null : _chatMessageSummary(message);
  }

  @override
  Future<FileTransferSummary> createFileOffer({
    required String recipientUserId,
    required List<FileTransferInput> files,
    required int createdAtMillis,
    required int uploadExpiresAtMillis,
    String? caption,
    String? replyToMessageId,
  }) async {
    final transfer = await rust_api.createFileOffer(
      databasePath: databasePath,
      recipientUserId: recipientUserId,
      files: files
          .map(
            (file) => rust_api.FileTransferInput(
              path: file.path,
              fileName: file.fileName,
              mimeType: file.mimeType,
              presentation: file.presentation,
              videoNoteThumbnail: file.videoNoteThumbnail == null
                  ? null
                  : rust_api.FileTransferThumbnailInput(
                      mimeType: file.videoNoteThumbnail!.mimeType,
                      width: file.videoNoteThumbnail!.width,
                      height: file.videoNoteThumbnail!.height,
                      bytes: file.videoNoteThumbnail!.bytes,
                    ),
              videoNote: file.videoNote == null
                  ? null
                  : rust_api.VideoNoteMessageMetadata(
                      durationMillis: file.videoNote!.durationMillis,
                      width: file.videoNote!.width,
                      height: file.videoNote!.height,
                    ),
              voice: file.voice == null
                  ? null
                  : rust_api.VoiceMessageMetadata(
                      durationMillis: file.voice!.durationMillis,
                      waveform: Uint8List.fromList(file.voice!.waveform),
                    ),
            ),
          )
          .toList(growable: false),
      createdAtMillis: createdAtMillis,
      uploadExpiresAtMillis: uploadExpiresAtMillis,
      caption: caption,
      replyToMessageId: replyToMessageId,
    );

    return _fileTransferSummary(transfer);
  }

  @override
  Future<FileTransferSummary> forwardFileOffer({
    required String sourceContactUserId,
    required String targetContactUserId,
    required String sourceMessageId,
    required int createdAtMillis,
    required int uploadExpiresAtMillis,
  }) async {
    final transfer = await rust_api.forwardFileOffer(
      databasePath: databasePath,
      sourceContactUserId: sourceContactUserId,
      targetContactUserId: targetContactUserId,
      sourceMessageId: sourceMessageId,
      createdAtMillis: createdAtMillis,
      uploadExpiresAtMillis: uploadExpiresAtMillis,
    );

    return _fileTransferSummary(transfer);
  }

  @override
  Future<FileTransferSummary> uploadFileTransfer({
    required String transferId,
    required int nowMillis,
  }) async {
    final transfer = await rust_api.uploadFileTransfer(
      databasePath: databasePath,
      transferId: transferId,
      nowMillis: nowMillis,
    );

    return _fileTransferSummary(transfer);
  }

  @override
  Stream<FileUploadProgress> uploadFileTransferWithProgress({
    required String transferId,
    required int nowMillis,
  }) {
    return rust_api
        .uploadFileTransferWithProgress(
          databasePath: databasePath,
          transferId: transferId,
          nowMillis: nowMillis,
        )
        .map(_fileUploadProgress);
  }

  @override
  Future<void> cancelFileTransferUpload({required String transferId}) async {
    await rust_api.cancelFileTransferUpload(transferId: transferId);
  }

  @override
  Future<FileTransferSummary> downloadFileTransfer({
    required String transferId,
    required String outputDir,
    required int nowMillis,
  }) async {
    final transfer = await rust_api.downloadFileTransfer(
      databasePath: databasePath,
      transferId: transferId,
      outputDir: outputDir,
      nowMillis: nowMillis,
    );

    return _fileTransferSummary(transfer);
  }

  @override
  Stream<FileDownloadProgress> downloadFileTransferWithProgress({
    required String transferId,
    required String outputDir,
    required int nowMillis,
  }) {
    return rust_api
        .downloadFileTransferWithProgress(
          databasePath: databasePath,
          transferId: transferId,
          outputDir: outputDir,
          nowMillis: nowMillis,
        )
        .map(_fileDownloadProgress);
  }

  @override
  Future<void> cancelFileTransferDownload({required String transferId}) async {
    await rust_api.cancelFileTransferDownload(transferId: transferId);
  }

  @override
  Future<FileTransferSummary> getFileTransfer({
    required String transferId,
  }) async {
    final transfer = await rust_api.getFileTransfer(
      databasePath: databasePath,
      transferId: transferId,
    );

    return _fileTransferSummary(transfer);
  }

  @override
  Future<MailboxSyncSummary> syncMailbox({required int nowMillis}) async {
    final summary = await rust_api.syncMailbox(
      databasePath: databasePath,
      nowMillis: nowMillis,
    );

    return MailboxSyncSummary(
      receivedMessages: summary.receivedMessages.toInt(),
      joinAcks: summary.joinAcks.toInt(),
      acknowledgedMessages: summary.acknowledgedMessages.toInt(),
      callSignalApplications: summary.callSignalApplications
          .map(_callSignalApplySummary)
          .toList(growable: false),
    );
  }

  @override
  Stream<MailboxStreamEvent> watchMailboxStream({required String streamId}) {
    return rust_api
        .watchMailboxStream(databasePath: databasePath, streamId: streamId)
        .map(
          (event) => MailboxStreamEvent(
            kind: event.kind,
            activeStreamCount: event.activeStreamCount.toInt(),
            totalEndpointCount: event.totalEndpointCount.toInt(),
            allEndpointsStreaming: event.allEndpointsStreaming,
            endpoint: event.endpoint,
            messageId: event.messageId,
            receivedAtMillis: event.receivedAtMillis?.toInt(),
          ),
        );
  }

  @override
  Future<void> cancelMailboxStream({required String streamId}) async {
    await rust_api.cancelMailboxStream(streamId: streamId);
  }

  @override
  Future<CallSessionSummary> startVoiceCall({
    required String contactUserId,
    required int nowMillis,
  }) async {
    final session = await rust_api.startVoiceCall(
      databasePath: databasePath,
      contactUserId: contactUserId,
      nowMillis: nowMillis,
    );

    return _callSessionSummary(session);
  }

  @override
  Future<CallSessionSummary> acceptCall({
    required String callId,
    required int nowMillis,
  }) async {
    final session = await rust_api.acceptCall(
      databasePath: databasePath,
      callId: callId,
      nowMillis: nowMillis,
    );

    return _callSessionSummary(session);
  }

  @override
  Future<CallSessionSummary> declineCall({
    required String callId,
    required int nowMillis,
    String? reason,
  }) async {
    final session = await rust_api.declineCall(
      databasePath: databasePath,
      callId: callId,
      nowMillis: nowMillis,
      reason: reason,
    );

    return _callSessionSummary(session);
  }

  @override
  Future<CallSessionSummary> hangUpCall({
    required String callId,
    required int nowMillis,
  }) async {
    final session = await rust_api.hangUpCall(
      databasePath: databasePath,
      callId: callId,
      nowMillis: nowMillis,
    );

    return _callSessionSummary(session);
  }

  @override
  Future<List<CallSessionSummary>> listCallHistory({
    required String contactUserId,
    int limit = 50,
  }) async {
    final sessions = await rust_api.listCallHistory(
      databasePath: databasePath,
      contactUserId: contactUserId,
      limit: limit,
    );

    return sessions.map(_callSessionSummary).toList(growable: false);
  }

  @override
  Future<CallRelayCredentialsSummary> fetchCallRelayCredentials({
    required String callId,
    required int nowMillis,
  }) async {
    final credentials = await rust_api.fetchCallRelayCredentials(
      databasePath: databasePath,
      callId: callId,
      nowMillis: nowMillis,
    );

    return _callRelayCredentialsSummary(credentials);
  }

  @override
  Future<CallSignalApplySummary> applyCallSignalMessage({
    required String messageId,
    required int nowMillis,
  }) async {
    final summary = await rust_api.applyCallSignalMessage(
      databasePath: databasePath,
      messageId: messageId,
      nowMillis: nowMillis,
    );

    return _callSignalApplySummary(summary);
  }

  @override
  Future<void> sendCallOffer({
    required String callId,
    required String sdp,
    int revision = 1,
    required int nowMillis,
  }) {
    return rust_api.sendCallOffer(
      databasePath: databasePath,
      callId: callId,
      sdp: sdp,
      revision: BigInt.from(revision),
      nowMillis: nowMillis,
    );
  }

  @override
  Future<void> sendCallAnswer({
    required String callId,
    required String sdp,
    int revision = 1,
    required int nowMillis,
  }) {
    return rust_api.sendCallAnswer(
      databasePath: databasePath,
      callId: callId,
      sdp: sdp,
      revision: BigInt.from(revision),
      nowMillis: nowMillis,
    );
  }

  @override
  Future<void> sendCallIceCandidate({
    required String callId,
    required String candidate,
    String? sdpMid,
    int? sdpMLineIndex,
    int revision = 1,
    required int nowMillis,
  }) {
    return rust_api.sendCallIceCandidate(
      databasePath: databasePath,
      callId: callId,
      candidate: candidate,
      sdpMid: sdpMid,
      sdpMlineIndex: sdpMLineIndex,
      revision: BigInt.from(revision),
      nowMillis: nowMillis,
    );
  }

  @override
  Future<void> sendPresenceUpdate({
    required String contactUserId,
    required int lastSeenAtMillis,
    required int onlineUntilMillis,
    required int nowMillis,
  }) {
    return rust_api.sendPresenceUpdate(
      databasePath: databasePath,
      contactUserId: contactUserId,
      lastSeenAtMillis: lastSeenAtMillis,
      onlineUntilMillis: onlineUntilMillis,
      nowMillis: nowMillis,
    );
  }

  @override
  Future<RelaySummary> addRelay({
    required String endpoint,
    required int nowMillis,
  }) async {
    final relay = await rust_api.addRelay(
      databasePath: databasePath,
      endpoint: endpoint,
      nowMillis: nowMillis,
    );

    return _relaySummary(relay);
  }

  @override
  Future<RelayStatusSummary> checkRelayStatus({
    required String endpoint,
    required int nowMillis,
  }) async {
    final status = await rust_api.checkRelayStatus(
      endpoint: endpoint,
      nowMillis: nowMillis,
    );

    return RelayStatusSummary(status: status.status);
  }

  @override
  Future<RelayRefreshSummary> refreshRelays({required int nowMillis}) async {
    final summary = await rust_api.refreshRelays(
      databasePath: databasePath,
      nowMillis: nowMillis,
    );

    return RelayRefreshSummary(
      refreshedCount: summary.refreshedCount.toInt(),
      failedCount: summary.failedCount.toInt(),
    );
  }

  @override
  Future<NodeSummary> addNode({
    required String endpoint,
    required int nowMillis,
  }) async {
    final node = await rust_api.addNode(
      databasePath: databasePath,
      endpoint: endpoint,
      nowMillis: nowMillis,
    );

    return _nodeSummary(node);
  }

  @override
  Future<void> removeNode({required String nodeId}) {
    return rust_api.removeNode(databasePath: databasePath, nodeId: nodeId);
  }

  @override
  Future<NodeStatusSummary> checkNodeStatus({
    required String endpoint,
    required int nowMillis,
  }) async {
    final status = await rust_api.checkNodeStatus(
      endpoint: endpoint,
      nowMillis: nowMillis,
    );

    return NodeStatusSummary(status: status.status);
  }

  @override
  Future<NodeRefreshSummary> refreshNodes({required int nowMillis}) async {
    final summary = await rust_api.refreshNodes(
      databasePath: databasePath,
      nowMillis: nowMillis,
    );

    return NodeRefreshSummary(
      refreshedCount: summary.refreshedCount.toInt(),
      failedCount: summary.failedCount.toInt(),
    );
  }

  @override
  Future<NetworkStateSummary> networkState({required int nowMillis}) async {
    final summary = await rust_api.networkState(
      databasePath: databasePath,
      nowMillis: nowMillis,
    );

    return NetworkStateSummary(state: summary.state);
  }

  @override
  Future<ClientIdentitySummary> createIdentity({
    required String displayName,
    required String passphrase,
    required int createdAtMillis,
  }) async {
    final identity = await rust_api.createIdentity(
      databasePath: databasePath,
      displayName: displayName,
      passphrase: passphrase,
      createdAtMillis: createdAtMillis,
    );

    return _clientIdentitySummary(identity);
  }

  @override
  Future<ClientIdentitySummary> unlockIdentity({
    required String passphrase,
  }) async {
    final identity = await rust_api.unlockIdentity(
      databasePath: databasePath,
      passphrase: passphrase,
    );

    return _clientIdentitySummary(identity);
  }

  @override
  Future<String> exportIdentity({required String passphrase}) {
    return rust_api.exportIdentity(
      databasePath: databasePath,
      passphrase: passphrase,
    );
  }

  @override
  Future<BackupExportSummary> exportBackup({
    required String passphrase,
    required bool includeMessages,
    required bool includeMedia,
    required int createdAtMillis,
  }) async {
    final summary = await rust_api.exportBackup(
      databasePath: databasePath,
      passphrase: passphrase,
      options: rust_api.BackupExportOptions(
        includeMessages: includeMessages,
        includeMedia: includeMedia,
        mediaBaseDirectory: null,
      ),
      createdAtMillis: createdAtMillis,
    );

    return _backupExportSummary(summary);
  }

  @override
  Future<BackupImportSummary> importBackup({
    required List<int> backupBytes,
    required String passphrase,
    required int importedAtMillis,
  }) async {
    final mediaDirectory = await _backupMediaDirectory(
      importedAtMillis: importedAtMillis,
    );
    final summary = await rust_api.importBackup(
      databasePath: databasePath,
      backupBytes: backupBytes,
      passphrase: passphrase,
      importedAtMillis: importedAtMillis,
      mediaRestoreDirectory: mediaDirectory,
    );

    return _backupImportSummary(summary);
  }

  @override
  Future<BackupSummary> inspectBackup({
    required List<int> backupBytes,
    required String passphrase,
  }) async {
    final summary = await rust_api.inspectBackup(
      backupBytes: backupBytes,
      passphrase: passphrase,
    );

    return _backupSummary(summary);
  }

  @override
  Future<ClientIdentitySummary> importIdentity({
    required String bundleJson,
    required String passphrase,
    required int importedAtMillis,
  }) async {
    final identity = await rust_api.importIdentity(
      databasePath: databasePath,
      bundleJson: bundleJson,
      passphrase: passphrase,
      importedAtMillis: importedAtMillis,
    );

    return _clientIdentitySummary(identity);
  }

  @override
  Future<ClientIdentitySummary> renameIdentity({
    required String passphrase,
    required String displayName,
    required int updatedAtMillis,
  }) async {
    final identity = await rust_api.renameIdentity(
      databasePath: databasePath,
      passphrase: passphrase,
      displayName: displayName,
      updatedAtMillis: updatedAtMillis,
    );

    return _clientIdentitySummary(identity);
  }

  @override
  Future<ClientIdentitySummary> updateAvatar({
    required List<int> bytes,
    required String mimeType,
    required int width,
    required int height,
    required int nowMillis,
  }) async {
    final identity = await rust_api.updateAvatar(
      databasePath: databasePath,
      bytes: bytes,
      mimeType: mimeType,
      width: width,
      height: height,
      nowMillis: nowMillis,
    );

    return _clientIdentitySummary(identity);
  }

  @override
  Future<ClientIdentitySummary> removeAvatar({required int nowMillis}) async {
    final identity = await rust_api.removeAvatar(
      databasePath: databasePath,
      nowMillis: nowMillis,
    );

    return _clientIdentitySummary(identity);
  }

  @override
  Future<InviteSummary> acceptInvite({
    required String inviteCode,
    required int importedAtMillis,
  }) async {
    final invite = await rust_api.acceptInvite(
      databasePath: databasePath,
      inviteCode: inviteCode,
      importedAtMillis: importedAtMillis,
    );

    return InviteSummary(
      inviterUserId: invite.inviterUserId,
      relayCount: invite.relayCount.toInt(),
    );
  }

  @override
  Future<String> createInvite({
    required int createdAtMillis,
    required int expiresAtMillis,
  }) {
    return rust_api.createInvite(
      databasePath: databasePath,
      createdAtMillis: createdAtMillis,
      expiresAtMillis: expiresAtMillis,
    );
  }

  @override
  Future<void> resetIdentity() {
    return rust_api.resetIdentity(databasePath: databasePath);
  }

  Future<String> _backupMediaDirectory({required int importedAtMillis}) async {
    final directory = await getApplicationDocumentsDirectory();
    final mediaRoot = Directory(
      [directory.path, 'restored-media'].join(Platform.pathSeparator),
    );
    await mediaRoot.create(recursive: true);

    for (var suffix = 0; ; suffix += 1) {
      final directoryName = suffix == 0
          ? '$importedAtMillis'
          : '$importedAtMillis-$suffix';
      final media = Directory(
        [mediaRoot.path, directoryName].join(Platform.pathSeparator),
      );
      final entityType = await FileSystemEntity.type(
        media.path,
        followLinks: false,
      );
      if (entityType != FileSystemEntityType.notFound) {
        continue;
      }

      await media.create();
      return media.path;
    }
  }

  ClientIdentitySummary _clientIdentitySummary(
    rust_api.IdentitySummary identity,
  ) {
    return ClientIdentitySummary(
      userId: identity.userId,
      displayName: identity.displayName,
      publicKey: identity.publicKey,
      deviceCount: identity.deviceCount.toInt(),
      avatarHash: identity.avatarHash,
      avatarMimeType: identity.avatarMimeType,
      avatarBytes: identity.avatarBytes,
    );
  }

  BackupExportSummary _backupExportSummary(
    rust_api.BackupExportSummary summary,
  ) {
    return BackupExportSummary(
      bytes: summary.bytes,
      sizeBytes: summary.sizeBytes.toInt(),
      includesMessages: summary.includesMessages,
      includesMedia: summary.includesMedia,
    );
  }

  BackupImportSummary _backupImportSummary(
    rust_api.BackupImportSummary summary,
  ) {
    return BackupImportSummary(
      userId: summary.userId,
      displayName: summary.displayName,
      contactsCount: summary.contactsCount.toInt(),
      relaysCount: summary.relaysCount.toInt(),
      nodesCount: summary.nodesCount.toInt(),
      messagesCount: summary.messagesCount.toInt(),
      mediaFilesCount: summary.mediaFilesCount.toInt(),
    );
  }

  BackupSummary _backupSummary(rust_api.BackupSummary summary) {
    return BackupSummary(
      userId: summary.userId,
      displayName: summary.displayName,
      createdAtMillis: summary.createdAtMillis,
      includesMessages: summary.includesMessages,
      includesMedia: summary.includesMedia,
    );
  }

  RelaySummary _relaySummary(rust_api.RelaySummary relay) {
    return RelaySummary(
      relayId: relay.relayId,
      endpointCount: relay.endpointCount.toInt(),
      endpoints: relay.endpoints,
      capabilities: relay.capabilities,
      expiresAtMillis: relay.expiresAtMillis,
    );
  }

  NodeSummary _nodeSummary(rust_api.NodeSummary node) {
    return NodeSummary(
      nodeId: node.nodeId,
      endpointCount: node.endpointCount.toInt(),
      endpoints: node.endpoints
          .map(_nodeEndpointSummary)
          .toList(growable: false),
      capabilities: node.capabilities,
      issuedAtMillis: node.issuedAtMillis,
      expiresAtMillis: node.expiresAtMillis,
      sources: node.sources,
      status: NodeStatusSummary(status: node.status.status),
    );
  }

  NodeEndpointSummary _nodeEndpointSummary(
    rust_api.NodeEndpointSummary endpoint,
  ) {
    return NodeEndpointSummary(
      endpointId: endpoint.endpointId,
      transport: endpoint.transport,
      address: endpoint.address,
      priority: endpoint.priority,
      declaredCost: endpoint.declaredCost,
      score: NodeStatusSummary(status: endpoint.score.status),
      lastEffectiveCost: endpoint.lastEffectiveCost,
    );
  }

  CallSessionSummary _callSessionSummary(rust_api.CallSessionSummary session) {
    return CallSessionSummary(
      callId: session.callId,
      contactUserId: session.contactUserId,
      direction: session.direction,
      mediaKind: session.mediaKind,
      status: session.status,
      startedAtMillis: session.startedAtMillis,
      answeredAtMillis: session.answeredAtMillis,
      endedAtMillis: session.endedAtMillis,
      endReason: session.endReason,
      selectedCandidateType: session.selectedCandidateType,
      usedRelayNodeId: session.usedRelayNodeId,
      usedTurnTransport: session.usedTurnTransport,
      setupTimeMs: session.setupTimeMs?.toInt(),
      iceConnectedTimeMs: session.iceConnectedTimeMs?.toInt(),
      packetLossPpm: session.packetLossPpm,
      rttMs: session.rttMs,
      jitterMs: session.jitterMs,
    );
  }

  CallRelayCredentialsSummary _callRelayCredentialsSummary(
    rust_api.CallRelayCredentialsSummary credentials,
  ) {
    return CallRelayCredentialsSummary(
      nodeId: credentials.nodeId,
      iceServers: credentials.iceServers
          .map(_iceServerSummary)
          .toList(growable: false),
      realm: credentials.realm,
      expiresAtMillis: credentials.expiresAtMillis,
    );
  }

  IceServerSummary _iceServerSummary(rust_api.IceServerSummary server) {
    return IceServerSummary(
      urls: server.urls,
      username: server.username,
      credential: server.credential,
    );
  }

  CallSignalApplySummary _callSignalApplySummary(
    rust_api.CallSignalApplySummary summary,
  ) {
    return CallSignalApplySummary(
      callId: summary.callId,
      status: summary.status,
      changed: summary.changed,
      buffered: summary.buffered,
      appliedBufferedEvents: summary.appliedBufferedEvents.toInt(),
      ignoredReason: summary.ignoredReason,
      signals: summary.signals
          .map(_appliedCallSignalSummary)
          .toList(growable: false),
    );
  }

  AppliedCallSignalSummary _appliedCallSignalSummary(
    rust_api.AppliedCallSignalSummary signal,
  ) {
    return AppliedCallSignalSummary(
      kind: signal.kind,
      callId: signal.callId,
      contactUserId: signal.contactUserId,
      mediaKind: signal.mediaKind,
      startedAtMillis: signal.startedAtMillis,
      sdp: signal.sdp,
      candidate: signal.candidate,
      sdpMid: signal.sdpMid,
      sdpMLineIndex: signal.sdpMlineIndex?.toInt(),
      revision: signal.revision?.toInt(),
    );
  }

  ChatMessageSummary _chatMessageSummary(rust_api.ChatMessageSummary message) {
    return ChatMessageSummary(
      messageId: message.messageId,
      senderUserId: message.senderUserId,
      recipientUserId: message.recipientUserId,
      text: message.text,
      createdAtMillis: message.createdAtMillis,
      isOutgoing: message.isOutgoing,
      editedAtMillis: message.editedAtMillis,
      isEdited: message.isEdited,
      isPendingDelete: message.isPendingDelete,
      deliveryStatus: message.deliveryStatus,
      fileTransfer: message.fileTransfer == null
          ? null
          : _fileTransferSummary(message.fileTransfer!),
      reply: message.reply == null ? null : _chatReplySummary(message.reply!),
      forwarded: message.forwarded == null
          ? null
          : _chatForwardSummary(message.forwarded!),
      reactions: message.reactions
          .map(_chatReactionSummary)
          .toList(growable: false),
    );
  }

  ChatReplySummary _chatReplySummary(rust_api.ChatReplySummary reply) {
    return ChatReplySummary(
      messageId: reply.messageId,
      authorUserId: reply.authorUserId,
      previewText: reply.previewText,
      fileName: reply.fileName,
    );
  }

  ChatForwardSummary _chatForwardSummary(
    rust_api.ChatForwardSummary forwarded,
  ) {
    return ChatForwardSummary(
      sourceMessageId: forwarded.sourceMessageId,
      sourceAuthorUserId: forwarded.sourceAuthorUserId,
      sourceAuthorName: forwarded.sourceAuthorName,
      originalSentAtMillis: forwarded.originalSentAtMillis,
    );
  }

  ChatReactionSummary _chatReactionSummary(
    rust_api.ChatReactionSummary reaction,
  ) {
    return ChatReactionSummary(
      reactionKey: reaction.reactionKey,
      emoji: reaction.emoji,
      count: reaction.count.toInt(),
      reactedByMe: reaction.reactedByMe,
      userIds: reaction.userIds,
    );
  }

  rust_api.ChatMessageCursor? _rustChatMessageCursor(
    ChatMessageCursor? cursor,
  ) {
    if (cursor == null) {
      return null;
    }

    return rust_api.ChatMessageCursor(
      createdAtMillis: cursor.createdAtMillis,
      messageId: cursor.messageId,
    );
  }

  rust_api.ChatMessageSearchCursor? _rustChatMessageSearchCursor(
    ChatMessageSearchCursor? cursor,
  ) {
    if (cursor == null) {
      return null;
    }

    return rust_api.ChatMessageSearchCursor(
      createdAtMillis: cursor.createdAtMillis,
      contactUserId: cursor.contactUserId,
      messageId: cursor.messageId,
    );
  }

  ChatMessageSearchResult _chatMessageSearchResult(
    rust_api.ChatMessageSearchResult result,
  ) {
    return ChatMessageSearchResult(
      messageId: result.messageId,
      contactUserId: result.contactUserId,
      senderUserId: result.senderUserId,
      recipientUserId: result.recipientUserId,
      createdAtMillis: result.createdAtMillis,
      previewText: result.previewText,
      matchedFileName: result.matchedFileName,
      fileTransferId: result.fileTransferId,
    );
  }

  FileTransferSummary _fileTransferSummary(
    rust_api.FileTransferSummary transfer,
  ) {
    return FileTransferSummary(
      transferId: transfer.transferId,
      messageId: transfer.messageId,
      contactUserId: transfer.contactUserId,
      direction: transfer.direction,
      status: transfer.status,
      presentation: transfer.presentation,
      caption: transfer.caption,
      totalSize: transfer.totalSize.toInt(),
      createdAtMillis: transfer.createdAtMillis,
      readyAtMillis: transfer.readyAtMillis,
      expiresAtMillis: transfer.expiresAtMillis,
      files: transfer.files.map(_fileItemSummary).toList(growable: false),
    );
  }

  FileItemSummary _fileItemSummary(rust_api.FileItemSummary item) {
    return FileItemSummary(
      fileId: item.fileId,
      fileName: item.fileName,
      mimeType: item.mimeType,
      presentation: item.presentation,
      size: item.size.toInt(),
      localPath: item.localPath,
      status: item.status,
      voiceDurationMillis: item.voiceDurationMillis?.toInt(),
      voiceWaveform: item.voiceWaveform,
      videoNoteDurationMillis: item.videoNoteDurationMillis?.toInt(),
      videoNoteWidth: item.videoNoteWidth,
      videoNoteHeight: item.videoNoteHeight,
      videoNoteThumbnailMimeType: item.videoNoteThumbnailMimeType,
      videoNoteThumbnailWidth: item.videoNoteThumbnailWidth,
      videoNoteThumbnailHeight: item.videoNoteThumbnailHeight,
      videoNoteThumbnailBytes: item.videoNoteThumbnailBytes,
    );
  }

  FileDownloadProgress _fileDownloadProgress(
    rust_api.FileDownloadProgress progress,
  ) {
    return FileDownloadProgress(
      transferId: progress.transferId,
      fileId: progress.fileId,
      fileName: progress.fileName,
      downloadedBytes: progress.downloadedBytes.toInt(),
      totalBytes: progress.totalBytes.toInt(),
      status: progress.status,
      error: progress.error,
    );
  }

  FileUploadProgress _fileUploadProgress(rust_api.FileUploadProgress progress) {
    return FileUploadProgress(
      transferId: progress.transferId,
      fileId: progress.fileId,
      fileName: progress.fileName,
      uploadedBytes: progress.uploadedBytes.toInt(),
      totalBytes: progress.totalBytes.toInt(),
      status: progress.status,
      error: progress.error,
    );
  }
}
