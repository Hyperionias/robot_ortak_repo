# CHANGELOG GRAPH — Graf Hafıza Değişiklik Akışı

> **Kural:** Yeni kayıtlar **EN ÜSTE** (reverse-chronological) eklenir. Her değişiklik sonrası 2–4 satırlık kompakt delta yazılır.

---

### Şablon
```markdown
## [YYYY-MM-DD] <Kısa Başlık>
- **Değişen Düğümler:** `id1`, `id2`
- **Özet:** <Ne değişti, hangi sözleşme/değişmez etkilendi>
- **Doğrulama:** `py memory_graph/graph_tool.py --verify` (PASS) [+ çalıştırılan testler]
```

---

## [2026-12-24] Canlı Modda 0,15 m Mesafe Kayması Giderildi
- **Değişen Düğümler:** `rust:vision`, `rust:ffi`, `rust:simulation`, `rust:constants`, `dart:core/app_constants`, `dart:widget/camera_view`, `dart:view/test_monitor_screen`
- **Özet:** Kamera kapalıyken telemetri mesafesinin sıfırı uygulama içi simülasyonun başlangıcıydı (0,15 m); canlı robotta 1,00 m sürüş 0,85 m ölçülüyordu (Görev 1 ve 4). Sıfır noktası artık moda bağlı: canlı 0, simülasyon `SIM_START_X`. `librobot_core.so` (arm64) yeniden derlendi.
- **Doğrulama:** `graph_tool.py --verify` (PASS), `cargo test` 23/23, `flutter test` 30/30, PC simülatörü uçtan uca 22/22, release APK derlendi. Telefonda PC simülatörüyle denendi: 0 / 0,5 / 1,5 m doğru okundu. Gerçek robotla denenmedi.

## [2026-12-24] Yeni Eldiven: Alıcı Robotun Kendisi
- **Değişen Düğümler:** yok (uygulama kodu değişmedi; `twip_firmware` ve `cdtp_eldiven` graf dışındadır)
- **Özet:** `cdtp_eldiven` eldiven ekibinin 14 Aralık sürümüyle değişti (kodu sabit). Robot 54 baytlık CRC'li paketi çözer ve eski alıcı kartın MAC adresini üstlenir. Uygulama-robot sözleşmesi aynı kaldı; `YOK` paketi kalktı.
- **Doğrulama:** `graph_tool.py --verify` (PASS); ESP32 derlemesi (normal + B14) başarılı; karar mantığı `Alici.ino` ile 3 milyon çevrimde aynı. Karta yükleme ve gerçek eldiven denenmedi.

## [2026-12-23] Robot Yazılımının İki Sürümü Birleştirildi
- **Değişen Düğümler:** yok (uygulama kodu değişmedi; `twip_firmware` graf dışındadır)
- **Özet:** Robot ekibinin motor, enkoder, anti-windup, yakala ve otomatik dock kodu depodaki `wifi_link` ile `feature/firmware-birlestirme` dalında birleştirildi. Uygulama-robot sözleşmesi aynı kaldı. `x` artık durdurur, motoru `e` keser.
- **Doğrulama:** `py memory_graph/graph_tool.py --verify` (PASS); firmware PC'de sahte donanımla derlendi (Arduino 2.x ve 3.x dalları), gerçek `robot_core.dll` ile telemetri, eldiven, dock/şarj, ACK ve Görev 2 (4/4) geçti. ESP32 derlemesi ve gerçek robot denenmedi.

## [2026-12-23] Hafıza ve Kural Dosyaları Güncel Kodla Eşitlendi
- **Değişen Düğümler:** `cfg:protocol`, `cfg:microservices_config` (yalnız belge; kod değişmedi)
- **Özet:** Firmware HMAC/ACK maddesi kodda çözüldüğü için açık işlerden çıktı; taşıma, hız sınırı ve komut imzası kaymaları ile öncelikli açık işler (`CONTRACTS_AND_DECISIONS.md` §4) eklendi. Robot ekibinin depoda olmayan 23 Aralık firmware sürümünün uygulamayla uyumsuzluğu kaydedildi. README yeniden yazıldı, iki depo ve cihaz değiştirme kuralı `AGENTS.md` içine girdi.
- **Doğrulama:** `py memory_graph/graph_tool.py --verify` (PASS).

## [2026-12-23] Görev 2: Testten Önceki Komut Etiketi Yok Sayılıyor
- **Değişen Düğümler:** `rust:arbiter`, `rust:core_tests`
- **Özet:** Firmware `last_command` etiketini sakladığından, testten önce verilen komut (örn. İLERİ) testin ilk komutu sayılıyor, gerçek komut ise fark edilmiyordu (3/4 KALDI). İlk karede duran robotun etiketi artık yok sayılır; aynı komut tekrarlanınca robotun harekete geçmesinden anlaşılır. Android `librobot_core.so` yenilendi.
- **Doğrulama:** `py memory_graph/graph_tool.py --verify` (PASS), `cargo test` 22/22, `flutter test` 30/30.

