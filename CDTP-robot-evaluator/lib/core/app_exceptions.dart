/// Uygulama genelinde fırlatılan özel hata ve istisna sınıfları
sealed class AppException implements Exception {
  final String message;
  final String? code;
  final dynamic details;

  const AppException(this.message, {this.code, this.details});

  @override
  String toString() => code != null ? '[$code] $message' : message;
}

/// Telemetri verisi format veya sınır doğrulama hatası
class TelemetryValidationException extends AppException {
  const TelemetryValidationException(super.message, {super.code = 'TELEMETRY_INVALID', super.details});
}

/// 2000 ms kuralı: Bağlantı zaman aşımı istisnası
class ConnectionTimeoutException extends AppException {
  final int elapsedMs;
  const ConnectionTimeoutException({
    required this.elapsedMs,
    String message = 'Robot ile telemetri bağlantısı 2 saniyeden uzun süre kesildi.',
  }) : super(message, code: 'TIMEOUT_2000MS', details: elapsedMs);
}

/// Paket bozulması veya CRC kontrol hatası
class CorruptedPacketException extends AppException {
  const CorruptedPacketException(super.message, {super.code = 'CORRUPTED_PACKET', super.details});
}

/// Hakem kural ihlali istisnası
class RuleViolationException extends AppException {
  final String ruleName;
  const RuleViolationException({
    required this.ruleName,
    required String message,
  }) : super(message, code: 'RULE_VIOLATION', details: ruleName);
}
