import 'package:flutter/material.dart';

import '../calls/call_models.dart';
import '../hognet_api.dart';
import '../i18n/strings.g.dart';
import 'call_quality_indicator.dart';

class CallMinimizedStrip extends StatelessWidget {
  const CallMinimizedStrip({
    super.key,
    required this.contact,
    required this.call,
    required this.onRestore,
    required this.onHangUp,
  });

  final ContactSummary contact;
  final CallViewModel call;
  final VoidCallback onRestore;
  final VoidCallback onHangUp;

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;
    final textTheme = Theme.of(context).textTheme;
    final label = contact.displayName.isEmpty
        ? contact.userId
        : contact.displayName;
    final qualityClass = call.qualityClass;

    return Material(
      key: const Key('call-minimized-strip'),
      color: colorScheme.surfaceContainerHighest,
      child: SafeArea(
        bottom: false,
        child: SizedBox(
          height: 48,
          child: Row(
            children: [
              Expanded(
                child: InkWell(
                  key: const Key('call-minimized-strip-open'),
                  onTap: onRestore,
                  child: Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 12),
                    child: Row(
                      children: [
                        Icon(Icons.call, color: colorScheme.primary, size: 20),
                        const SizedBox(width: 10),
                        Expanded(
                          child: Column(
                            mainAxisAlignment: MainAxisAlignment.center,
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                label,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: textTheme.bodyMedium?.copyWith(
                                  fontWeight: FontWeight.w700,
                                ),
                              ),
                              Text(
                                _statusText(context.t, call),
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: textTheme.bodySmall?.copyWith(
                                  color: colorScheme.onSurfaceVariant,
                                ),
                              ),
                            ],
                          ),
                        ),
                        if (qualityClass != null) ...[
                          const SizedBox(width: 8),
                          CallQualityIndicator(qualityClass: qualityClass),
                        ],
                      ],
                    ),
                  ),
                ),
              ),
              IconButton(
                key: const Key('call-minimized-strip-hang-up'),
                tooltip: context.t.hangUpCall,
                onPressed: onHangUp,
                icon: Icon(Icons.call_end, color: colorScheme.error),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

String _statusText(Translations l10n, CallViewModel call) {
  return switch (call.state) {
    CallUiState.connected ||
    CallUiState.reconnecting => _formatDuration(call.elapsedMillis),
    CallUiState.outgoing || CallUiState.connecting => l10n.calling,
    CallUiState.incoming => l10n.incomingVoiceCall,
    CallUiState.failed => l10n.couldNotConnectCall,
    CallUiState.ended || CallUiState.idle => l10n.callEnded,
  };
}

String _formatDuration(int millis) {
  final totalSeconds = Duration(milliseconds: millis).inSeconds;
  final minutes = totalSeconds ~/ 60;
  final seconds = totalSeconds % 60;
  return '${minutes.toString().padLeft(2, '0')}:'
      '${seconds.toString().padLeft(2, '0')}';
}