## [2026-12-23] Her Görev Ekranı Kendi Kontrol Listesini Gösteriyor
- **Değişen Düğümler:** `dart:models/mission_type`, `dart:view/test_monitor_screen`, `test:widget`
- **Özet:** Test başlamadan önce ekranda hakem motorunun son çalıştırdığı görevin maddeleri kalıyordu (örn. hepsinde 3.1–3.4). Artık açılan görevin boş listesi (`checklistPreview`) gösterilir; puanlama değişmedi.
- **Doğrulama:** `py memory_graph/graph_tool.py --verify` (PASS), `flutter test` 30/30.

## [2026-12-23] Görev 3: Şarjdayken Etiket Kaybı Çıkış Sayılmıyor
- **Değişen Düğümler:** `rust:arbiter`, `rust:core_tests`
- **Özet:** Robot şarjdayken (`CHG=1`) kamera etiketi kısa süre kaybedince hakem robotu istasyondan çıkmış sayıyor, 3.3'ü yanlışlıkla KALDI yapıyordu. Süre sınırları aynı; geç sönme ve dock içi erken kesilme hâlâ yakalanır. Android `librobot_core.so` yenilendi.
- **Doğrulama:** `py memory_graph/graph_tool.py --verify` (PASS), `cargo test` 20/20, `flutter test` 29/29.

## [2026-12-23] Görev 3 Hazırlık Kontrolü
- **Değişen Düğümler:** `dart:models/mission_type`, `dart:view/test_monitor_screen`
- **Özet:** Gerçek robotta Görev 3, kamera kapalıyken veya dock kaydı yokken başlamaz ve eksik adımı söyler; dock yalnız robot şarjdayken (`CHG=1`) kaydedilir. Önceden yanlış "şarj erken kesildi" / KALDI kararı çıkabiliyordu. Hakem kuralları değişmedi.
- **Doğrulama:** `py memory_graph/graph_tool.py --verify` (PASS), `flutter test` 29/29.

## [2026-12-23] Yön, Dock ve Yatay Telefon Düzeltmeleri
- **Değişen Düğümler:** `rust:vision`, `rust:ffi`, `rust:simulation`, `dart:svc/aruco_camera_tracker`, `dart:widget/live_camera_panel`, `rust:core_tests`, `test:widget`
- **Özet:** Kamera 90° dönüşleri görüyor; orijin sıfırlanınca dock kaymıyor; telemetri yaw işareti firmware ile eşlendi (pozitif = SOL), Görev 2'de 4/4 komut doğrulanıyor; yatay tutuşta çerçeve ve önizleme düzeltildi. Android `librobot_core.so` yenilendi.
- **Doğrulama:** `py memory_graph/graph_tool.py --verify` (PASS), `cargo test` 19/19, `flutter test` 27/27.

## [2026-12-12] Kamera Başlat Butonu ve AppBar Hızlı Kamera Anahtarı Her Modda Görünür Yapıldı
- **Değişen Düğümler:** `dart:view/test_monitor_screen`
- **Özet:** `TestMonitorScreen._buildVisionSection()` içindeki `if (!isSim)` gizleme koşulu kaldırıldı ve AppBar'a hızlı kamera aç/kapat ikonu eklendi; böylece simülasyon modu dahil her durumda gerçek kamera başlatılabilir.
- **Doğrulama:** `python3 memory_graph/graph_tool.py --verify` (PASS).

## [2026-12-12] Simülasyon Çıkışı Sonrası Kamera Başlat Butonu Düzeltmesi
- **Değişen Düğümler:** `rust:ffi`, `dart:view/test_monitor_screen`
- **Özet:** `robot_core_disconnect` modunu `LiveWebSocket`e sıfırladı ve `TestMonitorScreen._buildVisionSection()` içinde `isSim` kontrolü `_isConnected` ile sınırlandı; böylece simülasyondan çıkınca `GERÇEK KAMERAYI BAŞLAT` butonu her zaman görünür.
- **Doğrulama:** `python3 memory_graph/graph_tool.py --verify` (PASS), `cargo test` (12/12 PASS).

## [2026-12-12] Hakem G2 4-Komut Zorunluluğu, Transport Güvenlik Sertleştirmesi, Çok Sayfalı PDF & Yol/Sürüm Uyumu
- **Değişen Düğümler:** `rust:arbiter`, `rust:transport`, `rust:report`, `rust:ffi`, `dart:svc/simulation_engine`, `dart:rust/robot_core_bridge`, `dart:core/app_constants`, `cfg:protocol`, `cfg:microservices_config`
- **Özet:** Görev 2 başarısı için `g2_verified_commands.len() == 4` zorunlu kılındı; `transport.rs` gelen çerçevelerde rate-limit/monotonic `packet_id` ve reconnect sıfırlamasını etkinleştirdi; `report.rs` çok sayfalı A4 PDF ve tam Base64 Ed25519 sarma eklendi; `reset_at` simülasyon koordinatları iletildi; Linux/macOS FFI aday yolları ve `Tag36H11 ID:0` / `'2.0.0-rust'` doküman senkronu sağlandı.
- **Doğrulama:** `python3 memory_graph/graph_tool.py --verify` (PASS), `cargo test` (12/12 PASS).

