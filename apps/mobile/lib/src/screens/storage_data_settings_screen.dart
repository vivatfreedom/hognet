import 'package:flutter/material.dart';

import '../app_settings.dart';
import '../file_download_service.dart';
import '../i18n/strings.g.dart';
import '../widgets/escape_pop_scope.dart';

class StorageDataSettingsScreen extends StatefulWidget {
  const StorageDataSettingsScreen({
    super.key,
    required this.fileDownloadService,
  });

  final FileDownloadService fileDownloadService;

  @override
  State<StorageDataSettingsScreen> createState() =>
      _StorageDataSettingsScreenState();
}

class _StorageDataSettingsScreenState extends State<StorageDataSettingsScreen> {
  late Future<String> _defaultDownloadDirectory;

  @override
  void initState() {
    super.initState();
    _defaultDownloadDirectory = widget.fileDownloadService
        .defaultDownloadDirectory();
  }

  @override
  Widget build(BuildContext context) {
    final settings = AppSettingsScope.of(context);
    final l10n = context.t;

    return EscapePopScope(
      child: Scaffold(
        key: const Key('storage-data-settings-screen'),
        appBar: AppBar(title: Text(l10n.storageAndData)),
        body: SafeArea(
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 620),
              child: ListView(
                padding: const EdgeInsets.all(20),
                children: [
                  _SettingsBlock(
                    child: SwitchListTile(
                      key: const Key('storage-auto-downloads'),
                      contentPadding: const EdgeInsets.symmetric(
                        horizontal: 14,
                        vertical: 8,
                      ),
                      secondary: Icon(
                        Icons.cloud_download_outlined,
                        color: Theme.of(context).colorScheme.primary,
                      ),
                      title: Text(
                        l10n.automaticFileDownloads,
                        style: Theme.of(context).textTheme.titleMedium
                            ?.copyWith(fontWeight: FontWeight.w700),
                      ),
                      subtitle: Text(l10n.automaticFileDownloadsSubtitle),
                      value: settings.automaticFileDownloads,
                      onChanged: settings.setAutomaticFileDownloads,
                    ),
                  ),
                  const SizedBox(height: 10),
                  _SettingsBlock(
                    child: Padding(
                      padding: const EdgeInsets.all(14),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Row(
                            children: [
                              Icon(
                                Icons.data_usage_outlined,
                                color: Theme.of(context).colorScheme.primary,
                              ),
                              const SizedBox(width: 16),
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Text(
                                      l10n.maximumAutomaticDownloadSize,
                                      style: Theme.of(context)
                                          .textTheme
                                          .titleMedium
                                          ?.copyWith(
                                            fontWeight: FontWeight.w700,
                                          ),
                                    ),
                                    const SizedBox(height: 2),
                                    Text(
                                      l10n.maximumAutomaticDownloadSizeSubtitle,
                                    ),
                                  ],
                                ),
                              ),
                            ],
                          ),
                          const SizedBox(height: 12),
                          SizedBox(
                            width: 180,
                            child: TextFormField(
                              key: const Key('storage-auto-download-size-mb'),
                              initialValue: _bytesToMb(
                                settings.maxAutomaticDownloadBytes,
                              ).toString(),
                              keyboardType: TextInputType.number,
                              decoration: InputDecoration(
                                suffixText: l10n.megabytesShort,
                              ),
                              onChanged: (value) {
                                final megabytes = int.tryParse(value);
                                if (megabytes == null || megabytes < 0) {
                                  return;
                                }

                                settings.setMaxAutomaticDownloadBytes(
                                  megabytes * 1024 * 1024,
                                );
                              },
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                  const SizedBox(height: 10),
                  FutureBuilder<String>(
                    future: _defaultDownloadDirectory,
                    builder: (context, snapshot) {
                      final defaultDirectory = snapshot.data ?? '';
                      final directory =
                          settings.downloadDirectory ?? defaultDirectory;

                      return _SettingsBlock(
                        child: Column(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            ListTile(
                              key: const Key('storage-download-directory'),
                              contentPadding: const EdgeInsets.symmetric(
                                horizontal: 14,
                                vertical: 8,
                              ),
                              leading: Icon(
                                Icons.folder_outlined,
                                color: Theme.of(context).colorScheme.primary,
                              ),
                              title: Text(
                                l10n.downloadFolder,
                                style: Theme.of(context).textTheme.titleMedium
                                    ?.copyWith(fontWeight: FontWeight.w700),
                              ),
                              subtitle: Text(
                                directory.isEmpty
                                    ? l10n.loadingContact
                                    : directory,
                                maxLines: 2,
                                overflow: TextOverflow.ellipsis,
                              ),
                              trailing: const Icon(Icons.chevron_right),
                              onTap: _chooseDownloadDirectory,
                            ),
                            if (settings.downloadDirectory != null)
                              Align(
                                alignment: AlignmentDirectional.centerStart,
                                child: TextButton.icon(
                                  key: const Key(
                                    'storage-reset-download-directory',
                                  ),
                                  onPressed: () =>
                                      settings.setDownloadDirectory(null),
                                  icon: const Icon(Icons.restart_alt, size: 18),
                                  label: Text(l10n.useDefaultFolder),
                                ),
                              ),
                          ],
                        ),
                      );
                    },
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }

  Future<void> _chooseDownloadDirectory() async {
    final directory = await widget.fileDownloadService
        .chooseDownloadDirectory();
    if (!mounted || directory == null) {
      return;
    }

    await AppSettingsScope.of(context).setDownloadDirectory(directory);
  }
}

class _SettingsBlock extends StatelessWidget {
  const _SettingsBlock({required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: Theme.of(context).colorScheme.surface,
      shape: RoundedRectangleBorder(
        side: BorderSide(color: Theme.of(context).dividerColor),
        borderRadius: BorderRadius.circular(8),
      ),
      clipBehavior: Clip.antiAlias,
      child: child,
    );
  }
}

int _bytesToMb(int bytes) => bytes ~/ (1024 * 1024);
