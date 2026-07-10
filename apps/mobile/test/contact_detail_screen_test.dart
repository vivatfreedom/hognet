import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/calls/fake_call_webrtc_adapter.dart';
import 'package:hognet_mobile/src/hognet_api.dart';
import 'package:hognet_mobile/src/i18n/strings.g.dart';
import 'package:hognet_mobile/src/screens/contact_detail_screen.dart';

import 'support/hognet_test_harness.dart';

void main() {
  Widget buildSubject(ContactSummary contact) {
    return TranslationProvider(
      child: MaterialApp(
        home: ContactDetailScreen(
          contact: contact,
          onShareContact: (_) async {},
          onStartVoiceCall: null,
        ),
      ),
    );
  }

  testWidgets('last seen presence does not use Online as the row label', (
    tester,
  ) async {
    await tester.pumpWidget(
      buildSubject(
        const ContactSummary(
          userId: 'user:alice',
          displayName: 'Alice',
          publicKey: [1, 2, 3],
          encryptionPublicKey: [4, 5, 6],
          lastSeenAtMillis: 1000,
          onlineUntilMillis: 500,
        ),
      ),
    );

    expect(find.textContaining('Last seen at'), findsOneWidget);
    expect(find.text('Online'), findsNothing);
  });

  testWidgets('contact detail screen shows voice call button', (tester) async {
    await tester.pumpWidget(
      buildSubject(
        const ContactSummary(
          userId: 'user:alice',
          displayName: 'Alice',
          publicKey: [1, 2, 3],
          encryptionPublicKey: [4, 5, 6],
        ),
      ),
    );

    expect(
      find.byKey(const Key('contact-start-voice-call-button')),
      findsOneWidget,
    );
    final button = tester.widget<FilledButton>(
      find.byKey(const Key('contact-start-voice-call-button')),
    );
    expect(button.onPressed, isNull);
  });

  testWidgets('contact detail voice call starts through injected adapter', (
    tester,
  ) async {
    final adapters = <FakeCallWebRtcAdapter>[];
    final api = FakeHognetApi(hasIdentityVault: true)
      ..seedBootstrap(
        contacts: const [
          ContactSummary(
            userId: 'user:friend',
            displayName: 'Friend',
            publicKey: [1, 2, 3],
            encryptionPublicKey: [4, 5, 6],
          ),
        ],
      );

    await tester.pumpWidget(
      buildTestApp(
        api: api,
        callWebRtcAdapterFactory: () {
          final adapter = FakeCallWebRtcAdapter();
          adapters.add(adapter);
          return adapter;
        },
      ),
    );
    await tester.pumpAndSettle();
    await unlock(tester);
    await tester.tap(find.text('Friend').first);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('open-contact-details')));
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('contact-start-voice-call-button')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('call-screen')), findsOneWidget);
    expect(api.startedVoiceCallContactUserId, 'user:friend');
    expect(api.callCommandLog, contains('startVoiceCall:call:1'));
    expect(adapters.single.operationLog, contains('createAudioOffer'));
  });
}
