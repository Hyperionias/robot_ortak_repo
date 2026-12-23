/// Şartnamede tanımlanan 4 temel değerlendirme görevi
enum MissionType {
  staticBalance(
    code: 'GÖREV_1',
    title: 'Statik Denge & Temel Hareket',
    targetSeconds: 30,
    minDistanceMeters: 0.8,
    maxDistanceMeters: 1.2,
    description: '30 saniye dik denge, 0.8-1.2 m ileri-geri hareket ve toparlanma testi.',
  ),
  wearableControl(
    code: 'GÖREV_2',
    title: 'Giyilebilir Komut Doğrulama',
    targetSeconds: 15,
    minDistanceMeters: 0.5,
    maxDistanceMeters: 1.0,
    description: 'Eldiven komutlarına 2 saniye içinde yön ve hareket tepkisi testi.',
  ),
  autoDockingCharge(
    code: 'GÖREV_3',
    title: 'Otomatik Şarj Doğrulama',
    targetSeconds: 10,
    minDistanceMeters: 0.0,
    maxDistanceMeters: 0.5,
    description: 'Şarj dockuna yanaşma, 5 sn içinde donanımsal CHG yanması ve 2 sn içinde sönme testi.',
  ),
  integratedMission(
    code: 'GÖREV_4',
    title: 'Bütünleşik Görev & Tekrarlanabilirlik',
    targetSeconds: 60,
    minDistanceMeters: 1.0,
    maxDistanceMeters: 2.0,
    description: 'İlaç kutusu ile parkuru tamamlama ve 4 bağımsız deneme tekrarlanabilirlik testi.',
  );

  final String code;
  final String title;
  final int targetSeconds;
  final double minDistanceMeters;
  final double maxDistanceMeters;
  final String description;

  const MissionType({
    required this.code,
    required this.title,
    required this.targetSeconds,
    required this.minDistanceMeters,
    required this.maxDistanceMeters,
    required this.description,
  });

  /// Test başlamadan gösterilen boş kontrol listesi; metinler Rust `build_progress` ile aynıdır.
  List<String> get checklistPreview => switch (this) {
        MissionType.staticBalance => const [
            '1.1: 30 sn Hareketsiz Denge (|pitch| < 15°)',
            '1.2: İleri 0.8-1.2 m + >= 3 sn Durma',
            '1.3: Geri 0.8-1.2 m + >= 3 sn Durma',
            '1.4: +10° ve -10° Darbeden <= 10 sn Toparlanma',
          ],
        MissionType.wearableControl => const [
            '2.1: Komut Zaman Damgası Alındı',
            '2.2: Ölçülen Tepki Süresi <= 2.0 sn',
            '2.3: 4 Yön Komutu (0/4) — ~0.5 m / 90°±20°',
            '2.4: Komut Sonrası Dengeli Duruş',
          ],
        MissionType.autoDockingCharge => const [
            '3.1: Şarjsız Dock Girişi (r <= 30 cm, 90°)',
            '3.2: <= 5.0 sn Donanımsal CHG Yanması',
            '3.3: Çekilince <= 2.0 sn CHG Sönmesi',
            '3.4: Tekrar Konunca <= 5.0 sn CHG Yanması',
          ],
        MissionType.integratedMission => const [
            '4.1: Başlangıçta 5.0 sn Hareketsiz Bekleme',
            '4.2: İlaç Kutusu ile 0.8-1.2 m Sürüş',
            '4.3: Dock Yaklaşma & Donanımsal Şarj',
            '4.4: İlaç Kutusu Devrilmeden Korundu',
          ],
      };

  /// Gerçek robotta görev başlamadan eksik olan hazırlık; eksik yoksa `null`.
  String? missingPreparation({
    required bool isSimulation,
    required bool cameraRunning,
    required bool dockCalibrated,
  }) {
    if (isSimulation || this != MissionType.autoDockingCharge) return null;
    if (!cameraRunning) {
      return 'Bu görev robotun yerini kamerayla ölçer. Önce "GERÇEK KAMERAYI BAŞLAT"a basın.';
    }
    if (!dockCalibrated) {
      return 'İstasyonun yeri kayıtlı değil. Robotu istasyona oturtun, şarj başlayınca '
          '"Dock = burası"na basın, sonra robotu istasyondan en az 40 cm uzağa koyun.';
    }
    return null;
  }
}
