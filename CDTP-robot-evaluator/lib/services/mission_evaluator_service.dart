import '../models/mission_type.dart';
import '../models/test_result.dart';

/// Otomatik Hakem Değerlendirme Motoru Arayüzü (Faz 4 için temel iskelet)
abstract class IMissionEvaluatorService {
  /// Şu an yürütülen aktif görev
  MissionType? get activeMission;

  /// Testin çalışıp çalışmadığı
  bool get isEvaluating;

  /// Belirtilen görevi başlat
  void startMission(MissionType mission);

  /// Testi manuel veya erken durdur
  Future<TestResult> stopMission();

  /// Görev sonuç dinleyicisi
  Stream<TestResult> get resultStream;
}
