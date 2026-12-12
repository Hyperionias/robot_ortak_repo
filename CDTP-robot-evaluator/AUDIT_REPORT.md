# Mobil Uygulama Teknik Denetim Raporu (Audit Report)

> **Tarih:** 27 Kasım 2026  
> **Kapsam:** `mobil uygulama/` (Flutter + Dart Mikroservis Mimarisi) → **Saf Rust Çekirdek (`rust_core/`)** Geçişi Öncesi Denetim  
> **Referans Şartname:** `belgeler/YTU_EEF_CDTP_TR.pdf` & `mobil uygulama/rules.md`

Bu belge, mevcut Flutter mobil uygulamasının (`lib/`) saha testi, şartname uyumluluğu, haberleşme güvenilirliği, güvenlik ve raporlama bütünlüğü açısından denetiminde tespit edilen **11 sorunu** ve Rust çekirdeğindeki çözümlerini kayıt altına alır.

---

## Tespit Edilen Sorunlar ve Rust Çözüm Eşleştirmesi

### 1. Sabit Tripod Açısında 2B Perspektif Ölçekleme Hatası (Kritik)
- **Mevcut Sorun (`lib/microservices/vision_tracking_service/vision_tracking_microservice.dart`):**
  `processMarkerDetection` fonksiyonu telefon kamerasının zemine tam 90° dik (kuşbakışı) baktığını varsayarak `d = rel.distance * _camMetersPerPx` hesabı yapıyor. Telefon sabit bir tripotta açılı konumlandırıldığında perspektif kısalması (foreshortening) sebebiyle `0.8 m – 1.2 m` mesafe ölçümü hatalı çıkar; robot 90° döndüğünde tek yüzeydeki etiket görüşten çıkabilir.
- **Rust Çözümü (`rust_core/src/vision.rs`):**
  Tespit edilen `8 cm × 8 cm` **AprilTag (`Tag36H11`)** işaretçisinin 4 köşesinden 8×8 lineer sistem (Gauss eliminasyonu) ile `3×3` **düzlemsel homografi matrisi (`H`)** hesaplanır. Başlangıç anında kaydedilen `H_origin_inv` matrisiyle sonraki karelerdeki piksel merkezleri doğrudan zemin düzlemi metre koordinatlarına `(world_x, world_y)` projekte edilir.

### 2. Kamera Odak/Pozlama Erken Kilitlemesi ve iOS Format Eksikliği
- **Mevcut Sorun (`lib/services/aruco_camera_tracker.dart`):**
  `ctrl.initialize()` hemen ardından beklenmeden `FocusMode.locked` ve `ExposureMode.locked` çağrılıyor; Android kamerası AF/AE oturmadan bulanık veya karanlık kareye kilitlenebiliyor. Ayrıca `ImageFormatGroup.yuv420` sabitlendiği için iOS (`bgra8888`) desteği eksik.
- **Rust & Flutter Çözümü (`lib/services/aruco_camera_tracker.dart` & `rust_core/src/vision.rs`):**
  `initialize()` sonrasında AF/AE yakınsaması için **~800 ms** beklenir ve kilitlenir. Rust `extract_gray` fonksiyonu hem `format=0` (Android YUV420 Y düzlemi, stride temizlemeli) hem `format=1` (iOS BGRA8888 → parlaklık dönüşümü) destekler.

### 3. Sayfa Kapatıldığında Kamera/Hakem Sızıntısı ve Ekran Uyanık Tutma Eksikliği
- **Mevcut Sorun (`lib/views/test_monitor_screen.dart` & `android/app/src/main/AndroidManifest.xml`):**
  `TestMonitorScreen.dispose()` içinde `_cameraTracker.stop()` ve aktif görev durdurması yapılmadığı için ekrandan geri çıkıldığında kamera arka planda kare işlemeye devam eder. `AndroidManifest.xml` içinde `WAKE_LOCK` izni yoktur; test sırasında ekran kararabilir.
- **Çözüm:** `TestMonitorScreen.dispose()` kamera ve aktif testi temizler; `AndroidManifest.xml`'e `WAKE_LOCK` ve yerel SoftAP HTTP/WS için `usesCleartextTraffic="true"` eklenir.

