import 'package:flutter/material.dart';

import '../hognet_api.dart';
import '../i18n/strings.g.dart';

class MessageForwardHeader extends StatelessWidget {
  const MessageForwardHeader({
    super.key,
    required this.forwarded,
    required this.isSentByMe,
  });

  final ChatForwardSummary forwarded;
  final bool isSentByMe;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    final color = isSentByMe ? colorScheme.onPrimary : colorScheme.primary;

    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Icon(Icons.shortcut, size: 14, color: color.withValues(alpha: 0.82)),
        const SizedBox(width: 5),
        Flexible(
          child: Text(
            context.t.forwardedFrom(author: forwarded.sourceAuthorName),
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: theme.textTheme.labelSmall?.copyWith(
              color: color.withValues(alpha: 0.86),
              fontWeight: FontWeight.w700,
            ),
          ),
        ),
      ],
    );
  }
}
