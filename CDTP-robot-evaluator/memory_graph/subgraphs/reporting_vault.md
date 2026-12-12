# Alt-Graf: Mühürlü Raporlama, Kasa İzolasyonu ve PDF (`reporting_vault`)

> **Kapsam:** `rust_core/src/report.rs`, `lib/microservices/audit_report_service/audit_report_microservice.dart`, `lib/models/evaluation_report.dart`, `lib/services/pdf_download_service.dart`, `lib/services/report_service.dart`, `android/.../MainActivity.kt`.

---

## Lokal Bağlantı Grafı

```mermaid
flowchart LR
    ARM["AuditReportMicroservice"] -->|reportGenerateForMode / List / Export / Delete| REP_R["report.rs (AuditReportVault)"]
    REP_R -->|Gerçek| VAULT["Documents/cdtp_grup27_raporlar/RAPOR-*.report.json"]
    REP_R -->|Simülasyon| SIMV[".../sim_reports/SIM-RAPOR-*.report.json"]
    REP_R -->|Export| FILES[".pdf (krilla + DejaVuSans) & .signed.json"]
    FILES -->|share_plus| SHARE["ReportScreen (Birlikte Paylaşım)"]
    ARM -->|downloadPdfToDevice| PDS["PdfDownloadService"]
    PDS -->|MethodChannel| KT["MainActivity.kt (MediaStore Downloads)"]
```

---

## Düğümler ve Kriptografik Sözleşme

| Düğüm ID | Dosya | Ana Semboller | Kritik Değişmezler |
|---|---|---|---|
| `rust:report` | `rust_core/src/report.rs` | `AuditReportVault`, `ExportPaths` | Kanonik JSON → SHA-256 mühür + Ed25519 imza + `previous_report_hash` zinciri; `krilla` PDF üretimi |
| `dart:ms/audit_report` | `lib/microservices/audit_report_service/audit_report_microservice.dart` | `AuditReportMicroservice`, `ReportExportPaths` | `realReportsVault` & `simReportsVault` ayrı tutulur; `corruptedFiles` listelenir |
| `dart:models/evaluation_report` | `lib/models/evaluation_report.dart` | `EvaluationReport` | `schemaVersion = 2`, `createdAt` UTC, `signatureValid` |
| `dart:svc/pdf_download_service` | `lib/services/pdf_download_service.dart` | `PdfDownloadService`, `PdfDownloadResult` | Channel: `tr.edu.yildiz.eef.robot_evaluator/pdf_downloader` |
| `android:main_activity` | `android/.../MainActivity.kt` | `MainActivity`, `savePdfToDownloads`, `openUri` | Android Q+ `MediaStore.Downloads`, altı `DIRECTORY_DOWNLOADS` |

---

## Değişmezler (Ö4.4)
1. **Tam İzolasyon:** Simülasyon verisi `SIM-RAPOR-*` ön ekiyle `sim_reports/` kasasına, gerçek robot verisi `RAPOR-*` olarak ana kasaya yazılır; üzerine yazma yasaktır.
2. **Bozuk Dosya Görünürlüğü (Denetim #10):** Kasada tahrif edilmiş veya ayrıştırılamayan `.report.json` varsa sessizce yutulmaz; `corrupted_files` / `sim_corrupted_files` UI'da uyarılır.
3. **Çift Export & Paylaşım:** `reportExport` hem `.pdf` hem `.signed.json` yolunu döner; `ReportScreen` paylaşım sırasında ikisini birlikte ekler.
4. **Puan Hesabı:** `select_scoring_results()` G1–G3 son sonucu + G4 son 4 denemelik seri (tavan 35P) seçer; `executed_at` daima UTC (`Z`) yazılır.
