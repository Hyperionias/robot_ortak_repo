import 'dart:async';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../core/app_constants.dart';
import '../core/app_theme.dart';
import '../models/robot_telemetry.dart';
import '../services/robot_connection_service.dart';
import '../services/robot_simulation_engine.dart';
import '../services/telemetry_service.dart';
import '../widgets/battery_indicator_widget.dart';
import '../widgets/pitch_gauge_widget.dart';
import '../widgets/robot_simulation_canvas.dart';
import '../widgets/status_badge_widget.dart';

/// Faz 2: W-A-S-D Kontrollü İki Tekerlekli Robot Simülasyon Sayfası
class RobotSimulationScreen extends StatefulWidget {
  const RobotSimulationScreen({super.key});

  @override
  State<RobotSimulationScreen> createState() => _RobotSimulationScreenState();
}

class _RobotSimulationScreenState extends State<RobotSimulationScreen> {
  final RobotConnectionService _connectionService = RobotConnectionService();
  late final RobotSimulationEngine _engine;
  final FocusNode _focusNode = FocusNode();

  StreamSubscription<RobotSimulationEngine>? _engineSub;
  StreamSubscription<RobotTelemetry>? _telemetrySub;
  StreamSubscription<TelemetryConnectionStatus>? _statusSub;

  TelemetryConnectionStatus _connectionStatus = TelemetryConnectionStatus.disconnected;

  // Klavye aktif basılı tuşlar kümesi
  final Set<LogicalKeyboardKey> _pressedKeys = {};

  // Otonom senaryo çalışıyor mu?
  bool _isAutoMissionRunning = false;
  String _missionFeedback = '';

  bool get _isSimBridgeConnected =>
      _connectionService.isRobotConnected &&
      _connectionService.currentMode == ConnectionMode.mockSimulation;

