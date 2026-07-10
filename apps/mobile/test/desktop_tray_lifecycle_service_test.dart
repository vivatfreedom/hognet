import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hognet_mobile/src/app_settings.dart';
import 'package:hognet_mobile/src/desktop_tray_lifecycle_service.dart';
import 'package:tray_manager/tray_manager.dart';
import 'package:window_manager/window_manager.dart';

void main() {
  test('tray lifecycle hides close and quits explicitly', () async {
    final store = MemoryAppSettingsStore();
    final settings = AppSettingsController(store: store);
    final platform = FakeDesktopTrayPlatform();
    final service = TrayDesktopWindowLifecycleService(platform: platform);

    await service.initialize(settings);

    expect(platform.preventCloseValues, [true]);
    expect(platform.trayCreated, isTrue);

    await platform.closeWindowFromUser();
    expect(platform.hideWindowCount, 1);
    expect(platform.closeWindowCount, 0);

    await platform.openFromTray();
    expect(platform.showWindowCount, 1);
    expect(platform.focusWindowCount, 1);

    await platform.quitFromTray();
    expect(platform.preventCloseValues.last, isFalse);
    expect(platform.trayDestroyed, isTrue);
    expect(platform.closeWindowCount, 1);

    await service.dispose();
  });

  test('tray lifecycle follows minimize-to-tray setting changes', () async {
    final store = MemoryAppSettingsStore();
    final settings = AppSettingsController(store: store);
    final platform = FakeDesktopTrayPlatform();
    final service = TrayDesktopWindowLifecycleService(platform: platform);

    await service.initialize(settings);
    await settings.setMinimizeToTrayOnClose(false);

    expect(platform.preventCloseValues, [true, false]);
    expect(platform.trayDestroyed, isTrue);

    await settings.setMinimizeToTrayOnClose(true);

    expect(platform.preventCloseValues, [true, false, true]);
    expect(platform.trayCreateCount, 2);

    await service.dispose();
  });

  test(
    'plugin tray installs context menu when tooltip is unsupported',
    () async {
      final window = FakeWindowManagerBridge();
      final tray = FakeTrayManagerBridge(throwOnToolTip: true);
      final platform = PluginDesktopTrayPlatform(window: window, tray: tray);

      await platform.initialize(
        onWindowClose: () async {},
        onTrayOpen: () async {},
        onTrayQuit: () async {},
      );
      await platform.createTray();

      expect(tray.iconPath, 'assets/brand/logo.png');
      expect(tray.contextMenu, isNotNull);
      final menuItems = tray.contextMenu!.items ?? const <MenuItem>[];
      expect(menuItems.map((item) => item.key), containsAll(['open', 'quit']));
    },
  );

  test(
    'plugin tray uses ico asset and opens menu on Windows right click',
    () async {
      final tray = FakeTrayManagerBridge();
      final platform = PluginDesktopTrayPlatform(
        window: FakeWindowManagerBridge(),
        tray: tray,
        targetPlatform: TargetPlatform.windows,
      );

      await platform.initialize(
        onWindowClose: () async {},
        onTrayOpen: () async {},
        onTrayQuit: () async {},
      );
      await platform.createTray();

      expect(tray.iconPath, 'assets/brand/tray_icon.ico');

      platform.onTrayIconRightMouseDown();
      await pumpEventQueue();

      expect(tray.popUpContextMenuCount, 1);
      expect(tray.popUpBringAppToFrontValues, [true]);
    },
  );

  test('plugin tray opens window on mouse release', () async {
    final platform = PluginDesktopTrayPlatform(
      window: FakeWindowManagerBridge(),
      tray: FakeTrayManagerBridge(),
    );
    var openCount = 0;

    await platform.initialize(
      onWindowClose: () async {},
      onTrayOpen: () async {
        openCount += 1;
      },
      onTrayQuit: () async {},
    );

    platform.onTrayIconMouseUp();
    await pumpEventQueue();

    expect(openCount, 1);
  });
}

class FakeWindowManagerBridge implements WindowManagerBridge {
  final listeners = <WindowListener>[];
  final preventCloseValues = <bool>[];

  @override
  void addListener(WindowListener listener) {
    listeners.add(listener);
  }

  @override
  Future<void> close() async {}

  @override
  Future<void> ensureInitialized() async {}

  @override
  Future<void> focus() async {}

  @override
  Future<void> hide() async {}

  @override
  void removeListener(WindowListener listener) {
    listeners.remove(listener);
  }

  @override
  Future<void> setPreventClose(bool preventClose) async {
    preventCloseValues.add(preventClose);
  }

  @override
  Future<void> show() async {}
}

class FakeTrayManagerBridge implements TrayManagerBridge {
  FakeTrayManagerBridge({this.throwOnToolTip = false});

  final bool throwOnToolTip;
  final listeners = <TrayListener>[];
  String? iconPath;
  Menu? contextMenu;
  var popUpContextMenuCount = 0;
  final popUpBringAppToFrontValues = <bool>[];

  @override
  void addListener(TrayListener listener) {
    listeners.add(listener);
  }

  @override
  Future<void> destroy() async {}

  @override
  void removeListener(TrayListener listener) {
    listeners.remove(listener);
  }

  @override
  Future<void> setContextMenu(Menu menu) async {
    contextMenu = menu;
  }

  @override
  Future<void> setIcon(String iconPath) async {
    this.iconPath = iconPath;
  }

  @override
  Future<void> popUpContextMenu({required bool bringAppToFront}) async {
    popUpContextMenuCount += 1;
    popUpBringAppToFrontValues.add(bringAppToFront);
  }

  @override
  Future<void> setToolTip(String toolTip) async {
    if (throwOnToolTip) {
      throw UnsupportedError('tooltip unsupported');
    }
  }
}

class FakeDesktopTrayPlatform implements DesktopTrayPlatform {
  Future<void> Function()? _onWindowClose;
  Future<void> Function()? _onTrayOpen;
  Future<void> Function()? _onTrayQuit;

  final List<bool> preventCloseValues = [];
  var trayCreateCount = 0;
  var hideWindowCount = 0;
  var showWindowCount = 0;
  var focusWindowCount = 0;
  var closeWindowCount = 0;
  var trayDestroyed = false;

  bool get trayCreated => trayCreateCount > 0 && !trayDestroyed;

  @override
  Future<void> initialize({
    required Future<void> Function() onWindowClose,
    required Future<void> Function() onTrayOpen,
    required Future<void> Function() onTrayQuit,
  }) async {
    _onWindowClose = onWindowClose;
    _onTrayOpen = onTrayOpen;
    _onTrayQuit = onTrayQuit;
  }

  @override
  Future<void> createTray() async {
    trayCreateCount += 1;
    trayDestroyed = false;
  }

  @override
  Future<void> destroyTray() async {
    trayDestroyed = true;
  }

  @override
  Future<void> setPreventClose(bool preventClose) async {
    preventCloseValues.add(preventClose);
  }

  @override
  Future<void> hideWindow() async {
    hideWindowCount += 1;
  }

  @override
  Future<void> showWindow() async {
    showWindowCount += 1;
  }

  @override
  Future<void> focusWindow() async {
    focusWindowCount += 1;
  }

  @override
  Future<void> closeWindow() async {
    closeWindowCount += 1;
  }

  @override
  Future<void> dispose() async {}

  Future<void> closeWindowFromUser() async {
    await _onWindowClose?.call();
  }

  Future<void> openFromTray() async {
    await _onTrayOpen?.call();
  }

  Future<void> quitFromTray() async {
    await _onTrayQuit?.call();
  }
}
