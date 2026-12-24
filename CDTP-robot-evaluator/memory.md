> ⚠️ **TEK YETKİLİ PROJE HAFIZASI:** [memory_graph/INDEX.md](./memory_graph/INDEX.md) & [memory_graph/CHANGELOG_GRAPH.md](./memory_graph/CHANGELOG_GRAPH.md) | **Zorunlu Kurallar:** [AGENTS.md](./AGENTS.md)  
> Bu dosya tarihsel faz günlüğüdür; AI ajanlar güncel graf durumu için **`memory_graph/`** klasörünü okumalı ve her değişiklikte **`py memory_graph/graph_tool.py --verify`** ile güncellemelidir.

# MEMORY.MD — Modül D Proje Belleği, Durum Takibi ve Kararlar

> **Son Güncelleme:** 24 Aralık 2026 (Güncel durum ve açık işler `memory_graph/` içindedir)  
> **Modül:** Modül D (Mobil Değerlendirme & Hakem Uygulaması)  
> **Sorumlu:** Mert Danacı (Bilgisayar Mühendisliği)  
> **Dönem:** 2026-2027 Güz Yarıyılı  
> **Nihai Teslim:** 25 Aralık 2026

---

## 1. Mevcut Proje Durumu (State of Project)

* [x] Resmi ÇDTP şartnamesi, iş bölümü ve değerlendirme rubriği analiz edildi.
* [x] **FAZ 1 TAMAMLANDI (31 Ekim 2026):**
  * [x] `AppConstants`, `RobotTelemetry`, CRC16 doğrulaması ve temel UI bileşenleri tamamlandı.
* [x] **FAZ 2 TAMAMLANDI (31 Ekim 2026):**
  * [x] `RobotSimulationEngine` (60 Hz ters sarkaç + 1 Hz telemetri), `MockRobotService`, `RobotConnectionService` ve 3 perspektifli `RobotSimulationCanvas` tamamlandı.
* [x] **MİKROSERVİS MİMARİSİ & OWASP GÜVENLİK REFACTORING TAMAMLANDI (31 Ekim 2026):**
  * [x] `lib/microservices/service_bus/microservice_contract.dart`: `IMicroservice` sözleşmesi, `MicroserviceClusterBus` (Pub/Sub olay otobüsü ve Service Registry).
  * [x] `lib/microservices/security/owasp_security_guard.dart`: HMAC-SHA256 imzalı JWT/Bearer Token, Nonce + Timestamp Replay Attack koruması, Token Bucket Rate Limiter, Sıkı Input Validation & Komut Allowlist, TLS 1.3 / mTLS & Certificate Pinning (`createHardenedHttpClient`).
  * [x] `lib/microservices/api_gateway/api_gateway_service.dart`: Tek giriş noktası (API Gateway), komut yetkilendirme ve denetim izi (Audit Trail).
  * [x] `lib/microservices/hardware_comm_service/wifi_hardware_transport_service.dart`: Çoklu protokol Wi-Fi donanım iletişimi (WSS, WS, UDP, TCP, REST), 500 ms Heartbeat (`PING`/`PONG` RTT ölçümü), Üstel Geri Çekilme (Exponential Backoff + Jitter) & Circuit Breaker, `packet_id` sıra boşluğu (Packet Loss) ve `ACK`/`NACK` yeniden gönderim mekanizması.
  * [x] `lib/microservices/telemetry_state_service/telemetry_state_microservice.dart`: 1 Hz frekans izleyici, 2000 ms Watchdog zaman aşımı koruyucusu (Ö4.1) ve hareketli pencere istatistikleri.
* [x] **FAZ 3 TAMAMLANDI (31 Ekim 2026):**
  * [x] Task 3.1: `CameraViewWidget` ile sabit kamera kılavuz çizgileri, 0.8m-1.2m kabul bölgesi, 30 cm dock konisi ve zaman damgalı kare kayıt logu (`VisionFrameLogEntry`).
  * [x] Task 3.2: `VisionTrackingMicroservice` ile ArUco Marker (`DICT_4X4_50`, ID: 42, $8 \times 8\text{ cm}$) piksel-metre kalibratörü ($s = \frac{\text{gerçek boyut}}{\text{piksel boyutu}}$) ve Öklid yer değiştirme hesabı ($d = \sqrt{\Delta x^2 + \Delta y^2}$).
  * [x] Task 3.3: Canlı hareket sınıflandırma (`STATİK DENGE`, `İLERİ HAREKET`, `GERİ HAREKET`, `SAĞA DÖNÜŞ`, `SOLA DÖNÜŞ`, `TOPARLANMA`, `HEDEF KAYIP`).
