import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

void main() {
  test('Windows runner activates the existing instance on second launch', () {
    final source = File('windows/runner/main.cpp').readAsStringSync();

    expect(source, contains('CreateMutexW'));
    expect(source, contains('ERROR_ALREADY_EXISTS'));
    expect(source, contains('FindWindowW'));
    expect(source, contains('SetForegroundWindow'));
  });
}
