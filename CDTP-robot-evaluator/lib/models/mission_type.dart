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
}
