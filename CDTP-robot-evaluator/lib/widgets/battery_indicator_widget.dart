import 'package:flutter/material.dart';
import '../core/app_theme.dart';

/// Batarya Seviyesi ve Donanımsal Şarj Durumu Göstergesi
class BatteryIndicatorWidget extends StatelessWidget {
  final int batteryLevel; // 0-100
  final double batteryVoltage; // Volt cinsinden
  final bool isCharging;
  final int hardwareChgPin;
  final bool isConnected;

  const BatteryIndicatorWidget({
    super.key,
    required this.batteryLevel,
    required this.batteryVoltage,
    required this.isCharging,
    required this.hardwareChgPin,
    this.isConnected = true,
  });

  Color get _batteryColor {
    if (!isConnected) return AppTheme.textMuted;
    if (batteryLevel >= 50) return AppTheme.successGreen;
    if (batteryLevel >= 20) return AppTheme.accentOrange;
    return AppTheme.failRed;
  }

  @override
  Widget build(BuildContext context) {
    final effectiveLevel = isConnected ? batteryLevel.clamp(0, 100) : 0;

    return Container(
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: AppTheme.darkCard,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: Colors.white.withValues(alpha: 0.08)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Row(
                  children: [
                    Icon(
                      isConnected && isCharging
                          ? Icons.battery_charging_full
                          : Icons.battery_std,
                      color: _batteryColor,
                      size: 18,
                    ),
                    const SizedBox(width: 4),
                    const Expanded(
                      child: Text(
                        'GÜÇ & BATARYA',
                        style: TextStyle(
                          fontSize: 11,
                          fontWeight: FontWeight.bold,
                          letterSpacing: 0.3,
                          color: AppTheme.textMuted,
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 4),
              Text(
                isConnected ? '${batteryVoltage.toStringAsFixed(2)} V' : '-- V',
                style: TextStyle(
                  fontSize: 12,
                  fontWeight: FontWeight.w600,
                  color: isConnected ? AppTheme.textLight : AppTheme.textMuted,
                ),
              ),
            ],
          ),
          const SizedBox(height: 10),
          Row(
            children: [
              Expanded(
                child: ClipRRect(
                  borderRadius: BorderRadius.circular(6),
                  child: LinearProgressIndicator(
                    value: effectiveLevel / 100.0,
                    minHeight: 11,
                    backgroundColor: Colors.white.withValues(alpha: 0.1),
                    valueColor: AlwaysStoppedAnimation<Color>(_batteryColor),
                  ),
                ),
              ),
              const SizedBox(width: 8),
              Text(
                isConnected ? '$batteryLevel%' : '--%',
                style: TextStyle(
                  fontSize: 14,
                  fontWeight: FontWeight.bold,
                  color: _batteryColor,
                ),
              ),
            ],
          ),
          const SizedBox(height: 10),
          const Divider(height: 1, color: Colors.white12),
          const SizedBox(height: 8),
          Row(
            children: [
              Expanded(
                child: Row(
                  children: [
                    Container(
                      width: 8,
                      height: 8,
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        color: isConnected && hardwareChgPin == 1
                            ? AppTheme.successGreen
                            : Colors.grey,
                        boxShadow: isConnected && hardwareChgPin == 1
                            ? [
                                BoxShadow(
                                  color: AppTheme.successGreen.withValues(alpha: 0.6),
                                  blurRadius: 6,
                                  spreadRadius: 2,
                                ),
                              ]
                            : null,
                      ),
                    ),
                    const SizedBox(width: 6),
                    const Expanded(
                      child: Text(
                        'Donanımsal CHG Pini:',
                        style: TextStyle(fontSize: 11, color: AppTheme.textLight),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 4),
              Container(
                padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                decoration: BoxDecoration(
                  color: isConnected && hardwareChgPin == 1
                      ? AppTheme.successGreen.withValues(alpha: 0.2)
                      : Colors.white.withValues(alpha: 0.05),
                  borderRadius: BorderRadius.circular(6),
                ),
                child: Text(
                  !isConnected
                      ? 'YOK'
                      : (hardwareChgPin == 1 ? 'AKTİF (1)' : 'PASİF (0)'),
                  style: TextStyle(
                    fontSize: 10,
                    fontWeight: FontWeight.bold,
                    color: isConnected && hardwareChgPin == 1
                        ? AppTheme.successGreen
                        : AppTheme.textMuted,
                  ),
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}
