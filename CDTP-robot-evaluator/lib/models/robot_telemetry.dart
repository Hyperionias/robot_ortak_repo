import 'dart:convert';
import '../core/app_constants.dart';
import '../core/app_exceptions.dart';
import 'robot_state.dart';

/// Telemetri paketi doğrulama sonucu
class TelemetryValidationResult {
  final bool isValid;
  final List<String> errors;
  final List<String> warnings;

  const TelemetryValidationResult({
    required this.isValid,
    this.errors = const [],
    this.warnings = const [],
  });

  @override
  String toString() =>
      'TelemetryValidationResult(valid: $isValid, errors: ${errors.length}, warnings: ${warnings.length})';
}

/// Task 1.3: 1 Hz Robot Telemetri Veri Modeli
class RobotTelemetry {
  final int timestampMs;
  final int packetId;
  final double pitch; // Gövde eğim açısı (derece)
  final double roll; // Yan yatma açısı (derece)
  final double yaw; // Pusula / yönelim açısı (derece)
  final int batteryLevel; // Batarya şarj yüzdesi (0-100)
  final double batteryVoltage; // Batarya gerilimi (V)
  final bool isCharging; // Şarj durumu
  final int hardwareChgPin; // Donanımsal CHG pini (0: şarj yok, 1: şarjda)
  final RobotState robotState; // Denge / hareket durumu
  final String? lastCommand; // Son yürütülen giyilebilir komut
  final int? commandLatencyMs; // Komut gecikme süresi (ms)
  final double distanceTraveled; // Kat edilen toplam mesafe (metre)
  final int? crc; // Paket bütünlük kontrol kodu (CRC16/32)

  const RobotTelemetry({
    required this.timestampMs,
    required this.packetId,
    required this.pitch,
    this.roll = 0.0,
    this.yaw = 0.0,
    required this.batteryLevel,
    this.batteryVoltage = 12.0,
    required this.isCharging,
    this.hardwareChgPin = 0,
    required this.robotState,
    this.lastCommand,
    this.commandLatencyMs,
    this.distanceTraveled = 0.0,
    this.crc,
  });

  /// Güvenli kopya oluşturma
  RobotTelemetry copyWith({
    int? timestampMs,
    int? packetId,
    double? pitch,
    double? roll,
    double? yaw,
    int? batteryLevel,
    double? batteryVoltage,
    bool? isCharging,
    int? hardwareChgPin,
    RobotState? robotState,
    String? lastCommand,
    int? commandLatencyMs,
    double? distanceTraveled,
    int? crc,
  }) {
    return RobotTelemetry(
      timestampMs: timestampMs ?? this.timestampMs,
      packetId: packetId ?? this.packetId,
      pitch: pitch ?? this.pitch,
      roll: roll ?? this.roll,
      yaw: yaw ?? this.yaw,
      batteryLevel: batteryLevel ?? this.batteryLevel,
      batteryVoltage: batteryVoltage ?? this.batteryVoltage,
      isCharging: isCharging ?? this.isCharging,
      hardwareChgPin: hardwareChgPin ?? this.hardwareChgPin,
      robotState: robotState ?? this.robotState,
      lastCommand: lastCommand ?? this.lastCommand,
      commandLatencyMs: commandLatencyMs ?? this.commandLatencyMs,
      distanceTraveled: distanceTraveled ?? this.distanceTraveled,
      crc: crc ?? this.crc,
    );
  }

