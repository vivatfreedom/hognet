import 'package:flutter/material.dart';
import 'package:flutter/foundation.dart';

import '../calls/call_models.dart';
import '../i18n/strings.g.dart';

class CallControls extends StatelessWidget {
  const CallControls.active({
    super.key,
    required this.onToggleMute,
    required this.onToggleSpeaker,
    required this.onHangUp,
    this.isMuted = false,
    this.isSpeakerEnabled = false,
    this.audioDevices = const CallAudioDeviceState.empty(),
    this.onSelectAudioInput,
    this.onSelectAudioOutput,
  }) : onAccept = null,
       onDecline = null,
       showIncomingControls = false;

  const CallControls.incoming({
    super.key,
    required this.onAccept,
    required this.onDecline,
  }) : onToggleMute = null,
       onToggleSpeaker = null,
       onHangUp = null,
       isMuted = false,
       isSpeakerEnabled = false,
       audioDevices = const CallAudioDeviceState.empty(),
       onSelectAudioInput = null,
       onSelectAudioOutput = null,
       showIncomingControls = true;

  final VoidCallback? onToggleMute;
  final VoidCallback? onToggleSpeaker;
  final VoidCallback? onHangUp;
  final VoidCallback? onAccept;
  final VoidCallback? onDecline;
  final bool isMuted;
  final bool isSpeakerEnabled;
  final CallAudioDeviceState audioDevices;
  final ValueChanged<String>? onSelectAudioInput;
  final ValueChanged<String>? onSelectAudioOutput;
  final bool showIncomingControls;

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;
    final colorScheme = Theme.of(context).colorScheme;

    if (showIncomingControls) {
      return Row(
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          _RoundCallButton(
            key: const Key('call-decline-button'),
            tooltip: l10n.declineCall,
            icon: Icons.call_end,
            backgroundColor: colorScheme.error,
            foregroundColor: colorScheme.onError,
            onPressed: onDecline,
          ),
          const SizedBox(width: 28),
          _RoundCallButton(
            key: const Key('call-accept-button'),
            tooltip: l10n.acceptCall,
            icon: Icons.call,
            backgroundColor: const Color(0xFF0F766E),
            foregroundColor: Colors.white,
            onPressed: onAccept,
          ),
        ],
      );
    }

    final activeControls = <Widget>[
      if (_usesDesktopAudioControls)
        _DesktopAudioControl(
          isMuted: isMuted,
          devices: audioDevices,
          onToggleMute: onToggleMute,
          onSelectInput: onSelectAudioInput,
          onSelectOutput: onSelectAudioOutput,
        )
      else ...[
        _RoundCallButton(
          key: const Key('call-mute-button'),
          tooltip: l10n.muteCall,
          icon: isMuted ? Icons.mic_off : Icons.mic,
          backgroundColor: colorScheme.surfaceContainerHighest,
          foregroundColor: colorScheme.onSurfaceVariant,
          onPressed: onToggleMute,
        ),
        const SizedBox(width: 18),
        _RoundCallButton(
          key: const Key('call-speaker-button'),
          tooltip: l10n.speakerCall,
          icon: isSpeakerEnabled ? Icons.volume_up : Icons.volume_down,
          backgroundColor: colorScheme.surfaceContainerHighest,
          foregroundColor: colorScheme.onSurfaceVariant,
          onPressed: onToggleSpeaker,
        ),
      ],
      const SizedBox(width: 18),
      _RoundCallButton(
        key: const Key('call-hang-up-button'),
        tooltip: l10n.hangUpCall,
        icon: Icons.call_end,
        backgroundColor: colorScheme.error,
        foregroundColor: colorScheme.onError,
        onPressed: onHangUp,
      ),
    ];

    return Row(
      mainAxisAlignment: MainAxisAlignment.center,
      children: activeControls,
    );
  }
}

bool get _usesDesktopAudioControls {
  if (kIsWeb) {
    return false;
  }
  return switch (defaultTargetPlatform) {
    TargetPlatform.linux ||
    TargetPlatform.macOS ||
    TargetPlatform.windows => true,
    TargetPlatform.android ||
    TargetPlatform.fuchsia ||
    TargetPlatform.iOS => false,
  };
}

class _DesktopAudioControl extends StatefulWidget {
  const _DesktopAudioControl({
    required this.isMuted,
    required this.devices,
    required this.onToggleMute,
    required this.onSelectInput,
    required this.onSelectOutput,
  });

  final bool isMuted;
  final CallAudioDeviceState devices;
  final VoidCallback? onToggleMute;
  final ValueChanged<String>? onSelectInput;
  final ValueChanged<String>? onSelectOutput;

