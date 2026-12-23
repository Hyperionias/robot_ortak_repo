import 'dart:async';
import 'package:camera/camera.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import '../microservices/vision_tracking_service/vision_tracking_microservice.dart';
import '../rust/robot_core_bridge.dart';

/// Ö4.2: Sabit telefon kamerasından Saf Rust (`kornia-apriltag` Tag36H11) robot takibi.
///
/// Denetim Düzeltmeleri:
/// - #2: Android YUV420 (format=0) ve iOS BGRA8888 (format=1) desteği.
/// - #11: `opencv_dart` tamamen kaldırıldı; görüntü işleme Rust FFI üzerinde yürür.
/// - Odak iyileştirmesi: 720p (`ResolutionPreset.high`), sürekli otomatik odak (`FocusMode.auto`),
///   ekrana dokunarak odaklama (`focusAt`), manuel odak tetikleme (`triggerAutoFocus`) ve isteğe bağlı kilit.
class ArucoCameraTracker extends ChangeNotifier {
  static final ArucoCameraTracker _instance = ArucoCameraTracker._internal();
  factory ArucoCameraTracker() => _instance;
  ArucoCameraTracker._internal();

  final RobotCoreBridge _bridge = RobotCoreBridge();
  final VisionTrackingMicroservice _vision = VisionTrackingMicroservice();

  CameraController? _controller;
  bool _processing = false;
  bool _starting = false;
  bool _focusLocked = false;
  String? _lastError;
  double _detectionRate = 0.0;

  CameraController? get controller => _controller;
  bool get isRunning => _controller?.value.isStreamingImages ?? false;
  bool get isStarting => _starting;
  bool get isFocusLocked => _focusLocked;
  String? get lastError => _lastError;
  int get sensorOrientation => _controller?.description.sensorOrientation ?? 0;

  /// Sensör görüntüsünü ekrana dik getiren saat yönü açı (telefon yatayken de doğru).
  int get previewRotationDegrees => previewRotation(
        sensorOrientation,
        _controller?.value.deviceOrientation ?? DeviceOrientation.portraitUp,
      );

  static int previewRotation(int sensorOrientation, DeviceOrientation device) {
    final deviceDegrees = switch (device) {
      DeviceOrientation.portraitUp => 0,
      DeviceOrientation.landscapeLeft => 90,
      DeviceOrientation.portraitDown => 180,
      DeviceOrientation.landscapeRight => 270,
    };
    return (sensorOrientation - deviceDegrees + 360) % 360;
  }

  double get detectionRate => _detectionRate;

  static bool get isSupportedPlatform =>
      !kIsWeb &&
      (defaultTargetPlatform == TargetPlatform.android ||
          defaultTargetPlatform == TargetPlatform.iOS);

  Future<bool> start() async {
    if (isRunning || _starting) return isRunning;
    if (!isSupportedPlatform) {
      _lastError = 'Kamera takibi yalnız Android/iOS cihazda çalışır.';
      notifyListeners();
      return false;
    }
    _starting = true;
    _focusLocked = false;
    _lastError = null;
    notifyListeners();
    try {
      final cams = await availableCameras();
      if (cams.isEmpty) throw StateError('Cihazda kamera bulunamadı.');
      final back = cams.firstWhere(
        (c) => c.lensDirection == CameraLensDirection.back,
        orElse: () => cams.first,
      );
      final isIos = defaultTargetPlatform == TargetPlatform.iOS;
      final ctrl = CameraController(
        back,
        ResolutionPreset.high,
        enableAudio: false,
        imageFormatGroup: isIos ? ImageFormatGroup.bgra8888 : ImageFormatGroup.yuv420,
      );
      await ctrl.initialize();
      _controller = ctrl;
      _detectionRate = 0.0;
      _bridge.visionAction('set_camera_source');
      await ctrl.startImageStream(_onFrame);

      // Sürekli otomatik odak/pozlama açık kalsın ve merkeze ilk AF tetiklensin
      try {
        await ctrl.setFocusMode(FocusMode.auto);
        await ctrl.setExposureMode(ExposureMode.auto);
        if (ctrl.value.focusPointSupported) {
          await ctrl.setFocusPoint(const Offset(0.5, 0.5));
        }
      } catch (_) {}

      return true;
    } on CameraException catch (e) {
      _lastError = e.code == 'CameraAccessDenied'
          ? 'Kamera izni reddedildi. Ayarlardan izin verin.'
          : 'Kamera hatası: ${e.description ?? e.code}';
      await _disposeController();
      return false;
    } catch (e) {
      _lastError = 'Kamera başlatılamadı: $e';
      await _disposeController();
      return false;
    } finally {
      _starting = false;
      notifyListeners();
    }
  }

