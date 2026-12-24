import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../core/app_constants.dart';
import '../core/app_theme.dart';
import '../microservices/vision_tracking_service/vision_tracking_microservice.dart';
import '../services/camera_service.dart';

/// FAZ 3 — Task 3.1, 3.2, 3.3: Canlı Kamera Görüntüleme ve Bilgisayarlı Görü (ArUco) Arayüzü
class CameraViewWidget extends StatelessWidget {
  final VisionPoseEstimate pose;
  final bool isRecording;
  final bool isConnected;
  final double height;

  /// Başlangıç işaretinin yeri (m): canlı robotta 0, uygulama içi simülasyonda 0.15.
  final double startX;
  final VoidCallback? onResetOrigin;

  const CameraViewWidget({
    super.key,
    required this.pose,
    this.isRecording = false,
    this.isConnected = true,
    this.height = 215,
    this.startX = 0.0,
    this.onResetOrigin,
  });

  @override
  Widget build(BuildContext context) {
    final bool inBand = isConnected && pose.isInValidDistanceBand;
    final Color motionColor =
        isConnected ? _colorForMotion(pose.motionClass) : AppTheme.textMuted;

    return Container(
      height: height,
      width: double.infinity,
      decoration: BoxDecoration(
        color: const Color(0xFF090D16),
        borderRadius: BorderRadius.circular(14),
        border: Border.all(
          color: inBand ? AppTheme.successGreen.withValues(alpha: 0.7) : Colors.white12,
          width: inBand ? 1.8 : 1.0,
        ),
        boxShadow: [
          BoxShadow(
            color: Colors.black.withValues(alpha: 0.45),
            blurRadius: 10,
            offset: const Offset(0, 4),
          ),
        ],
      ),
      child: ClipRRect(
        borderRadius: BorderRadius.circular(14),
        child: Stack(
          children: [
            // 1. Kamera Optik Görüntü ve ArUco Kılavuz Çizim Katmanı
            Positioned.fill(
              child: CustomPaint(
                painter: _CameraVisionOverlayPainter(
                  pose: pose,
                  isConnected: isConnected,
                  startWorldX: startX,
                ),
              ),
            ),

            // Robot bağlı değilse ortada net bilgilendirme katmanı
            if (!isConnected)
              Center(
                child: Container(
                  padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
                  decoration: BoxDecoration(
                    color: Colors.black.withValues(alpha: 0.78),
                    borderRadius: BorderRadius.circular(10),
                    border: Border.all(color: Colors.white24),
                  ),
                  child: const Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(Icons.wifi_off, size: 16, color: AppTheme.accentOrange),
                      SizedBox(width: 8),
                      Text(
                        'Robot Bağlantısı Bekleniyor (AprilTag Pasif)',
                        style: TextStyle(
                          color: Colors.white70,
                          fontSize: 11,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ],
                  ),
                ),
              ),

            // 2. Üst Satır: Sol (FPS & REC) + Sağ (CV Hareket Sınıflandırma Rozeti)
            Positioned(
              top: 8,
              left: 8,
              right: 8,
              child: Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  Flexible(
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Flexible(
                          child: Container(
                            padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
                            decoration: BoxDecoration(
                              color: Colors.black.withValues(alpha: 0.75),
                              borderRadius: BorderRadius.circular(6),
                              border: Border.all(color: Colors.white12),
                            ),
                            child: Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                Icon(
                                  Icons.videocam,
                                  size: 13,
                                  color: !isConnected
                                      ? AppTheme.textMuted
                                      : (pose.fps >= AppConstants.minCameraFps
                                          ? AppTheme.successGreen
                                          : AppTheme.failRed),
                                ),
                                const SizedBox(width: 5),
                                Flexible(
                                  child: Text(
                                    isConnected
                                        ? '${pose.fps.toStringAsFixed(0)} FPS • ${pose.source.label}'
                                        : 'KAMERA HAZIR',
                                    style: TextStyle(
                                      color: isConnected
                                          ? AppTheme.successGreen
                                          : AppTheme.textMuted,
                                      fontSize: 10,
                                      fontWeight: FontWeight.bold,
                                    ),
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                  ),
                                ),
                              ],
                            ),
                          ),
                        ),
                        if (isRecording) ...[
                          const SizedBox(width: 6),
                          Container(
                            padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 4),
                            decoration: BoxDecoration(
                              color: AppTheme.failRed.withValues(alpha: 0.85),
                              borderRadius: BorderRadius.circular(6),
                            ),
                            child: const Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                Icon(Icons.fiber_manual_record, size: 10, color: Colors.white),
                                SizedBox(width: 4),
                                Text(
                                  'REC',
                                  style: TextStyle(
                                    color: Colors.white,
                                    fontSize: 9,
                                    fontWeight: FontWeight.bold,
                                  ),
                                ),
                              ],
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                  const SizedBox(width: 6),
                  Flexible(
                    child: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
                      decoration: BoxDecoration(
                        color: motionColor.withValues(alpha: 0.9),
                        borderRadius: BorderRadius.circular(6),
                      ),
                      child: Text(
                        isConnected ? 'CV: ${pose.motionClass.label}' : 'CV: BAĞLANTI YOK',
                        style: const TextStyle(
                          color: Colors.black,
                          fontSize: 10,
                          fontWeight: FontWeight.bold,
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                  ),
                ],
              ),
            ),

            // 4. Alt Bilgi Çubuğu: ArUco ID, Piksel Merkezi (x, y) ve Ölçülen Mesafe (Taşmasız)
            Positioned(
              bottom: 8,
              left: 8,
              right: 8,
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
                decoration: BoxDecoration(
                  color: Colors.black.withValues(alpha: 0.78),
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(color: Colors.white10),
                ),
                child: Row(
                  children: [
                    Expanded(
                      flex: 5,
                      child: Row(
                        children: [
                          const Icon(
                            Icons.qr_code_scanner,
                            size: 13,
                            color: AppTheme.primaryTeal,
                          ),
                          const SizedBox(width: 4),
                          Expanded(
                            child: Text(
                              isConnected && pose.isMarkerDetected
                                  ? 'AprilTag #${pose.markerId} (${pose.pixelCenter.dx.toInt()},${pose.pixelCenter.dy.toInt()}px)'
                                  : 'AprilTag #-- (Bekleniyor)',
                              style: const TextStyle(
                                color: Colors.white70,
                                fontSize: 10,
                                fontFamily: 'monospace',
                              ),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                            ),
                          ),
                        ],
                      ),
                    ),
                    const SizedBox(width: 6),
                    Expanded(
                      flex: 6,
                      child: Row(
                        mainAxisAlignment: MainAxisAlignment.end,
                        children: [
                          Flexible(
                            child: Text(
                              isConnected
                                  ? 'Mesafe: ${pose.displacementMeters.toStringAsFixed(2)}m ${inBand ? "(OK)" : "(0.8-1.2m)"}'
                                  : 'Mesafe: -- m (0.8-1.2m)',
                              style: TextStyle(
                                color: !isConnected
                                    ? Colors.white54
                                    : (inBand
                                        ? AppTheme.successGreen
                                        : AppTheme.accentOrange),
                                fontSize: 10,
                                fontWeight: FontWeight.bold,
                              ),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                            ),
                          ),
                          if (onResetOrigin != null) ...[
                            const SizedBox(width: 5),
                            InkWell(
                              onTap: onResetOrigin,
                              child: const Icon(
                                Icons.my_location,
                                size: 14,
                                color: AppTheme.primaryTeal,
                              ),
                            ),
                          ],
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Color _colorForMotion(MotionClassification motion) {
    switch (motion) {
      case MotionClassification.staticBalance:
        return AppTheme.successGreen;
      case MotionClassification.movingForward:
      case MotionClassification.movingBackward:
        return AppTheme.primaryTeal;
      case MotionClassification.turningLeft:
      case MotionClassification.turningRight:
        return const Color(0xFF38BDF8);
      case MotionClassification.recovering:
        return AppTheme.accentOrange;
      case MotionClassification.lost:
        return AppTheme.failRed;
    }
  }
}

class _CameraVisionOverlayPainter extends CustomPainter {
  final VisionPoseEstimate pose;
  final bool isConnected;
  final double startWorldX;

  _CameraVisionOverlayPainter({
    required this.pose,
    this.isConnected = true,
    this.startWorldX = 0.0,
  });

  @override
  void paint(Canvas canvas, Size size) {
    final double originX = 56.0;
    final double centerY = size.height * 0.50;
    final double usableW = size.width - 96.0;
    final double pxPerMeter = usableW / 2.0;

    // 1. Kamera Kalibrasyon Izgarası
    final gridPaint = Paint()
      ..color = Colors.white.withValues(alpha: 0.05)
      ..strokeWidth = 1.0;

    for (double m = 0.0; m <= 2.0; m += 0.2) {
      final x = originX + m * pxPerMeter;
      canvas.drawLine(Offset(x, 16), Offset(x, size.height - 28), gridPaint);
    }
    for (double y = 30; y < size.height - 30; y += 30) {
      canvas.drawLine(Offset(16, y), Offset(size.width - 16, y), gridPaint);
    }

    // Optik Merkez Eksen Kılavuz Çizgisi
    final guidePaint = Paint()
      ..color = AppTheme.primaryTeal.withValues(alpha: 0.25)
      ..strokeWidth = 1.2;
    canvas.drawLine(Offset(originX, centerY), Offset(size.width - 24, centerY), guidePaint);

    // 2. Şarj İstasyonu (Dock) 30 cm / 90° Koni Kılavuzu (Görev 3)
    final dockRadiusPx = 0.30 * pxPerMeter;
    final conePath = Path()
      ..moveTo(originX, centerY)
      ..lineTo(originX + dockRadiusPx, centerY - dockRadiusPx * 0.75)
      ..arcToPoint(
        Offset(originX + dockRadiusPx, centerY + dockRadiusPx * 0.75),
        radius: Radius.circular(dockRadiusPx),
      )
      ..close();
    canvas.drawPath(
      conePath,
      Paint()..color = const Color(0xFFFBBF24).withValues(alpha: 0.10),
    );

    // 3. Şartname 0.8m - 1.2m Mesafe Kabul Bandı Kılavuz Çizgileri (Task 3.1)
    final x08 = originX + (AppConstants.distanceMinMeters * pxPerMeter);
    final x12 = originX + (AppConstants.distanceMaxMeters * pxPerMeter);
    final bandRect = Rect.fromLTRB(x08, 28, x12, size.height - 36);

    canvas.drawRect(
      bandRect,
      Paint()..color = AppTheme.successGreen.withValues(alpha: 0.10),
    );
    canvas.drawRect(
      bandRect,
      Paint()
        ..color = AppTheme.successGreen.withValues(alpha: 0.65)
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.5,
    );

    _drawLabel(canvas, '0.8m', Offset(x08 - 12, 32), AppTheme.successGreen);
    _drawLabel(canvas, '1.2m', Offset(x12 - 12, 32), AppTheme.successGreen);

    // 4. Başlangıç Referans Noktası (0.0m Origin Crosshair)
    final startX = originX + (startWorldX * pxPerMeter);
    canvas.drawCircle(
      Offset(startX, centerY),
      4,
      Paint()..color = Colors.white54,
    );

    // 5. Tespit Edilen ArUco Marker (ID: 42) ve Poz Vektörü Çizimi (Yalnızca bağlıysa)
    if (isConnected && pose.isMarkerDetected) {
      final rx = (originX + (pose.worldX * pxPerMeter)).clamp(24.0, size.width - 24.0);
      final ry = (centerY + (pose.worldY * pxPerMeter)).clamp(36.0, size.height - 42.0);

      final vectorPaint = Paint()
        ..color = AppTheme.accentOrange.withValues(alpha: 0.8)
        ..strokeWidth = 1.8;
      canvas.drawLine(Offset(startX, centerY), Offset(rx, ry), vectorPaint);

      canvas.save();
      canvas.translate(rx, ry);
      canvas.rotate(pose.headingDeg * math.pi / 180.0);

      const boxSize = 26.0;
      final markerRect = Rect.fromCenter(center: Offset.zero, width: boxSize, height: boxSize);
      canvas.drawRect(markerRect, Paint()..color = Colors.white);
      canvas.drawRect(
        markerRect.deflate(3),
        Paint()..color = Colors.black,
      );
      canvas.drawRect(
        Rect.fromCenter(center: Offset.zero, width: 8, height: 8),
        Paint()..color = Colors.white,
      );

      canvas.drawRect(
        markerRect.inflate(4),
        Paint()
          ..color = AppTheme.successGreen
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2.0,
      );

      canvas.drawLine(
        Offset.zero,
        const Offset(24, 0),
        Paint()
          ..color = AppTheme.failRed
          ..strokeWidth = 2.2,
      );
      canvas.drawLine(
        Offset.zero,
        const Offset(0, -18),
        Paint()
          ..color = AppTheme.successGreen
          ..strokeWidth = 2.2,
      );
      canvas.restore();

      canvas.drawCircle(Offset(rx, ry), 2.5, Paint()..color = AppTheme.accentOrange);
    }
  }

  void _drawLabel(Canvas canvas, String text, Offset offset, Color color) {
    final tp = TextPainter(
      text: TextSpan(
        text: text,
        style: TextStyle(
          color: color,
          fontSize: 9,
          fontWeight: FontWeight.bold,
          fontFamily: 'monospace',
        ),
      ),
      textDirection: TextDirection.ltr,
    )..layout();
    tp.paint(canvas, offset);
  }

  @override
  bool shouldRepaint(covariant _CameraVisionOverlayPainter oldDelegate) => true;
}
