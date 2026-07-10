import 'dart:async';

import 'package:flutter/material.dart';

import '../calls/call_controller.dart';
import '../calls/call_models.dart';
import '../calls/call_wake_lock_service.dart';
import '../hognet_api.dart';
import '../i18n/strings.g.dart';
import '../widgets/call_controls.dart';
import '../widgets/call_quality_indicator.dart';
import '../widgets/contact_avatar.dart';
import '../widgets/escape_pop_scope.dart';

class CallScreen extends StatelessWidget {
  const CallScreen({
    super.key,
    required this.contact,
    required this.call,
    required this.onAccept,
    required this.onDecline,
    required this.onHangUp,
    required this.onToggleMute,
    required this.onToggleSpeaker,
    this.onMinimize,
    this.onSelectAudioInput,
    this.onSelectAudioOutput,
  });

  final ContactSummary contact;
  final CallViewModel call;
  final VoidCallback onAccept;
  final VoidCallback onDecline;
  final VoidCallback onHangUp;
  final VoidCallback onToggleMute;
  final VoidCallback onToggleSpeaker;
  final VoidCallback? onMinimize;
  final ValueChanged<String>? onSelectAudioInput;
  final ValueChanged<String>? onSelectAudioOutput;

  @override
  Widget build(BuildContext context) {
    final label = _contactLabel(contact);
    final l10n = context.t;

    return Scaffold(
      key: const Key('call-screen'),
      body: Stack(
        children: [
          SafeArea(
            child: Center(
              child: Padding(
                padding: const EdgeInsets.all(24),
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 420),
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    crossAxisAlignment: CrossAxisAlignment.center,
                    children: [
                      ContactAvatar(
                        label: label,
                        avatarBytes: contact.avatarBytes,
                        radius: 48,
                      ),
                      const SizedBox(height: 22),
                      Text(
                        label,
                        textAlign: TextAlign.center,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: Theme.of(context).textTheme.headlineSmall
                            ?.copyWith(fontWeight: FontWeight.w800),
                      ),
                      const SizedBox(height: 6),
                      Text(
                        _statusText(l10n, call),
                        textAlign: TextAlign.center,
                        style: Theme.of(context).textTheme.titleMedium
                            ?.copyWith(
                              color: Theme.of(
                                context,
                              ).colorScheme.onSurfaceVariant,
                            ),
                      ),
                      const SizedBox(height: 12),
                      Text(
                        _formatDuration(call.elapsedMillis),
                        style: Theme.of(context).textTheme.displaySmall
                            ?.copyWith(fontWeight: FontWeight.w700),
                      ),
                      const SizedBox(height: 36),
                      if (call.state == CallUiState.incoming)
                        CallControls.incoming(
                          onAccept: onAccept,
                          onDecline: onDecline,
                        )
                      else if (_showsActiveControls(call.state))
                        CallControls.active(
                          isMuted: call.isMuted,
                          isSpeakerEnabled: call.isSpeakerEnabled,
                          audioDevices: call.audioDevices,
                          onToggleMute: onToggleMute,
                          onToggleSpeaker: onToggleSpeaker,
                          onSelectAudioInput: onSelectAudioInput,
                          onSelectAudioOutput: onSelectAudioOutput,
                          onHangUp: onHangUp,
                        ),
                    ],
                  ),
                ),
              ),
            ),
          ),
          if (onMinimize != null)
            SafeArea(
              child: Align(
                alignment: AlignmentDirectional.topStart,
                child: Padding(
                  padding: const EdgeInsets.all(8),
                  child: IconButton(
                    key: const Key('call-minimize-button'),
                    tooltip: l10n.minimizeCall,
                    onPressed: onMinimize,
                    icon: const Icon(Icons.keyboard_arrow_down),
                  ),
                ),
              ),
            ),
          if (call.qualityClass case final qualityClass?)
            SafeArea(
              child: Align(
                alignment: AlignmentDirectional.topEnd,
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: CallQualityIndicator(qualityClass: qualityClass),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class VoiceCallScreen extends StatefulWidget {
  const VoiceCallScreen({
    super.key,
    required this.contact,
    required this.controller,
    this.startOutgoing = false,
    this.wakeLockService,
    this.onMinimize,
    this.disposeControllerOnClose = true,
  });

  final ContactSummary contact;
  final CallController controller;
  final bool startOutgoing;
  final CallWakeLockService? wakeLockService;
  final VoidCallback? onMinimize;
  final bool disposeControllerOnClose;

  @override
  State<VoiceCallScreen> createState() => _VoiceCallScreenState();
}

class _VoiceCallScreenState extends State<VoiceCallScreen> {
  bool _allowPop = false;
  bool _closeInProgress = false;
  bool _closedForRoute = false;
  bool _minimizedForRoute = false;
  late final CallWakeLockService _wakeLockService;
  bool _wakeLockEnabled = false;

  @override
  void initState() {
    super.initState();
    _wakeLockService =
        widget.wakeLockService ?? const WakelockPlusCallWakeLockService();
    widget.controller.addListener(_handleCallChanged);
    _handleCallChanged();
    if (widget.startOutgoing) {
      unawaited(
        widget.controller.startCall(
          contactUserId: widget.contact.userId,
          nowMillis: DateTime.now().millisecondsSinceEpoch,
        ),
      );
    }
  }

  @override
  void dispose() {
    widget.controller.removeListener(_handleCallChanged);
    if (!_minimizedForRoute) {
      unawaited(_disableWakeLock());
    }
    if (!_closedForRoute && !_minimizedForRoute) {
      unawaited(
        widget.controller.endForRouteClose(
          nowMillis: DateTime.now().millisecondsSinceEpoch,
        ),
      );
    }
    if (widget.disposeControllerOnClose) {
      widget.controller.dispose();
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return PopScope(
      canPop: _allowPop,
      onPopInvokedWithResult: (didPop, result) {
        if (didPop) {
          return;
        }

        if (_canMinimize()) {
          _minimizeAndPop(result);
          return;
        }

        unawaited(_endForRouteCloseAndPop(result));
      },
      child: EscapePopScope(
        child: AnimatedBuilder(
          animation: widget.controller,
          builder: (context, _) {
            final canMinimize = _canMinimize();
            return CallScreen(
              contact: widget.contact,
              call: widget.controller.viewModel,
              onAccept: () => unawaited(
                widget.controller.acceptIncomingCall(
                  nowMillis: DateTime.now().millisecondsSinceEpoch,
                ),
              ),
              onDecline: () => unawaited(_declineAndClose()),
              onHangUp: () => unawaited(_hangUpAndClose()),
              onToggleMute: () => unawaited(
                widget.controller.setMuted(
                  !widget.controller.viewModel.isMuted,
                ),
              ),
              onToggleSpeaker: () => unawaited(
                widget.controller.setSpeakerEnabled(
                  !widget.controller.viewModel.isSpeakerEnabled,
                ),
              ),
              onSelectAudioInput: (deviceId) =>
                  unawaited(widget.controller.selectAudioInput(deviceId)),
              onSelectAudioOutput: (deviceId) =>
                  unawaited(widget.controller.selectAudioOutput(deviceId)),
              onMinimize: canMinimize ? () => _minimizeAndPop(null) : null,
            );
          },
        ),
      ),
    );
  }

  void _handleCallChanged() {
    final shouldEnable = _wakeLockActiveFor(widget.controller.viewModel.state);
    if (shouldEnable == _wakeLockEnabled) {
      return;
    }

    _wakeLockEnabled = shouldEnable;
    unawaited(_setWakeLock(shouldEnable));
  }

  bool _canMinimize() {
    return widget.onMinimize != null &&
        _showsActiveControls(widget.controller.viewModel.state);
  }

  void _minimizeAndPop(Object? result) {
    if (_closeInProgress) {
      return;
    }

    _closeInProgress = true;
    _minimizedForRoute = true;
    widget.onMinimize?.call();
    if (!mounted) {
      _closeInProgress = false;
      return;
    }

    setState(() {
      _allowPop = true;
    });
    Navigator.of(context).pop(result);
  }

  Future<void> _disableWakeLock() async {
    _wakeLockEnabled = false;
    try {
      await _wakeLockService.dispose();
    } catch (_) {
      // Wake lock cleanup is best-effort and must not block route disposal.
    }
  }

  Future<void> _setWakeLock(bool enabled) async {
    try {
      await _wakeLockService.setEnabled(enabled);
    } catch (_) {
      // Wake lock failures must not affect call setup or teardown.
    }
  }

  Future<void> _endForRouteCloseAndPop(Object? result) async {
    if (_closeInProgress) {
      return;
    }

    _closeInProgress = true;
    try {
      await widget.controller.endForRouteClose(
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      );
    } catch (_) {
      // Route close is best-effort; do not trap the user on the call screen.
    } finally {
      _closedForRoute = true;
      if (mounted) {
        setState(() {
          _allowPop = true;
        });
        Navigator.of(context).pop(result);
      } else {
        _closeInProgress = false;
      }
    }
  }

  Future<void> _popAfterExplicitEnd() async {
    _closedForRoute = true;
    if (!mounted) {
      return;
    }

    setState(() {
      _allowPop = true;
    });
    await Navigator.of(context).maybePop();
  }

  Future<void> _declineAndClose() async {
    try {
      await widget.controller.declineIncomingCall(
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      );
    } catch (_) {
      // Explicit decline is best-effort; do not trap the user on the route.
    } finally {
      await _popAfterExplicitEnd();
    }
  }

  Future<void> _hangUpAndClose() async {
    try {
      await widget.controller.hangUp(
        nowMillis: DateTime.now().millisecondsSinceEpoch,
      );
    } catch (_) {
      // Explicit hang up is best-effort; do not trap the user on the route.
    } finally {
      await _popAfterExplicitEnd();
    }
  }
}

bool _showsActiveControls(CallUiState state) {
  return switch (state) {
    CallUiState.outgoing ||
    CallUiState.connecting ||
    CallUiState.connected ||
    CallUiState.reconnecting => true,
    CallUiState.idle ||
    CallUiState.incoming ||
    CallUiState.ended ||
    CallUiState.failed => false,
  };
}

bool _wakeLockActiveFor(CallUiState state) {
  return switch (state) {
    CallUiState.incoming ||
    CallUiState.outgoing ||
    CallUiState.connecting ||
    CallUiState.connected ||
    CallUiState.reconnecting => true,
    CallUiState.idle || CallUiState.ended || CallUiState.failed => false,
  };
}

String _statusText(Translations l10n, CallViewModel call) {
  return switch (call.state) {
    CallUiState.incoming => l10n.incomingVoiceCall,
    CallUiState.outgoing || CallUiState.connecting => l10n.calling,
    CallUiState.connected => l10n.connectedCall,
    CallUiState.reconnecting => l10n.tryingAnotherRoute,
    CallUiState.failed => l10n.couldNotConnectCall,
    CallUiState.ended => l10n.callEnded,
    CallUiState.idle => l10n.callEnded,
  };
}

String _formatDuration(int millis) {
  final totalSeconds = Duration(milliseconds: millis).inSeconds;
  final minutes = totalSeconds ~/ 60;
  final seconds = totalSeconds % 60;
  return '${minutes.toString().padLeft(2, '0')}:'
      '${seconds.toString().padLeft(2, '0')}';
}

String _contactLabel(ContactSummary contact) {
  return contact.displayName.isEmpty ? contact.userId : contact.displayName;
}
