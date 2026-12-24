# MEMORY GRAPH — `mobil uygulama/` Tek Yetkili Bilgi Grafı

> **Proje:** YTÜ EEF ÇDTP Grup 27 — Modül D (Mobil Değerlendirme & Hakem Uygulaması)  
> **Mimari:** İnce Flutter UI/Kamera Kabuğu + %100 Saf Rust Çekirdeği (`rust_core/` ↔ `dart:ffi`)  
> **Teslim Tarihi:** 25 Aralık 2026 | **Son Güncelleme:** 2026-12-24  
> **Token Kuralı:** Tüm kodu okumak yerine önce bu indeksten ilgili 1–2 alt-grafı aç veya `py memory_graph/graph_tool.py --query <terim>` çalıştır.

---

## 1. Anlık Proje Durumu
- **Tamamlanan:** Faz 1–5, 1 Kasım denetimi, **27 Kasım %100 Saf Rust çekirdek geçişi** ve `AUDIT_REPORT.md` içindeki 11 kritik denetim maddesi (`rust_core/src/*`). 12 Aralık güvenlik/yeniden bağlanma sertleştirmesi ve 23 Aralık yön, dock, Görev 2/3 düzeltmeleri.
- **Kamera:** 720p (`ResolutionPreset.high`), sürekli `FocusMode.auto`, dokunarak odaklama (`focusAt`), odak kilidi (`toggleFocusLock`).
- **Firmware uyumu:** Robot ekibinin motor/denge kodu ile `wifi_link` `feature/firmware-birlestirme` dalında (`robot_ortak_repo`) birleştirildi; PC'de sahte donanım + gerçek Rust çekirdeğiyle sınandı. 24 Aralık'ta yeni eldivenin alıcısı robot oldu ve ESP32 derlemesi geçti. **Gerçek robot denenmedi.** Ekibin ayrı kopyasına uygulama bağlanamaz.
- **Açık İşler:** öncelik sırasıyla [CONTRACTS_AND_DECISIONS.md §4](./CONTRACTS_AND_DECISIONS.md) içindedir. İlk ikisi: birleşik firmware tezgâh testi, sonra gerçek robot + AprilTag saha testi (Faz 6).

---

## 2. Görev → Alt-Graf Yönlendirme Tablosu (Router)

| Yapacağın İş / Değişiklik | Açılacak Alt-Graf(lar) | Hızlı CLI Sorgusu |
|---|---|---|
| Ekran, widget, tema, overflow, navigasyon | [flutter_ui.md](./subgraphs/flutter_ui.md) | `py memory_graph/graph_tool.py --query home_screen` |
| Yeni FFI fonksiyonu, snapshot alanı, köprü | [ffi_bridge.md](./subgraphs/ffi_bridge.md) | `py memory_graph/graph_tool.py --impact rust:ffi` |
| Kamera, odak, AprilTag, homografi, 90° dock | [vision_pipeline.md](./subgraphs/vision_pipeline.md) | `py memory_graph/graph_tool.py --impact rust:vision` |
| WS/WSS/TCP/UDP, 1 Hz, 2 sn Watchdog, HMAC/CRC | [comms_security.md](./subgraphs/comms_security.md) | `py memory_graph/graph_tool.py --query transport` |
| Görev 1–4 hakem kuralları, 60 Hz simülasyon, sabitler | [arbiter_sim.md](./subgraphs/arbiter_sim.md) | `py memory_graph/graph_tool.py --impact rust:arbiter` |
| Rapor kasası, SHA-256, Ed25519, PDF, paylaşım | [reporting_vault.md](./subgraphs/reporting_vault.md) | `py memory_graph/graph_tool.py --impact rust:report` |
| APK derleme (`subst`), `cargo ndk`, test, manifest | [build_ops.md](./subgraphs/build_ops.md) | `py memory_graph/graph_tool.py --query build` |
| Mimari kararlar (ADR) ve bilinen doküman kaymaları | [CONTRACTS_AND_DECISIONS.md](./CONTRACTS_AND_DECISIONS.md) | — |
| Son değişikliklerin kronolojik graf kaydı | [CHANGELOG_GRAPH.md](./CHANGELOG_GRAPH.md) | — |

---

## 3. Makro Mimari Grafı

