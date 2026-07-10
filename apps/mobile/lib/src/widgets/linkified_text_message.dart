import 'package:flutter/material.dart';
import 'package:flutter_chat_core/flutter_chat_core.dart' as chat_core;
import 'package:flutter_chat_ui/flutter_chat_ui.dart' as chat_ui;

import 'linkified_text.dart';

class LinkifiedTextMessage extends StatelessWidget {
  const LinkifiedTextMessage({
    super.key,
    required this.message,
    required this.isSentByMe,
    required this.onOpenLink,
    this.padding = const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
    this.header,
    this.editedLabel,
  });

  final chat_core.TextMessage message;
  final bool isSentByMe;
  final LinkOpenHandler onOpenLink;
  final EdgeInsetsGeometry padding;
  final Widget? header;
  final String? editedLabel;

  @override
  Widget build(BuildContext context) {
    final chatTheme = chat_core.ChatTheme.fromThemeData(Theme.of(context));
    final colors = chatTheme.colors;
    final backgroundColor = isSentByMe
        ? colors.primary
        : colors.surfaceContainer;
    final textStyle = chatTheme.typography.bodyMedium.copyWith(
      color: isSentByMe ? colors.onPrimary : colors.onSurface,
    );
    final linkStyle = textStyle.copyWith(
      color: isSentByMe ? colors.onPrimary : colors.primary,
      decoration: TextDecoration.underline,
      decorationColor: isSentByMe ? colors.onPrimary : colors.primary,
      fontWeight: FontWeight.w600,
    );
    final timeStyle = chatTheme.typography.labelSmall.copyWith(
      color: isSentByMe ? colors.onPrimary : colors.onSurface,
    );
    final timeAndStatus = chat_ui.TimeAndStatus(
      time: message.resolvedTime,
      status: message.resolvedStatus,
      showStatus: isSentByMe,
      textStyle: timeStyle,
    );
    final footer = editedLabel == null
        ? timeAndStatus
        : _EditedMessageFooter(
            label: editedLabel!,
            textStyle: timeStyle,
            timeAndStatus: timeAndStatus,
          );

    return ClipRRect(
      borderRadius: chatTheme.shape,
      child: DecoratedBox(
        decoration: BoxDecoration(color: backgroundColor),
        child: Padding(
          padding: padding,
          child: Stack(
            children: [
              Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  if (header case final header?) ...[
                    header,
                    const SizedBox(height: 8),
                  ],
                  LinkifiedText(
                    text: message.text,
                    style: textStyle,
                    linkStyle: linkStyle,
                    onOpenLink: onOpenLink,
                  ),
                  Opacity(opacity: 0, child: footer),
                ],
              ),
              Positioned.directional(
                textDirection: Directionality.of(context),
                end: 0,
                bottom: 0,
                child: footer,
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _EditedMessageFooter extends StatelessWidget {
  const _EditedMessageFooter({
    required this.label,
    required this.textStyle,
    required this.timeAndStatus,
  });

  final String label;
  final TextStyle textStyle;
  final Widget timeAndStatus;

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(label, style: textStyle),
        const SizedBox(width: 4),
        timeAndStatus,
      ],
    );
  }
}
