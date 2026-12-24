import 'dart:async';
import 'package:flutter/material.dart';
import '../core/app_constants.dart';
import '../core/app_theme.dart';
import '../microservices/mission_arbiter_service/mission_arbiter_microservice.dart';
import '../microservices/vision_tracking_service/vision_tracking_microservice.dart';
import '../models/mission_type.dart';
import '../models/robot_state.dart';
import '../models/robot_telemetry.dart';
import '../models/test_result.dart';
import '../services/aruco_camera_tracker.dart';
import '../services/camera_service.dart';
import '../services/robot_connection_service.dart';
import '../services/telemetry_service.dart';
import '../widgets/battery_indicator_widget.dart';
import '../widgets/camera_view_widget.dart';
import '../widgets/live_camera_panel.dart';
import '../widgets/live_telemetry_chart_widget.dart';
import '../widgets/pitch_gauge_widget.dart';
import '../widgets/robot_connection_dialog.dart';
import '../widgets/status_badge_widget.dart';
import 'report_screen.dart';
import 'robot_simulation_screen.dart';

/// Canlı Test, Kamera (Faz 3) ve Otomatik Hakem (Faz 4) İzleme Ekranı
class TestMonitorScreen extends StatefulWidget {
  final MissionType selectedMission;

  const TestMonitorScreen({
    super.key,
    this.selectedMission = MissionType.staticBalance,
  });

  @override
  State<TestMonitorScreen> createState() => _TestMonitorScreenState();
}

class _TestMonitorScreenState extends State<TestMonitorScreen> {
  final RobotConnectionService _connectionService = RobotConnectionService();
  late final VisionTrackingMicroservice _visionService;
  late final MissionArbiterMicroservice _arbiterService;
  final ArucoCameraTracker _cameraTracker = ArucoCameraTracker();
  int _lastPoseUiMs = 0;

  StreamSubscription<RobotTelemetry>? _telemetrySub;
  StreamSubscription<TelemetryConnectionStatus>? _statusSub;
  StreamSubscription<VisionPoseEstimate>? _poseSub;
  StreamSubscription<MissionLiveProgress>? _progressSub;
  Timer? _testTimer;

  late MissionType _currentMission;
  bool _isTestRunning = false;
  int _elapsedSeconds = 0;

  RobotTelemetry _telemetry = const RobotTelemetry(
    timestampMs: 0,
    packetId: 0,
    pitch: 0.0,
    roll: 0.0,
    yaw: 0.0,
    batteryLevel: 0,
    batteryVoltage: 0.0,
    isCharging: false,
    hardwareChgPin: 0,
    robotState: RobotState.idle,
    distanceTraveled: 0.0,
  );

  late VisionPoseEstimate _currentPose;
  MissionLiveProgress? _liveProgress;
  TestResult? _lastTestResult;

  final List<double> _pitchHistory = [];

  TelemetryConnectionStatus _connectionStatus =
      TelemetryConnectionStatus.disconnected;

  bool get _isConnected =>
      _connectionStatus == TelemetryConnectionStatus.connected;

