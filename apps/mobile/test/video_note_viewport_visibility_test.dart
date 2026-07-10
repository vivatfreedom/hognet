import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/widgets/media_viewport_visibility.dart';

void main() {
  test('media rect visibility uses visible area fraction', () {
    const viewport = Rect.fromLTWH(0, 0, 100, 100);

    expect(
      isMediaRectVisibleInViewport(
        const Rect.fromLTWH(10, 10, 40, 40),
        viewport,
      ),
      isTrue,
    );
    expect(
      isMediaRectVisibleInViewport(
        const Rect.fromLTWH(80, 80, 40, 40),
        viewport,
      ),
      isFalse,
    );
    expect(
      isMediaRectVisibleInViewport(
        const Rect.fromLTWH(0, 90, 100, 100),
        viewport,
      ),
      isFalse,
    );
  });
}
