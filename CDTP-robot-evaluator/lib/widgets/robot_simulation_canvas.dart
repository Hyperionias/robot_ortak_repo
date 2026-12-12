import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../core/app_constants.dart';
import '../models/robot_state.dart';
import '../services/robot_simulation_engine.dart';

/// Simülasyon Görünüm Modları
enum SimulationViewMode {
  topDown, // Kuş Bakışı (Top-down 2D Arena)
  isometric3D, // İzometrik / Sözde 3B (3D Görünüm)
  sideProfile, // Yandan Profil (2D Ters Sarkaç Eğim Görünümü)
}

/// İki Tekerlekli Denge Robotu Çoklu Perspektif Simülasyon Çizim Bileşeni
class RobotSimulationCanvas extends StatefulWidget {
  final RobotSimulationEngine engine;
  final double height;
  final SimulationViewMode initialViewMode;

  const RobotSimulationCanvas({
    super.key,
    required this.engine,
    this.height = 360,
    this.initialViewMode = SimulationViewMode.topDown,
  });

  @override
  State<RobotSimulationCanvas> createState() => _RobotSimulationCanvasState();
}

class _RobotSimulationCanvasState extends State<RobotSimulationCanvas> {
  late SimulationViewMode _currentView;

  @override
  void initState() {
    super.initState();
    _currentView = widget.initialViewMode;
  }

