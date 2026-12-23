import 'dart:async';
import 'package:camera/camera.dart';
import 'package:flutter/material.dart';
import '../core/app_constants.dart';
import '../core/app_theme.dart';
import '../microservices/vision_tracking_service/vision_tracking_microservice.dart';
import '../services/aruco_camera_tracker.dart';

/// Ö4.2: Gerçek kamera önizlemesi + ArUco tespit katmanı + dokunarak odaklama ve kalibrasyon kontrolleri
class LiveCameraPanel extends StatefulWidget {
  final ArucoCameraTracker tracker;
  final VisionPoseEstimate pose;
  final VoidCallback onResetOrigin;
  final VoidCallback onCalibrateDock;
  final bool dockCalibrated;

  const LiveCameraPanel({
    super.key,
    required this.tracker,
    required this.pose,
    required this.onResetOrigin,
    required this.onCalibrateDock,
    required this.dockCalibrated,
  });

  @override
  State<LiveCameraPanel> createState() => _LiveCameraPanelState();
}

class _LiveCameraPanelState extends State<LiveCameraPanel> {
  Offset? _focusIndicator;
  Timer? _focusTimer;

  @override
  void dispose() {
    _focusTimer?.cancel();
    super.dispose();
  }

  void _handleTapToFocus(TapDownDetails details, double width, double height) {
    if (width <= 0 || height <= 0) return;
    final norm = Offset(
      (details.localPosition.dx / width).clamp(0.0, 1.0),
      (details.localPosition.dy / height).clamp(0.0, 1.0),
    );
    _focusTimer?.cancel();
    setState(() {
      _focusIndicator = norm;
    });
    _focusTimer = Timer(const Duration(milliseconds: 1200), () {
      if (mounted) {
        setState(() {
          _focusIndicator = null;
        });
      }
    });
    widget.tracker.focusAt(norm);
  }

