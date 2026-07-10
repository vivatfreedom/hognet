import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/security/background_unlock_service.dart';

void main() {
  test(
    'memory background unlock service stores and deletes passphrase',
    () async {
      final service = MemoryBackgroundUnlockService(supported: true);

      expect(service.isSupported, isTrue);
      expect(await service.hasPassphrase(), isFalse);
      expect(await service.readPassphrase(), isNull);

      await service.savePassphrase('secret-passphrase');

      expect(await service.hasPassphrase(), isTrue);
      expect(await service.readPassphrase(), 'secret-passphrase');

      await service.deletePassphrase();

      expect(await service.hasPassphrase(), isFalse);
      expect(await service.readPassphrase(), isNull);
    },
  );

  test('disabled background unlock service ignores writes', () async {
    const service = DisabledBackgroundUnlockService();

    expect(service.isSupported, isFalse);
    await service.savePassphrase('secret-passphrase');

    expect(await service.hasPassphrase(), isFalse);
    expect(await service.readPassphrase(), isNull);
  });
}
