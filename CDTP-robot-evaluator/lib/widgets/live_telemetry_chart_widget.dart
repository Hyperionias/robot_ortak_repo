import 'package:flutter/material.dart';
import '../core/app_constants.dart';
import '../core/app_theme.dart';

/// Son 30 Saniyelik Canlı Eğim / Telemetri Grafiği
class LiveTelemetryChartWidget extends StatelessWidget {
  final List<double> pitchHistory; // Son 30 veri noktası
  final double height;

  const LiveTelemetryChartWidget({
    super.key,
    required this.pitchHistory,
    this.height = 140,
  });

  @override
  Widget build(BuildContext context) {
    return Container(
      height: height,
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: AppTheme.darkCard,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: Colors.white.withValues(alpha: 0.08)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              const Expanded(
                child: Row(
                  children: [
                    Icon(Icons.show_chart, color: AppTheme.primaryTeal, size: 18),
                    SizedBox(width: 6),
                    Expanded(
                      child: Text(
                        'CANLI EĞİM ZAMAN GRAFİĞİ (SON 30 SN)',
                        style: TextStyle(
                          fontSize: 11,
                          fontWeight: FontWeight.bold,
                          letterSpacing: 0.6,
                          color: AppTheme.textMuted,
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 8),
              Text(
                'Sınır: ±${AppConstants.maxPitchFailDeg.toInt()}°',
                style: const TextStyle(
                  fontSize: 10,
                  color: AppTheme.accentOrange,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ],
          ),
          const SizedBox(height: 8),
          Expanded(
            child: CustomPaint(
              size: Size.infinite,
              painter: _TelemetryChartPainter(
                data: pitchHistory,
                maxLimit: AppConstants.maxPitchFailDeg,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _TelemetryChartPainter extends CustomPainter {
  final List<double> data;
  final double maxLimit;

  _TelemetryChartPainter({required this.data, required this.maxLimit});

  @override
  void paint(Canvas canvas, Size size) {
    final width = size.width;
    final height = size.height;
    final midY = height / 2;

    // Kılavuz Çizgileri
    final gridPaint = Paint()
      ..color = Colors.white.withValues(alpha: 0.05)
      ..strokeWidth = 1;

    // Yatay merkez çizgisi (0°)
    final centerLinePaint = Paint()
      ..color = Colors.white.withValues(alpha: 0.2)
      ..strokeWidth = 1
      ..style = PaintingStyle.stroke;
    canvas.drawLine(Offset(0, midY), Offset(width, midY), centerLinePaint);

    // Eşik Çizgileri (+15° ve -15°)
    final limitPaint = Paint()
      ..color = AppTheme.failRed.withValues(alpha: 0.3)
      ..strokeWidth = 1
      ..style = PaintingStyle.stroke;

    final upperLimitY = midY - (height * 0.45);
    final lowerLimitY = midY + (height * 0.45);
    canvas.drawLine(Offset(0, upperLimitY), Offset(width, upperLimitY), limitPaint);
    canvas.drawLine(Offset(0, lowerLimitY), Offset(width, lowerLimitY), limitPaint);

    // Dikey ızgara çizgileri (5'er saniyelik aralıklar)
    for (int i = 1; i <= 6; i++) {
      final x = width * (i / 6.0);
      canvas.drawLine(Offset(x, 0), Offset(x, height), gridPaint);
    }

    if (data.isEmpty) {
      final textPainter = TextPainter(
        text: const TextSpan(
          text: 'Telemetri akışı bekleniyor...',
          style: TextStyle(color: AppTheme.textMuted, fontSize: 11),
        ),
        textDirection: TextDirection.ltr,
      )..layout();
      textPainter.paint(
        canvas,
        Offset((width - textPainter.width) / 2, (height - textPainter.height) / 2),
      );
      return;
    }

    // Veri Çizgisi Çizimi
    final path = Path();
    final pointCount = data.length;
    final stepX = pointCount > 1 ? width / (pointCount - 1) : width;

    // maxLimit scale faktörü
    final scale = (height * 0.45) / maxLimit;

    for (int i = 0; i < pointCount; i++) {
      final x = i * stepX;
      final val = data[i].clamp(-maxLimit * 1.5, maxLimit * 1.5);
      // Eğim pozitifse yukarı (midY - offset), negatifse aşağı
      final y = midY - (val * scale);

      if (i == 0) {
        path.moveTo(x, y);
      } else {
        path.lineTo(x, y);
      }
    }

    final linePaint = Paint()
      ..color = AppTheme.primaryTeal
      ..strokeWidth = 2
      ..style = PaintingStyle.stroke
      ..strokeJoin = StrokeJoin.round;
    canvas.drawPath(path, linePaint);

    // Son noktayı vurgula
    if (data.isNotEmpty) {
      final lastVal = data.last.clamp(-maxLimit * 1.5, maxLimit * 1.5);
      final lastX = (pointCount - 1) * stepX;
      final lastY = midY - (lastVal * scale);

      final dotPaint = Paint()
        ..color = lastVal.abs() >= maxLimit ? AppTheme.failRed : AppTheme.primaryTeal
        ..style = PaintingStyle.fill;
      canvas.drawCircle(Offset(lastX, lastY), 4, dotPaint);
    }
  }

  @override
  bool shouldRepaint(covariant _TelemetryChartPainter oldDelegate) {
    return oldDelegate.data != data;
  }
}
