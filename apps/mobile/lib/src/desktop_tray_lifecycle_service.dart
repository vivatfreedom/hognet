import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:tray_manager/tray_manager.dart';
import 'package:window_manager/window_manager.dart';

import 'app_settings.dart';

const _trayIconAsset = 'assets/brand/logo.png';
const _trayWindowsIconAsset = 'assets/brand/tray_icon.ico';
const _trayOpenKey = 'open';
const _trayQuitKey = 'quit';

abstract class DesktopWindowLifecycleService {
  Future<void> initialize(AppSettingsController settings);

  Future<void> dispose();
}

class DisabledDesktopWindowLifecycleService
    implements DesktopWindowLifecycleService {
  const DisabledDesktopWindowLifecycleService();

  @override
  Future<void> initialize(AppSettingsController settings) async {}

  @override
  Future<void> dispose() async {}
}

class TrayDesktopWindowLifecycleService
    implements DesktopWindowLifecycleService {
  TrayDesktopWindowLifecycleService({required this.platform});

  final DesktopTrayPlatform platform;
  AppSettingsController? _settings;
  var _initialized = false;
  var _trayCreated = false;
  var _quitting = false;

  @override
  Future<void> initialize(AppSettingsController settings) async {
    if (_initialized) {
      return;
    }

    _settings = settings;
    _initialized = true;
    await platform.initialize(
      onWindowClose: _handleWindowClose,
      onTrayOpen: _showWindow,
      onTrayQuit: _quit,
    );
    settings.addListener(_syncFromSettings);
    await _syncFromSettings();
  }

  Future<void> _syncFromSettings() async {
    final settings = _settings;
    if (settings == null || _quitting) {
      return;
    }

    if (settings.minimizeToTrayOnClose) {
      await platform.setPreventClose(true);
      await _ensureTray();
    } else {
      await platform.setPreventClose(false);
      await _destroyTray();
    }
  }

  Future<void> _ensureTray() async {
    if (_trayCreated) {
      return;
    }

    await platform.createTray();
    _trayCreated = true;
  }

  Future<void> _destroyTray() async {
    if (!_trayCreated) {
      return;
    }

    await platform.destroyTray();
    _trayCreated = false;
  }

  Future<void> _handleWindowClose() async {
    if (_quitting) {
      return;
    }

    if (_settings?.minimizeToTrayOnClose == true) {
      await platform.hideWindow();
    }
  }

  Future<void> _showWindow() async {
    await platform.showWindow();
    await platform.focusWindow();
  }

  Future<void> _quit() async {
    _quitting = true;
    _settings?.removeListener(_syncFromSettings);
    await platform.setPreventClose(false);
    await _destroyTray();
    await platform.closeWindow();
  }

  @override
  Future<void> dispose() async {
    _settings?.removeListener(_syncFromSettings);
    _settings = null;
    await _destroyTray();
    await platform.dispose();
  }
}

abstract class DesktopTrayPlatform {
  Future<void> initialize({
    required Future<void> Function() onWindowClose,
    required Future<void> Function() onTrayOpen,
    required Future<void> Function() onTrayQuit,
  });

  Future<void> setPreventClose(bool preventClose);

  Future<void> createTray();

  Future<void> destroyTray();

  Future<void> hideWindow();

  Future<void> showWindow();

  Future<void> focusWindow();

  Future<void> closeWindow();

  Future<void> dispose();
}