  /// JSON Parse (protocol.json snake_case ve camelCase formatlarını destekler)
  factory RobotTelemetry.fromJson(Map<String, dynamic> json) {
    // Sayısal değerlerin tür dönüşümünü emniyete al
    double parseDouble(dynamic v, [double defaultValue = 0.0]) {
      if (v == null) return defaultValue;
      if (v is num) return v.toDouble();
      return double.tryParse(v.toString()) ?? defaultValue;
    }

    int parseInt(dynamic v, [int defaultValue = 0]) {
      if (v == null) return defaultValue;
      if (v is num) return v.toInt();
      return int.tryParse(v.toString()) ?? defaultValue;
    }

    bool parseBool(dynamic v, [bool defaultValue = false]) {
      if (v == null) return defaultValue;
      if (v is bool) return v;
      if (v is num) return v != 0;
      final str = v.toString().toLowerCase().trim();
      return str == 'true' || str == '1';
    }

    final timestamp = parseInt(
      json['timestamp_ms'] ?? json['timestamp'] ?? json['timestampMs'],
      DateTime.now().millisecondsSinceEpoch,
    );

    final packetId = parseInt(json['packet_id'] ?? json['packetId'], 0);
    final pitch = parseDouble(json['pitch_deg'] ?? json['pitch']);
    final roll = parseDouble(json['roll_deg'] ?? json['roll']);
    final yaw = parseDouble(json['yaw_deg'] ?? json['yaw']);
    final batteryPct = parseInt(json['battery_pct'] ?? json['battery_level'] ?? json['batteryLevel'], 0);
    final voltage = parseDouble(json['battery_voltage_v'] ?? json['battery_voltage'] ?? json['batteryVoltage'], 12.0);
    final isCharging = parseBool(json['is_charging'] ?? json['isCharging']);
    final hwChgPin = parseInt(json['hardware_chg_pin'] ?? json['hardwareChgPin'], isCharging ? 1 : 0);

    final stateStr = (json['robot_state'] ?? json['robotState'] ?? json['state'])?.toString();
    final robotState = RobotState.fromString(stateStr);

    final lastCmd = (json['last_command'] ?? json['lastCommand'])?.toString();
    final cmdLatency = json['command_latency_ms'] != null
        ? parseInt(json['command_latency_ms'])
        : (json['commandLatencyMs'] != null ? parseInt(json['commandLatencyMs']) : null);
    final dist = parseDouble(json['distance_traveled_m'] ?? json['distance_traveled'] ?? json['distanceTraveled']);
    final crc = json['crc'] != null ? parseInt(json['crc']) : null;

    return RobotTelemetry(
      timestampMs: timestamp,
      packetId: packetId,
      pitch: pitch,
      roll: roll,
      yaw: yaw,
      batteryLevel: batteryPct,
      batteryVoltage: voltage,
      isCharging: isCharging,
      hardwareChgPin: hwChgPin,
      robotState: robotState,
      lastCommand: lastCmd,
      commandLatencyMs: cmdLatency,
      distanceTraveled: dist,
      crc: crc,
    );
  }

  /// JSON String Parse
  factory RobotTelemetry.fromJsonString(String jsonString) {
    try {
      final decoded = json.decode(jsonString);
      if (decoded is! Map<String, dynamic>) {
        throw const CorruptedPacketException('JSON nesnesi geçerli bir Map formatında değil.');
      }
      return RobotTelemetry.fromJson(decoded);
    } catch (e) {
      if (e is AppException) rethrow;
      throw CorruptedPacketException('JSON ayrıştırma hatası: $e');
    }
  }

  /// JSON Serialize (protocol.json tam uyumlu)
  Map<String, dynamic> toJson() {
    return {
      'timestamp_ms': timestampMs,
      'packet_id': packetId,
      'pitch_deg': double.parse(pitch.toStringAsFixed(2)),
      'roll_deg': double.parse(roll.toStringAsFixed(2)),
      'yaw_deg': double.parse(yaw.toStringAsFixed(2)),
      'battery_pct': batteryLevel,
      'battery_voltage_v': double.parse(batteryVoltage.toStringAsFixed(2)),
      'is_charging': isCharging,
      'hardware_chg_pin': hardwareChgPin,
      'robot_state': robotState.wireName,
      if (lastCommand != null) 'last_command': lastCommand,
      if (commandLatencyMs != null) 'command_latency_ms': commandLatencyMs,
      'distance_traveled_m': double.parse(distanceTraveled.toStringAsFixed(3)),
      if (crc != null) 'crc': crc,
    };
  }

