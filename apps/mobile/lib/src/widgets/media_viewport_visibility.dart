import 'package:flutter/widgets.dart';

const double minVisibleMediaAreaFraction = 0.35;

bool isMediaRectVisibleInViewport(Rect mediaRect, Rect viewport) {
  if (mediaRect.isEmpty || viewport.isEmpty || !mediaRect.overlaps(viewport)) {
    return false;
  }

  final visibleRect = mediaRect.intersect(viewport);
  final totalArea = mediaRect.width * mediaRect.height;
  if (totalArea <= 0) {
    return false;
  }

  final visibleArea = visibleRect.width * visibleRect.height;
  return visibleArea / totalArea >= minVisibleMediaAreaFraction;
}