  /// Ekranda dokunulan normalize (0..1) koordinata odaklanır ve pozlamayı ölçer.
  Future<void> focusAt(Offset normalizedPoint) async {
    final ctrl = _controller;
    if (ctrl == null || !ctrl.value.isInitialized) return;
    final pt = Offset(
      normalizedPoint.dx.clamp(0.0, 1.0),
      normalizedPoint.dy.clamp(0.0, 1.0),
    );
    try {
      if (ctrl.value.focusPointSupported) {
        await ctrl.setFocusPoint(pt);
      }
      if (ctrl.value.exposurePointSupported) {
        await ctrl.setExposurePoint(pt);
      }
    } catch (_) {}
  }

  /// Odağı kilidi açıp merkeze yeni bir otomatik odaklama tetikler.
  Future<void> triggerAutoFocus() async {
    final ctrl = _controller;
    if (ctrl == null || !ctrl.value.isInitialized) return;
    _focusLocked = false;
    try {
      await ctrl.setFocusMode(FocusMode.auto);
      await ctrl.setExposureMode(ExposureMode.auto);
      if (ctrl.value.focusPointSupported) {
        await ctrl.setFocusPoint(null);
        await ctrl.setFocusPoint(const Offset(0.5, 0.5));
      }
      if (ctrl.value.exposurePointSupported) {
        await ctrl.setExposurePoint(null);
      }
    } catch (_) {}
    notifyListeners();
  }

  /// Odağı ve pozlamayı sabitler veya sürekli otomatik odağa geri döndürür.
  Future<void> setFocusLocked(bool locked) async {
    final ctrl = _controller;
    if (ctrl == null || !ctrl.value.isInitialized) return;
    try {
      if (locked) {
        await ctrl.setFocusMode(FocusMode.locked);
        await ctrl.setExposureMode(ExposureMode.locked);
        _focusLocked = true;
      } else {
        await ctrl.setFocusMode(FocusMode.auto);
        if (ctrl.value.focusPointSupported) {
          await ctrl.setFocusPoint(null);
        }
        await ctrl.setExposureMode(ExposureMode.auto);
        if (ctrl.value.exposurePointSupported) {
          await ctrl.setExposurePoint(null);
        }
        _focusLocked = false;
      }
    } catch (_) {}
    notifyListeners();
  }

  Future<void> toggleFocusLock() => setFocusLocked(!_focusLocked);

  Future<void> stop() async {
    await _disposeController();
    _bridge.visionAction('set_telemetry_source');
    notifyListeners();
  }

  Future<void> _disposeController() async {
    final c = _controller;
    _controller = null;
    _focusLocked = false;
    if (c == null) return;
    try {
      if (c.value.isStreamingImages) await c.stopImageStream();
    } catch (_) {}
    await c.dispose();
  }

  void _onFrame(CameraImage img) {
    if (_processing) return;
    _processing = true;
    try {
      final plane = img.planes.first;
      final isBgra = img.format.group == ImageFormatGroup.bgra8888;
      final res = _bridge.processCameraFrame(
        plane.bytes,
        img.width,
        img.height,
        plane.bytesPerRow,
        format: isBgra ? 1 : 0,
      );
      _detectionRate = (res['detection_rate'] as num?)?.toDouble() ?? 0.0;
      if (res['pose'] is Map) {
        final pose = VisionPoseEstimate.fromJson(
          Map<String, dynamic>.from(res['pose'] as Map),
        );
        _vision.emitExternalPose(pose);
      }
      _lastError = null;
    } catch (e) {
      _lastError = 'AprilTag işleme hatası: $e';
    } finally {
      _processing = false;
    }
  }

  @override
  void dispose() {
    _disposeController();
    super.dispose();
  }
}
