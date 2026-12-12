import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../core/app_constants.dart';
import '../core/app_theme.dart';

/// Eğim Açısı (Pitch) Radyal Gösterge & Yapay Ufuk Bileşeni
class PitchGaugeWidget extends StatelessWidget {
  final double pitchDeg;
  final double size;
  final bool isConnected;

  const PitchGaugeWidget({
    super.key,
    required this.pitchDeg,
    this.size = 180,
    this.isConnected = true,
  });

  bool get isCritical => isConnected && pitchDeg.abs() >= AppConstants.maxPitchFailDeg;

  @override
  Widget build(BuildContext context) {
    final Color statusColor = !isConnected
        ? AppTheme.textMuted
        : (isCritical ? AppTheme.failRed : AppTheme.successGreen);

    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        SizedBox(
          width: size,
          height: size,
          child: CustomPaint(
            painter: _PitchGaugePainter(
              pitchDeg: isConnected ? pitchDeg : 0.0,
              isCritical: isCritical,
              isConnected: isConnected,
            ),
            child: Center(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Text(
                    isConnected
                        ? '${pitchDeg >= 0 ? "+" : ""}${pitchDeg.toStringAsFixed(1)}°'
                        : '--°',
                    style: TextStyle(
                      fontSize: size * 0.16,
                      fontWeight: FontWeight.bold,
                      color: !isConnected
                          ? AppTheme.textMuted
                          : (isCritical ? AppTheme.failRed : AppTheme.primaryTeal),
                    ),
                  ),
                  Text(
                    'EĞİM (PITCH)',
                    style: TextStyle(
                      fontSize: size * 0.07,
                      color: AppTheme.textMuted,
                      letterSpacing: 1.0,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
        const SizedBox(height: 6),
        Container(
          width: double.infinity,
          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
          decoration: BoxDecoration(
            color: statusColor.withValues(alpha: 0.15),
            borderRadius: BorderRadius.circular(12),
            border: Border.all(
              color: statusColor,
              width: 1,
            ),
          ),
          child: Text(
            !isConnected
                ? 'BAĞLANTI BEKLENİYOR'
                : (isCritical
                    ? 'UYARI: DEVRİLME SINIRI AŞILDI (±15°)'
                    : 'DENGE ALANINDA (TOLERANS İÇİ)'),
            textAlign: TextAlign.center,
            style: TextStyle(
              color: statusColor,
              fontSize: 10,
              fontWeight: FontWeight.w600,
            ),
          ),
        ),
      ],
    );
  }
}

class _PitchGaugePainter extends CustomPainter {
  final double pitchDeg;
  final bool isCritical;
  final bool isConnected;

  _PitchGaugePainter({
    required this.pitchDeg,
    required this.isCritical,
    this.isConnected = true,
  });

  @override
  void paint(Canvas canvas, Size size) {
    final center = Offset(size.width / 2, size.height / 2);
    final radius = size.width / 2 - 12;

    // Arka plan dairesi
    final bgPaint = Paint()
      ..color = AppTheme.darkCard
      ..style = PaintingStyle.fill;
    canvas.drawCircle(center, radius, bgPaint);

    // Dış çember
    final borderPaint = Paint()
      ..color = Colors.white.withValues(alpha: 0.1)
      ..strokeWidth = 3;
    canvas.drawCircle(center, radius, borderPaint);

    // Güvenli Bölge Yayı (±15°)
    final safeZonePaint = Paint()
      ..color = AppTheme.successGreen.withValues(alpha: isConnected ? 0.3 : 0.1)
      ..strokeWidth = 6
      ..strokeCap = StrokeCap.round;

    const startAngle = -math.pi / 2 - (15 * math.pi / 180);
    const sweepAngle = 30 * math.pi / 180;
    canvas.drawArc(
      Rect.fromCircle(center: center, radius: radius - 4),
      startAngle,
      sweepAngle,
      false,
      safeZonePaint,
    );

    final activeColor = !isConnected
        ? AppTheme.textMuted
        : (isCritical ? AppTheme.failRed : AppTheme.primaryTeal);

    // Eğim ibresi / açı çizgisi
    final angleRad = (pitchDeg - 90) * math.pi / 180;
    final needlePaint = Paint()
      ..color = activeColor
      ..strokeWidth = 4
      ..strokeCap = StrokeCap.round;

    final needleLength = radius - 16;
    final endPoint = Offset(
      center.dx + needleLength * math.cos(angleRad),
      center.dy + needleLength * math.sin(angleRad),
    );
    canvas.drawLine(center, endPoint, needlePaint);

    // Merkez noktası
    final centerDotPaint = Paint()
      ..color = activeColor
      ..style = PaintingStyle.fill;
    canvas.drawCircle(center, 5, centerDotPaint);
  }

  @override
  bool shouldRepaint(covariant _PitchGaugePainter oldDelegate) {
    return oldDelegate.pitchDeg != pitchDeg ||
        oldDelegate.isCritical != isCritical ||
        oldDelegate.isConnected != isConnected;
  }
}