  @override
  void initState() {
    super.initState();
    _currentMission = widget.selectedMission;
    _visionService = _connectionService.visionService;
    _arbiterService = _connectionService.missionArbiter;

    _visionService.initializeCamera();
    _currentPose = _visionService.latestPose ??
        VisionPoseEstimate(
          timestampMs: DateTime.now().millisecondsSinceEpoch,
          isMarkerDetected: false,
          pixelCenter: const Offset(640, 360),
          markerPixelSize: 36.0,
          metersPerPixel: 0.08 / 36.0,
          worldX: 0.0,
          worldY: 0.0,
          headingDeg: 0.0,
          displacementMeters: 0.0,
          motionClass: MotionClassification.lost,
          fps: 30.0,
        );

    _connectionStatus = _connectionService.connectionStatus;
    if (_connectionService.latestTelemetry != null && _isConnected) {
      _telemetry = _connectionService.latestTelemetry!;
      _currentPose = _visionService.latestPose ?? _currentPose;
      _pitchHistory.add(_telemetry.pitch);
    }

    _telemetrySub = _connectionService.telemetryStream.listen((data) {
      if (mounted) {
        setState(() {
          _telemetry = data;
          _pitchHistory.add(data.pitch);
          if (_pitchHistory.length > 30) {
            _pitchHistory.removeAt(0);
          }
        });
      }
    });

    _statusSub = _connectionService.statusStream.listen((status) async {
      if (!mounted) return;
      setState(() {
        _connectionStatus = status;
      });
      // Deney sırasında bağlantı koparsa deneyi otomatik sonlandır
      // Yalnız 2 sn watchdog ihlali veya tam kopma testi iptal eder.
      // "connecting" (yeniden bağlanma) 2 sn dolmadan iptal sebebi değildir.
      if (_isTestRunning &&
          (status == TelemetryConnectionStatus.timeoutAlert ||
              status == TelemetryConnectionStatus.disconnected)) {
        _testTimer?.cancel();
        final result = await _arbiterService.stopMission();
        if (!mounted) return;
        setState(() {
          _isTestRunning = false;
          _lastTestResult = result;
        });
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text(
              'Robot bağlantısı koptuğu için deney durduruldu ve geçersiz (0 Puan) sayıldı!',
            ),
            backgroundColor: AppTheme.failRed,
          ),
        );
      }
    });

    _cameraTracker.addListener(_onTrackerChanged);
    _poseSub = _visionService.poseStream.listen((pose) {
      if (!mounted) return;
      // Kamera 30 FPS akarken ekranı en çok ~10 Hz yenile
      final now = DateTime.now().millisecondsSinceEpoch;
      if (pose.source == VisionSource.arucoCamera && now - _lastPoseUiMs < 100) {
        _currentPose = pose;
        return;
      }
      _lastPoseUiMs = now;
      setState(() {
        _currentPose = pose;
      });
    });

    _progressSub = _arbiterService.progressStream.listen((progress) {
      if (mounted) {
        setState(() {
          _liveProgress = progress;
        });
      }
    });
  }

  void _onTrackerChanged() {
    if (mounted) setState(() {});
  }

  Future<void> _startCamera() async {
    final ok = await _cameraTracker.start();
    if (!ok && mounted) {
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(
        content: Text(_cameraTracker.lastError ?? 'Kamera başlatılamadı.'),
        backgroundColor: AppTheme.failRed,
      ));
    }
  }

  Widget _buildVisionSection() {
    if (_cameraTracker.isRunning) {
      return LiveCameraPanel(
        tracker: _cameraTracker,
        pose: _currentPose,
        dockCalibrated: _visionService.isDockCalibrated,
        onResetOrigin: () {
          _visionService.resetTrackingOrigin();
          ScaffoldMessenger.of(context).showSnackBar(const SnackBar(
            content: Text('Başlangıç noktası (0.00 m) işaretçinin şu anki konumu olarak ayarlandı.'),
            duration: Duration(seconds: 1),
          ));
        },
        onCalibrateDock: () {
          // Yanlış yerde kaydedilen dock "şarj erken kesildi" hatası üretir; CHG pini konumu doğrular
          if (_connectionService.currentMode != ConnectionMode.mockSimulation &&
              _telemetry.hardwareChgPin != 1) {
            ScaffoldMessenger.of(context).showSnackBar(const SnackBar(
              content: Text('Robot şarjda değil. Önce istasyona oturtun, şarj başlayınca kaydedin.'),
              backgroundColor: AppTheme.failRed,
            ));
            return;
          }
          final ok = _visionService.calibrateDockAtCurrentPosition();
          ScaffoldMessenger.of(context).showSnackBar(SnackBar(
            content: Text(ok ? 'Dock konumu kaydedildi (r <= 30 cm).' : 'İşaretçi görünmüyor.'),
            duration: const Duration(seconds: 1),
          ));
        },
      );
    }
    return Column(
      children: [
        CameraViewWidget(
          pose: _currentPose,
          isRecording: _visionService.isRecording,
          isConnected: _isConnected,
          startX: _connectionService.currentMode == ConnectionMode.mockSimulation
              ? AppConstants.simStartXMeters
              : 0.0,
          onResetOrigin: () {
            if (!_isConnected) return;
            _visionService.resetTrackingOrigin(
              currentWorldX: _currentPose.worldX,
              currentWorldY: _currentPose.worldY,
            );
            ScaffoldMessenger.of(context).showSnackBar(
              const SnackBar(
                content: Text('Referans başlangıç noktası (0.0m) sıfırlandı.'),
                duration: Duration(seconds: 1),
              ),
            );
          },
        ),
        const SizedBox(height: 6),
        Container(
          width: double.infinity,
          padding: const EdgeInsets.all(10),
          decoration: BoxDecoration(
            color: AppTheme.accentOrange.withValues(alpha: 0.12),
            borderRadius: BorderRadius.circular(10),
            border: Border.all(color: AppTheme.accentOrange.withValues(alpha: 0.6)),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text(
                'Gerçek kamera kapalı. Yukarıdaki görünüm telemetriden türetilmiştir; '
                'Ö4.2 için AprilTag (Tag36h11) kamera takibini başlatın.',
                style: TextStyle(fontSize: 11, color: AppTheme.accentOrange),
              ),
              const SizedBox(height: 6),
              SizedBox(
                width: double.infinity,
                child: ElevatedButton.icon(
                  onPressed: _cameraTracker.isStarting ? null : _startCamera,
                  icon: const Icon(Icons.videocam, size: 16),
                  label: Text(
                    _cameraTracker.isStarting
                        ? 'Kamera açılıyor…'
                        : 'GERÇEK KAMERAYI BAŞLAT (AprilTag ID ${AppConstants.arucoMarkerId})',
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ),
              if (_cameraTracker.lastError != null)
                Padding(
                  padding: const EdgeInsets.only(top: 4),
                  child: Text(_cameraTracker.lastError!,
                      style: const TextStyle(fontSize: 11, color: AppTheme.failRed)),
                ),
            ],
          ),
        ),
      ],
    );
  }

  @override
  void dispose() {
    _cameraTracker.removeListener(_onTrackerChanged);
    if (_cameraTracker.isRunning) {
      _cameraTracker.stop();
    }
    if (_isTestRunning || _arbiterService.isEvaluating) {
      _arbiterService.stopMission();
    }
    _testTimer?.cancel();
    _telemetrySub?.cancel();
    _statusSub?.cancel();
    _poseSub?.cancel();
    _progressSub?.cancel();
    super.dispose();
  }

  Future<void> _openConnectDialog() async {
    await showRobotConnectionDialog(context);
    if (mounted) {
      setState(() {
        _connectionStatus = _connectionService.connectionStatus;
      });
    }
  }

  Future<void> _showNotConnectedAlert() async {
    final shouldConnect = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: AppTheme.darkCard,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(14),
          side: const BorderSide(color: AppTheme.failRed),
        ),
        title: const Row(
          children: [
            Icon(Icons.warning_amber_rounded, color: AppTheme.failRed, size: 22),
            SizedBox(width: 8),
            Expanded(
              child: Text(
                'Robota Bağlı Değilsiniz!',
                style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold),
              ),
            ),
          ],
        ),
        content: const Text(
          'Robota bağlı olmadan hakem deneyi başlatılamaz.\n\nLütfen önce Wi-Fi üzerinden gerçek robota bağlanın veya Simülasyon Sayfasından deneme modunu etkinleştirin.',
          style: TextStyle(fontSize: 13, color: Colors.white70),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: const Text('İptal', style: TextStyle(color: AppTheme.textMuted)),
          ),
          ElevatedButton.icon(
            style: ElevatedButton.styleFrom(
              backgroundColor: AppTheme.primaryTeal,
              foregroundColor: Colors.black,
            ),
            onPressed: () => Navigator.of(ctx).pop(true),
            icon: const Icon(Icons.wifi, size: 16),
            label: const Text(
              'Robota Bağlan',
              style: TextStyle(fontWeight: FontWeight.bold),
            ),
          ),
        ],
      ),
    );

    if (shouldConnect == true && mounted) {
      await _openConnectDialog();
    }
  }

  /// Tekerlek sayacı robotun istasyona göre yerini bilemez; Görev 3 kamerasız yanlış KALDI verir.
  Future<void> _showMissionNotReady(String message) {
    return showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Görev için hazırlık eksik'),
        content: Text(message),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: const Text('Tamam'),
          ),
        ],
      ),
    );
  }

  Future<void> _toggleTest() async {
    if (!_isTestRunning) {
      // KURAL: Robota bağlı değilsek deney KESİNLİKLE başlamaz!
      if (!_connectionService.isRobotConnected) {
        await _showNotConnectedAlert();
        return;
      }
      final missing = _currentMission.missingPreparation(
        isSimulation: _connectionService.currentMode == ConnectionMode.mockSimulation,
        cameraRunning: _cameraTracker.isRunning,
        dockCalibrated: _visionService.isDockCalibrated,
      );
      if (missing != null) {
        await _showMissionNotReady(missing);
        return;
      }

      setState(() {
        _isTestRunning = true;
        _elapsedSeconds = 0;
        _lastTestResult = null;
      });
      _arbiterService.startMission(_currentMission);

      _testTimer?.cancel();
      _testTimer = Timer.periodic(const Duration(seconds: 1), (_) {
        if (!mounted) return;
        if (!_connectionService.isRobotConnected) return;
        setState(() {
          _elapsedSeconds++;
        });
      });
    } else {
      _testTimer?.cancel();
      final result = await _arbiterService.stopMission();
      if (!mounted) return;
      setState(() {
        _isTestRunning = false;
        _lastTestResult = result;
      });
    }
  }

  Future<void> _sendWearableCommand(String cmd) async {
    if (!_connectionService.isRobotConnected) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Robota bağlı değilsiniz! Komut göndermek için önce robota bağlanın.'),
          backgroundColor: AppTheme.failRed,
        ),
      );
      return;
    }

    try {
      final ok = await _connectionService.sendSecureRobotCommand(cmd);
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(ok
              ? 'İmzalı komut iletildi: $cmd'
              : 'Komut iletilemedi (robot ACK vermedi): $cmd'),
          backgroundColor: ok ? AppTheme.primaryTeal : AppTheme.failRed,
          duration: const Duration(milliseconds: 1200),
        ),
      );
    } catch (e) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text('$e'),
          backgroundColor: AppTheme.failRed,
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: Text(
          '${_currentMission.code}: ${_currentMission.title}',
          style: const TextStyle(fontSize: 15),
        ),
        actions: [
          IconButton(
            tooltip: _cameraTracker.isRunning
                ? 'Kamerayı Kapat'
                : 'Gerçek Kamerayı Başlat (AprilTag)',
            icon: Icon(
              _cameraTracker.isRunning ? Icons.videocam_off : Icons.videocam,
              color: _cameraTracker.isRunning
                  ? AppTheme.failRed
                  : AppTheme.successGreen,
            ),
            onPressed: _cameraTracker.isStarting
                ? null
                : (_cameraTracker.isRunning ? _cameraTracker.stop : _startCamera),
          ),
          IconButton(
            tooltip: 'Simülasyon Sayfasını Aç',
            icon: const Icon(Icons.sports_esports, color: AppTheme.primaryTeal),
            onPressed: () {
              Navigator.of(context).push(
                MaterialPageRoute(builder: (_) => const RobotSimulationScreen()),
              );
            },
          ),
          Container(
            margin: const EdgeInsets.only(right: 12),
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
            decoration: BoxDecoration(
              color: _isTestRunning
                  ? AppTheme.accentOrange.withValues(alpha: 0.2)
                  : Colors.white.withValues(alpha: 0.08),
              borderRadius: BorderRadius.circular(8),
              border: Border.all(
                color: _isTestRunning ? AppTheme.accentOrange : Colors.white24,
              ),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(
                  _isTestRunning ? Icons.timer : Icons.timer_outlined,
                  size: 16,
                  color: _isTestRunning ? AppTheme.accentOrange : AppTheme.textMuted,
                ),
                const SizedBox(width: 6),
                Text(
                  '${_elapsedSeconds.toString().padLeft(2, '0')} / ${_currentMission.targetSeconds}s',
                  style: TextStyle(
                    fontWeight: FontWeight.bold,
                    color: _isTestRunning ? AppTheme.accentOrange : AppTheme.textMuted,
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
      body: SingleChildScrollView(
        padding: const EdgeInsets.all(12),
        child: Column(
          children: [
            // Durum Rozetleri
            StatusBadgeWidget(
              robotState: _telemetry.robotState,
              connectionStatus: _connectionStatus,
              onConnectTap: _openConnectDialog,
            ),
            const SizedBox(height: 10),

            // Robot Bağlı Değilse Belirgin Uyarı & "Robota Bağlan" Çubuğu
            if (!_isConnected) ...[
              _buildNotConnectedBanner(),
              const SizedBox(height: 10),
            ],

            // Wi-Fi Mikroservis & OWASP Bağlantı Durum Çubuğu (Taşmasız)
            _buildMicroserviceTransportBar(),
            const SizedBox(height: 10),

            // FAZ 3: Canlı Kamera ve ArUco Poz Takip Görünümü (Task 3.1, 3.2, 3.3)
            _buildVisionSection(),
            const SizedBox(height: 10),

            // FAZ 4: Otomatik Hakem Karar Motoru Canlı Kontrol Listesi (Task 4.1 - 4.4)
            _buildMissionArbiterCard(),
            const SizedBox(height: 10),

            // Görev 2: Denetim #5 — Manuel komut paneli yalnız simülasyonda gösterilir (Şartname 5.1)
            if (_currentMission == MissionType.wearableControl) ...[
              if (_connectionService.currentMode == ConnectionMode.mockSimulation)
                _buildWearableCommandBar()
              else
                Container(
                  width: double.infinity,
                  padding: const EdgeInsets.all(10),
                  decoration: BoxDecoration(
                    color: AppTheme.darkCard,
                    borderRadius: BorderRadius.circular(10),
                    border: Border.all(color: Colors.white12),
                  ),
                  child: const Text(
                    'GÖREV 2: Şartname 5.1 gereği kabul testinde telefon manuel butonları kapalıdır; '
                    'komutlar kablosuz giyilebilir eldivenden beklenir (<= 2.0 sn tepki).',
                    style: TextStyle(fontSize: 11, color: AppTheme.textMuted),
                  ),
                ),
              const SizedBox(height: 10),
            ],

            // Telemetri Göstergeleri (Pitch Gauge & Battery)
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(
                  flex: 5,
                  child: PitchGaugeWidget(
                    pitchDeg: _telemetry.pitch,
                    size: 150,
                    isConnected: _isConnected,
                  ),
                ),
                const SizedBox(width: 10),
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
            const SizedBox(height: 12),

            // Canlı 30 Saniyelik Eğim Grafiği
            LiveTelemetryChartWidget(
              pitchHistory: _pitchHistory,
              height: 150,
            ),
            const SizedBox(height: 14),

            // Hakem Test Kontrol Butonları
            Row(
              children: [
                Expanded(
                  child: ElevatedButton.icon(
                    style: ElevatedButton.styleFrom(
                      backgroundColor: _isTestRunning
                          ? AppTheme.failRed
                          : (_isConnected
                              ? AppTheme.successGreen
                              : Colors.grey.shade800),
                      foregroundColor: Colors.white,
                    ),
                    icon: Icon(
                      _isTestRunning
                          ? Icons.stop
                          : (_isConnected ? Icons.play_arrow : Icons.lock_outline),
                    ),
                    label: Text(
                      _isTestRunning
                          ? 'TESTİ DURDUR'
                          : (_isConnected
                              ? 'HAKEM TESTİNİ BAŞLAT'
                              : 'HAKEM TESTİNİ BAŞLAT (BAĞLANTI YOK)'),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                    onPressed: _toggleTest,
                  ),
                ),
                const SizedBox(width: 10),
                OutlinedButton(
                  onPressed: () {
                    _sendWearableCommand('CMD_EMERGENCY_STOP');
                  },
                  child: const Text('ACİL STOP', style: TextStyle(color: AppTheme.failRed)),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildNotConnectedBanner() {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
      decoration: BoxDecoration(
        color: AppTheme.failRed.withValues(alpha: 0.14),
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: AppTheme.failRed.withValues(alpha: 0.6)),
      ),
      child: Row(
        children: [
          const Icon(Icons.wifi_off, color: AppTheme.failRed, size: 18),
          const SizedBox(width: 8),
          const Expanded(
            child: Text(
              'Robota bağlı değilsiniz. Deneyi başlatmak için önce robota bağlanın.',
              style: TextStyle(fontSize: 11, color: Colors.white),
            ),
          ),
          const SizedBox(width: 8),
          ElevatedButton(
            style: ElevatedButton.styleFrom(
              backgroundColor: AppTheme.primaryTeal,
              foregroundColor: Colors.black,
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
              minimumSize: Size.zero,
              tapTargetSize: MaterialTapTargetSize.shrinkWrap,
            ),
            onPressed: _openConnectDialog,
            child: const Text(
              'Robota Bağlan',
              style: TextStyle(fontSize: 11, fontWeight: FontWeight.bold),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildMicroserviceTransportBar() {
    final metrics = _connectionService.transportMetrics;
    final isSim = _isConnected &&
        _connectionService.currentMode == ConnectionMode.mockSimulation;

    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
      decoration: BoxDecoration(
        color: AppTheme.darkCard,
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: Colors.white12),
      ),
      child: Row(
        children: [
          Expanded(
            child: Row(
              children: [
                const Icon(Icons.security, size: 15, color: AppTheme.primaryTeal),
                const SizedBox(width: 6),
                Expanded(
                  child: Text(
                    _isConnected
                        ? 'Rust Core • RTT: ${metrics.rttMs}ms • Kayıp: %${(metrics.packetLossRate * 100).toStringAsFixed(1)}'
                        : 'Rust Core • Robot Bağlantısı Bekleniyor',
                    style: const TextStyle(fontSize: 11, color: AppTheme.textLight),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(width: 8),
          InkWell(
            onTap: _openConnectDialog,
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
              decoration: BoxDecoration(
                color: !_isConnected
                    ? AppTheme.failRed.withValues(alpha: 0.2)
                    : (isSim
                        ? AppTheme.primaryTeal.withValues(alpha: 0.18)
                        : AppTheme.successGreen.withValues(alpha: 0.2)),
                borderRadius: BorderRadius.circular(6),
              ),
              child: Text(
                !_isConnected
                    ? 'BAĞLI DEĞİL'
                    : (isSim ? 'MOD: SİMÜLASYON' : 'MOD: CANLI WI-FI'),
                style: TextStyle(
                  fontSize: 10,
                  fontWeight: FontWeight.bold,
                  color: !_isConnected
                      ? AppTheme.failRed
                      : (isSim ? AppTheme.primaryTeal : AppTheme.successGreen),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildMissionArbiterCard() {
    final latest = _liveProgress ?? _arbiterService.currentProgress;
    // Hakem motoru son görevin ilerlemesini tutar; bu ekranda test başlamadan gösterilmez
    final startedHere = _isTestRunning || _lastTestResult != null;
    final progress = startedHere && latest.mission == _currentMission
        ? latest
        : MissionLiveProgress(
            mission: _currentMission,
            isEvaluating: false,
            elapsedSeconds: 0.0,
            currentStepTitle: 'Hazır',
            statusDetail: 'Başlamak için "HAKEM TESTİNİ BAŞLAT"a basın.',
            checklistItems: _currentMission.checklistPreview,
          );

    return Container(
      width: double.infinity,
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: AppTheme.darkCard,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(
          color: progress.hasFailedEarly
              ? AppTheme.failRed
              : AppTheme.primaryTeal.withValues(alpha: 0.35),
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Row(
                  children: [
                    const Icon(Icons.gavel, size: 16, color: AppTheme.primaryTeal),
                    const SizedBox(width: 6),
                    Expanded(
                      child: Text(
                        'OTOMATİK HAKEM MOTORU (${_currentMission.code})',
                        style: const TextStyle(
                          fontSize: 12,
                          fontWeight: FontWeight.bold,
                          color: AppTheme.primaryTeal,
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                  ],
                ),
              ),
              if (_lastTestResult != null) ...[
                const SizedBox(width: 6),
                InkWell(
                  onTap: () {
                    Navigator.of(context).push(
                      MaterialPageRoute(builder: (_) => const ReportScreen()),
                    );
                  },
                  child: Container(
                    padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
                    decoration: BoxDecoration(
                      color: _lastTestResult!.isPassed
                          ? AppTheme.successGreen.withValues(alpha: 0.2)
                          : AppTheme.failRed.withValues(alpha: 0.2),
                      borderRadius: BorderRadius.circular(6),
                    ),
                    child: Text(
                      _lastTestResult!.isPassed
                          ? 'SON KARAR: GEÇTİ (+${_lastTestResult!.score}P)'
                          : 'SON KARAR: KALDI (0P)',
                      style: TextStyle(
                        fontSize: 10,
                        fontWeight: FontWeight.bold,
                        color: _lastTestResult!.isPassed
                            ? AppTheme.successGreen
                            : AppTheme.failRed,
                      ),
                    ),
                  ),
                ),
              ],
            ],
          ),
          const SizedBox(height: 6),
          Text(
            !_isConnected && !_isTestRunning && _lastTestResult == null
                ? 'Deneyi başlatmak için önce robota bağlanın.'
                : progress.statusDetail,
            style: const TextStyle(fontSize: 11, color: Colors.white70),
          ),
          const SizedBox(height: 8),
          ...List.generate(progress.checklistItems.length, (i) {
            final done = i < progress.checklistStates.length && progress.checklistStates[i];
            return Padding(
              padding: const EdgeInsets.only(bottom: 4),
              child: Row(
                children: [
                  Icon(
                    done ? Icons.check_circle : Icons.radio_button_unchecked,
                    size: 14,
                    color: done ? AppTheme.successGreen : Colors.white38,
                  ),
                  const SizedBox(width: 6),
                  Expanded(
                    child: Text(
                      progress.checklistItems[i],
                      style: TextStyle(
                        fontSize: 11,
                        color: done ? AppTheme.textLight : AppTheme.textMuted,
                        fontWeight: done ? FontWeight.w600 : FontWeight.normal,
                      ),
                    ),
                  ),
                ],
              ),
            );
          }),
          if (_currentMission == MissionType.integratedMission) ...[
            const Divider(height: 12, color: Colors.white12),
            Row(
              children: [
                Expanded(
                  child: Text(
                    '4 Bağımsız Deneme: ${_arbiterService.g4TrialResults.length}/4 '
                    '• Puan: ${_arbiterService.g4PassedTrialsCount * 5}/${AppConstants.totalEvaluationScore}',
                    style: const TextStyle(
                      fontSize: 11,
                      fontWeight: FontWeight.bold,
                      color: AppTheme.accentOrange,
                    ),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                const Tooltip(
                  message: 'Her deneme TESTİ BİTİR ile kapanır; karar hakem motorunca otomatik verilir.',
                  child: Icon(Icons.info_outline, size: 14, color: AppTheme.textMuted),
                ),
              ],
            ),
          ],
        ],
      ),
    );
  }

  Widget _buildWearableCommandBar() {
    return Container(
      padding: const EdgeInsets.all(10),
      decoration: BoxDecoration(
        color: AppTheme.darkCard,
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: Colors.white12),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const Text(
            'GÖREV 2: GİYİLEBİLİR ELDİVEN KOMUT PANELİ (<= 2.0 sn Tepki Testi)',
            style: TextStyle(
              fontSize: 10,
              fontWeight: FontWeight.bold,
              color: AppTheme.accentOrange,
            ),
          ),
          const SizedBox(height: 8),
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: [
              _cmdChip('İLERİ', 'CMD_FORWARD'),
              _cmdChip('GERİ', 'CMD_BACKWARD'),
              _cmdChip('SOLA DÖN', 'CMD_LEFT'),
              _cmdChip('SAĞA DÖN', 'CMD_RIGHT'),
              _cmdChip('DUR', 'CMD_STOP'),
            ],
          ),
        ],
      ),
    );
  }

  Widget _cmdChip(String label, String cmd) {
    return ActionChip(
      label: Text(label, style: const TextStyle(fontSize: 11, fontWeight: FontWeight.bold)),
      onPressed: () => _sendWearableCommand(cmd),
    );
  }
}