  @override
  State<_DesktopAudioControl> createState() => _DesktopAudioControlState();
}

class _DesktopAudioControlState extends State<_DesktopAudioControl> {
  final MenuController _menuController = MenuController();

  @override
  Widget build(BuildContext context) {
    final l10n = context.t;
    final colorScheme = Theme.of(context).colorScheme;

    return MenuAnchor(
      controller: _menuController,
      menuChildren: [
        _MenuSectionLabel(text: l10n.audioInputDevices),
        for (final device in widget.devices.inputs)
          MenuItemButton(
            key: Key('call-audio-input-device-${device.id}'),
            leadingIcon: device.selected ? const Icon(Icons.check) : null,
            onPressed: widget.onSelectInput == null
                ? null
                : () => widget.onSelectInput!(device.id),
            child: Text(device.label),
          ),
        const Divider(height: 1),
        _MenuSectionLabel(text: l10n.audioOutputDevices),
        if (!widget.devices.outputSelectionSupported)
          Padding(
            key: const Key('call-audio-output-unavailable'),
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
            child: Text(l10n.audioOutputUnavailable),
          )
        else
          for (final device in widget.devices.outputs)
            MenuItemButton(
              key: Key('call-audio-output-device-${device.id}'),
              leadingIcon: device.selected ? const Icon(Icons.check) : null,
              onPressed: widget.onSelectOutput == null
                  ? null
                  : () => widget.onSelectOutput!(device.id),
              child: Text(device.label),
            ),
      ],
      builder: (context, controller, child) {
        return SizedBox.square(
          dimension: 64,
          child: Stack(
            clipBehavior: Clip.none,
            children: [
              Center(
                child: _RoundCallButton(
                  key: const Key('call-mute-button'),
                  tooltip: l10n.muteCall,
                  icon: widget.isMuted ? Icons.mic_off : Icons.mic,
                  backgroundColor: colorScheme.surfaceContainerHighest,
                  foregroundColor: colorScheme.onSurfaceVariant,
                  onPressed: widget.onToggleMute,
                ),
              ),
              PositionedDirectional(
                end: 6,
                bottom: 6,
                child: _AudioDeviceMenuTrigger(
                  tooltip: l10n.audioInputDevices,
                  onHover: controller.open,
                  onPressed: () {
                    if (controller.isOpen) {
                      controller.close();
                    } else {
                      controller.open();
                    }
                  },
                ),
              ),
            ],
          ),
        );
      },
    );
  }
}

class _AudioDeviceMenuTrigger extends StatelessWidget {
  const _AudioDeviceMenuTrigger({
    required this.tooltip,
    required this.onHover,
    required this.onPressed,
  });

  final String tooltip;
  final VoidCallback onHover;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;

    return Tooltip(
      message: tooltip,
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        onEnter: (_) => onHover(),
        child: GestureDetector(
          key: const Key('call-audio-device-menu-button'),
          behavior: HitTestBehavior.translucent,
          onTap: onPressed,
          child: SizedBox.square(
            dimension: 28,
            child: Align(
              alignment: AlignmentDirectional.bottomEnd,
              child: Container(
                key: const Key('call-audio-device-menu-affordance'),
                width: 18,
                height: 18,
                decoration: BoxDecoration(
                  color: colorScheme.surfaceContainerHighest,
                  shape: BoxShape.circle,
                  border: Border.all(color: colorScheme.outlineVariant),
                ),
                child: Icon(
                  Icons.keyboard_arrow_down,
                  size: 14,
                  color: colorScheme.onSurfaceVariant,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _MenuSectionLabel extends StatelessWidget {
  const _MenuSectionLabel({required this.text});

  final String text;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 10, 12, 6),
      child: Text(
        text,
        style: Theme.of(context).textTheme.labelMedium?.copyWith(
          color: Theme.of(context).colorScheme.onSurfaceVariant,
          fontWeight: FontWeight.w700,
        ),
      ),
    );
  }
}

class _RoundCallButton extends StatelessWidget {
  const _RoundCallButton({
    super.key,
    required this.tooltip,
    required this.icon,
    required this.backgroundColor,
    required this.foregroundColor,
    required this.onPressed,
  });

  final String tooltip;
  final IconData icon;
  final Color backgroundColor;
  final Color foregroundColor;
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    return IconButton(
      tooltip: tooltip,
      iconSize: 28,
      style: IconButton.styleFrom(
        fixedSize: const Size.square(56),
        backgroundColor: backgroundColor,
        foregroundColor: foregroundColor,
      ),
      onPressed: onPressed,
      icon: Icon(icon),
    );
  }
}
