# Alt-Graf: Rust FFI Köprüsü ve Çekirdek Koordinasyonu (`ffi_bridge`)

> **Kapsam:** `lib/rust/robot_core_bridge.dart`, `lib/services/robot_connection_service.dart`, `rust_core/src/lib.rs`, `rust_core/src/ffi.rs`, `rust_core/src/models.rs`, `test/rust_ffi_bridge_test.dart`.

---

## Lokal Bağlantı Grafı

```mermaid
flowchart LR
    RCS["RobotConnectionService (250ms poll / snapshot dağıtıcı)"] --> RCB["RobotCoreBridge (dart:ffi singleton)"]
    SIM["RobotSimulationEngine (16ms step)"] --> RCB
    CAM["ArucoCameraTracker (frame)"] --> RCB
    VIS["VisionTrackingMicroservice"] --> RCB
    ARB["MissionArbiterMicroservice"] --> RCB
    REP["AuditReportMicroservice"] --> RCB
    RCB -->|C-ABI JSON| FFI["rust_core/src/ffi.rs (RobotCoreEngine)"]
    FFI --> MODS["models / vision / arbiter / transport / security / telemetry / simulation / report"]
```

---

## 21 C-ABI FFI Fonksiyonu (`rust_core/src/ffi.rs`)

| Kategori | C Sembolü (`robot_core_*`) | Dart Metodu (`RobotCoreBridge`) | Açıklama |
|---|---|---|---|
| **Yaşam Döngüsü** | `free_string`, `create`, `destroy`, `get_snapshot` | `_freeStr`, `initEngine`, `dispose`, `getSnapshot` | Motor oluşturma, `poll_tick()` + tam snapshot JSON |
| **Bağlantı & Komut** | `connect_real`, `connect_simulation`, `disconnect`, `send_command` | `connectReal`, `connectSimulation`, `disconnect`, `sendCommand` | Canlı soket / simülasyon modu ve OWASP komut gönderimi |
| **Simülasyon** | `sim_step`, `sim_control` | `simStep`, `simControl` | `dt` fizik adımı ve `reset/impulse/fall/start/stop/input` |
| **Görüntü İşleme** | `vision_process_frame`, `vision_action` | `processCameraFrame`, `visionAction` | Ham frame → AprilTag poz; kaynak/orijin/dock/tag_id/log |
| **Hakem** | `arbiter_start`, `arbiter_stop`, `arbiter_clear_results` | `arbiterStart`, `arbiterStop`, `arbiterClearResults` | Görev 1–4 başlat/durdur/mod bazlı temizle |
| **Rapor & Kasa** | `report_generate`, `report_generate_mode`, `report_list`, `report_export`, `report_delete`, `report_clear_vault` | `reportGenerate`, `reportGenerateForMode`, `reportList`, `reportExport`, `reportDelete`, `reportClearVault` | Çift izole kasa üretimi, listeleme, PDF+JSON export ve silme |

---

## Sözleşmeler ve Bellek Kuralları
- **JSON Zarfı:** Tüm string dönen FFI çağrıları `{"ok": true, "data": ...}` veya `{"ok": false, "error": "..."}` döner; `_unwrapJson()` hata varsa `StateError` fırlatır ve `finally` içinde `_freeStr(ptr)` çağırır.
- **Kamera Tamponu:** `processCameraFrame` tek bir `Pointer<Uint8>? _frameBuf` yeniden kullanır; yalnız boyut büyüdüğünde yeniden ayırır.
- **Kütüphane Yükleme Sırası (`_openLibrary`):** Android `librobot_core.so`, iOS `process()`, Windows sırasıyla `rust_core/target/release/robot_core.dll`, `target/debug/robot_core.dll`, `./robot_core.dll`.
- **Snapshot Dağıtımı:** `RobotConnectionService._applySnapshot()` her snapshot'ta `connectionStatus`, `latestTelemetry`, `transportMetrics`, `RobotSimulationEngine`, `VisionTrackingMicroservice` ve `MissionArbiterMicroservice` durumlarını günceller.
- **Kasa Başlatma:** `RobotConnectionService.ensureVaultInitialized()` `Documents/cdtp_grup27_raporlar` yolunu `initEngine(vaultDir: ...)` ile Rust'a verir (`sim_reports/` alt klasörü otomatik açılır).