## [2026-11-27] Kalıcı APK Derleyici (`build_and_install.ps1` / `telefona_kur.bat`) & Telefona Kurulum
- **Değişen Düğümler:** `ops:build_and_install`, `ops:telefona_kur`, `cfg:gradle_properties`, `android:manifest`
- **Özet:** `build_and_install.ps1` ve `telefona_kur.bat` oluşturuldu (`subst P:` + `FLUTTER_WINDOWS=false` + `udstmp`), `android/gradle.properties` içine `kotlin.incremental=false` eklendi; `AndroidManifest.xml` `camera.autofocus` kaydı işlendi; Release APK (27.02 MB) `rwizkbh64d9t9hkn` cihazına kuruldu.
- **Doğrulama:** `py memory_graph/graph_tool.py --verify` (PASS), `flutter analyze` + `flutter test` (25/25 PASS), `build_and_install.ps1 -Clean` (`adb install` Success).

## [2026-11-27] Graf Tabanlı Hafıza Sistemi (`memory_graph/`) Kuruldu
- **Değişen Düğümler:** `memory_graph/*`, `AGENTS.md`, `CLAUDE.md`, `.cursorrules`, `agent.md`, `memory.md`
- **Özet:** 55 düğüm (36 Dart, 12 Rust, 7 Native/Config/Ops), 21 FFI export ve 7 alt-graftan oluşan `graph.json` + katmanlı Markdown görünümleri + `graph_tool.py` doğrulayıcısı ve zorunlu AI ajan kuralları eklendi.
- **Doğrulama:** `py memory_graph/graph_tool.py --verify` (PASS)

## [2026-11-27] Kamera 720p Sürekli AF, Dokunarak Odaklama ve Odak Kilidi
- **Değişen Düğümler:** `dart:svc/aruco_camera_tracker`, `dart:widget/live_camera_panel`, `android:manifest`
- **Özet:** Başlangıçta otomatik kilit yerine `ResolutionPreset.high` (720p), sürekli `FocusMode.auto`, `focusAt()`, `triggerAutoFocus()` ve `toggleFocusLock()` eklendi; `AndroidManifest.xml` içine `WAKE_LOCK` eklendi (henüz commit edilmemiş çalışma ağacı değişikliği).
- **Doğrulama:** `git diff --stat` ile doğrulandı.

## [2026-11-27] %100 Saf Rust Çekirdeğine Geçiş & 11 Denetim Maddesi
- **Değişen Düğümler:** `rust:lib`, `rust:ffi`, `rust:vision`, `rust:arbiter`, `rust:transport`, `rust:security`, `rust:telemetry`, `rust:simulation`, `rust:report`, `rust:models`, `rust:constants`, `dart:rust/robot_core_bridge`, `cfg:pubspec`, `ops:build_and_install`
- **Özet:** `opencv_dart`, `pdf`, `cryptography`, `crypto` paketleri kaldırıldı; AprilTag (`Tag36H11` ID `0`) + 3×3 homografi, Tokio ağ katmanı, OWASP, Görev 1–4 hakem, 60 Hz simülasyon ve `krilla` PDF/Ed25519 raporlama `rust_core/` altına taşınıp 21 C-ABI fonksiyonu ile bağlandı. `AUDIT_REPORT.md` içindeki 11 sorun çözüldü.
- **Doğrulama:** `AUDIT_REPORT.md`, `memory.md`, `test/rust_ffi_bridge_test.dart`, `rust_core/tests/core_tests.rs`.

## [2026-11-01] İlk Denetim Düzeltmeleri ve Kalıcı Kasa
- **Değişen Düğümler:** `dart:ms/mission_arbiter`, `dart:ms/audit_report`, `dart:view/report_screen`
- **Özet:** `forcePass` kaldırıldı; kanonik JSON SHA-256 + Ed25519 + hash zinciri ve kalıcı dosya kasası (`Documents/cdtp_grup27_raporlar`) kuruldu (yedek: `../yedek_mobil_2026-11-01/`).
- **Doğrulama:** `memory.md` tarihçesi.

## [2026-10-31] Faz 1–5 Temel Mimari, Simülasyon, Kamera, Hakem ve Raporlama
- **Değişen Düğümler:** `dart:main`, `dart:core/*`, `dart:models/*`, `dart:views/*`, `dart:widgets/*`
- **Özet:** Flutter iskeleti, 3 sekmeli `HomeScreen`, W-A-S-D simülasyon ekranı, canlı test izleme ve raporlama ekranları oluşturuldu.
- **Doğrulama:** `tasks.md`, `memory.md` tarihçesi.
