import 'dart:io';
import 'dart:typed_data';
import 'package:flutter_test/flutter_test.dart';
import 'package:robot_evaluator/rust/robot_core_bridge.dart';

void main() {
  test('Rust FFI (robot_core.dll) simülasyon/gerçek ayrımı, AprilTag, hakem, PDF ve silme uçtan uca çalışır', () {
    final tempDir = Directory.systemTemp.createTempSync('cdtp_flutter_rust_test_');
    final bridge = RobotCoreBridge();
    bridge.initEngine(vaultDir: tempDir.path, requireHmac: false);

    // 1. Simülasyon köprüsü & 60 Hz adım
    final simSnap = bridge.connectSimulation();
    expect(simSnap['connection_status'], equals('connected'));
    bridge.simControl('input', forward: 0.8, turn: 0.0, brake: false);
    final step = bridge.simStep(0.016, emitTelemetry: true);
    expect(step['simulation'], isNotNull);

    // 2. Saf Rust AprilTag boş gri kare işleme (640x480 YUV420 Y-düzlemi)
    final emptyGray = Uint8List(640 * 480);
    final visionRes = bridge.processCameraFrame(emptyGray, 640, 480, 640, format: 0);
    expect(visionRes['pose']['source'], equals('apriltagCamera'));
    expect(visionRes['pose']['is_marker_detected'], isFalse);

    // 3. Simülasyon modunda hakem başlat -> durdur -> sim kasasına rapor üret
    bridge.arbiterStart('GÖREV_1');
    final simRes = bridge.arbiterStop();
    expect(simRes['mission_code'], equals('GÖREV_1'));
    expect(simRes['is_simulation'], isTrue);

    final simReport = bridge.reportGenerate();
    expect(simReport['is_simulation'], isTrue);
    expect(simReport['report_id'].toString().startsWith('SIM-RAPOR-'), isTrue);
    expect(simReport['digital_seal_hash'].toString().length, equals(64));
    expect(simReport['signature_ed25519'], isNotNull);

    // Gerçek kasa boş, sim kasasında 1 rapor var
    final list = bridge.reportList();
    expect(list['persistent'], isTrue);
    expect((list['real_reports'] as List).isEmpty, isTrue);
    expect((list['sim_reports'] as List).length, equals(1));
    expect((list['reports'] as List).single['signature_valid'], isTrue);

    final exported = bridge.reportExport(simReport['report_id'] as String);
    final pdfFile = File(exported['pdf_path'] as String);
    final jsonFile = File(exported['json_path'] as String);
    expect(pdfFile.existsSync(), isTrue);
    expect(jsonFile.existsSync(), isTrue);
    expect(pdfFile.readAsBytesSync().sublist(0, 5), equals('%PDF-'.codeUnits));

    // 4. Simülasyon oturumu temizleme ve tekil rapor silme
    final clearedPending = bridge.arbiterClearResults(isSimulation: true);
    expect(clearedPending['removed'], equals(1));
    expect(bridge.reportDelete(simReport['report_id'] as String), isTrue);
    expect((bridge.reportList()['sim_reports'] as List).isEmpty, isTrue);

    // 5. Gerçek mod simüle edilmeden doğrudan gerçek kasa kontrolü (boşken hata vermeli)
    expect(() => bridge.reportGenerateForMode(isSimulation: false), throwsStateError);
    expect(bridge.reportClearVault(isSimulation: false), equals(0));

    bridge.disconnect();
    tempDir.deleteSync(recursive: true);
  });
}