class PluginDesktopTrayPlatform
    with WindowListener, TrayListener
    implements DesktopTrayPlatform {
  PluginDesktopTrayPlatform({
    WindowManagerBridge? window,
    TrayManagerBridge? tray,
    TargetPlatform? targetPlatform,
  }) : _window = window ?? const PluginWindowManagerBridge(),
       _tray = tray ?? const PluginTrayManagerBridge(),
       _targetPlatform = targetPlatform ?? defaultTargetPlatform;

  final WindowManagerBridge _window;
  final TrayManagerBridge _tray;
  final TargetPlatform _targetPlatform;
  Future<void> Function()? _onWindowClose;
  Future<void> Function()? _onTrayOpen;
  Future<void> Function()? _onTrayQuit;

  @override
  Future<void> initialize({
    required Future<void> Function() onWindowClose,
    required Future<void> Function() onTrayOpen,
    required Future<void> Function() onTrayQuit,
  }) async {
    _onWindowClose = onWindowClose;
    _onTrayOpen = onTrayOpen;
    _onTrayQuit = onTrayQuit;
    await _window.ensureInitialized();
    _window.addListener(this);
    _tray.addListener(this);
  }

  @override
  Future<void> setPreventClose(bool preventClose) {
    return _window.setPreventClose(preventClose);
  }

  @override
  Future<void> createTray() async {
    await _tray.setIcon(_trayIconForPlatform());
    await _tray.setContextMenu(
      Menu(
        items: [
          MenuItem(key: _trayOpenKey, label: 'Open HOGNET'),
          MenuItem.separator(),
          MenuItem(key: _trayQuitKey, label: 'Quit'),
        ],
      ),
    );
    try {
      await _tray.setToolTip('HOGNET');
    } catch (_) {
      // Some Linux tray backends do not implement tooltip support.
    }
  }

  @override
  Future<void> destroyTray() {
    return _tray.destroy();
  }

  @override
  Future<void> hideWindow() {
    return _window.hide();
  }

  @override
  Future<void> showWindow() {
    return _window.show();
  }

  @override
  Future<void> focusWindow() {
    return _window.focus();
  }

  @override
  Future<void> closeWindow() {
    return _window.close();
  }

  @override
  void onWindowClose() {
    unawaited(_onWindowClose?.call());
  }

  @override
  void onTrayIconMouseDown() {
    unawaited(_onTrayOpen?.call());
  }

  @override
  void onTrayIconMouseUp() {
    unawaited(_onTrayOpen?.call());
  }

  @override
  void onTrayIconRightMouseDown() {
    if (_targetPlatform == TargetPlatform.windows) {
      unawaited(_tray.popUpContextMenu(bringAppToFront: true));
    }
  }

  @override
  void onTrayMenuItemClick(MenuItem menuItem) {
    switch (menuItem.key) {
      case _trayOpenKey:
        unawaited(_onTrayOpen?.call());
      case _trayQuitKey:
        unawaited(_onTrayQuit?.call());
    }
  }

  @override
  Future<void> dispose() async {
    _window.removeListener(this);
    _tray.removeListener(this);
    _onWindowClose = null;
    _onTrayOpen = null;
    _onTrayQuit = null;
  }

  String _trayIconForPlatform() {
    return _targetPlatform == TargetPlatform.windows
        ? _trayWindowsIconAsset
        : _trayIconAsset;
  }
}

abstract class WindowManagerBridge {
  Future<void> ensureInitialized();

  void addListener(WindowListener listener);

  void removeListener(WindowListener listener);

  Future<void> setPreventClose(bool preventClose);

  Future<void> hide();

  Future<void> show();

  Future<void> focus();

  Future<void> close();
}

class PluginWindowManagerBridge implements WindowManagerBridge {
  const PluginWindowManagerBridge();

  @override
  Future<void> ensureInitialized() {
    return windowManager.ensureInitialized();
  }

  @override
  void addListener(WindowListener listener) {
    windowManager.addListener(listener);
  }

  @override
  void removeListener(WindowListener listener) {
    windowManager.removeListener(listener);
  }

  @override
  Future<void> setPreventClose(bool preventClose) {
    return windowManager.setPreventClose(preventClose);
  }

  @override
  Future<void> hide() {
    return windowManager.hide();
  }

  @override
  Future<void> show() {
    return windowManager.show();
  }

  @override
  Future<void> focus() {
    return windowManager.focus();
  }

  @override
  Future<void> close() {
    return windowManager.close();
  }
}

abstract class TrayManagerBridge {
  void addListener(TrayListener listener);

  void removeListener(TrayListener listener);

  Future<void> setIcon(String iconPath);

  Future<void> setToolTip(String toolTip);

  Future<void> setContextMenu(Menu menu);

  Future<void> popUpContextMenu({required bool bringAppToFront});

  Future<void> destroy();
}

class PluginTrayManagerBridge implements TrayManagerBridge {
  const PluginTrayManagerBridge();

  @override
  void addListener(TrayListener listener) {
    trayManager.addListener(listener);
  }

  @override
  void removeListener(TrayListener listener) {
    trayManager.removeListener(listener);
  }

  @override
  Future<void> setIcon(String iconPath) {
    return trayManager.setIcon(iconPath);
  }

  @override
  Future<void> setToolTip(String toolTip) {
    return trayManager.setToolTip(toolTip);
  }

  @override
  Future<void> setContextMenu(Menu menu) {
    return trayManager.setContextMenu(menu);
  }

  @override
  Future<void> popUpContextMenu({required bool bringAppToFront}) {
    // ignore: deprecated_member_use
    return trayManager.popUpContextMenu(bringAppToFront: bringAppToFront);
  }

  @override
  Future<void> destroy() {
    return trayManager.destroy();
  }
}

DesktopWindowLifecycleService defaultDesktopWindowLifecycleService() {
  if (_isDesktopPlatform(defaultTargetPlatform)) {
    return TrayDesktopWindowLifecycleService(
      platform: PluginDesktopTrayPlatform(),
    );
  }

  return const DisabledDesktopWindowLifecycleService();
}

bool _isDesktopPlatform(TargetPlatform platform) {
  return switch (platform) {
    TargetPlatform.linux ||
    TargetPlatform.macOS ||
    TargetPlatform.windows => true,
    TargetPlatform.android ||
    TargetPlatform.fuchsia ||
    TargetPlatform.iOS => false,
  };
}
