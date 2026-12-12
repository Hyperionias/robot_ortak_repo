import '../models/evaluation_report.dart';
import '../models/test_result.dart';

/// Değiştirilemez Raporlama Servisi Arayüzü (Ölçüt 4.4)
abstract class IReportService {
  /// Test sonuçlarından imzalı, mühürlü ve kalıcı rapor üret
  Future<EvaluationReport> generateReport({
    required List<TestResult> results,
    Map<String, dynamic> telemetrySummary,
    String? visionLogSha256,
    int visionFrameCount,
  });

  /// İçerik mührü (SHA-256) kontrolü
  bool verifyReportSeal(EvaluationReport report);

  /// İçerik mührü + Ed25519 imza kontrolü
  Future<bool> verifyReportSignature(EvaluationReport report);

  /// Raporu PDF + JSON olarak dışa aktar; PDF dosya yolunu döndür
  Future<String> exportReportAsPdf(EvaluationReport report);
}
