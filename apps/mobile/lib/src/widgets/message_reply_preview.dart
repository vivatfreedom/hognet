import 'package:flutter/material.dart';

import '../hognet_api.dart';

class MessageReplyPreview extends StatelessWidget {
  const MessageReplyPreview({
    super.key,
    required this.reply,
    required this.authorLabel,
    this.onTap,
    this.onCancel,
    this.compact = false,
    this.isSentByMe = false,
  });

  final ChatReplySummary reply;
  final String authorLabel;
  final VoidCallback? onTap;
  final VoidCallback? onCancel;
  final bool compact;
  final bool isSentByMe;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final foreground = isSentByMe
        ? colorScheme.onPrimary
        : colorScheme.onSurface;
    final accent = isSentByMe
        ? colorScheme.onPrimary.withValues(alpha: 0.72)
        : colorScheme.primary;
    final background = isSentByMe
        ? colorScheme.onPrimary.withValues(alpha: 0.12)
        : colorScheme.primary.withValues(alpha: 0.10);
    final preview = _previewText(reply);
    final content = DecoratedBox(
      decoration: BoxDecoration(
        color: background,
        borderRadius: BorderRadius.circular(6),
        border: BorderDirectional(start: BorderSide(color: accent, width: 3)),
      ),
      child: Padding(
        padding: EdgeInsetsDirectional.only(
          start: 8,
          end: onCancel == null ? 8 : 2,
          top: compact ? 5 : 7,
          bottom: compact ? 5 : 7,
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Flexible(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    authorLabel,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.labelMedium?.copyWith(
                      color: accent,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                  const SizedBox(height: 1),
                  Text(
                    preview,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: foreground.withValues(alpha: 0.82),
                    ),
                  ),
                ],
              ),
            ),
            if (onCancel case final cancel?) ...[
              const SizedBox(width: 8),
              IconButton(
                key: Key('cancel-reply-${reply.messageId}'),
                visualDensity: VisualDensity.compact,
                tooltip: MaterialLocalizations.of(context).closeButtonTooltip,
                onPressed: cancel,
                icon: const Icon(Icons.close, size: 18),
              ),
            ],
          ],
        ),
      ),
    );

    if (onTap == null) {
      return content;
    }

    return InkWell(
      borderRadius: BorderRadius.circular(6),
      onTap: onTap,
      child: content,
    );
  }
}

String _previewText(ChatReplySummary reply) {
  final fileName = reply.fileName;
  if (fileName != null && fileName.isNotEmpty) {
    return fileName;
  }

  return reply.previewText;
}
