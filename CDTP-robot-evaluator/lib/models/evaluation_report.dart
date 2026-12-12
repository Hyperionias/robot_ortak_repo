import '../core/app_constants.dart';
import 'test_result.dart';

/// Ölçüt 4.4: Değiştirilemez ve Dijital Olarak Mühürlenmiş Sonuç Raporu
/// Mühürleme (SHA-256), Ed25519 imzalama, doğrulama ve PDF üretimi
/// tamamen Rust çekirdeğinde (`rust_core/src/report.rs`) yürütülür.
class EvaluationReport {
  static const int schemaVersion = 2;

  final String reportId;
  final String groupName;
  final String moduleResponsible;
  final DateTime createdAt;
  final List<TestResult> results;
  final int totalScore;
  final int maxScore;
  final bool isOverallPassed;
  final Map<String, dynamic> telemetrySummary;
  final String? visionLogSha256;
  final int visionFrameCount;
  final String? previousReportHash;
  final String digitalSealHash;
  final String? signatureBase64;
  final String? publicKeyBase64;
  final bool signatureValid;
  final bool isSimulation;

  const EvaluationReport({
    required this.reportId,
    this.groupName = AppConstants.groupName,
    this.moduleResponsible = AppConstants.moduleResponsible,
    required this.createdAt,
    required this.results,
    required this.totalScore,
    this.maxScore = AppConstants.totalEvaluationScore,
    required this.isOverallPassed,
    this.telemetrySummary = const {},
    this.visionLogSha256,
    this.visionFrameCount = 0,
    this.previousReportHash,
    required this.digitalSealHash,
    this.signatureBase64,
    this.publicKeyBase64,
    this.signatureValid = false,
    this.isSimulation = false,
  });

  bool get isSigned => signatureBase64 != null && publicKeyBase64 != null;

  String? get publicKeyFingerprint {
    if (publicKeyBase64 == null || publicKeyBase64!.isEmpty) return null;
    final clean = publicKeyBase64!;
    return clean.length > 20 ? '${clean.substring(0, 16)}...' : clean;
  }

  factory EvaluationReport.fromJson(
    Map<String, dynamic> json, {
    bool signatureValid = false,
  }) {
    final rawResults = (json['results'] as List<dynamic>?) ?? [];
    return EvaluationReport(
      reportId: json['report_id'] as String? ?? 'REP-000',
      groupName: json['group_name'] as String? ?? AppConstants.groupName,
      moduleResponsible:
          json['module_responsible'] as String? ?? AppConstants.moduleResponsible,
      createdAt:
          DateTime.tryParse(json['created_at'] as String? ?? '') ?? DateTime.now().toUtc(),
      results: rawResults.map((r) => TestResult.fromJson(r as Map<String, dynamic>)).toList(),
      totalScore: (json['total_score'] as num?)?.toInt() ?? 0,
      maxScore: (json['max_score'] as num?)?.toInt() ?? AppConstants.totalEvaluationScore,
      isOverallPassed: json['is_overall_passed'] as bool? ?? false,
      telemetrySummary:
          Map<String, dynamic>.from(json['telemetry_summary'] as Map? ?? const {}),
      visionLogSha256: json['vision_log_sha256'] as String?,
      visionFrameCount: (json['vision_frame_count'] as num?)?.toInt() ?? 0,
      previousReportHash: json['previous_report_hash'] as String?,
      digitalSealHash: json['digital_seal_hash'] as String? ?? '',
      signatureBase64: json['signature_ed25519'] as String?,
      publicKeyBase64: json['public_key_ed25519'] as String?,
      signatureValid: signatureValid,
      isSimulation: json['is_simulation'] as bool? ?? false,
    );
  }
}
