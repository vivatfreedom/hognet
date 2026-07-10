import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

const emojiFontFamilyFallback = [
  'Apple Color Emoji',
  'Segoe UI Emoji',
  'Noto Color Emoji',
  'Twemoji Mozilla',
  'EmojiOne Color',
];

String preferredEmojiFontFamily(TargetPlatform platform) {
  return switch (platform) {
    TargetPlatform.iOS || TargetPlatform.macOS => 'Apple Color Emoji',
    TargetPlatform.windows => 'Segoe UI Emoji',
    TargetPlatform.android ||
    TargetPlatform.fuchsia ||
    TargetPlatform.linux => 'Noto Color Emoji',
  };
}

class EmojiText extends StatelessWidget {
  const EmojiText(
    this.data, {
    super.key,
    this.fontSize,
    this.style,
    this.textAlign,
  });

  final String data;
  final double? fontSize;
  final TextStyle? style;
  final TextAlign? textAlign;

  @override
  Widget build(BuildContext context) {
    final baseStyle = style ?? DefaultTextStyle.of(context).style;

    return Text(
      data,
      textAlign: textAlign,
      style: baseStyle.copyWith(
        fontFamily: preferredEmojiFontFamily(defaultTargetPlatform),
        fontFamilyFallback: emojiFontFamilyFallback,
        fontSize: fontSize ?? baseStyle.fontSize,
      ),
    );
  }
}
