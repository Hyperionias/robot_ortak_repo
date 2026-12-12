import 'dart:async';
import '../models/robot_telemetry.dart';

/// Telemetri bağlantı durumları
enum TelemetryConnectionStatus {
  disconnected('Robota Bağlı Değil'),
  connecting('Robota Bağlanıyor...'),
  connected('Bağlantı Aktif (1 Hz)'),
  timeoutAlert('2 Sn Zaman Aşımı (KOPUKLUK)');

  final String label;
  const TelemetryConnectionStatus(this.label);
}

/// Telemetri iletişim servisi arayüzü (Faz 2'de Live WebSocket ve Mock implemente edilecek)
abstract class ITelemetryService {
  /// Canlı telemetri akışı (1 Hz)
  Stream<RobotTelemetry> get telemetryStream;

  /// Güncel bağlantı durumu
  TelemetryConnectionStatus get connectionStatus;

  /// Son alınan telemetri paketi
  RobotTelemetry? get latestTelemetry;

  /// Bağlantı başlatma
  Future<void> connect({String? host, int? port});

  /// Bağlantıyı sonlandırma
  Future<void> disconnect();

  /// Watchdog sayacını sıfırlama
  void ping();

  /// Servis kaynaklarını temizleme
  void dispose();
}
