import 'dart:async';
import 'dart:ui';
import '../../core/app_constants.dart';
import '../../rust/robot_core_bridge.dart';
import '../../services/camera_service.dart';

enum VisionSource {
  arucoCamera('KAMERA (AprilTag)'),
  telemetryDerived('SİMÜLASYON (telemetri)');

  final String label;
  const VisionSource(this.label);

  static VisionSource fromJson(String? s) =>
      s == 'apriltagCamera' ? VisionSource.arucoCamera : VisionSource.telemetryDerived;
}

class VisionPoseEstimate {
  final int timestampMs;
  final int markerId;
  final bool isMarkerDetected;
  final Offset pixelCenter;
  final List<Offset> markerCornersPx;
  final double markerPixelSize;
  final double metersPerPixel;
  final double worldX;
  final double worldY;
  final double headingDeg;
  final double displacementMeters;
  final double velocityMps;
  final double angularVelocityDps;
  final MotionClassification motionClass;
  final double fps;
  final VisionSource source;
  final Size imageSize;
  final double? dockDistanceMeters;
  final bool isInValidDistanceBand;
  final bool isInDockingCone;

  const VisionPoseEstimate({
    required this.timestampMs,
    this.markerId = AppConstants.arucoMarkerId,
    required this.isMarkerDetected,
    required this.pixelCenter,
    this.markerCornersPx = const [],
    required this.markerPixelSize,
    required this.metersPerPixel,
    required this.worldX,
    required this.worldY,
    required this.headingDeg,
    required this.displacementMeters,
    this.velocityMps = 0.0,
    this.angularVelocityDps = 0.0,
    required this.motionClass,
    required this.fps,
    this.source = VisionSource.telemetryDerived,
    this.imageSize = const Size(640, 480),
    this.dockDistanceMeters,
    this.isInValidDistanceBand = false,
    this.isInDockingCone = false,
  });

  factory VisionPoseEstimate.fromJson(Map<String, dynamic> json) {
    MotionClassification parseMotion(String? name) {
      for (final m in MotionClassification.values) {
        if (m.name == name) return m;
      }
      return MotionClassification.lost;
    }

    final pc = json['pixel_center'] as Map?;
    final rawCorners = (json['marker_corners_px'] as List<dynamic>?) ?? const [];
    final corners = rawCorners.map((c) {
      final m = c as Map;
      return Offset(
        (m['x'] as num?)?.toDouble() ?? 0.0,
        (m['y'] as num?)?.toDouble() ?? 0.0,
      );
    }).toList();

    return VisionPoseEstimate(
      timestampMs: (json['timestamp_ms'] as num?)?.toInt() ?? 0,
      markerId: (json['marker_id'] as num?)?.toInt() ?? AppConstants.arucoMarkerId,
      isMarkerDetected: json['is_marker_detected'] as bool? ?? false,
      pixelCenter: Offset(
        (pc?['x'] as num?)?.toDouble() ?? 0.0,
        (pc?['y'] as num?)?.toDouble() ?? 0.0,
      ),
      markerCornersPx: corners,
      markerPixelSize: (json['marker_pixel_size'] as num?)?.toDouble() ?? 0.0,
      metersPerPixel: (json['meters_per_pixel'] as num?)?.toDouble() ?? 0.0,
      worldX: (json['world_x'] as num?)?.toDouble() ?? 0.0,
      worldY: (json['world_y'] as num?)?.toDouble() ?? 0.0,
      headingDeg: (json['heading_deg'] as num?)?.toDouble() ?? 0.0,
      displacementMeters: (json['displacement_meters'] as num?)?.toDouble() ?? 0.0,
      velocityMps: (json['velocity_mps'] as num?)?.toDouble() ?? 0.0,
      angularVelocityDps: (json['angular_velocity_dps'] as num?)?.toDouble() ?? 0.0,
      motionClass: parseMotion(json['motion_class']?.toString()),
      fps: (json['fps'] as num?)?.toDouble() ?? 30.0,
      source: VisionSource.fromJson(json['source']?.toString()),
      imageSize: Size(
        (json['image_width'] as num?)?.toDouble() ?? 640.0,
        (json['image_height'] as num?)?.toDouble() ?? 480.0,
      ),
      dockDistanceMeters: (json['dock_distance_meters'] as num?)?.toDouble(),
      isInValidDistanceBand: json['in_valid_distance_band'] as bool? ?? false,
      isInDockingCone: json['in_docking_cone'] as bool? ?? false,
    );
  }
}

/// Rust çekirdeğindeki `AprilTagVisionTracker` durumunu sunan ince Dart köprüsü.
class VisionTrackingMicroservice implements ICameraService {
  static final VisionTrackingMicroservice _instance = VisionTrackingMicroservice._internal();
  factory VisionTrackingMicroservice() => _instance;
  VisionTrackingMicroservice._internal();

  final RobotCoreBridge _bridge = RobotCoreBridge();
  final StreamController<VisionPoseEstimate> _poseController =
      StreamController<VisionPoseEstimate>.broadcast();

  VisionPoseEstimate? _latestPose;
  bool _isRecording = false;
  bool _isDockCalibrated = false;
  bool _isCameraInitialized = true;

  Stream<VisionPoseEstimate> get poseStream => _poseController.stream;
  VisionPoseEstimate? get latestPose => _latestPose;
  bool get isRecording => _isRecording;
  bool get isDockCalibrated => _isDockCalibrated;

  @override
  bool get isCameraInitialized => _isCameraInitialized;

  @override
  double get currentFps => _latestPose?.fps ?? 30.0;

  @override
  double get estimatedDistanceMeters => _latestPose?.displacementMeters ?? 0.0;

  @override
  MotionClassification get currentMotion =>
      _latestPose?.motionClass ?? MotionClassification.staticBalance;

  @override
  Future<void> initializeCamera() async {
    _isCameraInitialized = true;
  }

  @override
  Future<void> stopCamera() async {
    _isCameraInitialized = false;
  }

  @override
  void resetTrackingOrigin({double? currentWorldX, double? currentWorldY}) {
    _bridge.visionAction('reset_origin');
  }

  bool calibrateDockAtCurrentPosition() {
    final ok = _bridge.visionAction('calibrate_dock') == true;
    _isDockCalibrated = ok;
    return ok;
  }

  void applySnapshot(Map<String, dynamic> snap) {
    _isRecording = snap['vision_recording'] as bool? ?? false;
    _isDockCalibrated = snap['vision_dock_calibrated'] as bool? ?? false;
    if (snap['vision_pose'] is Map) {
      final pose =
          VisionPoseEstimate.fromJson(Map<String, dynamic>.from(snap['vision_pose'] as Map));
      emitExternalPose(pose);
    }
  }

  void emitExternalPose(VisionPoseEstimate pose) {
    _latestPose = pose;
    if (!_poseController.isClosed) {
      _poseController.add(pose);
    }
  }

  void dispose() {
    _poseController.close();
  }
}
