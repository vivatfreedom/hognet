import 'dart:async';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_chat_core/flutter_chat_core.dart' as chat_core;

import '../hognet_api.dart';
import '../video_note/video_note_playback_service.dart';
import 'message_context_menu.dart';
import 'video_note_message_bubble.dart';
import 'video_note_preview_visibility.dart';
import 'voice_message_bubble.dart';

typedef FileTransferContextActionsBuilder =
    List<MessageContextMenuAction> Function(FileItemSummary file);
typedef FileTransferPhotoTapHandler = void Function(FileItemSummary file);
typedef VoiceFilePlayHandler = Future<void> Function(FileItemSummary file);
typedef VoiceFileSeekHandler =
    Future<void> Function(FileItemSummary file, double progress);
typedef VideoNoteFilePlayHandler = Future<void> Function(FileItemSummary file);
typedef VideoNoteFileSeekHandler =
    Future<void> Function(FileItemSummary file, double progress);
typedef VideoNotePreviewPlaybackBuilder =
    Widget Function(FileItemSummary file, bool paused, BoxFit fit);

class FileTransferCard extends StatelessWidget {
  const FileTransferCard({
    super.key,
    required this.transfer,
    required this.isSentByMe,
    required this.timeAndStatus,
    this.onRetry,
    this.onDownloadFile,
    this.onCancelDownload,
    this.onCancelUpload,
    this.onOpenFile,
    this.onPlayVoice,
    this.onPlayVideoNote,
    this.onSeekVideoNote,
    this.downloading = false,
    this.uploading = false,
    this.downloadProgress = const {},
    this.uploadProgress = const {},
    this.activeVoiceFileId,
    this.playingVoiceFileId,
    this.voicePlaybackProgress = 0,
    this.onSeekVoice,
    this.activeVideoNoteFileId,
    this.playingVideoNoteFileId,
    this.videoNotePlaybackProgress = 0,
    this.activeVideoNotePlaybackView,
    this.videoNotePreviewPlaybackBuilder,
    this.pauseVideoNotePreviews = false,
    this.retryLabel,
    this.waitingLabel = 'Sender is uploading file',
    this.copyLabel,
    this.copiedLabel,
    this.fileContextActionsBuilder,
    this.onOpenPhoto,
    this.header,
  });

  final FileTransferSummary transfer;
  final bool isSentByMe;
  final Widget timeAndStatus;
  final VoidCallback? onRetry;
  final Future<void> Function(FileItemSummary file)? onDownloadFile;
  final Future<void> Function()? onCancelDownload;
  final Future<void> Function()? onCancelUpload;
  final Future<void> Function(FileItemSummary file)? onOpenFile;
  final VoiceFilePlayHandler? onPlayVoice;
  final VideoNoteFilePlayHandler? onPlayVideoNote;
  final VideoNoteFileSeekHandler? onSeekVideoNote;
  final bool downloading;
  final bool uploading;
  final Map<String, FileDownloadProgress> downloadProgress;
  final Map<String, FileUploadProgress> uploadProgress;
  final String? activeVoiceFileId;
  final String? playingVoiceFileId;
  final double voicePlaybackProgress;
  final VoiceFileSeekHandler? onSeekVoice;
  final String? activeVideoNoteFileId;
  final String? playingVideoNoteFileId;
  final double videoNotePlaybackProgress;
  final VideoNotePlaybackViewBuilder? activeVideoNotePlaybackView;
  final VideoNotePreviewPlaybackBuilder? videoNotePreviewPlaybackBuilder;
  final bool pauseVideoNotePreviews;
  final String? retryLabel;
  final String waitingLabel;
  final String? copyLabel;
  final String? copiedLabel;
  final FileTransferContextActionsBuilder? fileContextActionsBuilder;
  final FileTransferPhotoTapHandler? onOpenPhoto;
  final Widget? header;

