import 'package:flutter/material.dart';

import '../i18n/strings.g.dart';
import 'hognet_logo.dart';

class HognetAppFrame extends StatelessWidget {
  const HognetAppFrame({super.key, required this.child, this.footer});

  final Widget child;
  final String? footer;

  @override
  Widget build(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    final l10n = context.t;
    final colorScheme = Theme.of(context).colorScheme;

    return Scaffold(
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(20),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 460),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  const HognetLogo(key: Key('hognet-logo'), size: 42),
                  const SizedBox(height: 10),
                  Text(
                    'HOGNET',
                    textAlign: TextAlign.center,
                    style: textTheme.headlineSmall?.copyWith(
                      fontWeight: FontWeight.w700,
                      letterSpacing: 0,
                    ),
                  ),
                  const SizedBox(height: 6),
                  Text(l10n.appIntro, textAlign: TextAlign.center),
                  if (footer case final footer?) ...[
                    const SizedBox(height: 6),
                    Text(
                      footer,
                      textAlign: TextAlign.center,
                      style: textTheme.bodySmall?.copyWith(
                        color: const Color(0xFF60736D),
                      ),
                    ),
                  ],
                  const SizedBox(height: 20),
                  DecoratedBox(
                    decoration: BoxDecoration(
                      color: colorScheme.surface,
                      borderRadius: BorderRadius.circular(10),
                      border: Border.all(color: Theme.of(context).dividerColor),
                      boxShadow: [
                        BoxShadow(
                          color: Colors.black.withValues(alpha: 0.08),
                          blurRadius: 24,
                          offset: Offset(0, 12),
                        ),
                      ],
                    ),
                    child: Padding(
                      padding: const EdgeInsets.all(18),
                      child: child,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