* [x] **FAZ 4 TAMAMLANDI (31 Ekim 2026):**
  * [x] Task 4.1: Görev 1 Hakemi (30 sn statik denge $|\text{pitch}| < 15^\circ$, 0.8-1.2m mesafe, 3 sn durma, $\pm 10^\circ$ darbeden $\le 10$ sn toparlanma).
  * [x] Task 4.2: Görev 2 Hakemi (Giyilebilir eldiven komutu zaman damgası ve $\le 2.0$ sn fiziksel tepki süresi doğrulaması).
  * [x] Task 4.3: Görev 3 Hakemi (Dock konisine girişte $\le 5.0$ sn donanımsal `CHG` yanması ve çekilince $\le 2.0$ sn sönmesi).
  * [x] Task 4.4: Görev 4 Hakemi (İlaç kutusu stabilite kontrolü ve 4 bağımsız deneme $\times 5 = 20$ puan jüri akışı).
  * [x] `AuditReportMicroservice` ile SHA-256 mühürlü değiştirilemez rapor üretimi.
* [x] **ROBOT BAĞLANTI YÖNETİMİ, SİMÜLASYON SAYFASI AYRIMI & GÖRSEL TAŞMA (OVERFLOW) DÜZELTMELERİ (31 Ekim 2026):**
  * [x] `RobotConnectionService` başlangıçta varsayılan olarak `TelemetryConnectionStatus.disconnected` ("Robota Bağlı Değil") ve gerçek Wi-Fi modunda başlar.
  * [x] `RobotConnectionDialog` (`lib/widgets/robot_connection_dialog.dart`) ve ana ekrandaki **Robota Bağlan** kartı ile IP adresi (`192.168.4.1`), Port (`8080`) ve protokol (`WS`, `WSS`, `UDP`, `TCP`) seçilerek gerçek robota bağlanma/bağlantıyı kesme akışı eklendi.
  * [x] `HomeScreen` alt navigasyon çubuğu ile **1. Hakem & Robot (Gerçek Sayfa)**, **2. Simülasyon Sayfası (`RobotSimulationScreen`)** ve **3. Raporlar (`ReportScreen`)** olarak ayrıldı; denemelik simülasyon ayrı sayfasına taşındı.
  * [x] `TestMonitorScreen` üzerinde robota bağlı değilken deneylerin (`_toggleTest`) ve komutların başlaması engellendi; bağlı değilken deney başlatılmak istendiğinde uyarı diyaloğu gösterilir ve deney sırasında bağlantı koparsa deney otomatik durdurulup 0 puan olarak kaydedilir.
  * [x] `BatteryIndicatorWidget`, `CameraViewWidget`, `TestMonitorScreen` (`_buildMicroserviceTransportBar`, `_buildMissionArbiterCard`), `PitchGaugeWidget` ve `LiveTelemetryChartWidget` bileşenlerindeki tüm `RenderFlex overflowed` görsel taşma hataları giderildi.
* [x] **DENETİM DÜZELTMELERİ (1 Kasım 2026)** — Yedek: `../yedek_mobil_2026-11-01/`
  * [x] Elle puan butonu (`forcePass`) ve sahte örnek rapor kaldırıldı (Ö4.3 / Ö4.4).
  * [x] Watchdog: `TelemetryStateMicroservice` 2000 ms denetimi oturum açılınca çalışır; soket `degraded` → `connecting` (2 sn dolmadan test iptal edilmez). Sahte ACK kaldırıldı; komutlar canlı modda simülatöre gitmez.
  * [x] Hakem motoru yeniden yazıldı: görev ancak TÜM alt maddelerle geçer; süreler gerçek paket zaman farkıyla; G1 ileri/geri ayrı + ±10° iki yönlü toparlanma; G2 tepki telefonun ölçtüğü süre (kamera kare hızında); G3 yanma+sönme+tekrar yanma zorunlu; G4 her durdurma = 1 deneme, çift kayıt yok, 4 sonrası seri otomatik sıfırlanır.
  * [x] Rapor: tüm içerik kanonik JSON → SHA-256, Ed25519 imza (anahtar `flutter_secure_storage`), hash zinciri, kalıcı kasa (`Documents/cdtp_grup27_raporlar/*.report.json`, üzerine yazma yasak), puan = görev başına son karar + G4 son seri (/35). PDF (`pdf` + DejaVu Sans) + imzalı JSON dışa aktarma, `share_plus` ile paylaşım.
  * [x] Gerçek kamera: `camera` + `opencv_dart 1.4.0` ArUco (DICT_4X4_50, ID 42), 640x480 Y düzlemi, dinamik ölçek s = 0.08/kenar_px, hareket kameradan (yalnız eğim telemetriden), "Başlangıç = burası" ve "Dock = burası" kalibrasyonu. Simülasyon modunda poz açıkça "SİMÜLASYON (telemetri)" etiketli.
  * Not: Windows'ta `flutter analyze/test` için yol "ç" içerdiğinden `subst P:` ile çalıştırılır. opencv_dart 2.x kaynak derlediği (MSVC gerekir) için 1.4.0'a sabitlendi.
  * Kalıcı APK derleme ve telefona kurma aracı: `build_and_install.ps1` / `telefona_kur.bat` (`-Clean`, `-RebuildRust`, `-DebugBuild`, `-NoInstall`, `-NoLaunch`, `-Device`; `subst P:` + `FLUTTER_WINDOWS=false` + `kotlin.incremental=false` ile çalışır).