### 4. UDP/TCP Port Yoksayılması, UDP Sahte "Bağlı" Durumu ve TCP Parçalı Çerçeve Hatası
- **Mevcut Sorun (`lib/microservices/hardware_comm_service/wifi_hardware_transport_service.dart`):**
  - `connectToHardware(..., port: port)` kullanıcının girdiği portu yalnızca `_wsPort`'a atar; `_udpPort` (`8888`) ve `_tcpPort` (`8081`) güncellenmez.
  - UDP bağlantısız olduğu için robot kapalıyken bile `_connectUdp()` başarı döner ve UI *"Bağlandı"* gösterir.
  - `_connectTcp()` gelen ham byte parçalarını tamponlamadan doğrudan `\n` ile böler; iki TCP paketine bölünen JSON çerçeveleri bozuk paket olarak atılır.
- **Rust Çözümü (`rust_core/src/transport.rs`):**
  Tokio asenkron taşıma katmanı tüm protokollerde seçilen portu kullanır; TCP tarafında `BufReader::read_line` ile satır tamponlaması yapar; UDP bağlantısı ilk geçerli telemetri veya `PONG` paketi gelene kadar `Connecting` durumunda kalır.

### 5. Görev 2 (Ö2): Manuel Komut Çubuğu, Tek Komut Kısıtı ve Yön Kontrolü Eksikliği
- **Mevcut Sorun (`lib/views/test_monitor_screen.dart` & `lib/microservices/mission_arbiter_service/mission_arbiter_microservice.dart`):**
  - Şartname Madde 5.1 *"kabul testinde telefondan manuel komut kullanılamaz"* derken Görev 2 ekranında canlı modda da manuel komut butonları görünüyor.
  - `_evaluateMission2` 4+1 komut yerine tek komutu geçerli sayıyor, hareket yönünün komuta uygun olup olmadığını doğrulamıyor ve mesafeyi 2B Öklid yerine skaler farkla ölçüyor.
- **Rust & UI Çözümü (`rust_core/src/arbiter.rs` & `test_monitor_screen.dart`):**
  Canlı modda manuel komut çubuğu gizlenir (yalnız simülasyonda aktif). Hakem motoru 4 hareket komutunu (`CMD_FORWARD`, `CMD_BACKWARD`, `CMD_LEFT`, `CMD_RIGHT`) ve sonrası dengeli duruşu ayrı ayrı takip eder; 2B Öklid mesafeyi (`0.4–0.7 m`), dönüş açısını (`90° ± 20°`) ve işaret yönünü doğrular.

### 6. Görev 1 (Ö1): Kesintisiz Denge Sayacı ve Geri Dönüş Yön Doğrulaması Eksikliği
- **Mevcut Sorun (`mission_arbiter_microservice.dart`):**
  1.1 statik denge sayacı robot arada hareket etse de sıfırlanmadan kümülatif toplanır. 1.3 geri dönüş kuralı yalnızca ileri duruş noktasından `0.8–1.2 m` uzaklaşmaya bakar; robot geri dönmek yerine 1 m daha ileri (`2.0 m`) gitse de geçer sayılır.
- **Rust Çözümü (`rust_core/src/arbiter.rs`):**
  1.1 sayacı 30 saniye dolmadan robot hareket ederse sıfırlanır (kesintisiz denge). 1.3 geri dönüşü, başlangıç noktasına dönüş projeksiyonu / yakınlığı (`<= 0.35 m` veya ileri vektöre ters `>= 0.8 m`) ile doğrulanır.

### 7. Görev 3 (Ö3): Kamera Modunda 90° Koni Açısı ve `CHG=0` Yarış Durumu
- **Mevcut Sorun (`vision_tracking_microservice.dart` & `mission_arbiter_microservice.dart`):**
  Kamera modunda `isInDockingCone` 90° yaklaşma konisi açısını kontrol etmez (yalnızca `r <= 0.30 m`). Çekilme aşamasında `CHG=0` bilgisi `!inDock` karesinden 1 adım önce gelirse `_g3UndockedMs` tetiklenmez.
