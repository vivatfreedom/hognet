import 'package:flutter/material.dart';

import '../hognet_api.dart';

class IdentityField extends StatelessWidget {
  const IdentityField({super.key, required this.label, required this.value});

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    final colorScheme = Theme.of(context).colorScheme;

    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 6),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            label,
            style: textTheme.labelMedium?.copyWith(
              color: colorScheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(height: 3),
          SelectableText(
            value,
            style: textTheme.bodyMedium?.copyWith(color: colorScheme.onSurface),
          ),
        ],
      ),
    );
  }
}

String exportFileName(ClientIdentitySummary identity) {
  final safeUserId = identity.userId.replaceAll(
    RegExp(r'[^a-zA-Z0-9_-]+'),
    '-',
  );

  return 'hognet-identity-$safeUserId.json';
}

String hexBytes(List<int> bytes) {
  return bytes.map((byte) => byte.toRadixString(16).padLeft(2, '0')).join();
}

String relayCountText(int count) {
  if (count == 1) {
    return '1 relay connected';
  }

  return '$count relays connected';
}

String contactCountText(int count) {
  if (count == 1) {
    return '1 contact';
  }

  return '$count contacts';
}
