import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';

typedef LinkOpenHandler = Future<void> Function(Uri uri);

class LinkifiedText extends StatefulWidget {
  const LinkifiedText({
    super.key,
    required this.text,
    required this.onOpenLink,
    this.style,
    this.linkStyle,
    this.textAlign,
  });

  final String text;
  final LinkOpenHandler onOpenLink;
  final TextStyle? style;
  final TextStyle? linkStyle;
  final TextAlign? textAlign;

  @override
  State<LinkifiedText> createState() => _LinkifiedTextState();
}

class _LinkifiedTextState extends State<LinkifiedText> {
  final _recognizers = <TapGestureRecognizer>[];
  var _segments = <_LinkifiedSegment>[];

  @override
  void initState() {
    super.initState();
    _rebuildSegments();
  }

  @override
  void didUpdateWidget(covariant LinkifiedText oldWidget) {
    super.didUpdateWidget(oldWidget);

    if (oldWidget.text != widget.text ||
        oldWidget.onOpenLink != widget.onOpenLink) {
      _rebuildSegments();
    }
  }

  @override
  void dispose() {
    _disposeRecognizers();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final defaultStyle = DefaultTextStyle.of(context).style;
    final textStyle = defaultStyle.merge(widget.style);
    final linkStyle =
        widget.linkStyle ??
        textStyle.copyWith(
          color: Theme.of(context).colorScheme.primary,
          decoration: TextDecoration.underline,
          decorationColor: Theme.of(context).colorScheme.primary,
        );

    return RichText(
      textAlign: widget.textAlign ?? TextAlign.start,
      text: TextSpan(
        style: textStyle,
        children: _segments
            .map((segment) {
              if (segment.recognizer == null) {
                return TextSpan(text: segment.text);
              }

              return TextSpan(
                text: segment.text,
                style: linkStyle,
                recognizer: segment.recognizer,
              );
            })
            .toList(growable: false),
      ),
    );
  }

  void _rebuildSegments() {
    _disposeRecognizers();

    final text = widget.text;
    final segments = <_LinkifiedSegment>[];
    var cursor = 0;

    for (final match in _linkCandidatePattern.allMatches(text)) {
      if (match.start > cursor) {
        segments.add(
          _LinkifiedSegment.text(text.substring(cursor, match.start)),
        );
      }

      final candidate = match.group(0)!;
      final trimmed = _withoutTrailingPunctuation(candidate);
      final trailing = candidate.substring(trimmed.length);
      final uri = _uriFor(trimmed);

      if (uri == null) {
        segments.add(_LinkifiedSegment.text(candidate));
      } else {
        final recognizer = TapGestureRecognizer()
          ..onTap = () => unawaited(widget.onOpenLink(uri));
        _recognizers.add(recognizer);
        segments.add(_LinkifiedSegment.link(trimmed, recognizer));

        if (trailing.isNotEmpty) {
          segments.add(_LinkifiedSegment.text(trailing));
        }
      }

      cursor = match.end;
    }

    if (cursor < text.length) {
      segments.add(_LinkifiedSegment.text(text.substring(cursor)));
    }

    if (segments.isEmpty) {
      segments.add(_LinkifiedSegment.text(text));
    }

    _segments = segments;
  }

  void _disposeRecognizers() {
    for (final recognizer in _recognizers) {
      recognizer.dispose();
    }
    _recognizers.clear();
  }
}

class _LinkifiedSegment {
  const _LinkifiedSegment.text(this.text) : recognizer = null;

  const _LinkifiedSegment.link(this.text, this.recognizer);

  final String text;
  final TapGestureRecognizer? recognizer;
}

final _linkCandidatePattern = RegExp(r'(?:https?:\/\/|www\.)[^\s<]+');
final _trailingPunctuationPattern = RegExp(r'[.,!?;:]+$');

String _withoutTrailingPunctuation(String value) {
  return value.replaceFirst(_trailingPunctuationPattern, '');
}

Uri? _uriFor(String value) {
  final normalized = value.startsWith('www.') ? 'https://$value' : value;
  final uri = Uri.tryParse(normalized);

  if (uri == null || !uri.hasScheme || uri.host.isEmpty) {
    return null;
  }

  return uri;
}