- **Rust Çözümü (`rust_core/src/vision.rs` & `rust_core/src/arbiter.rs`):**
  `calibrate_dock()` istasyon konumuyla birlikte yaklaşma yönü vektörünü de kaydeder; hem `r <= 0.30 m` hem `|açı| <= 45°` (90° koni) denetlenir. `CHG=0` veya `!inDock` olaylarından hangisi önce gelirse diğeriyle eşleştirilerek `<= 2.0 sn` sönme süresi doğru ölçülür.

### 8. Görev 4 (Ö5): Anlık `> 1.2 m` Aşımında Kalıcı Başarısızlık Kilitlenmesi
- **Mevcut Sorun (`mission_arbiter_microservice.dart`):**
  `_g4MaxDisplacement` tek yönlü maksimum tuttuğu için robot parkurda `1.21 m`'ye anlık taşarsa 4.2 adımı kalıcı olarak başarısız olur.
- **Rust Çözümü (`rust_core/src/arbiter.rs`):**
  Robot `0.8–1.2 m` bandına ulaşırsa adım tamamlanır; yalnızca hiç `0.8 m`'ye ulaşamazsa veya `1.5 m` sınırı aşırı taşılırsa başarısız sayılır.

### 9. Güvenlik Açıkları ve Ölü Konfigürasyon
- **Mevcut Sorun (`owasp_security_guard.dart`, `wifi_hardware_transport_service.dart`, `config/microservices_config.json`):**
  - HMAC gizli anahtarı kaynak kodda sabit; `enforceHmacIfPresent` bayrağı nedeniyle gelen paketten `hmac` alanı çıkarılırsa imza doğrulaması atlanabilir.
  - `microservices_config.json` uygulama tarafından yüklenmiyor.
- **Rust Çözümü (`rust_core/src/security.rs`):**
  Çalışma zamanında yapılandırılabilir gizli anahtar/konfigürasyon yükleme ve katı `require_hmac` zorunluluğu (istendiğinde açık/kapalı, varsayılan katı doğrulama).

### 10. Rapor Dışa Aktarımı, Kare Log Silinmesi ve Bozuk Dosyaların Gizlenmesi
- **Mevcut Sorun (`report_screen.dart`, `report_storage.dart`, `test_result.dart`):**
  - `SharePlus` yalnız PDF dosyasını paylaşıyor; doğrulama için bağlayıcı olan `.signed.json` paylaşılmıyor.
  - Her test başlangıcında `_recordedFrameLogs.clear()` önceki görevlerin kamera kayıtlarını siliyor.
  - `FileReportVault.loadAll()` bozuk/tahrif edilmiş `.report.json` dosyalarını sessizce atlıyor.
  - `TestResult.executedAt` yerel saatle serileştiriliyor (`toIso8601String()` UTC değil).
- **Rust & UI Çözümü (`rust_core/src/report.rs` & `lib/views/report_screen.dart`):**
  - Export hem `.pdf` hem `.signed.json` yollarını döner ve `ReportScreen` ikisini birlikte paylaşır.
  - Oturum kamera kare logları görevler arasında korunur; `TestResult.executed_at` daima UTC (`Z`) yazılır.
  - Kasadaki bozuk/tahrif edilmiş dosyalar `corrupted_files` listesiyle arayüzde uyarılır.

### 11. Türkçe Karakterli Yol (`ç`) ve Ağır OpenCV Derleme Bağımlılığı
- **Mevcut Sorun (`pubspec.yaml`, `memory.md`):**
  `opencv_dart` ağır yerel C++ OpenCV ikilileri gerektiriyor; çalışma yolu `ç` içerdiğinde `flutter analyze` LSP sunucusu çöküyor.
- **Çözüm:** `opencv_dart`, `pdf`, `cryptography` ve `crypto` paketleri Dart tarafından tamamen kaldırılır; görüntü işleme (`kornia-apriltag`), PDF (`krilla`), kripto (`ed25519-dalek`, `sha2`, `hmac`) ve ağ/hakem motoru tek bir kompakt **%100 Saf Rust** `librobot_core.so` / `robot_core.dll` kütüphanesinde birleştirilir.