  @override
  Widget build(BuildContext context) {
    final chatTheme = chat_core.ChatTheme.fromThemeData(Theme.of(context));
    final colors = chatTheme.colors;
    final backgroundColor = isSentByMe
        ? colors.primary
        : colors.surfaceContainer;
    final foregroundColor = isSentByMe ? colors.onPrimary : colors.onSurface;
    final secondaryColor = foregroundColor.withValues(alpha: 0.72);
    final voiceFile =
        transfer.files.length == 1 && transfer.presentation == 'voice'
        ? transfer.files.single
        : null;
    final videoNoteFile =
        transfer.files.length == 1 && transfer.presentation == 'video_note'
        ? transfer.files.single
        : null;
    final dedicatedBubbleFile = voiceFile ?? videoNoteFile;
    final photoFiles = dedicatedBubbleFile == null
        ? _photoFiles
        : const <FileItemSummary>[];
    final photoFileIds = photoFiles.map((file) => file.fileId).toSet();
    final rowFiles = dedicatedBubbleFile == null
        ? transfer.files
              .where((file) => !photoFileIds.contains(file.fileId))
              .toList(growable: false)
        : const <FileItemSummary>[];
    final hasPhotoGrid = photoFiles.isNotEmpty;
    final caption = transfer.caption?.trim();
    final hasCaption = caption != null && caption.isNotEmpty;
    final inlineVoiceTimeAndStatus =
        voiceFile != null && header == null && !hasCaption && onRetry == null;
    final inlineVideoNoteTimeAndStatus =
        videoNoteFile != null &&
        header == null &&
        !hasCaption &&
        onRetry == null;
    final inlineTimeAndStatus =
        inlineVoiceTimeAndStatus || inlineVideoNoteTimeAndStatus;
    final voiceIsActive =
        voiceFile != null &&
        (activeVoiceFileId ?? playingVoiceFileId) == voiceFile.fileId;
    final videoNoteIsActive =
        videoNoteFile != null &&
        (activeVideoNoteFileId ?? playingVideoNoteFileId) ==
            videoNoteFile.fileId;
    final videoNoteHasLocalFile = videoNoteFile == null
        ? false
        : _hasExistingLocalFile(videoNoteFile);
    final pauseVideoNotePreviewPlayback =
        pauseVideoNotePreviews || activeVideoNoteFileId != null;

    if (videoNoteFile != null &&
        header == null &&
        !hasCaption &&
        onRetry == null) {
      return VideoNotePreviewVisibilityBuilder(
        enabled:
            _canPreviewVideoNote(videoNoteFile) &&
            !pauseVideoNotePreviewPlayback &&
            !videoNoteIsActive,
        builder: (context, previewVisible) => VideoNoteMessageBubble(
          file: videoNoteFile,
          isSentByMe: isSentByMe,
          timeAndStatus: timeAndStatus,
          onPlay: _canPlayVideoNote(videoNoteFile)
              ? () => onPlayVideoNote!(videoNoteFile)
              : null,
          active: videoNoteIsActive,
          playing: playingVideoNoteFileId == videoNoteFile.fileId,
          progress: videoNoteIsActive ? videoNotePlaybackProgress : 0,
          playbackView: videoNoteIsActive ? activeVideoNotePlaybackView : null,
          previewPlaybackView: previewVisible
              ? ({fit = BoxFit.cover}) =>
                    videoNotePreviewPlaybackBuilder!(videoNoteFile, false, fit)
              : null,
          onSeek: _canSeekVideoNote(videoNoteFile)
              ? (progress) => onSeekVideoNote!(videoNoteFile, progress)
              : null,
          localFileAvailable: videoNoteHasLocalFile,
          onDownload: _canDownloadVideoNote(videoNoteFile)
              ? () => onDownloadFile!(videoNoteFile)
              : null,
        ),
      );
    }

    return ClipRRect(
      borderRadius: chatTheme.shape,
      child: DecoratedBox(
        decoration: BoxDecoration(color: backgroundColor),
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 320),
          child: Padding(
            padding: EdgeInsets.all(
              hasPhotoGrid
                  ? 4
                  : dedicatedBubbleFile != null
                  ? 8
                  : 12,
            ),
            child: Stack(
              children: [
                Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    if (header case final header?) ...[
                      header,
                      const SizedBox(height: 8),
                    ],
                    if (voiceFile case final voiceFile?) ...[
                      VoiceMessageBubble(
                        file: voiceFile,
                        isSentByMe: isSentByMe,
                        timeAndStatus: inlineTimeAndStatus
                            ? timeAndStatus
                            : const SizedBox.shrink(),
                        onPlay: _canPlayVoice(voiceFile)
                            ? () => onPlayVoice!(voiceFile)
                            : null,
                        active: voiceIsActive,
                        playing: playingVoiceFileId == voiceFile.fileId,
                        progress: voiceIsActive ? voicePlaybackProgress : 0,
                        onSeek: _canSeekVoice(voiceFile)
                            ? (progress) => onSeekVoice!(voiceFile, progress)
                            : null,
                        onDownload: _canDownload(voiceFile)
                            ? () => onDownloadFile!(voiceFile)
                            : null,
                      ),
                    ],
                    if (videoNoteFile case final videoNoteFile?) ...[
                      VideoNotePreviewVisibilityBuilder(
                        enabled:
                            _canPreviewVideoNote(videoNoteFile) &&
                            !pauseVideoNotePreviewPlayback &&
                            !videoNoteIsActive,
                        builder: (context, previewVisible) =>
                            VideoNoteMessageBubble(
                              file: videoNoteFile,
                              isSentByMe: isSentByMe,
                              timeAndStatus: inlineTimeAndStatus
                                  ? timeAndStatus
                                  : const SizedBox.shrink(),
                              onPlay: _canPlayVideoNote(videoNoteFile)
                                  ? () => onPlayVideoNote!(videoNoteFile)
                                  : null,
                              active: videoNoteIsActive,
                              playing:
                                  playingVideoNoteFileId ==
                                  videoNoteFile.fileId,
                              progress: videoNoteIsActive
                                  ? videoNotePlaybackProgress
                                  : 0,
                              playbackView: videoNoteIsActive
                                  ? activeVideoNotePlaybackView
                                  : null,
                              previewPlaybackView: previewVisible
                                  ? ({fit = BoxFit.cover}) =>
                                        videoNotePreviewPlaybackBuilder!(
                                          videoNoteFile,
                                          false,
                                          fit,
                                        )
                                  : null,
                              onSeek: _canSeekVideoNote(videoNoteFile)
                                  ? (progress) => onSeekVideoNote!(
                                      videoNoteFile,
                                      progress,
                                    )
                                  : null,
                              localFileAvailable: videoNoteHasLocalFile,
                              onDownload: _canDownloadVideoNote(videoNoteFile)
                                  ? () => onDownloadFile!(videoNoteFile)
                                  : null,
                            ),
                      ),
                    ],
                    if (hasPhotoGrid) ...[
                      _PhotoGrid(
                        key: Key('photo-grid-${transfer.messageId}'),
                        files: photoFiles,
                        copyLabel: copyLabel,
                        copiedLabel: copiedLabel,
                        contextActionsBuilder: fileContextActionsBuilder,
                        onOpenPhoto: onOpenPhoto,
                      ),
                      if (rowFiles.isNotEmpty || onRetry != null)
                        const SizedBox(height: 8),
                    ],
                    for (final file in rowFiles) ...[
                      _FileRow(
                        file: file,
                        transferStatus: transfer.status,
                        waitingForSender:
                            !isSentByMe && transfer.status == 'offered',
                        waitingLabel: waitingLabel,
                        downloading: downloading,
                        uploading: uploading,
                        downloadProgress: downloadProgress[file.fileId],
                        uploadProgress: uploadProgress[file.fileId],
                        color: foregroundColor,
                        secondaryColor: secondaryColor,
                        onCancelDownload: onCancelDownload,
                        onCancelUpload: onCancelUpload,
                        onDownload: _canDownload(file)
                            ? () => onDownloadFile!(file)
                            : null,
                        onOpen: _canOpen(file) ? () => onOpenFile!(file) : null,
                        copyLabel: copyLabel,
                        copiedLabel: copiedLabel,
                        contextMenuActions:
                            fileContextActionsBuilder?.call(file) ?? const [],
                      ),
                      if (file != rowFiles.last) const SizedBox(height: 8),
                    ],
                    if (hasCaption) ...[
                      if (voiceFile != null ||
                          videoNoteFile != null ||
                          hasPhotoGrid ||
                          rowFiles.isNotEmpty)
                        const SizedBox(height: 8),
                      Text(
                        key: Key('file-caption-${transfer.messageId}'),
                        caption,
                        style: chatTheme.typography.bodyMedium.copyWith(
                          color: foregroundColor,
                        ),
                      ),
                    ],
                    if (onRetry case final retry?) ...[
                      const SizedBox(height: 8),
                      TextButton.icon(
                        key: Key('retry-file-transfer-${transfer.transferId}'),
                        onPressed: retry,
                        style: TextButton.styleFrom(
                          foregroundColor: foregroundColor,
                          padding: EdgeInsets.zero,
                          minimumSize: const Size(0, 32),
                          tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                        ),
                        icon: const Icon(Icons.refresh, size: 16),
                        label: Text(retryLabel ?? 'Retry'),
                      ),
                    ],
                    if (!inlineTimeAndStatus) ...[
                      const SizedBox(height: 8),
                      Opacity(opacity: 0, child: timeAndStatus),
                    ],
                  ],
                ),
                if (!inlineTimeAndStatus)
                  Positioned.directional(
                    textDirection: Directionality.of(context),
                    end: 0,
                    bottom: 0,
                    child: timeAndStatus,
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  bool _canOpen(FileItemSummary file) {
    return onOpenFile != null &&
        file.localPath != null &&
        file.localPath!.isNotEmpty;
  }

  bool _canDownload(FileItemSummary file) {
    return onDownloadFile != null &&
        !downloading &&
        (transfer.status == 'ready' || transfer.status == 'downloading') &&
        (file.localPath == null || file.localPath!.isEmpty);
  }

  bool _canPlayVoice(FileItemSummary file) {
    return onPlayVoice != null &&
        file.localPath != null &&
        file.localPath!.isNotEmpty;
  }

  bool _canSeekVoice(FileItemSummary file) {
    return onSeekVoice != null &&
        file.localPath != null &&
        file.localPath!.isNotEmpty &&
        (file.voiceDurationMillis ?? 0) > 0;
  }

  bool _canPlayVideoNote(FileItemSummary file) {
    return onPlayVideoNote != null && _hasExistingLocalFile(file);
  }

  bool _canDownloadVideoNote(FileItemSummary file) {
    return onDownloadFile != null &&
        !downloading &&
        (transfer.status == 'ready' || transfer.status == 'downloading') &&
        !_hasExistingLocalFile(file);
  }

  bool _canSeekVideoNote(FileItemSummary file) {
    return onSeekVideoNote != null &&
        _hasExistingLocalFile(file) &&
        (file.videoNoteDurationMillis ?? 0) > 0;
  }

  bool _canPreviewVideoNote(FileItemSummary file) {
    return videoNotePreviewPlaybackBuilder != null &&
        _hasExistingLocalFile(file);
  }

  bool _hasExistingLocalFile(FileItemSummary file) {
    final localPath = file.localPath;
    if (localPath == null || localPath.isEmpty) {
      return false;
    }
    try {
      return File(localPath).existsSync();
    } on FileSystemException {
      return false;
    }
  }

  List<FileItemSummary> get _photoFiles {
    if (uploading || downloading || onOpenPhoto == null) {
      return const [];
    }

    return transfer.files.where(_isLocalImageFile).toList(growable: false);
  }
}

class _PhotoGrid extends StatelessWidget {
  const _PhotoGrid({
    super.key,
    required this.files,
    required this.copyLabel,
    required this.copiedLabel,
    required this.contextActionsBuilder,
    required this.onOpenPhoto,
  });

  final List<FileItemSummary> files;
  final String? copyLabel;
  final String? copiedLabel;
  final FileTransferContextActionsBuilder? contextActionsBuilder;
  final FileTransferPhotoTapHandler? onOpenPhoto;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final width = constraints.maxWidth.isFinite
            ? constraints.maxWidth
            : 312.0;
        final height = _gridHeight(width, files.length);
        final visibleFiles = files.take(4).toList(growable: false);

        return SizedBox(
          width: width,
          height: height,
          child: switch (visibleFiles.length) {
            1 => _PhotoTile(
              file: visibleFiles[0],
              copyLabel: copyLabel,
              copiedLabel: copiedLabel,
              contextActions: _contextActions(visibleFiles[0]),
              onOpenPhoto: onOpenPhoto,
            ),
            2 => Row(
              children: [
                Expanded(
                  child: _PhotoTile(
                    file: visibleFiles[0],
                    copyLabel: copyLabel,
                    copiedLabel: copiedLabel,
                    contextActions: _contextActions(visibleFiles[0]),
                    onOpenPhoto: onOpenPhoto,
                  ),
                ),
                const SizedBox(width: 4),
                Expanded(
                  child: _PhotoTile(
                    file: visibleFiles[1],
                    copyLabel: copyLabel,
                    copiedLabel: copiedLabel,
                    contextActions: _contextActions(visibleFiles[1]),
                    onOpenPhoto: onOpenPhoto,
                  ),
                ),
              ],
            ),
            3 => Row(
              children: [
                Expanded(
                  flex: 2,
                  child: _PhotoTile(
                    file: visibleFiles[0],
                    copyLabel: copyLabel,
                    copiedLabel: copiedLabel,
                    contextActions: _contextActions(visibleFiles[0]),
                    onOpenPhoto: onOpenPhoto,
                  ),
                ),
                const SizedBox(width: 4),
                Expanded(
                  child: Column(
                    children: [
                      Expanded(
                        child: _PhotoTile(
                          file: visibleFiles[1],
                          copyLabel: copyLabel,
                          copiedLabel: copiedLabel,
                          contextActions: _contextActions(visibleFiles[1]),
                          onOpenPhoto: onOpenPhoto,
                        ),
                      ),
                      const SizedBox(height: 4),
                      Expanded(
                        child: _PhotoTile(
                          file: visibleFiles[2],
                          copyLabel: copyLabel,
                          copiedLabel: copiedLabel,
                          contextActions: _contextActions(visibleFiles[2]),
                          onOpenPhoto: onOpenPhoto,
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
            _ => Column(
              children: [
                Expanded(
                  child: Row(
                    children: [
                      Expanded(
                        child: _PhotoTile(
                          file: visibleFiles[0],
                          copyLabel: copyLabel,
                          copiedLabel: copiedLabel,
                          contextActions: _contextActions(visibleFiles[0]),
                          onOpenPhoto: onOpenPhoto,
                        ),
                      ),
                      const SizedBox(width: 4),
                      Expanded(
                        child: _PhotoTile(
                          file: visibleFiles[1],
                          copyLabel: copyLabel,
                          copiedLabel: copiedLabel,
                          contextActions: _contextActions(visibleFiles[1]),
                          onOpenPhoto: onOpenPhoto,
                        ),
                      ),
                    ],
                  ),
                ),
                const SizedBox(height: 4),
                Expanded(
                  child: Row(
                    children: [
                      Expanded(
                        child: _PhotoTile(
                          file: visibleFiles[2],
                          copyLabel: copyLabel,
                          copiedLabel: copiedLabel,
                          contextActions: _contextActions(visibleFiles[2]),
                          onOpenPhoto: onOpenPhoto,
                        ),
                      ),
                      const SizedBox(width: 4),
                      Expanded(
                        child: _PhotoTile(
                          file: visibleFiles[3],
                          copyLabel: copyLabel,
                          copiedLabel: copiedLabel,
                          contextActions: _contextActions(visibleFiles[3]),
                          onOpenPhoto: onOpenPhoto,
                          hiddenCount: files.length > 4 ? files.length - 4 : 0,
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          },
        );
      },
    );
  }

  List<MessageContextMenuAction> _contextActions(FileItemSummary file) {
    return contextActionsBuilder?.call(file) ?? const [];
  }
}

class _PhotoTile extends StatelessWidget {
  const _PhotoTile({
    required this.file,
    required this.copyLabel,
    required this.copiedLabel,
    required this.contextActions,
    required this.onOpenPhoto,
    this.hiddenCount = 0,
  });

  final FileItemSummary file;
  final String? copyLabel;
  final String? copiedLabel;
  final List<MessageContextMenuAction> contextActions;
  final FileTransferPhotoTapHandler? onOpenPhoto;
  final int hiddenCount;

  @override
  Widget build(BuildContext context) {
    final localPath = file.localPath;
    final child = MouseRegion(
      cursor: SystemMouseCursors.click,
      child: GestureDetector(
        key: Key('photo-thumbnail-${file.fileId}'),
        behavior: HitTestBehavior.opaque,
        onTap: onOpenPhoto == null ? null : () => onOpenPhoto!(file),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(8),
          child: Stack(
            fit: StackFit.expand,
            children: [
              if (localPath == null)
                const ColoredBox(color: Colors.black12)
              else
                Image.file(
                  File(localPath),
                  fit: BoxFit.cover,
                  errorBuilder: (context, error, stackTrace) =>
                      const ColoredBox(
                        color: Colors.black26,
                        child: Center(child: Icon(Icons.broken_image_outlined)),
                      ),
                ),
              if (hiddenCount > 0)
                ColoredBox(
                  color: Colors.black.withValues(alpha: 0.48),
                  child: Center(
                    child: Text(
                      '+$hiddenCount',
                      style: Theme.of(context).textTheme.headlineMedium
                          ?.copyWith(
                            color: Colors.white,
                            fontWeight: FontWeight.w800,
                          ),
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );

    final copyLabel = this.copyLabel;
    final copiedLabel = this.copiedLabel;
    if (contextActions.isEmpty || copyLabel == null || copiedLabel == null) {
      return child;
    }

    return MessageContextMenu(
      messageText: file.fileName,
      copyLabel: copyLabel,
      copiedLabel: copiedLabel,
      actions: contextActions,
      child: child,
    );
  }
}

class _FileRow extends StatelessWidget {
  const _FileRow({
    required this.file,
    required this.transferStatus,
    required this.waitingForSender,
    required this.waitingLabel,
    required this.downloading,
    required this.uploading,
    required this.downloadProgress,
    required this.uploadProgress,
    required this.color,
    required this.secondaryColor,
    this.onCancelDownload,
    this.onCancelUpload,
    this.onDownload,
    this.onOpen,
    this.copyLabel,
    this.copiedLabel,
    this.contextMenuActions = const [],
  });

  final FileItemSummary file;
  final String transferStatus;
  final bool waitingForSender;
  final String waitingLabel;
  final bool downloading;
  final bool uploading;
  final FileDownloadProgress? downloadProgress;
  final FileUploadProgress? uploadProgress;
  final Color color;
  final Color secondaryColor;
  final Future<void> Function()? onCancelDownload;
  final Future<void> Function()? onCancelUpload;
  final Future<void> Function()? onDownload;
  final Future<void> Function()? onOpen;
  final String? copyLabel;
  final String? copiedLabel;
  final List<MessageContextMenuAction> contextMenuActions;

  @override
  Widget build(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    final action = _action;

    final row = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        _FileActionIcon(
          action: action,
          file: file,
          color: color,
          onCancelDownload: onCancelDownload,
          onCancelUpload: onCancelUpload,
        ),
        const SizedBox(width: 10),
        Flexible(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                file.fileName,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: textTheme.bodyMedium?.copyWith(
                  color: color,
                  fontWeight: FontWeight.w700,
                ),
              ),
              const SizedBox(height: 2),
              _FileStatusLine(
                file: file,
                action: action,
                waitingLabel: waitingLabel,
                downloadProgress: downloadProgress,
                uploadProgress: uploadProgress,
                style: textTheme.labelMedium?.copyWith(color: secondaryColor),
              ),
            ],
          ),
        ),
        if (action == _FileAction.open) ...[
          const SizedBox(width: 10),
          Icon(Icons.open_in_new, size: 16, color: secondaryColor),
        ],
      ],
    );

    final tap = switch (action) {
      _FileAction.download => onDownload,
      _FileAction.open => onOpen,
      _ => null,
    };

    final child = tap == null
        ? row
        : MouseRegion(
            cursor: SystemMouseCursors.click,
            child: GestureDetector(
              key: switch (action) {
                _FileAction.download => Key('download-file-${file.fileId}'),
                _FileAction.open => Key('open-file-${file.fileId}'),
                _ => null,
              },
              behavior: HitTestBehavior.opaque,
              onTap: () => unawaited(tap()),
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: 2),
                child: row,
              ),
            ),
          );

    final copyLabel = this.copyLabel;
    final copiedLabel = this.copiedLabel;
    if (contextMenuActions.isEmpty ||
        copyLabel == null ||
        copiedLabel == null) {
      return child;
    }

    return MessageContextMenu(
      messageText: file.fileName,
      copyLabel: copyLabel,
      copiedLabel: copiedLabel,
      actions: contextMenuActions,
      child: child,
    );
  }

  _FileAction get _action {
    if (uploading &&
        transferStatus != 'ready' &&
        transferStatus != 'stored_local') {
      return _FileAction.uploading;
    }

    if (waitingForSender) {
      return _FileAction.waiting;
    }

    if (downloading &&
        (file.localPath == null || file.localPath!.isEmpty) &&
        (transferStatus == 'ready' || transferStatus == 'downloading')) {
      return _FileAction.downloading;
    }

    if (file.localPath != null && file.localPath!.isNotEmpty) {
      return _FileAction.open;
    }

    if (onDownload != null) {
      return _FileAction.download;
    }

    return _FileAction.none;
  }
}

class _FileStatusLine extends StatelessWidget {
  const _FileStatusLine({
    required this.file,
    required this.action,
    required this.waitingLabel,
    required this.downloadProgress,
    required this.uploadProgress,
    required this.style,
  });

  final FileItemSummary file;
  final _FileAction action;
  final String waitingLabel;
  final FileDownloadProgress? downloadProgress;
  final FileUploadProgress? uploadProgress;
  final TextStyle? style;

  @override
  Widget build(BuildContext context) {
    if (action == _FileAction.waiting) {
      return Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Flexible(
            child: Text(
              waitingLabel,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: style,
            ),
          ),
          const SizedBox(width: 2),
          _WaveDots(key: Key('waiting-file-dots-${file.fileId}'), style: style),
        ],
      );
    }

    return Text(
      _fileProgressText(
        file,
        action: action,
        downloadProgress: downloadProgress,
        uploadProgress: uploadProgress,
      ),
      style: style,
    );
  }
}

class _WaveDots extends StatefulWidget {
  const _WaveDots({super.key, required this.style});

  final TextStyle? style;

  @override
  State<_WaveDots> createState() => _WaveDotsState();
}

class _WaveDotsState extends State<_WaveDots>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 900),
    )..repeat();
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: _controller,
      builder: (context, _) {
        return Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            for (var index = 0; index < 3; index += 1)
              Transform.translate(
                offset: Offset(0, _dotOffset(index)),
                child: Text('.', style: widget.style),
              ),
          ],
        );
      },
    );
  }

  double _dotOffset(int index) {
    final shifted = (_controller.value - index * 0.14) % 1.0;
    if (shifted > 0.42) {
      return 0;
    }

    final progress = shifted / 0.42;
    final distanceFromPeak = (progress - 0.5).abs() * 2;

    return -3 * (1 - distanceFromPeak);
  }
}

enum _FileAction { none, download, downloading, uploading, waiting, open }

double _gridHeight(double width, int fileCount) {
  final ratio = fileCount == 2 ? 0.56 : 0.72;
  final height = width * ratio;

  return height.clamp(160.0, 320.0);
}

bool _isLocalImageFile(FileItemSummary file) {
  return file.presentation == 'image' &&
      file.localPath != null &&
      file.localPath!.isNotEmpty;
}

class _FileActionIcon extends StatelessWidget {
  const _FileActionIcon({
    required this.action,
    required this.file,
    required this.color,
    this.onCancelDownload,
    this.onCancelUpload,
  });

  final _FileAction action;
  final FileItemSummary file;
  final Color color;
  final Future<void> Function()? onCancelDownload;
  final Future<void> Function()? onCancelUpload;

  @override
  Widget build(BuildContext context) {
    if (action == _FileAction.downloading) {
      return SizedBox.square(
        dimension: 32,
        child: IconButton(
          key: Key('cancel-download-file-${file.fileId}'),
          padding: EdgeInsets.zero,
          tooltip: MaterialLocalizations.of(context).cancelButtonLabel,
          onPressed: onCancelDownload == null
              ? null
              : () => unawaited(onCancelDownload!()),
          icon: Stack(
            alignment: Alignment.center,
            children: [
              SizedBox.square(
                dimension: 24,
                child: CircularProgressIndicator(
                  strokeWidth: 2.2,
                  color: color,
                ),
              ),
              Icon(Icons.close, size: 14, color: color),
            ],
          ),
        ),
      );
    }

    if (action == _FileAction.uploading) {
      return SizedBox.square(
        dimension: 32,
        child: IconButton(
          key: Key('cancel-upload-file-${file.fileId}'),
          padding: EdgeInsets.zero,
          tooltip: MaterialLocalizations.of(context).cancelButtonLabel,
          onPressed: onCancelUpload == null
              ? null
              : () => unawaited(onCancelUpload!()),
          icon: Stack(
            alignment: Alignment.center,
            children: [
              SizedBox.square(
                dimension: 24,
                child: CircularProgressIndicator(
                  strokeWidth: 2.2,
                  color: color,
                ),
              ),
              Icon(Icons.close, size: 14, color: color),
            ],
          ),
        ),
      );
    }

    if (action == _FileAction.download) {
      return Icon(Icons.file_download_outlined, color: color);
    }

    return Icon(_icon(file.presentation), color: color);
  }
}

IconData _icon(String presentation) {
  return switch (presentation) {
    'image' => Icons.image_outlined,
    'video' => Icons.movie_outlined,
    'audio' => Icons.audio_file_outlined,
    _ => Icons.insert_drive_file_outlined,
  };
}

String _formatBytes(int bytes) {
  if (bytes < 1024) {
    return '$bytes B';
  }

  final kib = bytes / 1024;
  if (kib < 1024) {
    return '${kib.toStringAsFixed(kib >= 10 ? 0 : 1)} KB';
  }

  final mib = kib / 1024;
  return '${mib.toStringAsFixed(mib >= 10 ? 0 : 1)} MB';
}

String _fileProgressText(
  FileItemSummary file, {
  required _FileAction action,
  required FileDownloadProgress? downloadProgress,
  required FileUploadProgress? uploadProgress,
}) {
  final (currentBytes, totalBytes) = switch (action) {
    _FileAction.downloading => (
      downloadProgress?.downloadedBytes ?? 0,
      downloadProgress?.totalBytes ?? file.size,
    ),
    _FileAction.uploading => (
      uploadProgress?.uploadedBytes ?? 0,
      uploadProgress?.totalBytes ?? file.size,
    ),
    _ => (file.size, file.size),
  };

  if (action != _FileAction.downloading && action != _FileAction.uploading) {
    return _formatBytes(totalBytes);
  }

  return '${_formatBytes(currentBytes)} / ${_formatBytes(totalBytes)}';
}
