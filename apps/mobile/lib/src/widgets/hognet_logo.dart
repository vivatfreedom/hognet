import 'package:flutter/material.dart';

class HognetLogo extends StatelessWidget {
  const HognetLogo({super.key, this.size = 56});

  final double size;

  @override
  Widget build(BuildContext context) {
    return Image.asset(
      'assets/brand/logo.png',
      width: size,
      height: size,
      fit: BoxFit.contain,
      filterQuality: FilterQuality.high,
      semanticLabel: 'HOGNET',
    );
  }
}
