import 'dart:async';
import '../../core/app_constants.dart';
import '../../models/evaluation_report.dart';
import '../../models/mission_type.dart';
import '../../models/test_result.dart';
import '../../rust/robot_core_bridge.dart';
import '../../services/pdf_download_service.dart';

class ReportExportPaths {
  final String pdfPath;
  final String jsonPath;
  const ReportExportPaths({required this.pdfPath, required this.jsonPath});
}

/// Rust çekirdeğindeki (`rust_core/src/report.rs`) SHA-256 + Ed25519 + krilla PDF
/// kasa servisini Dart UI ekranına bağlar (Gerçek & Simülasyon kasaları izole).
class AuditReportMicroservice {
  static final AuditReportMicroservice _instance = AuditReportMicroservice._internal();
  factory AuditReportMicroservice() => _instance;
  AuditReportMicroservice._internal();

  final RobotCoreBridge _bridge = RobotCoreBridge();
  final StreamController<List<EvaluationReport>> _vaultController =
      StreamController<List<EvaluationReport>>.broadcast();

  List<EvaluationReport> _sealedReportsVault = [];
  List<EvaluationReport> _realReportsVault = [];
  List<EvaluationReport> _simReportsVault = [];
  List<String> _corruptedFiles = [];
  List<String> _realCorruptedFiles = [];
  List<String> _simCorruptedFiles = [];
  bool _persistent = false;
  bool _chainValid = true;
  bool _realChainValid = true;
  bool _simChainValid = true;

  List<EvaluationReport> get sealedReportsVault => List.unmodifiable(_sealedReportsVault);
  List<EvaluationReport> get realReportsVault => List.unmodifiable(_realReportsVault);
  List<EvaluationReport> get simReportsVault => List.unmodifiable(_simReportsVault);
  List<String> get corruptedFiles => List.unmodifiable(_corruptedFiles);
  List<String> get realCorruptedFiles => List.unmodifiable(_realCorruptedFiles);
  List<String> get simCorruptedFiles => List.unmodifiable(_simCorruptedFiles);
  Stream<List<EvaluationReport>> get vaultStream => _vaultController.stream;
  bool get isPersistent => _persistent;

  static List<TestResult> selectScoringResults(List<TestResult> all) {
    final selected = <TestResult>[];
    for (final m in [
      MissionType.staticBalance,
      MissionType.wearableControl,
      MissionType.autoDockingCharge,
    ]) {
      final ofMission = all.where((r) => r.missionType == m).toList();
      if (ofMission.isNotEmpty) selected.add(ofMission.last);
    }
    final g4 = all.where((r) => r.missionType == MissionType.integratedMission).toList();
    if (g4.isNotEmpty) {
      var start = g4.lastIndexWhere((r) => r.testId == 'G4-DENEME-1');
      if (start < 0) start = (g4.length - 4).clamp(0, g4.length);
      final series = g4.sublist(start);
      selected.addAll(series.length > 4 ? series.sublist(series.length - 4) : series);
    }
    return selected;
  }

  static int maxScoreFor(List<TestResult> selected) {
    final missions = selected.map((r) => r.missionType).toSet();
    var max = 0;
    for (final m in missions) {
      max += m == MissionType.integratedMission
          ? 4 * AppConstants.pointsPerSubTest
          : AppConstants.pointsPerSubTest;
    }
    return max;
  }

  List<EvaluationReport> _parseReports(dynamic raw) {
    final list = (raw as List<dynamic>?) ?? const [];
    return list.map((item) {
      final m = item as Map<String, dynamic>;
      return EvaluationReport.fromJson(
        Map<String, dynamic>.from(m['report'] as Map),
        signatureValid: m['signature_valid'] as bool? ?? false,
      );
    }).toList();
  }

  Future<void> refreshVault() async {
    final data = _bridge.reportList();
    _persistent = data['persistent'] as bool? ?? false;
    _realChainValid = data['chain_valid'] as bool? ?? true;
    _simChainValid = data['sim_chain_valid'] as bool? ?? true;
    _chainValid = _realChainValid;

    _realCorruptedFiles =
        (data['corrupted_files'] as List<dynamic>?)?.map((e) => e.toString()).toList() ??
            const [];
    _simCorruptedFiles =
        (data['sim_corrupted_files'] as List<dynamic>?)?.map((e) => e.toString()).toList() ??
            const [];
    _corruptedFiles = _realCorruptedFiles;

    if (data['real_reports'] is List || data['sim_reports'] is List) {
      _realReportsVault = _parseReports(data['real_reports']);
      _simReportsVault = _parseReports(data['sim_reports']);
      _sealedReportsVault = [..._realReportsVault, ..._simReportsVault];
    } else {
      _sealedReportsVault = _parseReports(data['reports']);
      _realReportsVault = _sealedReportsVault.where((r) => !r.isSimulation).toList();
      _simReportsVault = _sealedReportsVault.where((r) => r.isSimulation).toList();
    }

    if (!_vaultController.isClosed) {
      _vaultController.add(List.unmodifiable(_sealedReportsVault));
    }
  }

  Future<EvaluationReport> generateReport() async {
    final json = _bridge.reportGenerate();
    await refreshVault();
    return EvaluationReport.fromJson(json, signatureValid: true);
  }

  Future<EvaluationReport> generateReportForMode({required bool isSimulation}) async {
    final json = _bridge.reportGenerateForMode(isSimulation: isSimulation);
    await refreshVault();
    return EvaluationReport.fromJson(json, signatureValid: true);
  }

  Future<bool> deleteReport(String reportId) async {
    final ok = _bridge.reportDelete(reportId);
    await refreshVault();
    return ok;
  }

  Future<int> clearVault({required bool isSimulation}) async {
    final deleted = _bridge.reportClearVault(isSimulation: isSimulation);
    await refreshVault();
    return deleted;
  }

  bool verifyChain() => _chainValid;
  bool verifyRealChain() => _realChainValid;
  bool verifySimChain() => _simChainValid;

  Future<ReportExportPaths> exportReport(String reportId) async {
    final data = _bridge.reportExport(reportId);
    return ReportExportPaths(
      pdfPath: data['pdf_path']?.toString() ?? '',
      jsonPath: data['json_path']?.toString() ?? '',
    );
  }

  Future<PdfDownloadResult> downloadPdfToDevice(String reportId) async {
    final paths = await exportReport(reportId);
    return PdfDownloadService.savePdfToDownloads(
      sourcePath: paths.pdfPath,
      fileName: '$reportId.pdf',
    );
  }

  void dispose() {
    _vaultController.close();
  }
}
