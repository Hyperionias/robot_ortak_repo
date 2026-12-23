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
| **Görsel İşaretçi Tipi & ID** | *Çözüldü (2026-12-12)* | `protocol.json` (L92), `config/microservices_config.json` (L59–60), `AppConstants.arucoMarkerId = 0` ve `vision.rs` tümü **`Tag36H11` ID `0` (`8×8 cm`)** ile senkron |
| **Mikroservis JSON Konfigürasyonu** | `config/microservices_config.json` port, rate limit, TLS pin ve kamera `1280x720` tanımlar | Çalışma zamanında Rust/Dart tarafından **yüklenmiyor** (statik referans belgesi) |
| **Uygulama Sürüm Etiketi** | *Çözüldü (2026-12-12)* | `lib/core/app_constants.dart` ve `rust_core/src/constants.rs` her ikisi de `'2.0.0-rust'` |
| **Firmware Protokol Uyumu** | Depodaki `twip_firmware` için *kodda çözüldü (2026-12-12)*; `protocol.json` ayrıca `crc` ve `timestamp_ms` gösterir | Depo sürümü HMAC-SHA256 imzalı telemetri, `ACK`/`NACK`, `PONG` yollar; `crc` ve `timestamp_ms` yollamaz. Kanonik metin: `hmac` hariç alfabetik `anahtar=değer\|` |
| **Robot Ekibinin Yeni Firmware'i (2026-12-23)** | Depoda değil; `wifi_link` modülü yok | SoftAP `TWIP-Robot`, `192.168.4.255:4210` UDP yayını, imzasız `{mode,move,x,th,psi,chg,glove}`; komut almaz. **Uygulama bu sürüme bağlanamaz** |
| **Taşıma Seçenekleri** | `protocol.json` WSS/UDP/REST, uygulama UDP ve WSS de sunar | Firmware yalnız 8080 WS + ham TCP dinler, tek istemci; REST hiçbir tarafta yok |
| **Hız Sınırı** | `protocol.json` ve `microservices_config.json`: 10 komut/s, 5 telemetri/s | `security.rs`: komut 15/s (kova 20), telemetri 10/s (kova 15) |
| **Komut İmzası** | `protocol.json` komutlarda JWT + HMAC ister | Uygulama imzalar, firmware gelen komutun imzasını **denetlemez** |

---

## 4. Açık İşler (2026-12-23, kod incelemesinden)

| # | İş | Neden / Kaynak |
|---|---|---|
| 1 | **Robot ekibinin yeni firmware'ini depo sürümünün `wifi_link` modülüyle birleştirmek** | Yeni sürümde ölçülmüş motor/enkoder/pin değerleri, depoda uygulamanın konuştuğu protokol var; ikisi tek başına yetmez |
| 2 | Gerçek robot + telefon + AprilTag saha testi (Faz 6) | Kayıtlı testlerin tümü birim testi veya simülatör; 1. maddeye bağlı |
| 3 | Batarya yüzdesini gerçek ölçüme bağlamak | Depo sürümü `ENABLE_VBAT_ADC 0` ile hep `%0` / `12.0 V` yollar; yeni sürüm batarya alanı hiç yollamaz (Ö4.1 şarj bilgisi) |
| 4 | Görev 1'de ~1 m sürüşün nasıl verileceği | Eldiven ve uygulama komutu `0.5 m` sürer; `1.0 m` yalnız USB seri ile (depo: `1`/`2`, yeni sürüm: `g`/`h`) |
| 5 | Eldivende boş el için `YOK` göndermek | Depodaki eldiven boş elde `DUR` yollar, jest bırakılınca hareket yarıda kesilir. Yeni firmware boş elde `YOK` bekler |
| 6 | Kutu düşmesinin gözle teyidi | Görev 4 kutuyu `pitch`/`roll` ile kestirir; firmware `roll_deg` hep `0.0` yollar |
| 7 | B14 tezgâh kalibrasyonu | Yeni sürümde `V_COMP = 1.7` tezgâhta, sol enkoder yönü robotta doğrulanmadı |
