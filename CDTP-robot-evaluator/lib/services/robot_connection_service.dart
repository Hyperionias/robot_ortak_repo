import 'dart:async';
import 'dart:io';
import 'package:path_provider/path_provider.dart';
import '../core/app_constants.dart';
import '../microservices/audit_report_service/audit_report_microservice.dart';
import '../microservices/mission_arbiter_service/mission_arbiter_microservice.dart';
import '../microservices/vision_tracking_service/vision_tracking_microservice.dart';
import '../models/robot_telemetry.dart';
import '../rust/robot_core_bridge.dart';
import 'robot_simulation_engine.dart';
import 'telemetry_service.dart';

enum ConnectionMode {
  liveWebSocket('Canlı Robot (Wi-Fi WS/TCP/UDP)'),
  mockSimulation('WASD Simülatör (Deneme Modu)');

  final String label;
  const ConnectionMode(this.label);
}

enum WifiTransportProtocol {
  webSocketSecure('WSS (TLS 1.3)'),
  webSocket('WS (Düşük Gecikme AP)'),
  udpDatagram('UDP (Gerçek Zamanlı Akış)'),
  tcpSocket('TCP (Soket Akışı)'),
  restHttp('REST API (Kontrol/Sağlık)');

  final String label;
  const WifiTransportProtocol(this.label);
}

class TransportMetricsView {
  final int rttMs;
  final double packetLossRate;
  const TransportMetricsView({this.rttMs = 14, this.packetLossRate = 0.0});
}

/// Rust çekirdeği (`RobotCoreBridge`) ile UI ekranları arasındaki ince bağlantı yöneticisi.
class RobotConnectionService implements ITelemetryService {
  static final RobotConnectionService _instance = RobotConnectionService._internal();
  factory RobotConnectionService() => _instance;

  final RobotCoreBridge bridge = RobotCoreBridge();
  late final RobotSimulationEngine simulationEngine;
  final VisionTrackingMicroservice visionService = VisionTrackingMicroservice();
  final MissionArbiterMicroservice missionArbiter = MissionArbiterMicroservice();
  final AuditReportMicroservice auditReportService = AuditReportMicroservice();

  final StreamController<RobotTelemetry> _telemetryController =
      StreamController<RobotTelemetry>.broadcast();
  final StreamController<TelemetryConnectionStatus> _statusController =
      StreamController<TelemetryConnectionStatus>.broadcast();

  ConnectionMode _currentMode = ConnectionMode.liveWebSocket;
  TelemetryConnectionStatus _connectionStatus = TelemetryConnectionStatus.disconnected;
  RobotTelemetry? _latestTelemetry;
  TransportMetricsView _transportMetrics = const TransportMetricsView();

  String _host = AppConstants.defaultWsHost;
  int _port = AppConstants.defaultWsPort;
  WifiTransportProtocol _activeProtocol = WifiTransportProtocol.webSocket;
  Timer? _livePollTimer;
  bool _storageReady = false;
  bool _requireHmac = true;
  String? _vaultDirPath;

  RobotConnectionService._internal() {
    simulationEngine = RobotSimulationEngine(bridge, onSnapshot: _applySnapshot);
  }

  Future<void> ensureVaultInitialized() async {
    if (_storageReady) return;
    _storageReady = true;
    try {
      final docs = await getApplicationDocumentsDirectory();
      _vaultDirPath = '${docs.path}${Platform.pathSeparator}cdtp_grup27_raporlar';
      bridge.initEngine(vaultDir: _vaultDirPath!, requireHmac: _requireHmac);
    } catch (_) {
      // Test ortamında platform eklentisi yoksa bellek içi kasa aktif kalır.
    }
    await auditReportService.refreshVault();
  }

  bool get requireHmac => _requireHmac;

  void setRequireHmac(bool value) {
    if (_requireHmac == value) return;
    _requireHmac = value;
    bridge.initEngine(vaultDir: _vaultDirPath ?? '', requireHmac: _requireHmac);
  }

  ConnectionMode get currentMode => _currentMode;
  String get host => _host;
  int get port => _port;
  WifiTransportProtocol get activeProtocol => _activeProtocol;
  TransportMetricsView get transportMetrics => _transportMetrics;
  bool get isRobotConnected => _connectionStatus == TelemetryConnectionStatus.connected;