  @override
  Widget build(BuildContext context) {
    final tracker = widget.tracker;
    final pose = widget.pose;
    final ctrl = tracker.controller;
    final detected = pose.isMarkerDetected && pose.source == VisionSource.arucoCamera;
    final inBand = detected && pose.isInValidDistanceBand;

    return Container(
      decoration: BoxDecoration(
        color: const Color(0xFF090D16),
        borderRadius: BorderRadius.circular(14),
        border: Border.all(
          color: inBand
              ? AppTheme.successGreen
              : (detected ? AppTheme.primaryTeal : AppTheme.failRed.withValues(alpha: 0.7)),
          width: 1.5,
        ),
      ),
      child: Column(
        children: [
          ClipRRect(
            borderRadius: const BorderRadius.vertical(top: Radius.circular(13)),
            child: ctrl == null || !ctrl.value.isInitialized
                ? const SizedBox(height: 200, child: Center(child: CircularProgressIndicator()))
                : ConstrainedBox(
                    // Yatay tutuşta önizleme ekran yüksekliğine sığsın ki sahanın tamamı görünsün
                    constraints: BoxConstraints(
                      maxHeight: MediaQuery.orientationOf(context) == Orientation.landscape
                          ? (MediaQuery.sizeOf(context).height - 90).clamp(180.0, 640.0)
                          : 320,
                    ),
                    child: CameraPreview(
                      ctrl,
                      child: LayoutBuilder(
                        builder: (context, constraints) {
                          final w = constraints.maxWidth;
                          final h = constraints.maxHeight;
                          final focusColor = tracker.isFocusLocked
                              ? AppTheme.accentOrange
                              : AppTheme.primaryTeal;
                          return GestureDetector(
                            behavior: HitTestBehavior.opaque,
                            onTapDown: (details) => _handleTapToFocus(details, w, h),
                            child: Stack(
                              fit: StackFit.expand,
                              children: [
                                CustomPaint(
                                  painter: _MarkerOverlayPainter(
                                    pose: pose,
                                    rotationDegrees: tracker.previewRotationDegrees,
                                  ),
                                ),
                                if (_focusIndicator != null)
                                  Positioned(
                                    left: (_focusIndicator!.dx * w - 24).clamp(0.0, (w - 48).clamp(0.0, w)),
                                    top: (_focusIndicator!.dy * h - 24).clamp(0.0, (h - 48).clamp(0.0, h)),
                                    child: IgnorePointer(
                                      child: Container(
                                        width: 48,
                                        height: 48,
                                        decoration: BoxDecoration(
                                          borderRadius: BorderRadius.circular(8),
                                          border: Border.all(color: focusColor, width: 2),
                                        ),
                                      ),
                                    ),
                                  ),
                              ],
                            ),
                          );
                        },
                      ),
                    ),
                  ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(10, 8, 10, 4),
            child: Wrap(
              spacing: 10,
              runSpacing: 4,
              children: [
                _chip(detected ? 'ID ${AppConstants.arucoMarkerId} GÖRÜLÜYOR' : 'İŞARETÇİ YOK',
                    detected ? AppTheme.successGreen : AppTheme.failRed),
                _chip(pose.motionClass.label, AppTheme.primaryTeal),
                _chip('${pose.displacementMeters.toStringAsFixed(2)} m',
                    inBand ? AppTheme.successGreen : AppTheme.textMuted),
                _chip('${pose.fps.toStringAsFixed(0)} FPS',
                    pose.fps >= AppConstants.minCameraFps ? AppTheme.textMuted : AppTheme.accentOrange),
                _chip('Tespit %${(tracker.detectionRate * 100).toStringAsFixed(0)}', AppTheme.textMuted),
                _chip(
                  tracker.isFocusLocked ? 'Odak: Kilitli' : 'Odak: Oto',
                  tracker.isFocusLocked ? AppTheme.accentOrange : AppTheme.primaryTeal,
                ),
                if (detected)
                  _chip('${(pose.metersPerPixel * 1000).toStringAsFixed(2)} mm/px', AppTheme.textMuted),
              ],
            ),
          ),
          if (tracker.lastError != null)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 10),
              child: Text(tracker.lastError!,
                  style: const TextStyle(fontSize: 11, color: AppTheme.failRed)),
            ),
          Padding(
            padding: const EdgeInsets.fromLTRB(6, 0, 6, 6),
            child: Wrap(
              spacing: 4,
              children: [
                TextButton.icon(
                  onPressed: tracker.triggerAutoFocus,
                  icon: const Icon(Icons.center_focus_strong, size: 16),
                  label: const Text('Odakla', style: TextStyle(fontSize: 11)),
                ),
                TextButton.icon(
                  onPressed: tracker.toggleFocusLock,
                  icon: Icon(
                    tracker.isFocusLocked ? Icons.lock_open : Icons.lock_outline,
                    size: 16,
                  ),
                  label: Text(
                    tracker.isFocusLocked ? 'Oto odak' : 'Odağı kilitle',
                    style: const TextStyle(fontSize: 11),
                  ),
                ),
                TextButton.icon(
                  onPressed: detected ? widget.onResetOrigin : null,
                  icon: const Icon(Icons.my_location, size: 16),
                  label: const Text('Başlangıç = burası', style: TextStyle(fontSize: 11)),
                ),
                TextButton.icon(
                  onPressed: detected ? widget.onCalibrateDock : null,
                  icon: Icon(widget.dockCalibrated ? Icons.ev_station : Icons.ev_station_outlined, size: 16),
                  label: Text(widget.dockCalibrated ? 'Dock kayıtlı (yenile)' : 'Dock = burası',
                      style: const TextStyle(fontSize: 11)),
                ),
                TextButton.icon(
                  onPressed: tracker.stop,
                  icon: const Icon(Icons.videocam_off, size: 16, color: AppTheme.failRed),
                  label: const Text('Kamerayı kapat',
                      style: TextStyle(fontSize: 11, color: AppTheme.failRed)),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget _chip(String text, Color color) => Container(
        padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
        decoration: BoxDecoration(
          color: color.withValues(alpha: 0.12),
          borderRadius: BorderRadius.circular(6),
          border: Border.all(color: color.withValues(alpha: 0.5)),
        ),
        child: Text(text, style: TextStyle(fontSize: 10, color: color, fontWeight: FontWeight.w600)),
      );
}

/// Sensör koordinatındaki işaretçi köşelerini (dikey veya yatay) önizlemeye çizer
class _MarkerOverlayPainter extends CustomPainter {
  final VisionPoseEstimate pose;
  final int rotationDegrees;

  _MarkerOverlayPainter({required this.pose, required this.rotationDegrees});

  Offset _map(Offset p, Size canvas) {
    final w = pose.imageSize.width;
    final h = pose.imageSize.height;
    late Offset r;
    late Size rs;
    switch (rotationDegrees) {
      case 90:
        r = Offset(h - p.dy, p.dx);
        rs = Size(h, w);
        break;
      case 270:
        r = Offset(p.dy, w - p.dx);
        rs = Size(h, w);
        break;
      case 180:
        r = Offset(w - p.dx, h - p.dy);
        rs = Size(w, h);
        break;
      default:
        r = p;
        rs = Size(w, h);
    }
    return Offset(r.dx / rs.width * canvas.width, r.dy / rs.height * canvas.height);
  }

  @override
  void paint(Canvas canvas, Size size) {
    if (!pose.isMarkerDetected || pose.markerCornersPx.length != 4) return;
    final pts = pose.markerCornersPx.map((p) => _map(p, size)).toList();
    final paint = Paint()
      ..color = AppTheme.successGreen
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2.5;
    canvas.drawPath(Path()..addPolygon(pts, true), paint);
    // Üst kenar = ileri yön
    canvas.drawLine(pts[0], pts[1], Paint()
      ..color = AppTheme.accentOrange
      ..strokeWidth = 4);
    canvas.drawCircle(_map(pose.pixelCenter, size), 4, Paint()..color = AppTheme.accentOrange);
  }

  @override
  bool shouldRepaint(covariant _MarkerOverlayPainter old) =>
      old.pose != pose || old.rotationDegrees != rotationDegrees;
}
