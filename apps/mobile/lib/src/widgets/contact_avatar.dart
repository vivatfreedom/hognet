import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter/material.dart';

class ContactAvatar extends StatefulWidget {
  const ContactAvatar({
    super.key,
    required this.label,
    this.avatarBytes,
    this.isOnline = false,
    this.radius = 20,
  });

  final String label;
  final List<int>? avatarBytes;
  final bool isOnline;
  final double radius;

  @override
  State<ContactAvatar> createState() => _ContactAvatarState();
}

class _ContactAvatarState extends State<ContactAvatar> {
  List<int>? _cachedAvatarBytes;
  int? _cachedAvatarLength;
  MemoryImage? _cachedAvatarImage;

  @override
  void initState() {
    super.initState();
    _refreshAvatarImage(force: true);
  }

  @override
  void didUpdateWidget(ContactAvatar oldWidget) {
    super.didUpdateWidget(oldWidget);
    _refreshAvatarImage();
  }

  void _refreshAvatarImage({bool force = false}) {
    final bytes = widget.avatarBytes;
    if (bytes == null || bytes.isEmpty) {
      _cachedAvatarBytes = null;
      _cachedAvatarLength = null;
      _cachedAvatarImage = null;
      return;
    }

    if (!force &&
        identical(bytes, _cachedAvatarBytes) &&
        bytes.length == _cachedAvatarLength) {
      return;
    }

    _cachedAvatarBytes = bytes;
    _cachedAvatarLength = bytes.length;
    _cachedAvatarImage = MemoryImage(
      bytes is Uint8List ? bytes : Uint8List.fromList(bytes),
    );
  }

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;
    final image = _cachedAvatarImage;
    final dotSize = math.min(12.0, math.max(8.0, widget.radius * 0.45));

    return Semantics(
      label: widget.label,
      image: image != null,
      child: SizedBox.square(
        dimension: widget.radius * 2,
        child: Stack(
          children: [
            Positioned.fill(
              child: CircleAvatar(
                radius: widget.radius,
                backgroundColor: colorScheme.surfaceContainerHighest,
                foregroundColor: colorScheme.onSurfaceVariant,
                backgroundImage: image,
                child: image == null
                    ? Icon(Icons.person_outline, size: widget.radius)
                    : null,
              ),
            ),
            if (widget.isOnline)
              Positioned(
                right: 0,
                bottom: 0,
                child: DecoratedBox(
                  key: const Key('contact-avatar-online-dot'),
                  decoration: BoxDecoration(
                    color: colorScheme.primary,
                    shape: BoxShape.circle,
                    border: Border.all(
                      color: colorScheme.surface,
                      width: math.max(1.5, dotSize * 0.18),
                    ),
                  ),
                  child: SizedBox.square(dimension: dotSize),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