  @override
  Stream<RobotTelemetry> get telemetryStream => _telemetryController.stream;
  Stream<TelemetryConnectionStatus> get statusStream => _statusController.stream;
  @override
  TelemetryConnectionStatus get connectionStatus => _connectionStatus;
  @override
  RobotTelemetry? get latestTelemetry => _latestTelemetry;

  void _applySnapshot(Map<String, dynamic> snap) {
    final modeStr = snap['mode']?.toString() ?? 'liveWebSocket';
    _currentMode = modeStr == 'mockSimulation'
        ? ConnectionMode.mockSimulation
        : ConnectionMode.liveWebSocket;

    final statusStr = snap['connection_status']?.toString() ?? 'disconnected';
    final nextStatus = switch (statusStr) {
      'connected' => TelemetryConnectionStatus.connected,
      'connecting' => TelemetryConnectionStatus.connecting,
      'timeoutAlert' => TelemetryConnectionStatus.timeoutAlert,
      _ => TelemetryConnectionStatus.disconnected,
    };
    if (nextStatus != _connectionStatus) {
      _connectionStatus = nextStatus;
      if (!_statusController.isClosed) _statusController.add(_connectionStatus);
    }

    if (snap['latest_telemetry'] is Map) {
      final t = RobotTelemetry.fromJson(
          Map<String, dynamic>.from(snap['latest_telemetry'] as Map));
      final isNew = _latestTelemetry == null ||
          _latestTelemetry!.packetId != t.packetId ||
          _latestTelemetry!.timestampMs != t.timestampMs;
      _latestTelemetry = t;
      if (isNew && !_telemetryController.isClosed) {
        _telemetryController.add(t);
      }
    }

    if (snap['transport_metrics'] is Map) {
      final tm = snap['transport_metrics'] as Map;
      _transportMetrics = TransportMetricsView(
        rttMs: (tm['rtt_ms'] as num?)?.toInt() ?? 14,
        packetLossRate: (tm['packet_loss_rate'] as num?)?.toDouble() ?? 0.0,
      );
    }

    if (snap['simulation'] is Map) {
      simulationEngine.applySnapshot(Map<String, dynamic>.from(snap['simulation'] as Map));
    }
    visionService.applySnapshot(snap);
    missionArbiter.applySnapshot(snap);
  }

  Future<bool> connectToRealRobot({
    String? host,
    int? port,
    WifiTransportProtocol? protocol,
  }) async {
    await ensureVaultInitialized();
    if (host != null && host.trim().isNotEmpty) _host = host.trim();
    if (port != null && port > 0) _port = port;
    if (protocol != null) _activeProtocol = protocol;

    simulationEngine.stop();
    _currentMode = ConnectionMode.liveWebSocket;
    _latestTelemetry = null;
    _connectionStatus = TelemetryConnectionStatus.connecting;
    if (!_statusController.isClosed) _statusController.add(_connectionStatus);

    try {
      final ok = bridge.connectReal(_host, _port, _activeProtocol.name);
      _applySnapshot(bridge.getSnapshot());
      if (ok) {
        _startLivePolling();
      }
      return ok;
    } catch (_) {
      _applySnapshot(bridge.getSnapshot());
      return false;
    }
  }

  Future<void> connectSimulationBridge() async {
    await ensureVaultInitialized();
    _livePollTimer?.cancel();
    final snap = bridge.connectSimulation();
    _applySnapshot(snap);
    simulationEngine.start();
  }

  void _startLivePolling() {
    _livePollTimer?.cancel();
    _livePollTimer = Timer.periodic(const Duration(milliseconds: 250), (_) {
      _applySnapshot(bridge.getSnapshot());
    });
  }

  Future<bool> sendSecureRobotCommand(
    String command, {
    Map<String, dynamic>? params,
  }) async {
    if (!isRobotConnected) {
      throw StateError('Robota bağlı değilsiniz! Komut göndermek için önce robota bağlanın.');
    }
    return bridge.sendCommand(command, params: params);
  }

  @override
  Future<void> connect({String? host, int? port}) async {
    if (_currentMode == ConnectionMode.mockSimulation) {
      await connectSimulationBridge();
    } else {
      await connectToRealRobot(host: host, port: port);
    }
  }

  @override
  Future<void> disconnect() async {
    _livePollTimer?.cancel();
    simulationEngine.stop();
    _latestTelemetry = null;
    _applySnapshot(bridge.disconnect());
  }

  @override
  void ping() {}

  @override
  void dispose() {
    _livePollTimer?.cancel();
    simulationEngine.dispose();
    _telemetryController.close();
    _statusController.close();
  }
}
