import 'dart:async';
import 'package:flutter/material.dart';
import 'package:share_plus/share_plus.dart';
import '../core/app_constants.dart';
import '../core/app_theme.dart';
import '../microservices/audit_report_service/audit_report_microservice.dart';
import '../models/evaluation_report.dart';
import '../models/test_result.dart';
import '../services/pdf_download_service.dart';
import '../services/robot_connection_service.dart';

/// Değiştirilemez Değerlendirme Raporu ve Jüri Ekranı (Ölçüt 4.4)
///
/// - Gerçek robot testleri ve simülasyon denemeleri birbirinden izole kasalarda tutulur.
/// - Her rapor SHA-256 içerik mührü + Ed25519 imza + hash zinciri taşır.
/// - Mühürlü raporlar tek dokunuşla telefona PDF olarak indirilebilir, paylaşılabilir veya silinebilir.
class ReportScreen extends StatefulWidget {
  const ReportScreen({super.key});

  @override
  State<ReportScreen> createState() => _ReportScreenState();
}

class _ReportScreenState extends State<ReportScreen> {
  final RobotConnectionService _connectionService = RobotConnectionService();
  AuditReportMicroservice get _audit => _connectionService.auditReportService;

  StreamSubscription<TestResult>? _resultSub;
  StreamSubscription<List<TestResult>>? _resultsListSub;
  StreamSubscription<List<EvaluationReport>>? _vaultSub;

  List<TestResult> _pending = const [];
  List<EvaluationReport> _realVault = const [];
  List<EvaluationReport> _simVault = const [];
  final Map<String, bool> _signatureOk = {};

  bool _showSimTab = false;
  bool _busy = false;
  bool _ready = false;

  @override
  void initState() {
    super.initState();
    _refreshPending();
    _resultSub = _connectionService.missionArbiter.resultStream.listen((_) {
      if (mounted) setState(_refreshPending);
    });
    _resultsListSub = _connectionService.missionArbiter.resultsListStream.listen((_) {
      if (mounted) setState(_refreshPending);
    });
    _vaultSub = _audit.vaultStream.listen((_) {
      if (mounted) {
        setState(() {
          _realVault = _audit.realReportsVault;
          _simVault = _audit.simReportsVault;
        });
        _verifyAll();
      }
    });
    _connectionService.ensureVaultInitialized().then((_) {
      if (!mounted) return;
      setState(() {
        _realVault = _audit.realReportsVault;
        _simVault = _audit.simReportsVault;
        _ready = true;
      });
      _verifyAll();
    });
  }

  @override
  void dispose() {
    _resultSub?.cancel();
    _resultsListSub?.cancel();
    _vaultSub?.cancel();
    super.dispose();
  }

  void _refreshPending() {
    final ofMode = _connectionService.missionArbiter.resultsForMode(
      isSimulation: _showSimTab,
    );
    _pending = AuditReportMicroservice.selectScoringResults(ofMode);
  }

  Future<void> _verifyAll() async {
    if (!mounted) return;
    setState(() {
      for (final r in _realVault) {
        _signatureOk[r.reportId] = r.signatureValid;
      }
      for (final r in _simVault) {
        _signatureOk[r.reportId] = r.signatureValid;
      }
    });
  }

  void _snack(String msg, {bool error = false, SnackBarAction? action}) {
    if (!mounted) return;
    ScaffoldMessenger.of(context).showSnackBar(SnackBar(
      content: Text(msg),
      backgroundColor: error ? AppTheme.failRed : AppTheme.successGreen,
      action: action,
    ));
  }