  /// JSON Metin Çıktısı
  String toJsonString() => json.encode(toJson());

  /// Task 1.3: Şartname ve Sınır Kontrolü (Boundary & Sanity Check)
  TelemetryValidationResult validate() {
    final errors = <String>[];
    final warnings = <String>[];

    // Zaman damgası kontrolü
    if (timestampMs <= 0) {
      errors.add('Geçersiz zaman damgası: $timestampMs');
    }

    // Eğim açısı sınırları (-90° ile +90° arası fiziksel kabul, aksi sensör arızası)
    if (pitch.isNaN || pitch.isInfinite || pitch < -90.0 || pitch > 90.0) {
      errors.add('Eğim açısı (pitch) fiziksel sınırların dışında: $pitch°');
    }

    // Statik denge düşme uyarısı (|pitch| >= 15°)
    if (pitch.abs() >= AppConstants.maxPitchFailDeg) {
      warnings.add('Robot gövde açısı devrilme eşiğini aştı: ${pitch.toStringAsFixed(1)}°');
    }

    // Batarya yüzdesi kontrolü (0 - 100%)
    if (batteryLevel < 0 || batteryLevel > 100) {
      errors.add('Batarya şarj yüzdesi 0-100 aralığında değil: $batteryLevel%');
    }

    // Gerilim Altın Kuralı (Maksimum 24V)
    if (batteryVoltage < 0.0 || batteryVoltage > AppConstants.maxAllowedVoltage) {
      errors.add(
        'Sistem gerilimi şartname azami limitini (24V) aştı veya negatif: ${batteryVoltage.toStringAsFixed(2)}V',
      );
    }

    // Donanımsal Şarj Uyumluluk Denetimi (Madde 1.4: Donanımsal CHG pini kuralı)
    if (isCharging && hardwareChgPin == 0) {
      warnings.add('Donanımsal CHG Uyarısı: Yazılımsal şarj bayrağı aktif fakat donanımsal CHG pini LOW (0).');
    }

    // CRC kontrolü (eğer pakette CRC varsa doğrula)
    if (crc != null) {
      final expectedCrc = calculateCrc16(toJsonWithoutCrc());
      if (crc != expectedCrc) {
        errors.add('CRC16 sağlama toplamı uyuşmuyor: beklenen=$expectedCrc, gelen=$crc');
      }
    }

    return TelemetryValidationResult(
      isValid: errors.isEmpty,
      errors: errors,
      warnings: warnings,
    );
  }

  /// CRC hariç veri haritası
  Map<String, dynamic> toJsonWithoutCrc() {
    final map = toJson();
    map.remove('crc');
    return map;
  }

  /// 16-Bit Modbus-benzeri CRC hesaplama fonksiyonu (Hatalı paketleri filtrelemek için)
  static int calculateCrc16(Map<String, dynamic> data) {
    final sortedKeys = data.keys.toList()..sort();
    final buffer = StringBuffer();
    for (final key in sortedKeys) {
      buffer.write('$key:${data[key]};');
    }
    final bytes = utf8.encode(buffer.toString());

    int crc = 0xFFFF;
    for (final byte in bytes) {
      crc ^= byte;
      for (int i = 0; i < 8; i++) {
        if ((crc & 0x0001) != 0) {
          crc = (crc >> 1) ^ 0xA001;
        } else {
          crc = crc >> 1;
        }
      }
    }
    return crc & 0xFFFF;
  }

  /// Hızlı geçerlilik denetimi
  bool get isValid => validate().isValid;

  @override
  String toString() {
    return 'RobotTelemetry(pkg: $packetId, t: $timestampMs, pitch: ${pitch.toStringAsFixed(1)}°, '
        'bat: $batteryLevel%, state: ${robotState.wireName}, chg: $isCharging)';
  }
}