  @override
  void initState() {
    super.initState();
    _engine = _connectionService.simulationEngine;
    _engine.start();
    _connectionStatus = _connectionService.connectionStatus;

    // 60 Hz Canvas Yenileme Dinleyicisi
    _engineSub = _engine.stateStream.listen((_) {
      if (mounted) setState(() {});
    });

    // 1 Hz Şartname Telemetri Dinleyicisi
    _telemetrySub = _connectionService.telemetryStream.listen((_) {
      if (mounted) setState(() {});
    });

    // Bağlantı ve Watchdog Durumu Dinleyicisi
    _statusSub = _connectionService.statusStream.listen((status) {
      if (mounted) {
        setState(() {
          _connectionStatus = status;
        });
      }
    });

    // Sayfa açıldığında klavye odağını otomatik al
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _focusNode.requestFocus();
    });
  }

  @override
  void dispose() {
    if (!_isSimBridgeConnected) {
      _engine.stop();
    }
    _focusNode.dispose();
    _engineSub?.cancel();
    _telemetrySub?.cancel();
    _statusSub?.cancel();
    super.dispose();
  }

  Future<void> _toggleSimulationBridge(bool enable) async {
    if (enable) {
      await _connectionService.connectSimulationBridge();
      if (!mounted) return;
      setState(() {
        _missionFeedback =
            'Sanal Robot Hakem Sistemine bağlandı. Artık Hakem Görevlerini simülasyon verisiyle deneyebilirsiniz.';
      });
    } else {
      await _connectionService.disconnect();
      _engine.start();
      if (!mounted) return;
      setState(() {
        _missionFeedback = 'Sanal Robot Hakem Sisteminden ayrıldı.';
      });
    }
  }

  void _clearSimulationSession() {
    if (_connectionService.missionArbiter.isEvaluating) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Aktif test devam ederken simülasyon oturumu temizlenemez.'),
          backgroundColor: AppTheme.failRed,
        ),
      );
      return;
    }
    final removed = _connectionService.missionArbiter.clearPendingResults(
      isSimulation: true,
    );
    _engine.reset();
    setState(() {
      _missionFeedback =
          'Simülasyon oturumu temizlendi ($removed deneme silindi). Gerçek robot kasasına dokunulmadı.';
    });
  }

  // --- Klavye Dinleyici (W, A, S, D, Boşluk, R, T, F) ---
  void _handleKeyEvent(KeyEvent event) {
    if (event is KeyDownEvent) {
      _pressedKeys.add(event.logicalKey);
    } else if (event is KeyUpEvent) {
      _pressedKeys.remove(event.logicalKey);
    }

    _processKeyInputs();
  }

  void _processKeyInputs() {
    if (_isAutoMissionRunning) return;

    double forward = 0.0;
    double turn = 0.0;
    bool brake = false;

    // W veya Yukarı Ok: İleri
    if (_pressedKeys.contains(LogicalKeyboardKey.keyW) ||
        _pressedKeys.contains(LogicalKeyboardKey.arrowUp)) {
      forward += 1.0;
    }
    // S veya Aşağı Ok: Geri
    if (_pressedKeys.contains(LogicalKeyboardKey.keyS) ||
        _pressedKeys.contains(LogicalKeyboardKey.arrowDown)) {
      forward -= 1.0;
    }
    // A veya Sol Ok: Sola Dönüş
    if (_pressedKeys.contains(LogicalKeyboardKey.keyA) ||
        _pressedKeys.contains(LogicalKeyboardKey.arrowLeft)) {
      turn -= 1.0;
    }
    // D veya Sağ Ok: Sağa Dönüş
    if (_pressedKeys.contains(LogicalKeyboardKey.keyD) ||
        _pressedKeys.contains(LogicalKeyboardKey.arrowRight)) {
      turn += 1.0;
    }
    // Space: Fren / Denge
    if (_pressedKeys.contains(LogicalKeyboardKey.space)) {
      brake = true;
    }
    // R: +10° Harici Darbe (Toparlanma Testi)
    if (_pressedKeys.contains(LogicalKeyboardKey.keyR)) {
      _engine.applyImpulse(degree: 10.0);
      _pressedKeys.remove(LogicalKeyboardKey.keyR);
    }
    // T: -10° Harici Darbe
    if (_pressedKeys.contains(LogicalKeyboardKey.keyT)) {
      _engine.applyImpulse(degree: -10.0);
      _pressedKeys.remove(LogicalKeyboardKey.keyT);
    }
    // F: Devrilme Testi
    if (_pressedKeys.contains(LogicalKeyboardKey.keyF)) {
      _engine.triggerFall();
      _pressedKeys.remove(LogicalKeyboardKey.keyF);
    }

    _engine.setInput(forward: forward, turn: turn, brake: brake);
  }

  // --- Otonom Test Senaryoları (Şartname Ölçütleri Doğrulama) ---
  Future<void> _runMission1MeterDrive() async {
    if (_isAutoMissionRunning) return;
    setState(() {
      _isAutoMissionRunning = true;
      _missionFeedback = 'Otonom 1.0m İleri Sürüş Başladı...';
    });

    _engine.reset(startX: 0.15);
    await Future.delayed(const Duration(milliseconds: 500));

    while (_engine.positionX < 1.0 && mounted) {
      _engine.setInput(forward: 0.7);
      await Future.delayed(const Duration(milliseconds: 30));
    }

    _engine.setInput(forward: 0.0, brake: true);
    setState(() {
      _missionFeedback =
          'Hedefe Ulaşıldı (${_engine.positionX.toStringAsFixed(2)}m). 3 sn Denge Bekleniyor...';
    });
    await Future.delayed(const Duration(seconds: 3));

    final bool pass = _engine.positionX >= AppConstants.distanceMinMeters &&
        _engine.positionX <= AppConstants.distanceMaxMeters;

    if (!mounted) return;
    setState(() {
      _isAutoMissionRunning = false;
      _missionFeedback = pass
          ? 'BAŞARILI: ${_engine.positionX.toStringAsFixed(2)}m (0.8m-1.2m aralığında durdu)'
          : 'BAŞARISIZ: Hedef aralık dışı';
    });
  }

  Future<void> _runMissionDisturbanceRecovery() async {
    if (_isAutoMissionRunning) return;
    setState(() {
      _isAutoMissionRunning = true;
      _missionFeedback = '+10° Harici Eğim Darbesi Veriliyor...';
    });

    _engine.applyImpulse(degree: 10.0);
    final stopwatch = Stopwatch()..start();

    while (stopwatch.elapsedMilliseconds < 10000 && mounted) {
      await Future.delayed(const Duration(milliseconds: 50));
      if (_engine.pitch.abs() < 1.5 && stopwatch.elapsedMilliseconds > 800) {
        break;
      }
    }
    stopwatch.stop();

    final double recoverySeconds = stopwatch.elapsedMilliseconds / 1000.0;
    final bool pass = recoverySeconds <= AppConstants.recoveryMaxSeconds;

    if (!mounted) return;
    setState(() {
      _isAutoMissionRunning = false;
      _missionFeedback = pass
          ? 'BAŞARILI: ${recoverySeconds.toStringAsFixed(2)} sn içinde toparlandı (Hedef <= 10 sn)'
          : 'BAŞARISIZ: 10 sn aşıldı';
    });
  }

  Future<void> _runMissionDocking() async {
    if (_isAutoMissionRunning) return;
    setState(() {
      _isAutoMissionRunning = true;
      _missionFeedback = 'Şarj İstasyonuna Geri Dönülüyor...';
    });

    while (_engine.positionX > 0.18 && mounted) {
      _engine.setInput(forward: -0.6);
      await Future.delayed(const Duration(milliseconds: 30));
    }

    _engine.setInput(forward: 0.0, brake: true);
    await Future.delayed(const Duration(seconds: 1));

    if (!mounted) return;
    setState(() {
      _isAutoMissionRunning = false;
      _missionFeedback = _engine.isCharging
          ? 'BAŞARILI: İstasyona yerleşti, CHG Pini: 1 (Şarj Başladı)'
          : 'BAŞARISIZ: Şarj algılanamadı';
    });
  }

  @override
  Widget build(BuildContext context) {
    return KeyboardListener(
      focusNode: _focusNode,
      autofocus: true,
      onKeyEvent: _handleKeyEvent,
      child: Scaffold(
        appBar: AppBar(
          title: const Text(
            'Simülasyon Sayfası (W-A-S-D Deneme)',
            style: TextStyle(fontSize: 15),
          ),
          actions: [
            IconButton(
              tooltip: 'Simülasyon Oturumunu Temizle',
              icon: const Icon(Icons.cleaning_services_outlined, color: AppTheme.accentOrange),
              onPressed: _clearSimulationSession,
            ),
            IconButton(
              tooltip: 'Robotu İstasyona Sıfırla',
              icon: const Icon(Icons.refresh),
              onPressed: () {
                _engine.reset();
                setState(() {
                  _missionFeedback = 'Robot başlangıç dengesine sıfırlandı.';
                });
              },
            ),
          ],
        ),
        body: SingleChildScrollView(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              // Deneme Amaçlı Sanal Robot Bağlantı Köprüsü Kartı
              _buildSimulationBridgeCard(),
              const SizedBox(height: 12),

              // Bağlantı ve Watchdog Durum Rozeti (Simülasyon İçi)
              StatusBadgeWidget(
                robotState: _engine.robotState,
                connectionStatus: _isSimBridgeConnected
                    ? _connectionStatus
                    : TelemetryConnectionStatus.connected,
              ),
              const SizedBox(height: 12),

              // Canlı Robot Simülasyon Parkuru Canvas'ı (Kuş Bakışı / 3D / Yandan)
              RobotSimulationCanvas(engine: _engine, height: 350),

              if (_missionFeedback.isNotEmpty) ...[
                const SizedBox(height: 8),
                Container(
                  width: double.infinity,
                  padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                  decoration: BoxDecoration(
                    color: _missionFeedback.contains('BAŞARILI')
                        ? const Color(0xFF10B981).withValues(alpha: 0.15)
                        : const Color(0xFF0284C7).withValues(alpha: 0.15),
                    borderRadius: BorderRadius.circular(8),
                    border: Border.all(
                      color: _missionFeedback.contains('BAŞARILI')
                          ? const Color(0xFF10B981)
                          : const Color(0xFF0284C7),
                    ),
                  ),
                  child: Row(
                    children: [
                      Icon(
                        _missionFeedback.contains('BAŞARILI')
                            ? Icons.check_circle_outline
                            : Icons.info_outline,
                        size: 18,
                        color: _missionFeedback.contains('BAŞARILI')
                            ? const Color(0xFF10B981)
                            : const Color(0xFF38BDF8),
                      ),
                      const SizedBox(width: 8),
                      Expanded(
                        child: Text(
                          _missionFeedback,
                          style: const TextStyle(fontSize: 12, fontWeight: FontWeight.w600),
                        ),
                      ),
                    ],
                  ),
                ),
              ],

              const SizedBox(height: 16),

              // Klavye & Dokunmatik WASD Kontrol Alanı
              _buildControlPad(),

              const SizedBox(height: 16),

              // Canlı Telemetri Göstergeleri
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Expanded(
                    flex: 5,
                    child: PitchGaugeWidget(
                      pitchDeg: _engine.pitch,
                      size: 150,
                    ),
                  ),
                  const SizedBox(width: 12),
                  Expanded(
                    flex: 6,
                    child: BatteryIndicatorWidget(
                      batteryLevel: _engine.batteryLevel.round(),
                      batteryVoltage: _engine.batteryVoltage,
                      isCharging: _engine.isCharging,
                      hardwareChgPin: _engine.hardwareChgPin,
                    ),
                  ),
                ],
              ),

              const SizedBox(height: 16),

              // Hızlı Senaryo ve Test Butonları
              _buildQuickActionButtons(),

              const SizedBox(height: 20),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildSimulationBridgeCard() {
    final simResultCount = _connectionService.missionArbiter
        .resultsForMode(isSimulation: true)
        .length;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
      decoration: BoxDecoration(
        color: AppTheme.darkCard,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(
          color: _isSimBridgeConnected
              ? AppTheme.primaryTeal.withValues(alpha: 0.6)
              : Colors.white12,
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(
                _isSimBridgeConnected ? Icons.hub : Icons.science_outlined,
                color: _isSimBridgeConnected ? AppTheme.primaryTeal : AppTheme.accentOrange,
                size: 20,
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      _isSimBridgeConnected
                          ? 'Sanal Robot Hakem Sistemine Bağlı'
                          : 'Deneme Simülasyonu (Bağımsız Mod)',
                      style: const TextStyle(
                        fontSize: 12,
                        fontWeight: FontWeight.bold,
                        color: Colors.white,
                      ),
                    ),
                    const SizedBox(height: 2),
                    const Text(
                      'Simülasyon sonuçları gerçek jüri kasasına karışmaz; ayrı sekmede tutulur.',
                      style: TextStyle(fontSize: 10, color: AppTheme.textMuted),
                    ),
                  ],
                ),
              ),
              Switch(
                value: _isSimBridgeConnected,
                activeThumbColor: AppTheme.primaryTeal,
                onChanged: _toggleSimulationBridge,
              ),
            ],
          ),
          if (simResultCount > 0) ...[
            const SizedBox(height: 8),
            SizedBox(
              width: double.infinity,
              child: OutlinedButton.icon(
                style: OutlinedButton.styleFrom(
                  foregroundColor: AppTheme.accentOrange,
                  side: const BorderSide(color: AppTheme.accentOrange),
                  padding: const EdgeInsets.symmetric(vertical: 6),
                  minimumSize: Size.zero,
                  tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                ),
                icon: const Icon(Icons.cleaning_services_outlined, size: 15),
                label: Text(
                  'Simülasyon Oturumunu Temizle ($simResultCount deneme)',
                  style: const TextStyle(fontSize: 11, fontWeight: FontWeight.w600),
                ),
                onPressed: _clearSimulationSession,
              ),
            ),
          ],
        ],
      ),
    );
  }

  /// W-A-S-D Dokunmatik & Klavye Yönlendirme Paneli
  Widget _buildControlPad() {
    return Container(
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: AppTheme.darkCard,
        borderRadius: BorderRadius.circular(16),
        border: Border.all(color: Colors.white12),
      ),
      child: Column(
        children: [
          Row(
            children: [
              const Expanded(
                child: Row(
                  children: [
                    Icon(Icons.sports_esports_outlined, color: AppTheme.primaryTeal, size: 20),
                    SizedBox(width: 8),
                    Expanded(
                      child: Text(
                        'W - A - S - D ROBOT SÜRÜŞÜ',
                        style: TextStyle(
                          fontSize: 12,
                          fontWeight: FontWeight.bold,
                          letterSpacing: 0.4,
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 6),
              Container(
                padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
                decoration: BoxDecoration(
                  color: Colors.white.withValues(alpha: 0.08),
                  borderRadius: BorderRadius.circular(6),
                ),
                child: const Text(
                  'Klavye & Dokunmatik',
                  style: TextStyle(fontSize: 10, color: AppTheme.textMuted),
                ),
              ),
            ],
          ),
          const SizedBox(height: 12),

          // WASD D-Pad Buton Grubu
          Column(
            children: [
              _buildDirectionBtn(
                label: 'W (İLERİ)',
                icon: Icons.keyboard_arrow_up,
                forward: 1.0,
                turn: 0.0,
                isHighlight: _engine.throttleInput > 0.1,
              ),
              const SizedBox(height: 6),
              Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  _buildDirectionBtn(
                    label: 'A (SOL)',
                    icon: Icons.keyboard_arrow_left,
                    forward: 0.0,
                    turn: -1.0,
                    isHighlight: _engine.steerInput < -0.1,
                  ),
                  const SizedBox(width: 8),
                  _buildBrakeBtn(),
                  const SizedBox(width: 8),
                  _buildDirectionBtn(
                    label: 'D (SAĞ)',
                    icon: Icons.keyboard_arrow_right,
                    forward: 0.0,
                    turn: 1.0,
                    isHighlight: _engine.steerInput > 0.1,
                  ),
                ],
              ),
              const SizedBox(height: 6),
              _buildDirectionBtn(
                label: 'S (GERİ)',
                icon: Icons.keyboard_arrow_down,
                forward: -1.0,
                turn: 0.0,
                isHighlight: _engine.throttleInput < -0.1,
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _buildDirectionBtn({
    required String label,
    required IconData icon,
    required double forward,
    required double turn,
    required bool isHighlight,
  }) {
    return GestureDetector(
      onTapDown: (_) {
        _engine.setInput(forward: forward, turn: turn);
      },
      onTapUp: (_) {
        _engine.setInput(forward: 0.0, turn: 0.0);
      },
      onTapCancel: () {
        _engine.setInput(forward: 0.0, turn: 0.0);
      },
      child: AnimatedContainer(
        duration: const Duration(milliseconds: 100),
        width: 96,
        height: 48,
        decoration: BoxDecoration(
          color: isHighlight
              ? AppTheme.primaryTeal.withValues(alpha: 0.3)
              : Colors.white.withValues(alpha: 0.07),
          borderRadius: BorderRadius.circular(10),
          border: Border.all(
            color: isHighlight ? AppTheme.primaryTeal : Colors.white24,
            width: isHighlight ? 2 : 1,
          ),
        ),
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            Icon(
              icon,
              size: 20,
              color: isHighlight ? AppTheme.primaryTeal : Colors.white70,
            ),
            Text(
              label,
              style: TextStyle(
                fontSize: 10,
                fontWeight: FontWeight.bold,
                color: isHighlight ? AppTheme.primaryTeal : Colors.white70,
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildBrakeBtn() {
    return GestureDetector(
      onTapDown: (_) {
        _engine.setInput(forward: 0.0, turn: 0.0, brake: true);
      },
      onTapUp: (_) {
        _engine.setInput(forward: 0.0, turn: 0.0, brake: false);
      },
      onTapCancel: () {
        _engine.setInput(forward: 0.0, turn: 0.0, brake: false);
      },
      child: Container(
        width: 96,
        height: 48,
        decoration: BoxDecoration(
          color: _engine.isBraking
              ? AppTheme.accentOrange.withValues(alpha: 0.3)
              : Colors.white.withValues(alpha: 0.07),
          borderRadius: BorderRadius.circular(10),
          border: Border.all(
            color: _engine.isBraking ? AppTheme.accentOrange : Colors.white24,
            width: _engine.isBraking ? 2 : 1,
          ),
        ),
        child: const Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            Icon(Icons.pan_tool_alt_outlined, size: 18, color: AppTheme.accentOrange),
            Text(
              'SPACE (DUR)',
              style: TextStyle(
                fontSize: 10,
                fontWeight: FontWeight.bold,
                color: AppTheme.accentOrange,
              ),
            ),
          ],
        ),
      ),
    );
  }

  /// Hızlı Test & Şartname Doğrulama Butonları
  Widget _buildQuickActionButtons() {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        const Text(
          'SİMÜLASYON İÇİ ŞARTNAME TESTLERİ VE MÜDAHALE',
          style: TextStyle(
            fontSize: 12,
            fontWeight: FontWeight.bold,
            letterSpacing: 0.6,
            color: AppTheme.primaryTeal,
          ),
        ),
        const SizedBox(height: 8),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: [
            ElevatedButton.icon(
              icon: const Icon(Icons.arrow_forward_ios, size: 14),
              label: const Text('1m İleri Git (Ö4.3)'),
              style: ElevatedButton.styleFrom(
                backgroundColor: const Color(0xFF0284C7),
                padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
              ),
              onPressed: _isAutoMissionRunning ? null : _runMission1MeterDrive,
            ),
            ElevatedButton.icon(
              icon: const Icon(Icons.flash_on, size: 14),
              label: const Text('+10° Darbe Ver (Ö4.3)'),
              style: ElevatedButton.styleFrom(
                backgroundColor: AppTheme.accentOrange,
                padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
              ),
              onPressed: _isAutoMissionRunning ? null : _runMissionDisturbanceRecovery,
            ),
            ElevatedButton.icon(
              icon: const Icon(Icons.ev_station, size: 14),
              label: const Text('İstasyona Park Et (Ö4.3)'),
              style: ElevatedButton.styleFrom(
                backgroundColor: const Color(0xFF10B981),
                padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
              ),
              onPressed: _isAutoMissionRunning ? null : _runMissionDocking,
            ),
            OutlinedButton.icon(
              icon: const Icon(Icons.wifi_off, size: 14, color: Colors.redAccent),
              label: const Text(
                '2 Sn Kopma Simüle Et (Ö4.1)',
                style: TextStyle(color: Colors.redAccent),
              ),
              onPressed: () {
                _engine.stop();
                setState(() {
                  _missionFeedback =
                      '2 sn iletişim kopması simüle ediliyor (Watchdog alarmı bekleniyor)...';
                });
                Future.delayed(const Duration(seconds: 4), () {
                  if (mounted) {
                    _engine.start();
                    setState(() {
                      _missionFeedback = 'Bağlantı yeniden kuruldu.';
                    });
                  }
                });
              },
            ),
            OutlinedButton.icon(
              icon: const Icon(Icons.warning_amber_rounded, size: 14, color: Colors.amber),
              label: const Text(
                'Devrilme Testi (>15°)',
                style: TextStyle(color: Colors.amber),
              ),
              onPressed: () {
                _engine.triggerFall();
                setState(() {
                  _missionFeedback =
                      'Robot devrildi (>15°). Denge kuralı gereği motorlar durduruldu.';
                });
              },
            ),
          ],
        ),
      ],
    );
  }
}