* [x] **SAF RUST ÇEKİRDEK GEÇİŞİ & DENETİM DÜZELTMELERİ (27 Kasım 2026)** — Denetim Raporu: `AUDIT_REPORT.md`
  * [x] `rust_core/`: Tüm bilgisayarlı görü (`kornia-apriltag` Tag36H11 + 4 köşe düzlemsel homografi + 90° dock konisi), asenkron haberleşme (Tokio WS/TCP/UDP), OWASP güvenlik (katı HMAC zorunluluğu + JWT + Nonce Replay + Rate Limit), 1 Hz telemetri & 2000 ms Watchdog, 60 Hz simülasyon, Görev 1-4 hakem motoru, SHA-256 + Ed25519 + `krilla` PDF rapor üretimi %100 Saf Rust'a taşındı.
  * [x] `opencv_dart`, `pdf`, `cryptography`, `crypto` paketleri kaldırıldı; Flutter ince UI + kamera kabuğu `dart:ffi` (`lib/rust/robot_core_bridge.dart`) ile `librobot_core.so` / `robot_core.dll`'e bağlandı.
  * [x] `AUDIT_REPORT.md` içindeki 11 sorun (eğik tripod homografi düzeltmesi, 800 ms kamera AF/AE yakınsama gecikmesi, `dispose()` sızıntı çözümü + Android `WAKE_LOCK`, TCP satır tamponlamalı okuma / UDP el sıkışma & port düzeltmesi, Görev 2 canlı mod buton gizleme + yön kontrolü, Görev 1 kesintisiz denge & geri dönüş projeksiyonu, Görev 3 90° koni açısı & `CHG=0` yarışı, Görev 4 taşma esnekliği, PDF + `.signed.json` birlikte paylaşım ve bozuk dosya uyarısı) çözüldü.
* [x] **ARALIK DÜZELTMELERİ (12–23 Aralık 2026)** — ayrıntı: `memory_graph/CHANGELOG_GRAPH.md`
  * [x] Görev 2 için 4 komut zorunluluğu, otomatik yeniden bağlanma, TLS 1.3 pinleme, varsayılan katı HMAC, çok sayfalı PDF.
  * [x] Kamera yönü, dock kalibrasyonu, yaw işareti, yatay telefon ve Görev 2/3 yanlış KALDI düzeltmeleri.
* [ ] **Açık İşler** — tam liste: `memory_graph/CONTRACTS_AND_DECISIONS.md` §4
  * [x] Depodaki firmware ile HMAC, ACK/NACK ve PONG çerçeveleri kodda eşlendi (12 Aralık 2026; CRC kullanılmıyor).
  * [x] Robot ekibinin 23 Aralık firmware sürümü `wifi_link` ile birleştirildi (`feature/firmware-birlestirme`; PC'de sınandı).
  * [x] Yeni eldivenin alıcısı robot oldu; firmware ESP32 için derlendi (24 Aralık).
  * [ ] Birleşik firmware ESP32'ye yüklenip tezgâhta, eldivenle ve gerçek robotta denenmeli.
  * [ ] Gerçek cihazda AprilTag (Tag36H11, ID 0, 8×8 cm) saha testi (ışık, mesafe, tripod açısı).
* [ ] **FAZ 6: Final Jüri Saha Demosu (Sıradaki Aşama)**