```mermaid
flowchart TD
    UI["Flutter Views (4) & Widgets (8)"] -->|stream / action| SVC["Dart İnce Köprüleri (RobotConnectionService, ArucoCameraTracker, Audit/Arbiter/Vision MS)"]
    SVC -->|dart:ffi JSON envelope| FFI["RobotCoreBridge <-> rust_core/src/ffi.rs (21 extern C fn)"]
    SVC -->|MethodChannel| AND["Android MainActivity.kt (MediaStore Downloads)"]
    FFI --> ENG["RobotCoreEngine"]
    ENG --> VIS["vision.rs (kornia-apriltag + 3x3 Homografi)"]
    ENG --> TRN["transport.rs + security.rs + telemetry.rs (Tokio WS/TCP/UDP + OWASP + 2000ms Watchdog)"]
    ENG --> ARB["arbiter.rs + simulation.rs (Görev 1-4 + 60Hz Ters Sarkaç)"]
    ENG --> REP["report.rs (SHA-256 Zincir + Ed25519 + krilla PDF + Çift Kasa)"]
```

---

## 4. Kırılmaz 10 Çapraz Kural (Invariants)
1. **Türkçe Yol (`ç`) Kuralı:** Windows'ta `flutter` / `gradle` / `ndk` asla doğrudan `çok disiplinli PROJE` yolunda çalıştırılmaz; `build_and_install.ps1` veya `subst P:` ile ASCII sürücüye bağlanarak çalıştırılır.
2. **Sahte Geçiş Yasağı (Ö4.3):** `MissionArbiter` içinde elle `forcePass` veya skor manipülasyonu kesinlikle yasaktır; her görev yalnız otomatik alt kriterlerle geçer.
3. **1 Hz & 2000 ms Watchdog (Ö4.1):** Son telemetri paketinden itibaren `> 2000 ms` geçerse `TimeoutAlert` tetiklenir ve aktif hakem testi geçersiz/FAIL sayılır.
4. **AprilTag & Homografi (Ö4.2):** Kod `Tag36H11`, ID `0`, `8×8 cm` ve 4 köşeli `3×3` düzlemsel homografi (`H_origin_inv`) kullanır. Eski belgelerdeki `ArUco ID:42` geçersizdir.
5. **Çift İzole Kasa (Ö4.4):** Gerçek test raporları (`RAPOR-*`, `vault`) ve simülasyon raporları (`SIM-RAPOR-*`, `sim_vault`) fiziksel olarak ayrı klasörlerde tutulur ve asla karıştırılmaz.
6. **FFI Bellek Güvenliği:** Rust'tan dönen her `*mut c_char` Dart tarafında `_unwrapJson` `finally` bloğunda `robot_core_free_string` ile serbest bırakılır; kamera tamponu `_frameBuf` yeniden kullanılır.
7. **Görev 2 Canlı Mod Kısıtı:** Canlı robot modunda Görev 2 manuel komut çubuğu UI'da gizlenir (yalnız simülasyonda görünür).
8. **Ekran Yaşam Döngüsü:** `TestMonitorScreen.dispose()` kamera akışını ve aktif hakem oturumunu mutlaka durdurur; `AndroidManifest.xml` `WAKE_LOCK` taşır.
9. **Kriptografik Zaman & Bütünlük:** `TestResult.executed_at` daima UTC (`Z`) yazılır; bozuk/tahrif edilmiş dosyalar gizlenmez, `corrupted_files` ile UI'da uyarılır.
10. **Çift Dosya Paylaşımı:** Rapor paylaşımı hem `.pdf` hem doğrulama için bağlayıcı `.signed.json` dosyasını birlikte dışa aktarır.

---

## 5. Zorunlu Güncelleme Protokolü (Kısa Özet)
Her kod, FFI, sabit, config veya görev değişikliğinin **aynı turn içinde**:
1. `memory_graph/graph.json` (`nodes`, `edges`, `ffi_exports`, `last_updated`) güncellenir.
2. Etkilenen `memory_graph/subgraphs/*.md` ve gerekirse `CONTRACTS_AND_DECISIONS.md` güncellenir.
3. `memory_graph/CHANGELOG_GRAPH.md` en üstüne 2–4 satırlık delta eklenir.
4. `py memory_graph/graph_tool.py --verify` çalıştırılıp `0` çıkış kodu doğrulanır.  
Detaylı matris için: [UPDATE_PROTOCOL.md](./UPDATE_PROTOCOL.md).
