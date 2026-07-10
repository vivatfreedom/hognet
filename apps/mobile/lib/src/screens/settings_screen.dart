import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

import '../app_settings.dart';
import '../calls/call_diagnostics_log.dart';
import '../file_download_service.dart';
import '../hognet_api.dart';
import '../i18n/strings.g.dart';
import '../security/quick_unlock_service.dart';
import '../widgets/escape_pop_scope.dart';
import 'call_diagnostics_screen.dart';
import 'identity_settings_screen.dart';
import 'language_settings_screen.dart';
import 'network_node_settings_screen.dart';
import 'security_settings_screen.dart';
import 'storage_data_settings_screen.dart';

class SettingsScreen extends StatefulWidget {
  const SettingsScreen({
    super.key,
    required this.identity,
    required this.nodes,
    required this.networkState,
    required this.onExportIdentity,
    required this.onExportBackup,
    required this.onRenameIdentity,
    required this.onSetAvatar,
    required this.onRemoveAvatar,
    required this.quickUnlockAvailable,
    required this.quickUnlockEnabled,
    required this.onEnableQuickUnlock,
    required this.onDisableQuickUnlock,
    required this.onAddNode,
    required this.onRemoveNode,
    required this.onCheckNodeStatus,
    required this.onRefreshNodes,
    required this.onOpenInvite,
    required this.fileDownloadService,
    this.sdkVersion,
    this.callDiagnosticsLog,
    required this.backgroundConnectionSupported,
    required this.onBackgroundConnectionChanged,
    required this.onLogout,
  });

  final ClientIdentitySummary identity;
  final List<NodeSummary> nodes;
  final NetworkStateSummary networkState;
  final Future<void> Function(String passphrase) onExportIdentity;
  final Future<void> Function(
    String passphrase, {
    required bool includeMessages,
    required bool includeMedia,
  })
  onExportBackup;
  final Future<ClientIdentitySummary> Function(
    String displayName,
    String passphrase,
  )
  onRenameIdentity;
  final Future<ClientIdentitySummary> Function() onSetAvatar;
  final Future<ClientIdentitySummary> Function() onRemoveAvatar;
  final bool quickUnlockAvailable;
  final bool quickUnlockEnabled;
  final Future<QuickUnlockSaveResult> Function(String passphrase)
  onEnableQuickUnlock;
  final Future<void> Function() onDisableQuickUnlock;
  final Future<NetworkNodeSettingsSnapshot> Function(String endpoint) onAddNode;
  final Future<NetworkNodeSettingsSnapshot> Function(String nodeId)
  onRemoveNode;
  final Future<NodeStatusSummary> Function(String endpoint) onCheckNodeStatus;
  final Future<NetworkNodeSettingsSnapshot> Function() onRefreshNodes;
  final VoidCallback onOpenInvite;
  final FileDownloadService fileDownloadService;
  final String? sdkVersion;
  final CallDiagnosticsLog? callDiagnosticsLog;
  final bool backgroundConnectionSupported;
  final Future<void> Function(bool enabled) onBackgroundConnectionChanged;
  final Future<void> Function() onLogout;

  @override
  State<SettingsScreen> createState() => _SettingsScreenState();
}

class _SettingsScreenState extends State<SettingsScreen> {
  late ClientIdentitySummary _identity = widget.identity;
  late List<NodeSummary> _nodes = List.of(widget.nodes);
  late NetworkStateSummary _networkState = widget.networkState;
  bool _engineeringMenuVisible = false;

