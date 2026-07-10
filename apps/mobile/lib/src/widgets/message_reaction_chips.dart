import 'package:flutter/material.dart';

import '../hognet_api.dart';
import 'emoji_text.dart';

class MessageReactionChips extends StatelessWidget {
  const MessageReactionChips({
    super.key,
    required this.messageId,
    required this.reactions,
    required this.onReactionSelected,
  });

  final String messageId;
  final List<ChatReactionSummary> reactions;
  final ValueChanged<ChatReactionSummary> onReactionSelected;

  @override
  Widget build(BuildContext context) {
    if (reactions.isEmpty) {
      return const SizedBox.shrink();
    }

    return Wrap(
      key: Key('message-reaction-chips-$messageId'),
      spacing: 4,
      runSpacing: 4,
      children: [
        for (final reaction in reactions)
          ActionChip(
            key: Key(
              'message-reaction-chip-$messageId-${reaction.reactionKey}',
            ),
            visualDensity: VisualDensity.compact,
            side: BorderSide(
              color: reaction.reactedByMe
                  ? Theme.of(context).colorScheme.primary
                  : Theme.of(context).dividerColor,
            ),
            label: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                EmojiText(reaction.emoji),
                if (reaction.count > 1) ...[
                  const SizedBox(width: 4),
                  Text('${reaction.count}'),
                ],
              ],
            ),
            onPressed: () => onReactionSelected(reaction),
          ),
      ],
    );
  }
}
