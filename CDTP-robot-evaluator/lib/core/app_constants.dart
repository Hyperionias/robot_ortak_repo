/// YTÜ EEF Çok Disiplinli Tasarım Projesi (ÇDTP) — Grup 27
/// Modül D: Mobil Değerlendirme & Hakem Uygulaması
///
/// Şartname (rules.md) ve İletişim Protokolü (protocol.json) Sabitleri
class AppConstants {
  AppConstants._();

  // --- Proje & Kurumsal Bilgiler ---
  static const String appTitle = 'YTÜ ÇDTP - Modül D Hakem Sistemi';
  static const String groupName = 'Grup 27';
  static const String projectTitle = 'İki Tekerlekli Ev İçi Hasta Destek Robotu';
  static const String moduleResponsible = 'Mert Danacı (22011645)';
  static const String department = 'Bilgisayar Mühendisliği';
  static const String faculty = 'Yıldız Teknik Üniversitesi Elektrik-Elektronik Fakültesi';
  static const String appVersion = '2.0.0-rust';

  // --- Task 1.2: Şartname Sınırları & Kural Sabitleri (rules.md) ---

  /// Telemetri akış sıklığı (1 Hz = 1000 ms)
  static const int telemetryIntervalMs = 1000;

  /// Maksimum bağlantı kopma toleransı (2000 ms / 2 saniye kuralı)
  /// Bu süreyi aşan kopmalarda test doğrudan geçersiz sayılır.
  static const int maxDisconnectToleranceMs = 2000;

  /// Görev 1: Statik denge hedef süresi (30 saniye)
  static const int staticBalanceTargetSeconds = 30;

  /// İleri ve geri hareket görevlerinde izin verilen minimum mesafe (0.8 metre)
  static const double distanceMinMeters = 0.8;

  /// İleri ve geri hareket görevlerinde izin verilen maksimum mesafe (1.2 metre)
  static const double distanceMaxMeters = 1.2;

  /// Uygulama içi simülasyonda robotun başlangıç konumu (canlı robotta 0)
  static const double simStartXMeters = 0.15;

  /// Görev 3: İstasyon bölgesine girildikten sonra donanımsal şarjın algılanması için azami süre (5.0 sn)
  static const double chargeDetectMaxSeconds = 5.0;

  /// Görev 3: Robot istasyondan ayrıldığında şarj sinyalinin sönmesi için azami süre (2.0 sn)
  static const double chargeOffMaxSeconds = 2.0;

  // --- İlave Şartname Sabitleri ---

  /// Statik dengede gövdenin devrilme/düşme eşiği (|pitch| >= 15°)
  static const double maxPitchFailDeg = 15.0;

  /// Görev 1.4: Denge toparlanma hedef açısı (±10°)
  static const double recoveryPitchTargetDeg = 10.0;

  /// Görev 1.4: Denge toparlanma maksimum süresi (10.0 sn)
  static const double recoveryMaxSeconds = 10.0;

  /// Görev 2: Giyilebilir eldiven komutu sonrası azami fiziksel tepki süresi (2.0 sn)
  static const double commandResponseMaxSeconds = 2.0;

  /// Hareket sonrası durma doğrulama asgari süresi (3.0 sn)
  static const double stopVerificationMinSeconds = 3.0;

  /// Şartname Altın Kuralı: Maksimum izin verilen sistem gerilimi (24.0 V DC)
  static const double maxAllowedVoltage = 24.0;

  /// Kamera asgari kabul edilebilir FPS değeri
  static const int minCameraFps = 15;

  /// AprilTag Referans Etiket boyutu (Tag36H11, kenar uzunluğu cm)
  static const double arucoMarkerSizeCm = 8.0;

  /// AprilTag Referans ID (Tag36H11 ID: 0)
  static const int arucoMarkerId = 0;

  // --- Ağ & Bağlantı Sabitleri ---
  static const String defaultRobotSsid = 'Robot_Grup27';
  static const String defaultWsHost = '192.168.4.1';
  static const int defaultWsPort = 8080;
  static const String wsEndpoint = 'ws://192.168.4.1:8080/telemetry';

  // --- Rubrik & Değerlendirme Puanları (Ölçüt 4: 20 Tam Puan) ---
  static const int pointsPerSubTest = 5;
  static const int totalEvaluationScore = 20;

  /// Görev puan tavanı: G1 + G2 + G3 (5'er) + G4 (4 deneme x 5 = 20)
  static const int missionsMaxScore = 35;
}
