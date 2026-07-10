import 'package:flutter/material.dart';

class StatusMessage extends StatelessWidget {
  const StatusMessage({super.key, required this.message});

  final String message;

  @override
  Widget build(BuildContext context) {
    final dark = Theme.of(context).brightness == Brightness.dark;

    return _MessageBoxStyle(
      icon: Icons.task_alt_outlined,
      color: dark ? const Color(0xFF7DD3C7) : const Color(0xFF0F766E),
      backgroundColor: dark ? const Color(0xFF123A36) : const Color(0xFFE6F4F1),
    ).build(context, message);
  }
}

class ErrorMessage extends StatelessWidget {
  const ErrorMessage({super.key, required this.message});

  final String message;

  @override
  Widget build(BuildContext context) {
    final error = Theme.of(context).colorScheme.error;
    final dark = Theme.of(context).brightness == Brightness.dark;

    return _MessageBoxStyle(
      icon: Icons.error_outline,
      color: error,
      backgroundColor: dark ? const Color(0xFF3A1719) : const Color(0xFFFFF1F1),
    ).build(context, message);
  }
}

class _MessageBoxStyle {
  const _MessageBoxStyle({
    required this.icon,
    required this.color,
    required this.backgroundColor,
  });

  final IconData icon;
  final Color color;
  final Color backgroundColor;

  Widget build(BuildContext context, String message) {
    return DecoratedBox(
      decoration: BoxDecoration(
        color: backgroundColor,
        borderRadius: BorderRadius.circular(8),
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
        child: Row(
          children: [
            Icon(icon, size: 18, color: color),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                message,
                style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                  color: color,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
