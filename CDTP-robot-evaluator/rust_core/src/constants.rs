/// YTÜ EEF Çok Disiplinli Tasarım Projesi (ÇDTP) — Grup 27
/// Modül D: Resmi Şartname (YTU_EEF_CDTP_TR.pdf & rules.md) Sabitleri
pub const APP_TITLE: &str = "YTÜ ÇDTP - Modül D Hakem Sistemi";
pub const GROUP_NAME: &str = "Grup 27";
pub const PROJECT_TITLE: &str = "İki Tekerlekli Ev İçi Hasta Destek Robotu";
pub const MODULE_RESPONSIBLE: &str = "Mert Danacı (22011645)";
pub const FACULTY: &str = "Yıldız Teknik Üniversitesi Elektrik-Elektronik Fakültesi";
pub const APP_VERSION: &str = "2.0.0-rust";

/// Telemetri akış sıklığı (1 Hz = 1000 ms)
pub const TELEMETRY_INTERVAL_MS: u64 = 1000;

/// Maksimum bağlantı kopma toleransı (2000 ms / 2 saniye kuralı)
pub const MAX_DISCONNECT_TOLERANCE_MS: i64 = 2000;

/// Görev 1: Statik denge hedef süresi (30 saniye)
pub const STATIC_BALANCE_TARGET_SECONDS: f64 = 30.0;

/// İleri ve geri hareket görevlerinde izin verilen mesafe bandı (0.8 m - 1.2 m)
pub const DISTANCE_MIN_METERS: f64 = 0.8;
pub const DISTANCE_MAX_METERS: f64 = 1.2;

/// Hareket sonrası durma doğrulama asgari süresi (3.0 sn)
pub const STOP_VERIFICATION_MIN_SECONDS: f64 = 3.0;

/// Statik dengede gövdenin devrilme eşiği (|pitch| >= 15°)
pub const MAX_PITCH_FAIL_DEG: f64 = 15.0;

/// Görev 1.4: Denge toparlanma darbe açısı (±10°) ve azami süresi (10.0 sn)
pub const RECOVERY_IMPULSE_DEG: f64 = 10.0;
pub const RECOVERY_MAX_SECONDS: f64 = 10.0;

/// Görev 2: Giyilebilir eldiven komutu sonrası azami fiziksel tepki süresi (2.0 sn)
pub const COMMAND_RESPONSE_MAX_SECONDS: f64 = 2.0;

/// Görev 3: Otomatik şarj zamanlama sınırları
pub const CHARGE_DETECT_MAX_SECONDS: f64 = 5.0;
pub const CHARGE_OFF_MAX_SECONDS: f64 = 2.0;
pub const DOCK_RADIUS_METERS: f64 = 0.30;
pub const DOCK_HALF_CONE_DEG: f64 = 45.0; // ±45° = 90° toplam koni açısı

/// Altın Kural: Maksimum sistem gerilimi (24.0 V DC)
pub const MAX_ALLOWED_VOLTAGE: f64 = 24.0;

/// Kamera asgari FPS ve AprilTag fiziksel parametreleri (Tag36H11, 8x8 cm)
pub const MIN_CAMERA_FPS: f64 = 15.0;
pub const APRILTAG_SIZE_CM: f64 = 8.0;
pub const APRILTAG_SIZE_METERS: f64 = 0.08;
pub const APRILTAG_DEFAULT_ID: usize = 0;

/// Uygulama içi simülasyonda robotun başlangıç konumu (canlı robotta odometri 0'dan başlar)
pub const SIM_START_X: f64 = 0.15;

/// Puanlama sabitleri (Her alt test 5 puan)
pub const POINTS_PER_SUBTEST: i32 = 5;
pub const TOTAL_EVALUATION_SCORE: i32 = 20;

/// Varsayılan ağ ayarları
pub const DEFAULT_WS_HOST: &str = "192.168.4.1";
pub const DEFAULT_WS_PORT: u16 = 8080;