  @override
  Widget build(BuildContext context) {
    return Container(
      height: widget.height,
      width: double.infinity,
      decoration: BoxDecoration(
        color: const Color(0xFF0F172A),
        borderRadius: BorderRadius.circular(16),
        border: Border.all(color: Colors.white12),
        boxShadow: [
          BoxShadow(
            color: Colors.black.withValues(alpha: 0.5),
            blurRadius: 12,
            offset: const Offset(0, 4),
          ),
        ],
      ),
      child: Stack(
        children: [
          // Ana Çizim Katmanı
          Positioned.fill(
            child: ClipRRect(
              borderRadius: BorderRadius.circular(16),
              child: CustomPaint(
                painter: _MultiViewSimulationPainter(
                  engine: widget.engine,
                  viewMode: _currentView,
                ),
                size: Size.infinite,
              ),
            ),
          ),

          // Üst Perspektif Değiştirme Butonları (Kuş Bakışı / 3D / Yandan)
          Positioned(
            bottom: 12,
            right: 12,
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 2),
              decoration: BoxDecoration(
                color: const Color(0xFF1E293B).withValues(alpha: 0.85),
                borderRadius: BorderRadius.circular(8),
                border: Border.all(color: Colors.white24),
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  _viewButton(
                    icon: Icons.map,
                    label: 'Kuş Bakışı',
                    mode: SimulationViewMode.topDown,
                  ),
                  const SizedBox(width: 4),
                  _viewButton(
                    icon: Icons.view_in_ar,
                    label: '3D İzometrik',
                    mode: SimulationViewMode.isometric3D,
                  ),
                  const SizedBox(width: 4),
                  _viewButton(
                    icon: Icons.view_sidebar,
                    label: 'Yandan (Eğim)',
                    mode: SimulationViewMode.sideProfile,
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _viewButton({
    required IconData icon,
    required String label,
    required SimulationViewMode mode,
  }) {
    final bool isSelected = _currentView == mode;
    return InkWell(
      onTap: () {
        setState(() {
          _currentView = mode;
        });
      },
      borderRadius: BorderRadius.circular(6),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
        decoration: BoxDecoration(
          color: isSelected ? const Color(0xFF38BDF8) : Colors.transparent,
          borderRadius: BorderRadius.circular(6),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(
              icon,
              size: 14,
              color: isSelected ? Colors.black87 : Colors.white70,
            ),
            const SizedBox(width: 4),
            Text(
              label,
              style: TextStyle(
                color: isSelected ? Colors.black87 : Colors.white70,
                fontSize: 11,
                fontWeight: isSelected ? FontWeight.bold : FontWeight.normal,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _MultiViewSimulationPainter extends CustomPainter {
  final RobotSimulationEngine engine;
  final SimulationViewMode viewMode;

  _MultiViewSimulationPainter({
    required this.engine,
    required this.viewMode,
  });

  @override
  void paint(Canvas canvas, Size size) {
    switch (viewMode) {
      case SimulationViewMode.topDown:
        _paintTopDownView(canvas, size);
        break;
      case SimulationViewMode.isometric3D:
        _paintIsometric3DView(canvas, size);
        break;
      case SimulationViewMode.sideProfile:
        _paintSideProfileView(canvas, size);
        break;
    }
    _drawHudOverlay(canvas, size);
  }

  // ==========================================================
  // 1. KUŞ BAKIŞI ARENA PERSPEKTİFİ (Top-down Planar Arena)
  // ==========================================================
  void _paintTopDownView(Canvas canvas, Size size) {
    // Parkur boyutları: X [0.0m - 2.5m], Y [-1.0m - +1.0m]
    final double originX = 60.0;
    final double originY = size.height * 0.50; // Y ekseni ortada (0.0 m)
    final double trackWidth = size.width - 90.0;
    final double pixelsPerMeter = trackWidth / 2.3;

    // 1. Zemin ve Izgara
    final bgPaint = Paint()..color = const Color(0xFF0B132B);
    canvas.drawRect(Rect.fromLTWH(0, 0, size.width, size.height), bgPaint);

    // Oda Duvar Sınırları: X [0.05m - 2.20m], Y [-0.75m - +0.75m]
    final double wallLeft = originX + (0.05 * pixelsPerMeter);
    final double wallRight = originX + (2.20 * pixelsPerMeter);
    final double wallTop = originY - (0.75 * pixelsPerMeter);
    final double wallBottom = originY + (0.75 * pixelsPerMeter);

    final roomRect = Rect.fromLTRB(wallLeft, wallTop, wallRight, wallBottom);

    // Oda İçi Zemin
    final roomFillPaint = Paint()..color = const Color(0xFF1E293B);
    canvas.drawRect(roomRect, roomFillPaint);

    // Parkur Izgarası (Her 0.25m)
    final gridPaint = Paint()
      ..color = Colors.white.withValues(alpha: 0.05)
      ..strokeWidth = 1.0;
    for (double x = 0.25; x <= 2.0; x += 0.25) {
      final px = originX + (x * pixelsPerMeter);
      canvas.drawLine(
        Offset(px, roomRect.top),
        Offset(px, roomRect.bottom),
        gridPaint,
      );
    }
    for (double y = -0.50; y <= 0.50; y += 0.25) {
      final py = originY + (y * pixelsPerMeter);
      canvas.drawLine(
        Offset(roomRect.left, py),
        Offset(roomRect.right, py),
        gridPaint,
      );
    }

    // Orta Eksen Çizgisi (Kesik çizgili)
    final centerLinePaint = Paint()
      ..color = const Color(0xFF38BDF8).withValues(alpha: 0.3)
      ..strokeWidth = 1.5;
    for (double x = roomRect.left; x < roomRect.right; x += 12) {
      canvas.drawLine(Offset(x, originY), Offset(x + 6, originY), centerLinePaint);
    }

    // Oda Duvarları (Kalın Güvenlik Duvarı & Çizgili Vurgu)
    final wallBorderPaint = Paint()
      ..color = const Color(0xFF64748B)
      ..strokeWidth = 5.0
      ..style = PaintingStyle.stroke;
    canvas.drawRect(roomRect, wallBorderPaint);

    final wallOuterGlow = Paint()
      ..color = const Color(0xFF38BDF8).withValues(alpha: 0.2)
      ..strokeWidth = 1.5
      ..style = PaintingStyle.stroke;
    canvas.drawRect(roomRect.inflate(3), wallOuterGlow);

    _drawText(
      canvas,
      'ODA SINIRI (DURMA BÖLGESİ)',
      Offset(roomRect.center.dx, roomRect.bottom - 16),
      color: Colors.white24,
      fontSize: 10,
      isCenter: true,
      bold: true,
    );

    // 2. Şartname 0.8m - 1.2m Hedef Başarı Bölgesi
    final double zoneStart = originX + (AppConstants.distanceMinMeters * pixelsPerMeter);
    final double zoneEnd = originX + (AppConstants.distanceMaxMeters * pixelsPerMeter);
    final zoneRect = Rect.fromLTWH(
      zoneStart,
      roomRect.top + 4,
      zoneEnd - zoneStart,
      roomRect.height - 8,
    );
    final zonePaint = Paint()
      ..color = const Color(0xFF10B981).withValues(alpha: 0.12)
      ..style = PaintingStyle.fill;
    canvas.drawRect(zoneRect, zonePaint);

    final zoneBorderPaint = Paint()
      ..color = const Color(0xFF10B981).withValues(alpha: 0.6)
      ..strokeWidth = 1.5
      ..style = PaintingStyle.stroke;
    canvas.drawRect(zoneRect, zoneBorderPaint);

    _drawText(
      canvas,
      '0.8m - 1.2m HEDEF BÖLGE (GEÇTİ)',
      Offset((zoneStart + zoneEnd) / 2, roomRect.top + 8),
      color: const Color(0xFF10B981),
      fontSize: 10,
      isCenter: true,
      bold: true,
    );

    // 3. Şarj İstasyonu (Dock) Alanı
    final dockRect = Rect.fromLTWH(
      originX - 25,
      originY - 35,
      25,
      70,
    );
    final dockPaint = Paint()..color = const Color(0xFF334155);
    canvas.drawRRect(
      RRect.fromRectAndRadius(dockRect, const Radius.circular(6)),
      dockPaint,
    );

    final pinPaint = Paint()
      ..color = engine.isCharging ? const Color(0xFFFBBF24) : Colors.white24
      ..strokeWidth = 3;
    canvas.drawLine(Offset(originX, originY - 15), Offset(originX + 4, originY - 15), pinPaint);
    canvas.drawLine(Offset(originX, originY + 15), Offset(originX + 4, originY + 15), pinPaint);

    _drawText(
      canvas,
      'DOCK',
      Offset(originX - 12, originY - 6),
      color: Colors.white70,
      fontSize: 9,
      isCenter: true,
    );

    // Cetvel Etiketleri
    for (double m = 0.0; m <= 2.0; m += 0.5) {
      final px = originX + (m * pixelsPerMeter);
      _drawText(
        canvas,
        '${m.toStringAsFixed(1)}m',
        Offset(px, roomRect.bottom + 4),
        color: Colors.white54,
        fontSize: 9,
        isCenter: true,
      );
    }

    // 4. Kuş Bakışı Robot Çizimi (Gövde + İki Tekerlek + ArUco + Yön Oku)
    final double rx = originX + (engine.positionX * pixelsPerMeter);
    final double ry = originY + (engine.positionY * pixelsPerMeter);
    final double yawRad = (engine.yaw * math.pi) / 180.0;

    canvas.save();
    canvas.translate(rx, ry);
    canvas.rotate(yawRad);

    // İki Tekerlek (Sağ ve Sol Palet / Teker)
    const double wheelW = 28.0;
    const double wheelH = 9.0;
    const double trackHalf = 22.0;
    final wheelPaint = Paint()..color = const Color(0xFF0F172A);
    final rimPaint = Paint()
      ..color = const Color(0xFF06B6D4)
      ..strokeWidth = 1.5
      ..style = PaintingStyle.stroke;

    // Sol Tekerlek
    final leftWheel = RRect.fromRectAndRadius(
      const Rect.fromLTWH(-wheelW / 2, -trackHalf - wheelH / 2, wheelW, wheelH),
      const Radius.circular(2),
    );
    canvas.drawRRect(leftWheel, wheelPaint);
    canvas.drawRRect(leftWheel, rimPaint);

    // Sağ Tekerlek
    final rightWheel = RRect.fromRectAndRadius(
      const Rect.fromLTWH(-wheelW / 2, trackHalf - wheelH / 2, wheelW, wheelH),
      const Radius.circular(2),
    );
    canvas.drawRRect(rightWheel, wheelPaint);
    canvas.drawRRect(rightWheel, rimPaint);

    // Tekerlek Mili / Aksı
    final axlePaint = Paint()
      ..color = Colors.white54
      ..strokeWidth = 2;
    canvas.drawLine(
      const Offset(0, -trackHalf),
      const Offset(0, trackHalf),
      axlePaint,
    );

    // Robot Gövdesi
    final bodyPaint = Paint()
      ..color = engine.robotState == RobotState.fallen
          ? Colors.redAccent
          : const Color(0xFF0284C7);
    final bodyRect = RRect.fromRectAndRadius(
      const Rect.fromLTWH(-16, -18, 32, 36),
      const Radius.circular(5),
    );
    canvas.drawRRect(bodyRect, bodyPaint);

    // ArUco Marker (Üstten görünüm)
    final arucoBg = Paint()..color = Colors.white;
    canvas.drawRect(const Rect.fromLTWH(-7, -7, 14, 14), arucoBg);
    final arucoBlack = Paint()..color = Colors.black;
    canvas.drawRect(const Rect.fromLTWH(-5, -5, 10, 10), arucoBlack);
    final arucoCenter = Paint()..color = Colors.white;
    canvas.drawRect(const Rect.fromLTWH(-2, -2, 4, 4), arucoCenter);

    // İlaç Kutusu (Turuncu Kutu - Üstten)
    final boxPaint = Paint()..color = const Color(0xFFF97316);
    canvas.drawRRect(
      RRect.fromRectAndRadius(
        const Rect.fromLTWH(-8, -6, 16, 12),
        const Radius.circular(2),
      ),
      boxPaint,
    );
    _drawText(
      canvas,
      'RX',
      const Offset(0, -4),
      color: Colors.white,
      fontSize: 7,
      isCenter: true,
      bold: true,
    );

    // Ön Yönelim Oku (Heading Indicator)
    final arrowPaint = Paint()
      ..color = const Color(0xFFFBBF24)
      ..strokeWidth = 2.5
      ..strokeCap = StrokeCap.round;
    canvas.drawLine(const Offset(16, 0), const Offset(28, 0), arrowPaint);
    final arrowHead = Path()
      ..moveTo(34, 0)
      ..lineTo(26, -5)
      ..lineTo(26, 5)
      ..close();
    canvas.drawPath(arrowHead, Paint()..color = const Color(0xFFFBBF24));

    canvas.restore();

    // Robot Etiketi (X, Y)
    _drawText(
      canvas,
      'X: ${engine.positionX.toStringAsFixed(2)}m, Y: ${engine.positionY.toStringAsFixed(2)}m',
      Offset(rx, ry + 36),
      color: const Color(0xFF38BDF8),
      fontSize: 10,
      isCenter: true,
      bold: true,
    );
  }

  // ==========================================================
  // 2. 3D İZOMETRİK PERSPEKTİF (Isometric 3D View)
  // ==========================================================
  void _paintIsometric3DView(Canvas canvas, Size size) {
    final double originScreenX = size.width * 0.35;
    final double originScreenY = size.height * 0.45;
    const double pixelsPerMeter = 110.0;

    // İzometrik Dönüşüm Fonksiyonu: (x, y, z) -> (screenX, screenY)
    // x: ileri parkur mesafesi (+x sağ-aşağı gider)
    // y: yanal mesafe (+y sol-aşağı gider)
    // z: yükseklik (+z yukarı gider)
    Offset toIso(double x, double y, double z) {
      final double sx = originScreenX + (x - y) * pixelsPerMeter * 0.866;
      final double sy = originScreenY + (x + y) * pixelsPerMeter * 0.5 - (z * pixelsPerMeter);
      return Offset(sx, sy);
    }

    // 1. Zemin Izgarası (3B Düzlem)
    final gridLinePaint = Paint()
      ..color = Colors.white.withValues(alpha: 0.08)
      ..strokeWidth = 1.0;

    for (double x = 0.0; x <= 2.2; x += 0.25) {
      canvas.drawLine(toIso(x, -0.8, 0), toIso(x, 0.8, 0), gridLinePaint);
    }
    for (double y = -0.8; y <= 0.8; y += 0.25) {
      canvas.drawLine(toIso(0, y, 0), toIso(2.2, y, 0), gridLinePaint);
    }

    // 2. 3D Hedef Başarı Bölgesi (0.8m - 1.2m Yeşil Poligon)
    final zonePath = Path()
      ..moveTo(toIso(0.8, -0.8, 0).dx, toIso(0.8, -0.8, 0).dy)
      ..lineTo(toIso(1.2, -0.8, 0).dx, toIso(1.2, -0.8, 0).dy)
      ..lineTo(toIso(1.2, 0.8, 0).dx, toIso(1.2, 0.8, 0).dy)
      ..lineTo(toIso(0.8, 0.8, 0).dx, toIso(0.8, 0.8, 0).dy)
      ..close();

    canvas.drawPath(
      zonePath,
      Paint()..color = const Color(0xFF10B981).withValues(alpha: 0.18),
    );
    canvas.drawPath(
      zonePath,
      Paint()
        ..color = const Color(0xFF10B981).withValues(alpha: 0.8)
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.5,
    );

    // 3. Şarj İstasyonu (3D Dock Kutusu)
    final dockCorner1 = toIso(0.0, -0.25, 0);
    final dockCorner2 = toIso(-0.25, -0.25, 0);
    final dockCorner3 = toIso(-0.25, 0.25, 0);
    final dockCorner4 = toIso(0.0, 0.25, 0);

    final dockBase = Path()
      ..moveTo(dockCorner1.dx, dockCorner1.dy)
      ..lineTo(dockCorner2.dx, dockCorner2.dy)
      ..lineTo(dockCorner3.dx, dockCorner3.dy)
      ..lineTo(dockCorner4.dx, dockCorner4.dy)
      ..close();
    canvas.drawPath(dockBase, Paint()..color = const Color(0xFF334155));

    // 4. 3D Robot Çizimi (Robot Konumu, Yönü ve Eğim Açısı)
    final double rx = engine.positionX;
    final double ry = engine.positionY;
    final double yawRad = (engine.yaw * math.pi) / 180.0;
    final double pitchRad = (engine.pitch * math.pi) / 180.0;

    final Offset baseIso = toIso(rx, ry, 0.05);

    // Tekerlek İzi / İki Tekerlek
    final double wheelDist = 0.16;
    final Offset leftWheel = toIso(
      rx - math.sin(yawRad) * wheelDist,
      ry + math.cos(yawRad) * wheelDist,
      0.05,
    );
    final Offset rightWheel = toIso(
      rx + math.sin(yawRad) * wheelDist,
      ry - math.cos(yawRad) * wheelDist,
      0.05,
    );

    final wheelP = Paint()..color = const Color(0xFF0F172A);
    final wheelBorder = Paint()
      ..color = const Color(0xFF06B6D4)
      ..strokeWidth = 2
      ..style = PaintingStyle.stroke;
    canvas.drawCircle(leftWheel, 8, wheelP);
    canvas.drawCircle(leftWheel, 8, wheelBorder);
    canvas.drawCircle(rightWheel, 8, wheelP);
    canvas.drawCircle(rightWheel, 8, wheelBorder);
    canvas.drawLine(leftWheel, rightWheel, Paint()..color = Colors.white70..strokeWidth = 2);

    // Robot Gövdesi (Ters Sarkaç Direği ve Üst Şasi)
    final double bodyHeight = 0.35;
    // Pitch eğimi ile gövde tepesinin kayması
    final double leanX = math.sin(pitchRad) * math.cos(yawRad) * bodyHeight;
    final double leanY = math.sin(pitchRad) * math.sin(yawRad) * bodyHeight;
    final double topZ = 0.05 + math.cos(pitchRad) * bodyHeight;

    final Offset topIso = toIso(rx + leanX, ry + leanY, topZ);

    // Gövde Direği
    final mastPaint = Paint()
      ..color = engine.robotState == RobotState.fallen
          ? Colors.redAccent
          : const Color(0xFF0284C7)
      ..strokeWidth = 8
      ..strokeCap = StrokeCap.round;
    canvas.drawLine(baseIso, topIso, mastPaint);

    // Üst Platform / İlaç Kutusu (3D Kutu)
    final boxCenter = topIso;
    final boxPaint = Paint()..color = const Color(0xFFF97316);
    canvas.drawRRect(
      RRect.fromRectAndRadius(
        Rect.fromCenter(center: boxCenter, width: 22, height: 16),
        const Radius.circular(3),
      ),
      boxPaint,
    );
    _drawText(
      canvas,
      'RX',
      Offset(boxCenter.dx, boxCenter.dy - 5),
      color: Colors.white,
      fontSize: 8,
      isCenter: true,
      bold: true,
    );

    // Yön Oku (3B İleri Vektör)
    final Offset frontIso = toIso(
      rx + math.cos(yawRad) * 0.25,
      ry + math.sin(yawRad) * 0.25,
      0.05,
    );
    canvas.drawLine(
      baseIso,
      frontIso,
      Paint()
        ..color = const Color(0xFFFBBF24)
        ..strokeWidth = 2.5
        ..strokeCap = StrokeCap.round,
    );
  }

  // ==========================================================
  // 3. YANDAN PROFİL PERSPEKTİFİ (Eğim ve Denge Ters Sarkaç)
  // ==========================================================
  void _paintSideProfileView(Canvas canvas, Size size) {
    final double groundY = size.height * 0.75;
    final double trackWidth = size.width;
    const double maxTrackMeters = 2.2;
    final double pixelsPerMeter = (trackWidth - 80) / maxTrackMeters;
    final double originX = 50.0;

    // Zemin
    final groundPaint = Paint()..color = const Color(0xFF1E293B);
    canvas.drawRect(Rect.fromLTRB(0, groundY, size.width, size.height), groundPaint);

    final groundLinePaint = Paint()
      ..color = const Color(0xFF38BDF8).withValues(alpha: 0.4)
      ..strokeWidth = 2.5;
    canvas.drawLine(Offset(0, groundY), Offset(size.width, groundY), groundLinePaint);

    // Hedef Bölge
    final double zoneStart = originX + (AppConstants.distanceMinMeters * pixelsPerMeter);
    final double zoneEnd = originX + (AppConstants.distanceMaxMeters * pixelsPerMeter);
    canvas.drawRect(
      Rect.fromLTRB(zoneStart, groundY - 70, zoneEnd, groundY),
      Paint()..color = const Color(0xFF10B981).withValues(alpha: 0.15),
    );

    // Robot Profil
    final double robotX = originX + (engine.positionX * pixelsPerMeter);
    const double wheelRadius = 18.0;
    final double wheelCenterY = groundY - wheelRadius;

    canvas.save();
    final double pitchRad = (engine.pitch * math.pi) / 180.0;
    canvas.translate(robotX, wheelCenterY);
    canvas.rotate(pitchRad);

    final chassisRect = RRect.fromRectAndRadius(
      const Rect.fromLTWH(-12, -75, 24, 75),
      const Radius.circular(6),
    );
    canvas.drawRRect(
      chassisRect,
      Paint()..color = engine.robotState == RobotState.fallen ? Colors.redAccent : const Color(0xFF0284C7),
    );

    // Kutu
    canvas.drawRRect(
      RRect.fromRectAndRadius(const Rect.fromLTWH(-10, -96, 20, 18), const Radius.circular(3)),
      Paint()..color = const Color(0xFFF97316),
    );

    // Tekerlek
    canvas.drawCircle(Offset.zero, wheelRadius, Paint()..color = const Color(0xFF1E293B));
    canvas.drawCircle(
      Offset.zero,
      wheelRadius,
      Paint()
        ..color = const Color(0xFF06B6D4)
        ..strokeWidth = 3
        ..style = PaintingStyle.stroke,
    );
    canvas.restore();
  }

  // ==========================================================
  // HUD BİLGİ PANELİ
  // ==========================================================
  void _drawHudOverlay(Canvas canvas, Size size) {
    final Color pitchColor = engine.pitch.abs() > 10.0
        ? Colors.amber
        : engine.robotState == RobotState.fallen
            ? Colors.redAccent
            : const Color(0xFF10B981);

    _drawText(
      canvas,
      'EĞİM: ${engine.pitch >= 0 ? "+" : ""}${engine.pitch.toStringAsFixed(1)}° | YÖN: ${engine.yaw.toStringAsFixed(0)}°',
      const Offset(16, 12),
      color: pitchColor,
      fontSize: 12,
      bold: true,
    );

    _drawText(
      canvas,
      'HIZ: ${(engine.speed).toStringAsFixed(2)} m/s | X: ${engine.positionX.toStringAsFixed(2)}m, Y: ${engine.positionY.toStringAsFixed(2)}m',
      const Offset(16, 28),
      color: Colors.white70,
      fontSize: 11,
    );

    final String chgText = engine.isCharging ? 'ŞARJDA (PIN: 1)' : 'DEŞARJ (PIN: 0)';
    final Color chgColor = engine.isCharging ? const Color(0xFFFBBF24) : Colors.white60;

    _drawText(
      canvas,
      'BATARYA: %${engine.batteryLevel.toStringAsFixed(0)} (${engine.batteryVoltage.toStringAsFixed(2)}V) • $chgText',
      const Offset(16, 44),
      color: chgColor,
      fontSize: 10,
      bold: true,
    );
  }

  void _drawText(
    Canvas canvas,
    String text,
    Offset offset, {
    Color color = Colors.white,
    double fontSize = 12,
    bool isCenter = false,
    bool isRight = false,
    bool bold = false,
  }) {
    final textSpan = TextSpan(
      text: text,
      style: TextStyle(
        color: color,
        fontSize: fontSize,
        fontWeight: bold ? FontWeight.bold : FontWeight.normal,
        fontFamily: 'monospace',
      ),
    );
    final textPainter = TextPainter(
      text: textSpan,
      textDirection: TextDirection.ltr,
    );
    textPainter.layout();

    double dx = offset.dx;
    if (isCenter) {
      dx -= textPainter.width / 2;
    } else if (isRight) {
      dx -= textPainter.width;
    }

    textPainter.paint(canvas, Offset(dx, offset.dy));
  }

  @override
  bool shouldRepaint(covariant _MultiViewSimulationPainter oldDelegate) => true;
}
