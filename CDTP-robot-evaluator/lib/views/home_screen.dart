import 'dart:async';
import 'package:flutter/material.dart';
import '../core/app_constants.dart';
import '../core/app_theme.dart';
import '../models/mission_type.dart';
import '../models/robot_state.dart';
import '../models/robot_telemetry.dart';
import '../services/robot_connection_service.dart';
import '../services/telemetry_service.dart';
import '../widgets/battery_indicator_widget.dart';
import '../widgets/pitch_gauge_widget.dart';
import '../widgets/robot_connection_dialog.dart';
import '../widgets/status_badge_widget.dart';
import 'report_screen.dart';
import 'robot_simulation_screen.dart';
import 'test_monitor_screen.dart';

/// Ana Kontrol, Robot Bağlantı Yönetimi ve Görev Seçim Ekranı
class HomeScreen extends StatefulWidget {
  const HomeScreen({super.key});

  @override
  State<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends State<HomeScreen> {
  final RobotConnectionService _connectionService = RobotConnectionService();
  StreamSubscription<RobotTelemetry>? _telemetrySub;
  StreamSubscription<TelemetryConnectionStatus>? _statusSub;

  int _selectedTabIndex = 0;

  RobotTelemetry _telemetry = const RobotTelemetry(
    timestampMs: 0,
    packetId: 0,
    pitch: 0.0,
    batteryLevel: 0,
    batteryVoltage: 0.0,
    isCharging: false,
    hardwareChgPin: 0,
    robotState: RobotState.idle,
    distanceTraveled: 0.0,
  );

  TelemetryConnectionStatus _connectionStatus = TelemetryConnectionStatus.disconnected;

  bool get _isConnected => _connectionStatus == TelemetryConnectionStatus.connected;

  @override
  void initState() {
    super.initState();
    if (_connectionService.latestTelemetry != null) {
      _telemetry = _connectionService.latestTelemetry!;
    }
    _connectionStatus = _connectionService.connectionStatus;

    _telemetrySub = _connectionService.telemetryStream.listen((data) {
      if (mounted) {
        setState(() {
          _telemetry = data;
        });
      }
    });

    _statusSub = _connectionService.statusStream.listen((status) {
      if (mounted) {
        setState(() {
          _connectionStatus = status;
        });
      }
    });
  }

  @override
  void dispose() {
    _telemetrySub?.cancel();
    _statusSub?.cancel();
    super.dispose();
  }

  Future<void> _openConnectDialog() async {
    await showRobotConnectionDialog(context);
    if (mounted) {
      setState(() {
        _connectionStatus = _connectionService.connectionStatus;
        if (_connectionService.latestTelemetry != null) {
          _telemetry = _connectionService.latestTelemetry!;
        }
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: _selectedTabIndex == 0
          ? AppBar(
              title: const Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    AppConstants.appTitle,
                    style: TextStyle(fontSize: 16),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  Text(
                    '${AppConstants.groupName} • ${AppConstants.moduleResponsible}',
                    style: TextStyle(fontSize: 11, color: AppTheme.textMuted),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ],
              ),
              actions: [
                IconButton(
                  tooltip: 'Robota Bağlan (Wi-Fi)',
                  icon: Icon(
                    _isConnected ? Icons.wifi : Icons.wifi_off,
                    color: _isConnected ? AppTheme.successGreen : AppTheme.accentOrange,
                  ),
                  onPressed: _openConnectDialog,
                ),
                IconButton(
                  tooltip: 'Değerlendirme Raporları',
                  icon: const Icon(Icons.assignment_outlined, color: AppTheme.primaryTeal),
                  onPressed: () {
                    Navigator.of(context).push(
                      MaterialPageRoute(builder: (_) => const ReportScreen()),
                    );
                  },
                ),
              ],
            )
          : null,
      body: IndexedStack(
        index: _selectedTabIndex,
        children: [
          _buildRealControlPage(context),
          const RobotSimulationScreen(),
          const ReportScreen(),
        ],
      ),
      bottomNavigationBar: BottomNavigationBar(
        currentIndex: _selectedTabIndex,
        backgroundColor: AppTheme.darkCard,
        selectedItemColor: AppTheme.primaryTeal,
        unselectedItemColor: AppTheme.textMuted,
        type: BottomNavigationBarType.fixed,
        selectedFontSize: 12,
        unselectedFontSize: 11,
        onTap: (index) {
          setState(() {
            _selectedTabIndex = index;
          });
        },
        items: const [
          BottomNavigationBarItem(
            icon: Icon(Icons.gavel_outlined),
            activeIcon: Icon(Icons.gavel),
            label: 'Hakem & Robot',
          ),
          BottomNavigationBarItem(
            icon: Icon(Icons.sports_esports_outlined),
            activeIcon: Icon(Icons.sports_esports),
            label: 'Simülasyon Sayfası',
          ),
          BottomNavigationBarItem(
            icon: Icon(Icons.verified_outlined),
            activeIcon: Icon(Icons.verified),
            label: 'Raporlar',
          ),
        ],
      ),
    );
  }

  /// Asıl Gerçek Sayfa: Robot Bağlantısı, Canlı Telemetri ve Hakem Görevleri
  Widget _buildRealControlPage(BuildContext context) {
    return SingleChildScrollView(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          // Durum ve Bağlantı Rozeti
          StatusBadgeWidget(
            robotState: _telemetry.robotState,
            connectionStatus: _connectionStatus,
            onConnectTap: _openConnectDialog,
          ),
          const SizedBox(height: 12),

          // Robot Bağlantı Kontrol Kartı ("Robota Bağlan" Seçeneği)
          _buildRobotConnectionCard(),
          const SizedBox(height: 16),

          // Hızlı Telemetri Özeti
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Expanded(
                flex: 5,
                child: PitchGaugeWidget(
                  pitchDeg: _telemetry.pitch,
                  size: 155,
                  isConnected: _isConnected,
                ),
              ),
              const SizedBox(width: 12),
              Expanded(
                flex: 6,
                child: BatteryIndicatorWidget(
                  batteryLevel: _telemetry.batteryLevel,
                  batteryVoltage: _telemetry.batteryVoltage,
                  isCharging: _telemetry.isCharging,
                  hardwareChgPin: _telemetry.hardwareChgPin,
                  isConnected: _isConnected,
                ),
              ),
            ],
          ),
          const SizedBox(height: 20),

          // Değerlendirme Görevleri Başlığı
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              const Expanded(
                child: Text(
                  'HAKEM DEĞERLENDİRME GÖREVLERİ',
                  style: TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.bold,
                    letterSpacing: 0.8,
                    color: AppTheme.primaryTeal,
                  ),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              const SizedBox(width: 8),
              Text(
                'Ölçüt 4 (20 Puan)',
                style: TextStyle(
                  fontSize: 12,
                  fontWeight: FontWeight.w600,
                  color: Colors.white.withValues(alpha: 0.6),
                ),
              ),
            ],
          ),
          const SizedBox(height: 10),

          // Görev Kartları Listesi
          ...MissionType.values.map((mission) => _buildMissionCard(context, mission)),

          const SizedBox(height: 16),

          // Doğrudan Canlı İzleme Butonu
          SizedBox(
            width: double.infinity,
            child: ElevatedButton.icon(
              icon: const Icon(Icons.videocam_outlined),
              label: const Text('CANLI TEST & HAKEM İZLEME PANELİNİ AÇ'),
              onPressed: () {
                Navigator.of(context).push(
                  MaterialPageRoute(
                    builder: (_) => const TestMonitorScreen(
                      selectedMission: MissionType.staticBalance,
                    ),
                  ),
                );
              },
            ),
          ),
        ],
      ),
    );
  }

  /// Ana Ekrandaki Doğrudan "Robota Bağlan" Paneli
  Widget _buildRobotConnectionCard() {
    final bool isSimMode =
        _isConnected && _connectionService.currentMode == ConnectionMode.mockSimulation;

    return Container(
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: AppTheme.darkCard,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(
          color: _isConnected
              ? AppTheme.successGreen.withValues(alpha: 0.5)
              : AppTheme.accentOrange.withValues(alpha: 0.5),
          width: 1.2,
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Container(
                padding: const EdgeInsets.all(8),
                decoration: BoxDecoration(
                  color: (_isConnected ? AppTheme.successGreen : AppTheme.accentOrange)
                      .withValues(alpha: 0.15),
                  shape: BoxShape.circle,
                ),
                child: Icon(
                  _isConnected ? Icons.wifi_tethering : Icons.wifi_tethering_off,
                  color: _isConnected ? AppTheme.successGreen : AppTheme.accentOrange,
                  size: 20,
                ),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      _isConnected
                          ? (isSimMode
                              ? 'Sanal Robot Bağlı (Simülasyon Köprüsü)'
                              : 'Gerçek Robota Bağlı (${_connectionService.host}:${_connectionService.port})')
                          : 'Robota Bağlı Değilsiniz',
                      style: TextStyle(
                        fontSize: 13,
                        fontWeight: FontWeight.bold,
                        color: _isConnected ? AppTheme.successGreen : Colors.white,
                      ),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                    const SizedBox(height: 2),
                    Text(
                      _isConnected
                          ? '1 Hz telemetri akışı aktif. Hakem deneylerini başlatabilirsiniz.'
                          : 'Deneyleri başlatmak için önce Wi-Fi üzerinden robota bağlanın.',
                      style: const TextStyle(
                        fontSize: 11,
                        color: AppTheme.textMuted,
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
          const SizedBox(height: 12),
          Row(
            children: [
              Expanded(
                child: ElevatedButton.icon(
                  style: ElevatedButton.styleFrom(
                    backgroundColor:
                        _isConnected ? AppTheme.darkCard : AppTheme.primaryTeal,
                    foregroundColor: _isConnected ? AppTheme.textLight : Colors.black,
                    side: _isConnected
                        ? const BorderSide(color: Colors.white24)
                        : null,
                    padding: const EdgeInsets.symmetric(vertical: 10),
                  ),
                  icon: Icon(
                    _isConnected ? Icons.settings_ethernet : Icons.wifi,
                    size: 16,
                  ),
                  label: Text(
                    _isConnected ? 'BAĞLANTI AYARLARI' : 'ROBOTA BAĞLAN',
                    style: const TextStyle(fontSize: 12, fontWeight: FontWeight.bold),
                  ),
                  onPressed: _openConnectDialog,
                ),
              ),
              if (_isConnected) ...[
                const SizedBox(width: 8),
                OutlinedButton.icon(
                  style: OutlinedButton.styleFrom(
                    foregroundColor: AppTheme.failRed,
                    side: const BorderSide(color: AppTheme.failRed),
                    padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
                  ),
                  icon: const Icon(Icons.link_off, size: 16),
                  label: const Text(
                    'KES',
                    style: TextStyle(fontSize: 12, fontWeight: FontWeight.bold),
                  ),
                  onPressed: () async {
                    await _connectionService.disconnect();
                  },
                ),
              ],
            ],
          ),
        ],
      ),
    );
  }

  Widget _buildMissionCard(BuildContext context, MissionType mission) {
    return Card(
      margin: const EdgeInsets.only(bottom: 10),
      child: ListTile(
        contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
        leading: Container(
          width: 44,
          height: 44,
          decoration: BoxDecoration(
            color: AppTheme.primaryTeal.withValues(alpha: 0.15),
            borderRadius: BorderRadius.circular(8),
          ),
          child: Center(
            child: Text(
              mission.code.replaceFirst('GÖREV_', 'G'),
              style: const TextStyle(
                fontWeight: FontWeight.bold,
                color: AppTheme.primaryTeal,
              ),
            ),
          ),
        ),
        title: Text(
          mission.title,
          style: const TextStyle(fontWeight: FontWeight.bold, fontSize: 14),
        ),
        subtitle: Padding(
          padding: const EdgeInsets.only(top: 4),
          child: Text(
            mission.description,
            style: const TextStyle(fontSize: 12, color: AppTheme.textMuted),
          ),
        ),
        trailing: const Icon(Icons.arrow_forward_ios, size: 14, color: AppTheme.textMuted),
        onTap: () {
          Navigator.of(context).push(
            MaterialPageRoute(
              builder: (_) => TestMonitorScreen(selectedMission: mission),
            ),
          );
        },
      ),
    );
  }
}
