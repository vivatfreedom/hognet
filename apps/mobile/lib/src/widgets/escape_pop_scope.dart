import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

class EscapePopScope extends StatelessWidget {
  const EscapePopScope({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Focus(
      autofocus: true,
      onKeyEvent: (node, event) {
        if (event is! KeyDownEvent ||
            event.logicalKey != LogicalKeyboardKey.escape) {
          return KeyEventResult.ignored;
        }

        Navigator.of(context).maybePop();
        return KeyEventResult.handled;
      },
      child: child,
    );
  }
}
