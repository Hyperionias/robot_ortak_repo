# Sözleşmeler, Mimari Kararlar (ADR) ve Bilinen Kaymalar

> Bu dosya, tekrar tekrar uzun açıklama okunmasını önlemek için kritik mimari kararları ve kod-doküman farklarını (drift) özetler.

---

## 1. Mimari Karar Kayıtları (ADR)

| ID | Tarih | Karar | Gerekçe & Etkilenen Düğümler |
|---|---|---|---|
| **ADR-001** | 2026-11-27 | **%100 Saf Rust Çekirdeğine Geçiş** | `opencv_dart` C++/MSVC derleme yükünü ve Dart tarafındaki güvenlik/hakem tekrarlarını kaldırmak için CV, ağ, OWASP, hakem, simülasyon ve PDF (`krilla`) `rust_core/` içine taşındı (`lib/rust/robot_core_bridge.dart`, `rust_core/src/ffi.rs`). |
| **ADR-002** | 2026-11-27 | **AprilTag (`Tag36H11`, ID `0`, `8×8 cm`) + 3×3 Düzlemsel Homografi** | Eğik tripod açısında 2B piksel-metre ölçekleme hatasını önlemek için 4 köşeden 8×8 Gauss eliminasyonu ile `H_origin_inv` zemin projeksiyonu seçildi (`rust_core/src/vision.rs`). |
| **ADR-003** | 2026-11-27 | **Gerçek & Simülasyon Çift İzole Rapor Kasası** | Jüri raporlarının simülasyon denemeleriyle kirlenmesini önlemek için `vault` (`RAPOR-*`) ve `sim_vault` (`sim_reports/SIM-RAPOR-*`) ayrıldı (`rust_core/src/report.rs`, `ffi.rs`). |
| **ADR-004** | 2026-11-27 | **11 Denetim Maddesinin Çözümü (`AUDIT_REPORT.md`)** | Homografi, 800 ms kamera kararlılığı (sonra sürekli AF'ye evrildi), `dispose()` + `WAKE_LOCK`, TCP satır tamponu & UDP el sıkışma, G1–G4 hakem açıkları, katı HMAC, `.pdf + .signed.json` çift paylaşım ve `corrupted_files` uyarısı uygulandı. |
| **ADR-005** | 2026-11-27 | **720p Sürekli AF + Dokunarak Odaklama + İsteğe Bağlı Kilit** | Çalışma ağacındaki güncelleme ile başlangıç kilidi yerine `ResolutionPreset.high`, `FocusMode.auto`, `focusAt()`, `triggerAutoFocus()` ve `toggleFocusLock()` eklendi (`aruco_camera_tracker.dart`, `live_camera_panel.dart`). |
| **ADR-006** | 2026-11-27 | **Windows Türkçe Karakter (`ç`) İçin `subst` Derleme Hattı** | Flutter/Gradle/NDK araçlarının `ç` içeren yolda çökmesini önlemek için `build_and_install.ps1` ve testler geçici ASCII sürücü (`P:`, `X:`...) üzerinde yürütülür. |

---

## 2. Çekirdek Veri Sözleşmeleri
- **FFI Zarfı:** Her `robot_core_*` çağrısı (create/destroy/free_string hariç) `{"ok": true, "data": ...}` veya `{"ok": false, "error": "..."}` JSON stringi döner; caller `robot_core_free_string` çağırmak zorundadır.
- **Snapshot Sözleşmesi (`snapshot_json()`):** `mode`, `connection_status`, `host`, `port`, `protocol`, `latest_telemetry`, `telemetry_analytics`, `vision_pose`, `vision_detection_rate`, `vision_dock_calibrated`, `vision_recording`, `vision_frame_count`, `arbiter_progress`, `arbiter_results`, `g4_passed_trials`, `g4_trial_results`, `simulation`, `transport_metrics`.
- **Android MethodChannel:** `tr.edu.yildiz.eef.robot_evaluator/pdf_downloader` → `savePdfToDownloads(sourcePath, fileName)` ve `openContentUri(uri, mimeType)`.
- **Puanlama Sözleşmesi:** `selectScoringResults` G1, G2, G3'ten son 1'er sonuç (5'er puan) + G4'ten son 4 denemelik seri (4×5=20 puan) → toplam tavan 35 puan (Ö4 rubrik alt testleri 20 puan).

---

## 3. Bilinen Doküman / Konfigürasyon Kaymaları (Drifts)

| Kayma Alanı | Doküman / Eski Konfigürasyon | Gerçek Çalışan Kod |
|---|---|---|
| **Görsel İşaretçi Tipi & ID** | `protocol.json` (L92) ve `config/microservices_config.json` (L59–61) hâlâ `ArUco DICT_4X4_50 ID:42` yazar | `AppConstants.arucoMarkerId = 0`, `constants.rs::APRILTAG_DEFAULT_ID = 0`, `vision.rs` → **`kornia-apriltag` `Tag36H11` ID `0` (`8×8 cm`)** |
| **Mikroservis JSON Konfigürasyonu** | `config/microservices_config.json` port, rate limit, TLS pin ve kamera `1280x720` tanımlar | Çalışma zamanında Rust/Dart tarafından **yüklenmiyor** (statik referans belgesi) |
| **Uygulama Sürüm Etiketi** | `lib/core/app_constants.dart` → `'1.0.0'` | `rust_core/src/constants.rs` → `'2.0.0-rust'` |
| **Firmware Protokol Uyumu** | `protocol.json` v2.0.0 (`CRC16-Modbus + HMAC-SHA256 + ACK/PONG`) | Açık iş: Gerçek ESP32 firmware ile CRC/HMAC/ACK çerçeve formatı henüz sahada sabitlenmedi |
