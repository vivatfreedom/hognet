import 'package:flutter/material.dart';

import '../calls/call_models.dart';
import '../i18n/strings.g.dart';

class CallQualityIndicator extends StatelessWidget {
  const CallQualityIndicator({super.key, required this.qualityClass});

  final CallQualityClass qualityClass;

  @override
  Widget build(BuildContext context) {
    final color = _colorFor(context, qualityClass);
    final label = _labelFor(context.t, qualityClass);

    return Tooltip(
      key: const Key('call-quality-indicator'),
      message: label,
      triggerMode: TooltipTriggerMode.tap,
      child: Icon(Icons.network_check, size: 20, color: color),
    );
  }
}

String _labelFor(Translations l10n, CallQualityClass qualityClass) {
  return switch (qualityClass) {
    CallQualityClass.good => l10n.callQualityGood,
    CallQualityClass.fair => l10n.callQualityFair,
    CallQualityClass.poor => l10n.callQualityPoor,
  };
}

Color _colorFor(BuildContext context, CallQualityClass qualityClass) {
  final colorScheme = Theme.of(context).colorScheme;
  return switch (qualityClass) {
    CallQualityClass.good => const Color(0xFF0F766E),
    CallQualityClass.fair => const Color(0xFFB45309),
    CallQualityClass.poor => colorScheme.error,
  };
}
