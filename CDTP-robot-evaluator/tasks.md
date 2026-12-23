# TASKS.MD — AI Geliştirici Ajanı İçin Adım Adım İş Listesi (Backlog)

> **Proje:** YTÜ EEF ÇDTP Grup 27 — Modül D Mobil Değerlendirme Uygulaması  
> **Geliştirici Sorumlusu:** Mert Danacı  
> **Kullanım Kuralı:** Ajan her görevi bitirdiğinde kutucuğu `[x]` olarak işaretler ve `memory_graph/` dosyalarını günceller (bkz. `AGENTS.md`).

---

## 🏁 FAZ 1: Temel Mimari, UI İskeleti ve Veri Modelleri (Gün 1-7)

- [x] **Task 1.1: Mobil Proje İskeletinin Kurulması**
  - Flutter veya Kotlin Android projesini `mobil uygulama/` kökünde başlat.
  - Temiz mimari klasör yapısını kur:
    - `lib/core/` (sabitler, temalar, hata yönetimi)
    - `lib/models/` (telemetri, test sonucu, rapor modelleri)
    - `lib/services/` (iletişim, kamera, değerlendirme, raporlama servisleri)
    - `lib/views/` (ana ekran, test izleme ekranı, rapor ekranı)
    - `lib/widgets/` (eğim gauge'ı, canlı grafik, batarya barı)

- [x] **Task 1.2: Sabitler ve Kurallar Modülünün Kodlanması (`AppConstants`)**
  - `rules.md` dosyasındaki tüm sınırları sabit olarak tanımla:
    - `TELEMETRY_INTERVAL_MS = 1000`
    - `MAX_DISCONNECT_TOLERANCE_MS = 2000`
    - `STATIC_BALANCE_TARGET_SECONDS = 30`
    - `DISTANCE_MIN_METERS = 0.8`
    - `DISTANCE_MAX_METERS = 1.2`
    - `CHARGE_DETECT_MAX_SECONDS = 5.0`
    - `CHARGE_OFF_MAX_SECONDS = 2.0`

- [x] **Task 1.3: Telemetri Veri Modeli ve Doğrulama Sınıfı**
  - `RobotTelemetry` sınıfını yaz (`pitch`, `batteryLevel`, `isCharging`, `robotState`, `timestamp`).
  - JSON parse ve serialize metotlarını (`fromJson`, `toJson`) ekle.
  - Hatalı paketleri filtreleyen CRC veya sınır kontrol fonksiyonu yaz.

---

## 📡 FAZ 2: Telemetri İletişim Katmanı & Sahte Veri Simülatörü (Gün 8-14)

- [x] **Task 2.1: Mock Telemetri Servisi & WASD Simülatörü (`MockRobotService` & `RobotSimulationEngine`)**
  - Gerçek robot olmadan da UI ve hakem motorunun test edilebilmesi için 60 Hz ters sarkaç fizik ve 1 Hz telemetri akış motoru kodlandı.
  - W (İleri), S (Geri), A (Sola Dönüş), D (Sağa Dönüş), Space (Fren/Denge) klavye ve dokunmatik kontrolleri eklendi.
  - ±10° toparlanma darbe simülasyonu, devrilme eşiği (>15°) koruması, 0.28m şarj istasyonu kenetlenmesi ve donanımsal CHG pini entegre edildi.

- [x] **Task 2.2: Gerçek Robot İletişim Servisi (`RobotConnectionService`)**
  - WebSocket (`ws://192.168.4.1:8080`) ve Mock modunu tek merkezden yöneten servis katmanı oluşturuldu.
  - Otomatik yeniden bağlanma (auto-reconnect) mantığı kodlandı.
  - Son paket zamanını izleyen ve $2.0\text{ sn}$ veri gelmezse UI'ı `timeoutAlert` durumuna sokan Watchdog Timer (Ölçüt 4.1) kodlandı.

- [x] **Task 2.3: Telemetri UI Göstergeleri & Simülasyon Ekranı**
  - `RobotSimulationScreen` ve `RobotSimulationCanvas` oluşturuldu: canlı parkur, 0.8m-1.2m hedef başarı bölgesi, şarj dock istasyonu ve gövde eğim animasyonu.
  - `HomeScreen` ve `TestMonitorScreen` canlı 1 Hz telemetri akışına ve simülatöre bağlandı.

---

## 📷 FAZ 3: Kamera Entegrasyonu ve Bilgisayarlı Görü (Gün 15-28)

- [x] **Task 3.1: Canlı Kamera Görüntüleme Arayüzü (`CameraViewWidget`)**
  - Sabit kamera görünümü, 0.8m-1.2m kılavuz referans çizgileri ve 30 cm dock konisi çizdirildi.
  - Kamera görüntüsü ve poz verisini test süresince zaman damgalı kaydetme (`VisionFrameLogEntry`) altyapısı kuruldu.

- [x] **Task 3.2: Robot Takip ve Poz Kestirimi (`VisionTrackingMicroservice`)**
  - ArUco Marker (`DICT_4X4_50`, ID: 42, $8 \times 8\text{ cm}$) takip algoritması kamera ve telemetri akışına bağlandı.
  - Kamera koordinat düzlemindeki $(x, y)$ piksel merkezi ve dinamik piksel-metre kalibratörü ($s = \frac{\text{gerçek boyut}}{\text{piksel boyutu}}$, $d = \sqrt{\Delta x^2 + \Delta y^2}$) kodlandı.

- [x] **Task 3.3: Hareket Sınıflandırma Mantığı**
  - Robotun anlık hareketi (`STATİK DENGE`, `İLERİ HAREKET`, `GERİ HAREKET`, `SAĞA DÖNÜŞ`, `SOLA DÖNÜŞ`, `TOPARLANMA`, `HEDEF KAYIP`) sınıflandırıldı ve canlı ekranda rozetlerle gösterildi.

---

## ⚖️ FAZ 4: Otomatik Hakem Motoru (`MissionArbiterMicroservice`) (Gün 29-42)

- [x] **Task 4.1: Görev 1 — Statik Denge & Temel Hareket Hakemi**
  - 30 saniye statik denge sayacı, $|\text{pitch}| < 15^\circ$ devrilme kontrolü, $0.8 - 1.2\text{ m}$ mesafe doğrulaması, 3 sn durma ve $\pm 10^\circ$ darbeden $\le 10\text{ sn}$ toparlanma denetimi kodlandı.

- [x] **Task 4.2: Görev 2 — Giyilebilir Komut Tepki Hakemi**
  - Eldiven komutu geldiğinde zaman damgası alma ve robotun $\le 2.0\text{ sn}$ içinde harekete geçip geçmediğini kameradan ve telemetriden doğrulama mantığı kodlandı.

- [x] **Task 4.3: Görev 3 — Otomatik Şarj Hakemi**
  - Dock bölgesine ($30\text{ cm}$, $90^\circ$ koni) girişte kronometre başlatma, $\le 5.0\text{ sn}$ içinde `isCharging == true` (`hardwareChgPin == 1`) ve çekilince $\le 2.0\text{ sn}$ içinde `isCharging == false` doğrulaması kodlandı.

- [x] **Task 4.4: Görev 4 — Bütünleşik Görev ve Tekrarlanabilirlik Hakemi**
  - İlaç kutusu stabilite kontrolü ve 4 bağımsız denemenin sonuçlarını kaydedip $4 \times 5 = 20$ puanı hesaplayan jüri akışı kodlandı.

---

## 📄 FAZ 5: Değiştirilemez Raporlama ve Şifreleme (Gün 43-50)

- [x] **Task 5.1: SHA-256 Dijital Mühür Oluşturucu (`AuditReportMicroservice`)**
  - Test ID, tarih-saat, süre, mesafe, telemetri özeti ve test sonucundan SHA-256 kriptografik mühür üretildi ve bütünlük doğrulaması (`verifyIntegrity`) eklendi.

- [x] **Task 5.2: Dijital PDF Rapor Çıktısı** (1 Kasım 2026: `PdfReportBuilder`, Ed25519 imzalı JSON eşliğinde)
  - YTÜ EEF ve Grup 27 kurumsal başlığı taşıyan PDF şablonu ve dışa aktarma entegrasyonu.

---

## 🏆 FAZ 6: Saf Rust Çekirdek Geçişi, Simülasyon ve Final Testleri (Gün 51-55)

- [x] **Task 6.0: Mobil Uygulama Denetimi & %100 Saf Rust Çekirdeğine Geçiş**
  - Tüm denetim bulguları `AUDIT_REPORT.md` içine kaydedildi ve 11 madde düzeltildi.
  - Görüntü işleme (`kornia-apriltag` Tag36H11 + düzlemsel homografi), haberleşme (`tokio` WS/TCP/UDP), OWASP güvenlik, simülasyon, hakem motoru ve PDF/Ed25519 raporlama (`krilla`) `rust_core/` içine taşınıp `dart:ffi` ile bağlandı.
- [x] **Task 6.0b: Firmware Protokol Eşlemesi ve Hakem Düzeltmeleri** (12–23 Aralık 2026)
  - İmzalı telemetri/ACK/PONG, yeniden bağlanma, yaw işareti, dock kalibrasyonu ve Görev 2/3 kararları düzeltildi.
- [ ] **Task 6.1: Uçtan Uca Bütünleşik Test**
  - Tüm sistemi fiziksel robot + AprilTag (Tag36H11, ID 0, 8×8 cm) ile canlı saha testinden geçir.
