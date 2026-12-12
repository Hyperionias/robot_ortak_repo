import 'package:flutter/material.dart';
import '../core/app_theme.dart';
import '../models/robot_state.dart';
import '../services/telemetry_service.dart';

/// Robot Durumu ve Bağlantı Rozeti
class StatusBadgeWidget extends StatelessWidget {
  final RobotState robotState;
  final TelemetryConnectionStatus connectionStatus;
  final VoidCallback? onConnectTap;

  const StatusBadgeWidget({
    super.key,
    required this.robotState,
    required this.connectionStatus,
    this.onConnectTap,
  });

  bool get _isConnected => connectionStatus == TelemetryConnectionStatus.connected;

  @override
  Widget build(BuildContext context) {
    final Color stateColor = _isConnected ? robotState.color : AppTheme.textMuted;
    final String stateLabel = _isConnected ? robotState.label : 'Bağlantı Bekleniyor';

    return Row(
      children: [
        // Bağlantı Durumu Rozeti (Tıklanırsa Bağlantı Diyaloğu açılabilir)
        Expanded(
          child: InkWell(
            onTap: onConnectTap,
            borderRadius: BorderRadius.circular(8),
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
              decoration: BoxDecoration(
                color: _connectionColor.withValues(alpha: 0.15),
                borderRadius: BorderRadius.circular(8),
                border: Border.all(color: _connectionColor.withValues(alpha: 0.5)),
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Container(
                    width: 8,
                    height: 8,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: _connectionColor,
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      connectionStatus.label,
                      style: TextStyle(
                        color: _connectionColor,
                        fontSize: 12,
                        fontWeight: FontWeight.w600,
                      ),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  if (onConnectTap != null) ...[
                    const SizedBox(width: 4),
                    Icon(
                      _isConnected ? Icons.settings_ethernet : Icons.link,
                      size: 14,
                      color: _connectionColor,
                    ),
                  ],
                ],
              ),
            ),
          ),
        ),
        const SizedBox(width: 10),
        // Robot Denge/Hareket Durumu Rozeti
        Expanded(
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
            decoration: BoxDecoration(
              color: stateColor.withValues(alpha: 0.15),
              borderRadius: BorderRadius.circular(8),
              border: Border.all(color: stateColor.withValues(alpha: 0.5)),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(
                  _isConnected ? _getStateIcon(robotState) : Icons.hourglass_empty,
                  color: stateColor,
                  size: 16,
                ),
                const SizedBox(width: 6),
                Expanded(
                  child: Text(
                    stateLabel,
                    style: TextStyle(
                      color: stateColor,
                      fontSize: 12,
                      fontWeight: FontWeight.w600,
                    ),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }

  Color get _connectionColor {
    switch (connectionStatus) {
      case TelemetryConnectionStatus.connected:
        return AppTheme.successGreen;
      case TelemetryConnectionStatus.connecting:
        return AppTheme.accentOrange;
      case TelemetryConnectionStatus.timeoutAlert:
      case TelemetryConnectionStatus.disconnected:
        return AppTheme.failRed;
    }
  }

  IconData _getStateIcon(RobotState state) {
    switch (state) {
      case RobotState.balancing:
        return Icons.balance;
      case RobotState.movingForward:
        return Icons.arrow_upward;
      case RobotState.movingBackward:
        return Icons.arrow_downward;
      case RobotState.turningLeft:
        return Icons.rotate_left;
      case RobotState.turningRight:
        return Icons.rotate_right;
      case RobotState.stationDocking:
        return Icons.input;
      case RobotState.charging:
        return Icons.bolt;
      case RobotState.recovering:
        return Icons.replay;
      case RobotState.fallen:
        return Icons.warning_amber_rounded;
      case RobotState.emergencyStop:
        return Icons.dangerous;
      case RobotState.idle:
        return Icons.pause_circle_outline;
    }
  }
}
