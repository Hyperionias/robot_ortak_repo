import 'dart:async';
import '../models/robot_state.dart';
import '../rust/robot_core_bridge.dart';

/// Rust çekirdeğindeki (`rust_core/src/simulation.rs`) 60 Hz ters sarkaç
/// simülasyon motorunu UI (`RobotSimulationCanvas` & `RobotSimulationScreen`)
/// için sunan ince Dart sarmalayıcısı.
class RobotSimulationEngine {
  final RobotCoreBridge _bridge;
  final void Function(Map<String, dynamic> snapshot)? onSnapshot;

  double pitch = 0.0;
  double pitchVelocity = 0.0;
  double roll = 0.0;
  double yaw = 0.0;
  double positionX = 0.15;
  double positionY = 0.0;
  double speed = 0.0;
  double totalDistance = 0.0;
  double batteryLevel = 88.0;
  double batteryVoltage = 11.85;
  bool isCharging = true;
  int hardwareChgPin = 1;
  RobotState robotState = RobotState.balancing;
  String? lastCommand = 'DUR';
  double throttleInput = 0.0;
  double steerInput = 0.0;
  bool isBraking = false;
  bool _isRunning = false;

  Timer? _physicsTimer;
  int _stepCount = 0;
  final StreamController<RobotSimulationEngine> _stateController =
      StreamController<RobotSimulationEngine>.broadcast();

  RobotSimulationEngine(this._bridge, {this.onSnapshot});

  Stream<RobotSimulationEngine> get stateStream => _stateController.stream;
  bool get isRunning => _isRunning;

  void applySnapshot(Map<String, dynamic> sim) {
    pitch = (sim['pitch'] as num?)?.toDouble() ?? pitch;
    pitchVelocity = (sim['pitch_velocity'] as num?)?.toDouble() ?? pitchVelocity;
    roll = (sim['roll'] as num?)?.toDouble() ?? roll;
    yaw = (sim['yaw'] as num?)?.toDouble() ?? yaw;
    positionX = (sim['position_x'] as num?)?.toDouble() ?? positionX;
    positionY = (sim['position_y'] as num?)?.toDouble() ?? positionY;
    speed = (sim['speed'] as num?)?.toDouble() ?? speed;
    totalDistance = (sim['total_distance'] as num?)?.toDouble() ?? totalDistance;
    batteryLevel = (sim['battery_level'] as num?)?.toDouble() ?? batteryLevel;
    batteryVoltage = (sim['battery_voltage'] as num?)?.toDouble() ?? batteryVoltage;
    isCharging = sim['is_charging'] as bool? ?? isCharging;
    hardwareChgPin = (sim['hardware_chg_pin'] as num?)?.toInt() ?? hardwareChgPin;
    robotState = RobotState.fromString(sim['robot_state']?.toString());
    lastCommand = sim['last_command']?.toString();
    throttleInput = (sim['throttle_input'] as num?)?.toDouble() ?? 0.0;
    steerInput = (sim['steer_input'] as num?)?.toDouble() ?? 0.0;
    isBraking = sim['is_braking'] as bool? ?? false;
    if (!_stateController.isClosed) {
      _stateController.add(this);
    }
  }

  void start() {
    if (_isRunning) return;
    _isRunning = true;
    _bridge.simControl('start');
    _physicsTimer?.cancel();
    _physicsTimer = Timer.periodic(const Duration(milliseconds: 16), (_) {
      _stepCount++;
      final emitTelemetry = _stepCount % 62 == 0; // ~1 Hz (16 ms * 62 ≈ 992 ms)
      final fullSnap = _bridge.simStep(0.016, emitTelemetry: emitTelemetry);
      if (fullSnap['simulation'] is Map) {
        applySnapshot(Map<String, dynamic>.from(fullSnap['simulation'] as Map));
      }
      onSnapshot?.call(fullSnap);
    });
  }

  void stop() {
    _isRunning = false;
    _physicsTimer?.cancel();
    _physicsTimer = null;
    _bridge.simControl('stop');
  }

  void setInput({double forward = 0.0, double turn = 0.0, bool brake = false}) {
    final sim = _bridge.simControl('input', forward: forward, turn: turn, brake: brake);
    applySnapshot(sim);
  }

  void applyImpulse({double degree = 10.0}) {
    final sim = _bridge.simControl('impulse', impulseDeg: degree);
    applySnapshot(sim);
  }

  void triggerFall() {
    final sim = _bridge.simControl('fall');
    applySnapshot(sim);
  }

  void reset({double startX = 0.15, double startY = 0.0}) {
    final sim = _bridge.simControl('reset_at', forward: startX, turn: startY);
    applySnapshot(sim);
  }

  void dispose() {
    stop();
    _stateController.close();
  }
}