  Future<void> _openIdentitySettings() async {
    await Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (context) => IdentitySettingsScreen(
          identity: _identity,
          onExportIdentity: widget.onExportIdentity,
          onExportBackup: widget.onExportBackup,
          onSetAvatar: () async {
            final identity = await widget.onSetAvatar();
            if (mounted) {
              setState(() => _identity = identity);
            }

            return identity;
          },
          onRemoveAvatar: () async {
            final identity = await widget.onRemoveAvatar();
            if (mounted) {
              setState(() => _identity = identity);
            }

            return identity;
          },
          onRenameIdentity: (displayName, passphrase) async {
            final identity = await widget.onRenameIdentity(
              displayName,
              passphrase,
            );

            if (mounted) {
              setState(() => _identity = identity);
            }

            return identity;
          },
        ),
      ),
    );
  }

  Future<void> _openSecuritySettings() async {
    final settings = AppSettingsScope.of(context);

    await Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (context) => SecuritySettingsScreen(
          quickUnlockAvailable: widget.quickUnlockAvailable,
          quickUnlockEnabled:
              widget.quickUnlockAvailable && settings.quickUnlockEnabled,
          onEnableQuickUnlock: widget.onEnableQuickUnlock,
          onDisableQuickUnlock: widget.onDisableQuickUnlock,
        ),
      ),
    );
  }

  Future<void> _openNetworkNodeSettings() async {
    await Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (context) => NetworkNodeSettingsScreen(
          nodes: _nodes,
          networkState: _networkState,
          onCheckNodeStatus: widget.onCheckNodeStatus,
          onRefreshNodes: () async {
            final snapshot = await widget.onRefreshNodes();

            if (mounted) {
              setState(() {
                _nodes = snapshot.nodes;
                _networkState = snapshot.networkState;
              });
            }

            return snapshot;
          },
          onAddNode: (endpoint) async {
            final snapshot = await widget.onAddNode(endpoint);

            if (mounted) {
              setState(() {
                _nodes = snapshot.nodes;
                _networkState = snapshot.networkState;
              });
            }

            return snapshot;
          },
          onRemoveNode: (nodeId) async {
            final snapshot = await widget.onRemoveNode(nodeId);

            if (mounted) {
              setState(() {
                _nodes = snapshot.nodes;
                _networkState = snapshot.networkState;
              });
            }

            return snapshot;
          },
        ),
      ),
    );
  }

  Future<void> _openLanguageSettings() async {
    await Navigator.of(context).push<void>(
      MaterialPageRoute(builder: (context) => const LanguageSettingsScreen()),
    );
  }

  Future<void> _openStorageDataSettings() async {
    await Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (context) => StorageDataSettingsScreen(
          fileDownloadService: widget.fileDownloadService,
        ),
      ),
    );
  }

  Future<void> _openCallDiagnostics() async {
    final diagnosticsLog = widget.callDiagnosticsLog;
    if (diagnosticsLog == null) {
      return;
    }

    await Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (context) =>
            CallDiagnosticsScreen(diagnosticsLog: diagnosticsLog),
      ),
    );
  }

  void _revealEngineeringMenu() {
    if (widget.callDiagnosticsLog == null || _engineeringMenuVisible) {
      return;
    }

    setState(() => _engineeringMenuVisible = true);
  }

  Future<void> _setBackgroundConnectionEnabled(bool enabled) async {
    if (!widget.backgroundConnectionSupported) {
      return;
    }

    await widget.onBackgroundConnectionChanged(enabled);
  }

  Future<void> _confirmLogout() async {
    final l10n = context.t;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) {
        return AlertDialog(
          key: const Key('logout-warning-dialog'),
          title: Text(l10n.logoutTitle),
          content: Text(l10n.logoutWarning),
          actions: [
            TextButton(
              key: const Key('cancel-logout'),
              onPressed: () => Navigator.of(context).pop(false),
              child: Text(l10n.cancel),
            ),
            FilledButton(
              key: const Key('confirm-logout'),
              style: FilledButton.styleFrom(
                backgroundColor: Theme.of(context).colorScheme.error,
              ),
              onPressed: () => Navigator.of(context).pop(true),
              child: Text(l10n.logout),
            ),
          ],
        );
      },
    );

    if (confirmed != true) {
      return;
    }

    await widget.onLogout();

    if (mounted) {
      Navigator.of(context).pop();
    }
  }

  @override
  Widget build(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    final l10n = context.t;
    final settings = AppSettingsScope.of(context);
    final backgroundConnectionEnabled =
        settings.backgroundConnectionEnabled &&
        widget.backgroundConnectionSupported;
    final desktopPlatform = _isDesktopPlatform(defaultTargetPlatform);

    return EscapePopScope(
      child: Scaffold(
        key: const Key('settings-screen'),
        appBar: AppBar(title: Text(l10n.settings)),
        body: SafeArea(
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 620),
              child: ListView(
                padding: const EdgeInsets.all(20),
                children: [
                  Text(
                    _identity.displayName,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: textTheme.headlineSmall?.copyWith(
                      fontWeight: FontWeight.w800,
                    ),
                  ),
                  const SizedBox(height: 4),
                  Text(
                    _shortUserId(_identity.userId),
                    style: textTheme.bodyMedium?.copyWith(
                      color: const Color(0xFF60736D),
                    ),
                  ),
                  const SizedBox(height: 22),
                  _SettingsTile(
                    key: const Key('settings-open-identity'),
                    icon: Icons.badge_outlined,
                    title: l10n.identity,
                    subtitle: l10n.settingsIdentitySubtitle,
                    onTap: _openIdentitySettings,
                  ),
                  const SizedBox(height: 10),
                  _SettingsTile(
                    key: const Key('settings-open-security'),
                    icon: Icons.lock_outline,
                    title: l10n.security,
                    subtitle: l10n.settingsSecuritySubtitle,
                    onTap: _openSecuritySettings,
                  ),
                  const SizedBox(height: 10),
                  _SettingsTile(
                    key: const Key('settings-open-network-nodes'),
                    icon: Icons.dns_outlined,
                    title: l10n.networkNodes,
                    subtitle: _networkStateLabel(context, _networkState.state),
                    onTap: _openNetworkNodeSettings,
                  ),
                  const SizedBox(height: 10),
                  _SettingsTile(
                    key: const Key('settings-open-invite'),
                    icon: Icons.ios_share_outlined,
                    title: l10n.invite,
                    subtitle: l10n.settingsInviteSubtitle,
                    onTap: widget.onOpenInvite,
                  ),
                  const SizedBox(height: 10),
                  _SettingsTile(
                    key: const Key('settings-open-language'),
                    icon: Icons.language_outlined,
                    title: l10n.language,
                    subtitle: l10n.settingsLanguageSubtitle,
                    onTap: _openLanguageSettings,
                  ),
                  const SizedBox(height: 10),
                  _SettingsTile(
                    key: const Key('settings-open-storage-data'),
                    icon: Icons.storage_outlined,
                    title: l10n.storageAndData,
                    subtitle: l10n.settingsStorageDataSubtitle,
                    onTap: _openStorageDataSettings,
                  ),
                  if (widget.backgroundConnectionSupported) ...[
                    const SizedBox(height: 10),
                    _SettingsSwitchTile(
                      key: const Key('settings-background-connection'),
                      icon: Icons.sync_outlined,
                      title: l10n.backgroundConnection,
                      subtitle: l10n.backgroundConnectionSubtitle,
                      value: backgroundConnectionEnabled,
                      enabled: true,
                      onChanged: _setBackgroundConnectionEnabled,
                    ),
                  ],
                  if (desktopPlatform) ...[
                    const SizedBox(height: 10),
                    _SettingsSwitchTile(
                      key: const Key('settings-minimize-to-tray'),
                      icon: Icons.system_update_alt_outlined,
                      title: l10n.minimizeToTrayOnClose,
                      subtitle: l10n.minimizeToTrayOnCloseSubtitle,
                      value: settings.minimizeToTrayOnClose,
                      enabled: true,
                      onChanged: settings.setMinimizeToTrayOnClose,
                    ),
                  ],
                  const SizedBox(height: 28),
                  OutlinedButton.icon(
                    key: const Key('settings-logout'),
                    onPressed: _confirmLogout,
                    style: OutlinedButton.styleFrom(
                      foregroundColor: Theme.of(context).colorScheme.error,
                      side: BorderSide(
                        color: Theme.of(context).colorScheme.error,
                      ),
                    ),
                    icon: const Icon(Icons.logout_outlined),
                    label: Text(l10n.logout),
                  ),
                  if (_engineeringMenuVisible &&
                      widget.callDiagnosticsLog != null) ...[
                    const SizedBox(height: 28),
                    Text(
                      'Engineering',
                      style: textTheme.titleSmall?.copyWith(
                        fontWeight: FontWeight.w800,
                      ),
                    ),
                    const SizedBox(height: 10),
                    _SettingsTile(
                      key: const Key('settings-open-call-diagnostics'),
                      icon: Icons.bug_report_outlined,
                      title: 'Call diagnostics',
                      subtitle: 'Recent call signaling and WebRTC events',
                      onTap: _openCallDiagnostics,
                    ),
                  ],
                  if (widget.sdkVersion case final sdkVersion?) ...[
                    const SizedBox(height: 22),
                    GestureDetector(
                      key: const Key('settings-version'),
                      behavior: HitTestBehavior.opaque,
                      onLongPress: _revealEngineeringMenu,
                      child: Padding(
                        padding: const EdgeInsets.symmetric(vertical: 8),
                        child: Text(
                          'Rust SDK $sdkVersion',
                          textAlign: TextAlign.center,
                          style: textTheme.bodySmall?.copyWith(
                            color: const Color(0xFF60736D),
                          ),
                        ),
                      ),
                    ),
                  ],
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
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

class _SettingsSwitchTile extends StatelessWidget {
  const _SettingsSwitchTile({
    super.key,
    required this.icon,
    required this.title,
    required this.subtitle,
    required this.value,
    required this.enabled,
    required this.onChanged,
  });

  final IconData icon;
  final String title;
  final String subtitle;
  final bool value;
  final bool enabled;
  final ValueChanged<bool> onChanged;

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;

    return Material(
      color: colorScheme.surface,
      shape: RoundedRectangleBorder(
        side: BorderSide(color: Theme.of(context).dividerColor),
        borderRadius: BorderRadius.circular(8),
      ),
      clipBehavior: Clip.antiAlias,
      child: SwitchListTile(
        contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
        secondary: Icon(
          icon,
          color: enabled
              ? colorScheme.primary
              : colorScheme.onSurface.withValues(alpha: 0.38),
        ),
        title: Text(
          title,
          style: Theme.of(context).textTheme.titleMedium?.copyWith(
            fontWeight: FontWeight.w700,
            color: enabled
                ? null
                : colorScheme.onSurface.withValues(alpha: 0.38),
          ),
        ),
        subtitle: Text(subtitle),
        value: value,
        onChanged: enabled ? onChanged : null,
      ),
    );
  }
}

class _SettingsTile extends StatelessWidget {
  const _SettingsTile({
    super.key,
    required this.icon,
    required this.title,
    required this.subtitle,
    required this.onTap,
  });

  final IconData icon;
  final String title;
  final String subtitle;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;

    return Material(
      color: colorScheme.surface,
      shape: RoundedRectangleBorder(
        side: BorderSide(color: Theme.of(context).dividerColor),
        borderRadius: BorderRadius.circular(8),
      ),
      clipBehavior: Clip.antiAlias,
      child: ListTile(
        contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
        leading: Icon(icon, color: colorScheme.primary),
        title: Text(
          title,
          style: Theme.of(
            context,
          ).textTheme.titleMedium?.copyWith(fontWeight: FontWeight.w700),
        ),
        subtitle: Text(subtitle),
        trailing: const Icon(Icons.chevron_right),
        onTap: onTap,
      ),
    );
  }
}

String _shortUserId(String userId) {
  if (userId.length <= 18) {
    return userId;
  }

  return '${userId.substring(0, 12)}...${userId.substring(userId.length - 4)}';
}

String _networkStateLabel(BuildContext context, String state) {
  final l10n = context.t;
  return switch (state) {
    'connected' => l10n.networkConnected,
    'recovering' => l10n.networkRecovering,
    'no_available_path' => l10n.networkNoAvailablePath,
    _ => l10n.networkNoAvailablePath,
  };
}
