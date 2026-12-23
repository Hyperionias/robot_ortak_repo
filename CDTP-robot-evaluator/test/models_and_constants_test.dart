import 'package:flutter_test/flutter_test.dart';
import 'package:robot_evaluator/core/app_constants.dart';
import 'package:robot_evaluator/core/app_exceptions.dart';
import 'package:robot_evaluator/models/mission_type.dart';
import 'package:robot_evaluator/models/robot_state.dart';
import 'package:robot_evaluator/models/robot_telemetry.dart';
import 'package:robot_evaluator/models/test_result.dart';

void main() {
  group('Task 1.2: AppConstants Kural ve Sınır Testleri (rules.md)', () {
    test('1 Hz Telemetri frekansı 1000 ms olmalıdır', () {
      expect(AppConstants.telemetryIntervalMs, equals(1000));
    });

    test('Maksimum bağlantı kopma süresi 2000 ms olmalıdır', () {
      expect(AppConstants.maxDisconnectToleranceMs, equals(2000));
    });

    test('Statik denge hedef süresi 30 saniye olmalıdır', () {
      expect(AppConstants.staticBalanceTargetSeconds, equals(30));
    });

    test('İleri-geri mesafe kabul aralığı 0.8 m ile 1.2 m olmalıdır', () {
      expect(AppConstants.distanceMinMeters, equals(0.8));
      expect(AppConstants.distanceMaxMeters, equals(1.2));
      expect(AppConstants.distanceMinMeters < AppConstants.distanceMaxMeters, isTrue);
    });

    test('Otomatik şarj algılama azami süresi 5.0 sn, sönme süresi 2.0 sn olmalıdır', () {
      expect(AppConstants.chargeDetectMaxSeconds, equals(5.0));
      expect(AppConstants.chargeOffMaxSeconds, equals(2.0));
    });

    test('Devrilme eşiği 15 derece ve maksimum gerilim 24V olmalıdır', () {
      expect(AppConstants.maxPitchFailDeg, equals(15.0));
      expect(AppConstants.maxAllowedVoltage, equals(24.0));
    });

    test('Ölçüt 4 toplam puanı 20 tam puan ve 4 alt test olmalıdır', () {
      expect(AppConstants.totalEvaluationScore, equals(20));
      expect(AppConstants.pointsPerSubTest, equals(5));
      expect(MissionType.values.length, equals(4));
    });
  });

  group('Task 1.3: RobotTelemetry Veri Modeli ve JSON Testleri', () {
    test('protocol.json örnek telemetri paketi başarıyla parse edilmelidir', () {
      final sampleJson = {
        'timestamp_ms': 1730386800000,
        'packet_id': 420,
        'pitch_deg': 1.42,
        'roll_deg': -0.15,
        'yaw_deg': 45.2,
        'battery_pct': 86,
        'battery_voltage_v': 11.45,
        'is_charging': false,
        'hardware_chg_pin': 0,
        'robot_state': 'BALANCING',
        'last_command': 'FORWARD',
        'command_latency_ms': 120,
        'distance_traveled_m': 0.95,
      };

      final telemetry = RobotTelemetry.fromJson(sampleJson);

      expect(telemetry.packetId, equals(420));
      expect(telemetry.pitch, closeTo(1.42, 0.001));
      expect(telemetry.batteryLevel, equals(86));
      expect(telemetry.batteryVoltage, closeTo(11.45, 0.001));
      expect(telemetry.isCharging, isFalse);
      expect(telemetry.hardwareChgPin, equals(0));
      expect(telemetry.robotState, equals(RobotState.balancing));
      expect(telemetry.distanceTraveled, closeTo(0.95, 0.001));
      expect(telemetry.isValid, isTrue);
    });

    test('camelCase JSON alanları da uyumlulukla parse edilmelidir', () {
      final camelJson = {
        'timestampMs': 1730386800000,
        'packetId': 100,
        'pitch': 3.14,
        'batteryLevel': 92,
        'batteryVoltage': 12.4,
        'isCharging': true,
        'hardwareChgPin': 1,
        'robotState': 'CHARGING',
      };

      final telemetry = RobotTelemetry.fromJson(camelJson);

      expect(telemetry.packetId, equals(100));
      expect(telemetry.pitch, closeTo(3.14, 0.01));
      expect(telemetry.batteryLevel, equals(92));
      expect(telemetry.isCharging, isTrue);
      expect(telemetry.hardwareChgPin, equals(1));
      expect(telemetry.robotState, equals(RobotState.charging));
    });

    test('toJson ve fromJson iki yönlü döngü veriyi korumalıdır', () {
      const original = RobotTelemetry(
        timestampMs: 1730386800000,
        packetId: 77,
        pitch: -2.45,
        roll: 1.12,
        yaw: 90.0,
        batteryLevel: 75,
        batteryVoltage: 11.20,
        isCharging: false,
        hardwareChgPin: 0,
        robotState: RobotState.movingForward,
        distanceTraveled: 1.05,
      );

      final jsonMap = original.toJson();
      final restored = RobotTelemetry.fromJson(jsonMap);

      expect(restored.packetId, equals(original.packetId));
      expect(restored.pitch, closeTo(original.pitch, 0.01));
      expect(restored.batteryLevel, equals(original.batteryLevel));
      expect(restored.robotState, equals(original.robotState));
      expect(restored.distanceTraveled, closeTo(original.distanceTraveled, 0.001));
    });

    test('Geçersiz JSON string girişi CorruptedPacketException fırlatmalıdır', () {
      expect(
        () => RobotTelemetry.fromJsonString('Bu gecerli bir json degildir'),
        throwsA(isA<CorruptedPacketException>()),
      );
    });
  });

  group('Task 1.3: Sınır Kontrolü ve Doğrulama (Sanity / Boundary Checks)', () {
    test('Normal aralıktaki telemetri paketi geçerli (valid) olmalıdır', () {
      const normal = RobotTelemetry(
        timestampMs: 1730386800000,
        packetId: 1,
        pitch: 2.0,
        batteryLevel: 80,
        batteryVoltage: 12.0,
        isCharging: false,
        robotState: RobotState.balancing,
      );

      final result = normal.validate();
      expect(result.isValid, isTrue);
      expect(result.errors, isEmpty);
      expect(result.warnings, isEmpty);
    });

    test('Fiziksel sınır dışı pitch (>90°) hata olarak algılanmalıdır', () {
      const invalidPitch = RobotTelemetry(
        timestampMs: 1730386800000,
        packetId: 2,
        pitch: 120.0, // Fiziksel sınır dışı
        batteryLevel: 80,
        isCharging: false,
        robotState: RobotState.balancing,
      );

      final result = invalidPitch.validate();
      expect(result.isValid, isFalse);
      expect(result.errors.any((e) => e.contains('Eğim açısı')), isTrue);
    });

    test('Devrilme sınırını aşan pitch (>=15°) uyarı üretmelidir', () {
      const warningPitch = RobotTelemetry(
        timestampMs: 1730386800000,
        packetId: 3,
        pitch: 16.5,
        batteryLevel: 80,
        isCharging: false,
        robotState: RobotState.balancing,
      );

      final result = warningPitch.validate();
      expect(result.warnings.any((w) => w.contains('devrilme')), isTrue);
    });

    test('Geçersiz batarya yüzdesi (<0 veya >100) hata olarak algılanmalıdır', () {
      const invalidBat = RobotTelemetry(
        timestampMs: 1730386800000,
        packetId: 4,
        pitch: 0.0,
        batteryLevel: 150, // 100 üstü olamaz
        isCharging: false,
        robotState: RobotState.balancing,
      );

      expect(invalidBat.validate().isValid, isFalse);
    });

    test('Maksimum 24V sınırını aşan voltaj şartname ihlali hatası vermelidir', () {
      const highVoltage = RobotTelemetry(
        timestampMs: 1730386800000,
        packetId: 5,
        pitch: 0.0,
        batteryLevel: 80,
        batteryVoltage: 28.5, // 24V üstü yasak
        isCharging: false,
        robotState: RobotState.balancing,
      );

      final result = highVoltage.validate();
      expect(result.isValid, isFalse);
      expect(result.errors.any((e) => e.contains('24V')), isTrue);
    });

    test('Donanımsal şarj pini kuralı ihlali (isCharging=true ama pin=0) uyarı vermelidir', () {
      const swOnlyCharging = RobotTelemetry(
        timestampMs: 1730386800000,
        packetId: 6,
        pitch: 0.0,
        batteryLevel: 50,
        isCharging: true,
        hardwareChgPin: 0, // Donanımsal pin pasif!
        robotState: RobotState.charging,
      );

      final result = swOnlyCharging.validate();
      expect(result.warnings.any((w) => w.toLowerCase().contains('donanımsal chg')), isTrue);
    });

    test('CRC16 sağlama toplamı doğru paketi onaylamalı, bozulmuş paketi reddetmelidir', () {
      final base = RobotTelemetry(
        timestampMs: 1730386800000,
        packetId: 10,
        pitch: 1.5,
        batteryLevel: 90,
        batteryVoltage: 12.1,
        isCharging: false,
        robotState: RobotState.balancing,
      );

      final crc = RobotTelemetry.calculateCrc16(base.toJsonWithoutCrc());
      final validPkgWithCrc = base.copyWith(crc: crc);
      expect(validPkgWithCrc.validate().isValid, isTrue);

      // Manipüle edilmiş paket (CRC uyuşmazlığı)
      final corruptedPkg = validPkgWithCrc.copyWith(crc: crc + 1);
      final corResult = corruptedPkg.validate();
      expect(corResult.isValid, isFalse);
      expect(corResult.errors.any((e) => e.contains('CRC16')), isTrue);
    });
  });

  group('Faz 1 / Ölçüt 4.4: TestResult UTC Serileştirme Testleri', () {
    test('TestResult JSON gidiş-dönüşünde alanları korumalıdır', () {
      final now = DateTime.now().toUtc();
      final r = TestResult(
        testId: 'TEST-1',
        missionType: MissionType.staticBalance,
        isPassed: true,
        score: 5,
        elapsedSeconds: 30.0,
        summaryNotes: 'Test başarılı',
        executedAt: now,
      );
      final back = TestResult.fromJson(r.toJson());
      expect(back.testId, equals('TEST-1'));
      expect(back.score, equals(5));
      expect(back.isPassed, isTrue);
    });
  });

  group('Görev 3 hazırlık kontrolü', () {
    String? check(MissionType m, {bool sim = false, bool cam = false, bool dock = false}) =>
        m.missingPreparation(isSimulation: sim, cameraRunning: cam, dockCalibrated: dock);

    test('gerçek robotta kamera ve dock kaydı olmadan başlamaz', () {
      expect(check(MissionType.autoDockingCharge), contains('KAMERAYI'));
      expect(check(MissionType.autoDockingCharge, dock: true), contains('KAMERAYI'));
      expect(check(MissionType.autoDockingCharge, cam: true), contains('Dock = burası'));
      expect(check(MissionType.autoDockingCharge, cam: true, dock: true), isNull);
    });

    test('simülasyon modunu ve diğer görevleri engellemez', () {
      expect(check(MissionType.autoDockingCharge, sim: true), isNull);
      for (final m in MissionType.values.where((m) => m != MissionType.autoDockingCharge)) {
        expect(check(m), isNull);
      }
    });
  });
}
