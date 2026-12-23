import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:robot_evaluator/main.dart';
import 'package:robot_evaluator/microservices/mission_arbiter_service/mission_arbiter_microservice.dart';
import 'package:robot_evaluator/models/mission_type.dart';
import 'package:robot_evaluator/services/aruco_camera_tracker.dart';
import 'package:robot_evaluator/services/robot_connection_service.dart';
import 'package:robot_evaluator/views/test_monitor_screen.dart';
import 'package:robot_evaluator/widgets/battery_indicator_widget.dart';
import 'package:robot_evaluator/widgets/pitch_gauge_widget.dart';

void main() {
  testWidgets('RobotEvaluatorApp ana ekranı, Robota Bağlan seçeneği ve görev kartları doğru yüklenmelidir', (
    WidgetTester tester,
  ) async {
    await RobotConnectionService().disconnect();
    await tester.pumpWidget(const RobotEvaluatorApp());
    await tester.pumpAndSettle();

    // Başlık ve grup bilgisi
    expect(find.textContaining('YTÜ ÇDTP - Modül D'), findsOneWidget);
    expect(find.textContaining('Grup 27'), findsOneWidget);

    // Robota Bağlan seçeneği ve bağlantı kontrolü
    expect(find.text('Robota Bağlı Değilsiniz'), findsOneWidget);
    expect(find.text('ROBOTA BAĞLAN'), findsOneWidget);

    // Simülasyon Sayfası alt sekmesi
    expect(find.text('Simülasyon Sayfası'), findsOneWidget);

    // Görev başlığı ve 4 hakem görevi
    expect(find.text('HAKEM DEĞERLENDİRME GÖREVLERİ'), findsOneWidget);
    expect(find.text('Statik Denge & Temel Hareket'), findsOneWidget);
    expect(find.text('Giyilebilir Komut Doğrulama'), findsOneWidget);
    expect(find.text('Otomatik Şarj Doğrulama'), findsOneWidget);
    expect(find.text('Bütünleşik Görev & Tekrarlanabilirlik'), findsOneWidget);

    // Canlı test paneli butonu
    expect(find.text('CANLI TEST & HAKEM İZLEME PANELİNİ AÇ'), findsOneWidget);
  });

  testWidgets('Robota bağlı değilken Hakem Testi başlamamalı ve uyarı diyaloğu açılmalıdır', (
    WidgetTester tester,
  ) async {
    await RobotConnectionService().disconnect();
    await tester.pumpWidget(
      const MaterialApp(
        home: TestMonitorScreen(),
      ),
    );
    await tester.pumpAndSettle();

    // Başlangıçta sayaç 00 / 30s olmalı
    expect(find.text('00 / 30s'), findsOneWidget);
    expect(find.textContaining('HAKEM TESTİNİ BAŞLAT'), findsOneWidget);

    // Butona tıkla (Kaydırarak görünür yap)
    final startBtn = find.textContaining('HAKEM TESTİNİ BAŞLAT');
    await tester.ensureVisible(startBtn);
    await tester.tap(startBtn);
    await tester.pumpAndSettle();

    // Deney başlamamalı, "Robota Bağlı Değilsiniz!" uyarı penceresi açılmalı
    expect(find.text('Robota Bağlı Değilsiniz!'), findsOneWidget);
    expect(find.text('00 / 30s'), findsOneWidget);
  });

  testWidgets('Dar telefon ekranında (340px) HomeScreen ve TestMonitorScreen taşma (RenderFlex overflow) yapmamalıdır', (
    WidgetTester tester,
  ) async {
    tester.view.physicalSize = const Size(340, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(() {
      tester.view.resetPhysicalSize();
      tester.view.resetDevicePixelRatio();
    });

    final conn = RobotConnectionService();
    await conn.connectSimulationBridge();

    // 1. HomeScreen dar ekran testi
    await tester.pumpWidget(const RobotEvaluatorApp());
    await tester.pump();
    expect(tester.takeException(), isNull);

    // 2. TestMonitorScreen dar ekran + SON KARAR rozeti testi
    await tester.pumpWidget(const MaterialApp(home: TestMonitorScreen()));
    await tester.pump();
    expect(tester.takeException(), isNull);

    // Testi başlat ve durdur ki SON KARAR: KALDI (0P) rozeti de ekranda görünsün
    final startBtn = find.text('HAKEM TESTİNİ BAŞLAT');
    await tester.ensureVisible(startBtn);
    await tester.tap(startBtn);
    await tester.pump();

    final stopBtn = find.text('TESTİ DURDUR');
    await tester.ensureVisible(stopBtn);
    await tester.tap(stopBtn);
    await tester.pump();

    expect(find.textContaining('SON KARAR:'), findsOneWidget);
    expect(tester.takeException(), isNull);

    await conn.disconnect();
  });

  testWidgets('PitchGaugeWidget normal ve devrilme eşiği uyarılarını doğru göstermelidir', (
    WidgetTester tester,
  ) async {
    // Normal durum (< 15°)
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(body: PitchGaugeWidget(pitchDeg: 3.5)),
      ),
    );
    expect(find.text('+3.5°'), findsOneWidget);
    expect(find.text('DENGE ALANINDA (TOLERANS İÇİ)'), findsOneWidget);

    // Kritik durum (>= 15°)
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(body: PitchGaugeWidget(pitchDeg: 18.2)),
      ),
    );
    expect(find.text('+18.2°'), findsOneWidget);
    expect(find.text('UYARI: DEVRİLME SINIRI AŞILDI (±15°)'), findsOneWidget);
  });

  testWidgets('BatteryIndicatorWidget dar ekranlarda taşma yapmadan voltaj ve CHG durumunu göstermelidir', (
    WidgetTester tester,
  ) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(
          body: SizedBox(
            width: 165, // Dar telefon ekranındaki yarı genişlik testi
            child: BatteryIndicatorWidget(
              batteryLevel: 85,
              batteryVoltage: 11.75,
              isCharging: true,
              hardwareChgPin: 1,
            ),
          ),
        ),
      ),
    );

    expect(find.text('85%'), findsOneWidget);
    expect(find.text('11.75 V'), findsOneWidget);
    expect(find.text('Donanımsal CHG Pini:'), findsOneWidget);
    expect(find.text('AKTİF (1)'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  test('İşaretçi çerçevesi dikey ve yatay tutuşta doğru açıyla çizilmelidir', () {
    const f = ArucoCameraTracker.previewRotation;
    expect(f(90, DeviceOrientation.portraitUp), 90);
    expect(f(90, DeviceOrientation.landscapeLeft), 0);
    expect(f(90, DeviceOrientation.portraitDown), 270);
    expect(f(90, DeviceOrientation.landscapeRight), 180);
  });

  testWidgets('Yatay telefon ekranında (800x360) TestMonitorScreen taşma yapmamalıdır', (
    WidgetTester tester,
  ) async {
    tester.view.physicalSize = const Size(800, 360);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(() {
      tester.view.resetPhysicalSize();
      tester.view.resetDevicePixelRatio();
    });
    await RobotConnectionService().disconnect();
    await tester.pumpWidget(const MaterialApp(home: TestMonitorScreen()));
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
  });

  testWidgets('Her görev ekranı, önceki görevden bağımsız olarak kendi maddelerini göstermelidir', (
    WidgetTester tester,
  ) async {
    await RobotConnectionService().disconnect();
    final arbiter = MissionArbiterMicroservice();
    // Ön izleme metinleri hakem motorununkilerle aynı kalmalı
    for (final m in MissionType.values) {
      arbiter.startMission(m);
      expect(arbiter.currentProgress.checklistItems, m.checklistPreview);
      await arbiter.stopMission();
    }
    // Son çalışan görev Görev 3 olsun
    arbiter.startMission(MissionType.autoDockingCharge);
    await arbiter.stopMission();

    for (final m in MissionType.values) {
      await tester.pumpWidget(
        MaterialApp(home: TestMonitorScreen(key: ValueKey(m), selectedMission: m)),
      );
      await tester.pumpAndSettle();
      for (final other in MissionType.values) {
        for (final item in other.checklistPreview) {
          expect(find.text(item), other == m ? findsOneWidget : findsNothing);
        }
      }
    }
  });
}
