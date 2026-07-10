import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'support/hognet_test_harness.dart';

void main() {
  testWidgets('app opens the identity gate when no vault exists', (
    tester,
  ) async {
    final api = FakeHognetApi(hasIdentityVault: false);

    await tester.pumpWidget(buildTestApp(api: api));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('identity-gate-screen')), findsOneWidget);
  });
}
