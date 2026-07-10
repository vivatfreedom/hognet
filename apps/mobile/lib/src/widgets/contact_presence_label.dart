import 'package:flutter/material.dart';

import '../i18n/strings.g.dart';

class ContactPresenceLabel extends StatelessWidget {
  const ContactPresenceLabel({
    super.key,
    required this.lastSeenAtMillis,
    required this.onlineUntilMillis,
    this.nowMillis,
  });

  final int? lastSeenAtMillis;
  final int? onlineUntilMillis;
  final int? nowMillis;

  @override
  Widget build(BuildContext context) {
    final effectiveNowMillis =
        nowMillis ?? DateTime.now().millisecondsSinceEpoch;
    final onlineUntil = onlineUntilMillis;

    if (onlineUntil != null && onlineUntil > effectiveNowMillis) {
      return Text(
        context.t.online,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: Theme.of(context).textTheme.bodySmall,
      );
    }

    final lastSeenAt = lastSeenAtMillis;
    if (lastSeenAt == null) {
      return const SizedBox.shrink();
    }

    final time = TimeOfDay.fromDateTime(
      DateTime.fromMillisecondsSinceEpoch(lastSeenAt),
    ).format(context);

    return Text(
      context.t.lastSeenAt(time: time),
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      style: Theme.of(context).textTheme.bodySmall,
    );
  }
}