  Future<bool> _confirmDialog({
    required String title,
    required String message,
    required String confirmLabel,
    bool destructive = false,
  }) async {
    final res = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: AppTheme.darkCard,
        title: Text(title, style: const TextStyle(fontSize: 16)),
        content: Text(message, style: const TextStyle(fontSize: 13, color: Colors.white70)),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('İptal')),
          ElevatedButton(
            style: destructive
                ? ElevatedButton.styleFrom(
                    backgroundColor: AppTheme.failRed,
                    foregroundColor: Colors.white,
                  )
                : null,
            onPressed: () => Navigator.pop(ctx, true),
            child: Text(confirmLabel),
          ),
        ],
      ),
    );
    return res == true;
  }

  Future<void> _sealReport() async {
    final confirm = await _confirmDialog(
      title: _showSimTab ? 'Simülasyon raporu oluşturulsun mu?' : 'Raporu mühürle?',
      message: _showSimTab
          ? 'Bu rapor simülasyon deneme kasasına kaydedilir ve gerçek jüri kasasına karışmaz.'
          : 'Mühürlenen rapor imzalanır ve gerçek test kasasına yazılır. İçeriği sonradan değiştirilemez.',
      confirmLabel: _showSimTab ? 'Oluştur' : 'Mühürle',
    );
    if (!confirm) return;

    setState(() => _busy = true);
    try {
      final report = await _audit.generateReportForMode(isSimulation: _showSimTab);
      _snack('Rapor oluşturuldu: ${report.reportId}');
    } catch (e) {
      _snack('Rapor hatası: $e', error: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _clearPendingSession() async {
    if (_connectionService.missionArbiter.isEvaluating) {
      _snack('Aktif test devam ederken oturum temizlenemez.', error: true);
      return;
    }
    final confirm = await _confirmDialog(
      title: _showSimTab
          ? 'Simülasyon Oturumunu Temizle?'
          : 'Bekleyen Test Sonuçlarını Temizle?',
      message: _showSimTab
          ? 'Henüz raporlanmamış simülasyon denemeleri temizlenir. Gerçek robot verilerine dokunulmaz.'
          : 'Mühürlenmemiş gerçek robot test kararları temizlenir.',
      confirmLabel: 'Temizle',
      destructive: true,
    );
    if (!confirm) return;

    try {
      final removed = _connectionService.missionArbiter.clearPendingResults(
        isSimulation: _showSimTab,
      );
      setState(_refreshPending);
      _snack('$removed test sonucu oturumdan temizlendi.');
    } catch (e) {
      _snack('Temizleme hatası: $e', error: true);
    }
  }

  Future<void> _downloadPdf(EvaluationReport report) async {
    setState(() => _busy = true);
    try {
      final res = await _audit.downloadPdfToDevice(report.reportId);
      _snack(
        'PDF indirildi: ${res.displayPath}',
        action: res.contentUri != null
            ? SnackBarAction(
                label: 'AÇ',
                textColor: Colors.white,
                onPressed: () {
                  PdfDownloadService.openPdf(res);
                },
              )
            : null,
      );
    } catch (e) {
      _snack('PDF indirme hatası: $e', error: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _sharePdfAndJson(EvaluationReport report) async {
    setState(() => _busy = true);
    try {
      final paths = await _audit.exportReport(report.reportId);
      await SharePlus.instance.share(ShareParams(
        files: [XFile(paths.pdfPath), XFile(paths.jsonPath)],
        subject: report.reportId,
        text: 'ÇDTP ${AppConstants.groupName} raporu (PDF + İmzalı JSON): ${report.reportId}',
      ));
      _snack('PDF + İmzalı JSON paylaşıma hazır: ${paths.pdfPath}');
    } catch (e) {
      _snack('Paylaşım hatası: $e', error: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _deleteReport(EvaluationReport report) async {
    final confirm = await _confirmDialog(
      title: 'Rapor silinsin mi?',
      message: report.isSimulation
          ? '${report.reportId} simülasyon kasasından kalıcı olarak silinecek.'
          : '${report.reportId} gerçek test kasasından kalıcı olarak silinecek. (Önceki raporlardan biri aradan silinirse kalan raporların zincir bağlantısı bozulabilir.)',
      confirmLabel: 'Sil',
      destructive: true,
    );
    if (!confirm) return;

    setState(() => _busy = true);
    try {
      final ok = await _audit.deleteReport(report.reportId);
      if (ok) {
        _snack('Rapor silindi: ${report.reportId}');
      } else {
        _snack('Rapor bulunamadı.', error: true);
      }
    } catch (e) {
      _snack('Silme hatası: $e', error: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _clearActiveVault() async {
    final activeList = _showSimTab ? _simVault : _realVault;
    if (activeList.isEmpty) return;

    final confirm = await _confirmDialog(
      title: _showSimTab ? 'Tüm Simülasyon Raporları Silinsin mi?' : 'Tüm Gerçek Test Raporları Silinsin mi?',
      message: _showSimTab
          ? 'Simülasyon kasasındaki ${activeList.length} raporun tamamı silinecek. Gerçek robot kasasına dokunulmaz.'
          : 'Gerçek test kasasındaki ${activeList.length} raporun tamamı kalıcı olarak silinecek. Jüri öncesi deneme kayıtlarını temizlemek için uygundur.',
      confirmLabel: 'Tümünü Sil',
      destructive: true,
    );
    if (!confirm) return;

    setState(() => _busy = true);
    try {
      final count = await _audit.clearVault(isSimulation: _showSimTab);
      _snack('$count rapor kasadan silindi.');
    } catch (e) {
      _snack('Kasa temizleme hatası: $e', error: true);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final pendingScore = _pending.fold<int>(0, (s, r) => s + r.score);
    final pendingMax = AuditReportMicroservice.maxScoreFor(_pending);
    final activeVault = _showSimTab ? _simVault : _realVault;
    final activeCorrupted = _showSimTab ? _audit.simCorruptedFiles : _audit.realCorruptedFiles;
    final chainOk = _showSimTab ? _audit.verifySimChain() : _audit.verifyRealChain();

    return Scaffold(
      appBar: AppBar(title: const Text('Raporlar & Dijital Mühür')),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          _buildVaultSwitch(),
          const SizedBox(height: 14),
          if (_ready && activeCorrupted.isNotEmpty)
            Container(
              margin: const EdgeInsets.only(bottom: 12),
              padding: const EdgeInsets.all(10),
              decoration: BoxDecoration(
                color: AppTheme.failRed.withValues(alpha: 0.15),
                borderRadius: BorderRadius.circular(10),
                border: Border.all(color: AppTheme.failRed),
              ),
              child: Text(
                'UYARI: Kasada bozuk/tahrif edilmiş dosya tespit edildi: ${activeCorrupted.join(", ")}',
                style: const TextStyle(fontSize: 12, color: AppTheme.failRed),
              ),
            ),
          if (_ready && !_audit.isPersistent)
            Container(
              margin: const EdgeInsets.only(bottom: 12),
              padding: const EdgeInsets.all(10),
              decoration: BoxDecoration(
                color: AppTheme.accentOrange.withValues(alpha: 0.15),
                borderRadius: BorderRadius.circular(10),
                border: Border.all(color: AppTheme.accentOrange),
              ),
              child: const Text(
                'Kalıcı depolama kullanılamıyor. Raporlar yalnız bu oturumda tutulur.',
                style: TextStyle(fontSize: 12, color: AppTheme.accentOrange),
              ),
            ),
          _sectionTitle(
            _showSimTab
                ? 'BEKLEYEN SİMÜLASYON DENEMELERİ'
                : 'MÜHÜRLENMEMİŞ GERÇEK HAKEM KARARLARI',
          ),
          const SizedBox(height: 8),
          if (_pending.isEmpty)
            _emptyBox(_showSimTab
                ? 'Henüz tamamlanmış simülasyon testi yok. Simülasyon sonuçları gerçek jüri kasasına karışmaz.'
                : 'Henüz tamamlanmış gerçek robot testi yok. Rapor yalnız hakem motorunun gerçek kararlarından oluşur.')
          else ...[
            Text(
              'Her görevin son kararı, Görev 4 için son seri • Görev puanı: $pendingScore / $pendingMax',
              style: const TextStyle(fontSize: 12, color: AppTheme.textMuted),
            ),
            const SizedBox(height: 8),
            ..._pending.map(_buildResultTile),
            const SizedBox(height: 8),
            SizedBox(
              width: double.infinity,
              child: ElevatedButton.icon(
                icon: _busy
                    ? const SizedBox(
                        width: 16, height: 16, child: CircularProgressIndicator(strokeWidth: 2))
                    : const Icon(Icons.verified_user_outlined),
                label: Text(
                  _showSimTab ? 'SİMÜLASYON RAPORU OLUŞTUR' : 'RAPORU MÜHÜRLE VE İMZALA',
                ),
                onPressed: _busy || !_ready ? null : _sealReport,
              ),
            ),
            const SizedBox(height: 8),
            SizedBox(
              width: double.infinity,
              child: OutlinedButton.icon(
                style: OutlinedButton.styleFrom(
                  foregroundColor: AppTheme.accentOrange,
                  side: const BorderSide(color: AppTheme.accentOrange),
                ),
                icon: const Icon(Icons.cleaning_services_outlined, size: 16),
                label: Text(
                  _showSimTab
                      ? 'SİMÜLASYON OTURUMUNU TEMİZLE'
                      : 'BEKLEYEN DENEMELERİ TEMİZLE',
                ),
                onPressed: _busy ? null : _clearPendingSession,
              ),
            ),
          ],
          const SizedBox(height: 20),
          Row(
            children: [
              Expanded(
                child: _sectionTitle(
                  _showSimTab
                      ? 'SİMÜLASYON RAPOR KASASI (${activeVault.length})'
                      : 'GERÇEK JÜRİ RAPOR KASASI (${activeVault.length})',
                ),
              ),
              if (activeVault.length > 1)
                Padding(
                  padding: const EdgeInsets.only(right: 8),
                  child: Text(
                    chainOk ? 'Zincir ✓' : 'Zincir KIRIK',
                    style: TextStyle(
                      fontSize: 11,
                      fontWeight: FontWeight.bold,
                      color: chainOk ? AppTheme.successGreen : AppTheme.failRed,
                    ),
                  ),
                ),
              if (activeVault.isNotEmpty)
                TextButton.icon(
                  style: TextButton.styleFrom(
                    foregroundColor: AppTheme.failRed,
                    padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
                    minimumSize: Size.zero,
                    tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                  ),
                  icon: const Icon(Icons.delete_sweep_outlined, size: 16),
                  label: const Text('Tümünü Sil', style: TextStyle(fontSize: 11)),
                  onPressed: _busy ? null : _clearActiveVault,
                ),
            ],
          ),
          const SizedBox(height: 8),
          if (activeVault.isEmpty)
            _emptyBox(_showSimTab
                ? 'Simülasyon kasasında kayıtlı rapor yok.'
                : 'Gerçek jüri kasasında mühürlü rapor yok.')
          else
            ...activeVault.reversed.map(_buildSealedCard),
        ],
      ),
    );
  }

  Widget _buildVaultSwitch() {
    return Container(
      padding: const EdgeInsets.all(4),
      decoration: BoxDecoration(
        color: AppTheme.darkCard,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: Colors.white12),
      ),
      child: Row(
        children: [
          Expanded(
            child: _vaultTabButton(
              isSim: false,
              icon: Icons.verified_user,
              label: 'Gerçek Robot (${_realVault.length})',
              activeColor: AppTheme.primaryTeal,
            ),
          ),
          const SizedBox(width: 4),
          Expanded(
            child: _vaultTabButton(
              isSim: true,
              icon: Icons.science_outlined,
              label: 'Simülasyon (${_simVault.length})',
              activeColor: AppTheme.accentOrange,
            ),
          ),
        ],
      ),
    );
  }

  Widget _vaultTabButton({
    required bool isSim,
    required IconData icon,
    required String label,
    required Color activeColor,
  }) {
    final selected = _showSimTab == isSim;
    return InkWell(
      borderRadius: BorderRadius.circular(9),
      onTap: () {
        if (_showSimTab != isSim) {
          setState(() {
            _showSimTab = isSim;
            _refreshPending();
          });
        }
      },
      child: Container(
        padding: const EdgeInsets.symmetric(vertical: 9, horizontal: 8),
        decoration: BoxDecoration(
          color: selected ? activeColor.withValues(alpha: 0.18) : Colors.transparent,
          borderRadius: BorderRadius.circular(9),
          border: Border.all(
            color: selected ? activeColor : Colors.transparent,
          ),
        ),
        child: Row(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            Icon(icon, size: 15, color: selected ? activeColor : AppTheme.textMuted),
            const SizedBox(width: 6),
            Flexible(
              child: Text(
                label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(
                  fontSize: 12,
                  fontWeight: selected ? FontWeight.bold : FontWeight.w500,
                  color: selected ? activeColor : AppTheme.textMuted,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _sectionTitle(String t) => Text(
        t,
        style: const TextStyle(
          fontSize: 12,
          fontWeight: FontWeight.bold,
          letterSpacing: 0.8,
          color: AppTheme.primaryTeal,
        ),
      );

  Widget _emptyBox(String msg) => Container(
        padding: const EdgeInsets.all(14),
        decoration: BoxDecoration(
          color: AppTheme.darkCard,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(color: Colors.white12),
        ),
        child: Text(msg, style: const TextStyle(fontSize: 12, color: AppTheme.textMuted)),
      );

  Widget _buildSealedCard(EvaluationReport r) {
    final sig = _signatureOk[r.reportId];
    final valid = sig == true;
    final color = sig == null
        ? AppTheme.textMuted
        : (valid ? AppTheme.successGreen : AppTheme.failRed);
    return Card(
      margin: const EdgeInsets.only(bottom: 10),
      child: ExpansionTile(
        tilePadding: const EdgeInsets.only(left: 12, right: 6),
        leading: Icon(
          r.isSimulation
              ? Icons.science
              : (valid ? Icons.verified : Icons.gpp_maybe),
          color: r.isSimulation ? AppTheme.accentOrange : color,
        ),
        title: Text(
          r.reportId,
          style: const TextStyle(fontSize: 13, fontWeight: FontWeight.bold),
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
        ),
        subtitle: Text(
          '${r.createdAt.toLocal().toString().split('.').first} • '
          '${r.totalScore}/${r.maxScore} • '
          '${sig == null ? "doğrulanıyor…" : (valid ? "imza geçerli" : "İMZA/MÜHÜR GEÇERSİZ")}',
          style: TextStyle(fontSize: 11, color: color),
        ),
        trailing: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            IconButton(
              tooltip: 'PDF İndir',
              icon: const Icon(Icons.download_rounded, size: 20, color: AppTheme.primaryTeal),
              constraints: const BoxConstraints(minWidth: 34, minHeight: 34),
              padding: EdgeInsets.zero,
              onPressed: _busy || !valid ? null : () => _downloadPdf(r),
            ),
            IconButton(
              tooltip: 'Raporu Sil',
              icon: const Icon(Icons.delete_outline, size: 20, color: AppTheme.failRed),
              constraints: const BoxConstraints(minWidth: 34, minHeight: 34),
              padding: EdgeInsets.zero,
              onPressed: _busy ? null : () => _deleteReport(r),
            ),
            const Icon(Icons.expand_more, size: 20, color: AppTheme.textMuted),
          ],
        ),
        childrenPadding: const EdgeInsets.fromLTRB(12, 0, 12, 12),
        children: [
          ...r.results.map(_buildResultTile),
          const SizedBox(height: 6),
          _monoLine('SHA-256', r.digitalSealHash),
          _monoLine('Önceki', r.previousReportHash ?? '— (ilk rapor)'),
          _monoLine('Anahtar', r.publicKeyFingerprint ?? '—'),
          const SizedBox(height: 10),
          SizedBox(
            width: double.infinity,
            child: ElevatedButton.icon(
              icon: const Icon(Icons.download_rounded, size: 18),
              label: const Text('TELEFONA PDF İNDİR'),
              onPressed: _busy || !valid ? null : () => _downloadPdf(r),
            ),
          ),
          const SizedBox(height: 8),
          Row(
            children: [
              Expanded(
                child: OutlinedButton.icon(
                  icon: const Icon(Icons.share_outlined, size: 16),
                  label: const Text('PDF + JSON PAYLAŞ', style: TextStyle(fontSize: 11)),
                  onPressed: _busy || !valid ? null : () => _sharePdfAndJson(r),
                ),
              ),
              const SizedBox(width: 8),
              OutlinedButton.icon(
                style: OutlinedButton.styleFrom(
                  foregroundColor: AppTheme.failRed,
                  side: const BorderSide(color: AppTheme.failRed),
                ),
                icon: const Icon(Icons.delete_outline, size: 16),
                label: const Text('SİL', style: TextStyle(fontSize: 11)),
                onPressed: _busy ? null : () => _deleteReport(r),
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _monoLine(String k, String v) => Padding(
        padding: const EdgeInsets.only(bottom: 4),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SizedBox(
              width: 60,
              child: Text(k, style: const TextStyle(fontSize: 10, color: AppTheme.textMuted)),
            ),
            Expanded(
              child: SelectableText(
                v,
                style: const TextStyle(fontFamily: 'monospace', fontSize: 10, color: AppTheme.primaryTeal),
              ),
            ),
          ],
        ),
      );

  Widget _buildResultTile(TestResult r) {
    return Card(
      margin: const EdgeInsets.only(bottom: 8),
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Expanded(
                  child: Text(
                    '${r.testId} • ${r.missionType.code}: ${r.missionType.title}',
                    style: const TextStyle(fontWeight: FontWeight.bold, fontSize: 13),
                  ),
                ),
                const SizedBox(width: 6),
                Container(
                  padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
                  decoration: BoxDecoration(
                    color: r.isPassed
                        ? AppTheme.successGreen.withValues(alpha: 0.2)
                        : AppTheme.failRed.withValues(alpha: 0.2),
                    borderRadius: BorderRadius.circular(6),
                  ),
                  child: Text(
                    '+${r.score} Puan',
                    style: TextStyle(
                      fontSize: 11,
                      fontWeight: FontWeight.bold,
                      color: r.isPassed ? AppTheme.successGreen : AppTheme.failRed,
                    ),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 6),
            Text(
              r.summaryNotes,
              style: const TextStyle(fontSize: 12, color: AppTheme.textLight),
            ),
            const SizedBox(height: 4),
            Wrap(
              spacing: 12,
              children: [
                Text(
                  'Süre: ${r.elapsedSeconds.toStringAsFixed(1)}s',
                  style: const TextStyle(fontSize: 11, color: AppTheme.textMuted),
                ),
                if (r.measuredDistanceMeters != null) ...[
                  Text(
                    'Mesafe: ${r.measuredDistanceMeters!.toStringAsFixed(2)}m',
                    style: const TextStyle(fontSize: 11, color: AppTheme.textMuted),
                  ),
                ],
                if (r.maxPitchDeviationDeg != null) ...[
                  Text(
                    'Maks Eğim: ${r.maxPitchDeviationDeg!.toStringAsFixed(1)}°',
                    style: const TextStyle(fontSize: 11, color: AppTheme.textMuted),
                  ),
                ],
              ],
            ),
          ],
        ),
      ),
    );
  }
}
