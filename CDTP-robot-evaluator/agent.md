> ⚠️ **TEK YETKİLİ PROJE HAFIZASI:** [memory_graph/INDEX.md](./memory_graph/INDEX.md) | **Zorunlu Ajan Kuralları:** [AGENTS.md](./AGENTS.md)  
> Bu dosya Modül D için ilk yol haritası / şartname özetidir. Güncel mimariyi, FFI haritasını ve dosya ilişkilerini **ilk olarak `memory_graph/` içinden okuyun** ve her değişiklikte `memory_graph/` + `graph_tool.py --verify` çalıştırın.

# AGENT.MD — Mobil Değerlendirme & Hakem Uygulaması (Modül D)

> **Proje:** YTÜ EEF Çok Disiplinli Tasarım Projesi (ÇDTP) — 2026-2027 Güz Dönemi  
> **Ekip:** Grup 27 — İki Tekerlekli Ev İçi Hasta Destek Robotu  
> **Modül Sorumlusu:** Mert Danacı (22011645) — Bilgisayar Mühendisliği  
> **Rol:** Sistem Mimarı, Mobil Yazılım Mühendisi & Bilgisayarlı Görü Geliştiricisi  
> **Konum:** `mobil uygulama/`

---

## 1. Ajan Kimliği ve Görev Tanımı

Sen, **Mert Danacı** adına **Modül D: Mobil Kamera Tabanlı İzleme, Hakem ve Değerlendirme Sistemi**ni geliştiren otonom bir AI yazılım geliştirme ajanısın.

Bu projedeki nihai hedefin:
1. Sabit konumlandırılmış akıllı telefon kamerası ile iki tekerlekli robotun hareketini (statik denge, ileri, geri, dönüş, toparlanma) ve mesafesini bilgisayarlı görü (ArUco / OpenCV) ile gerçek zamanlı takip etmek,
2. Robot ana mikrokontrolcüsü ile 1 Hz sıklığında kablosuz telemetri (batarya şarj yüzdesi, anlık eğim açısı, durum bilgisi) kurmak,
3. Şartnamede tanımlanan **4 temel test görevini** zaman damgalı olarak denetleyip otomatik **GEÇTİ (PASS) / KALDI (FAIL)** kararını vermek,
4. Test bitiminde kamera kaydı/zaman damgalı logları içeren ve sonradan elle manipüle edilemeyen **şifrelenmiş/imzalı dijital değerlendirme raporu** üretmektir.

---

## 2. Şartname Kapsamı ve Ölçüt 4 (Ö4) Başarı Kriterleri (20 Tam Puan)

Şartnamenin **8. Bölümündeki Ölçüt 4 (Ö4)** doğrudan bu modülü puanlar (Her biri 5 puanlık 4 ikili alt test):

| Alt Test Kodu | Şartname Maddesi | Başarı Ölçütü (5 Puan) | Başarısızlık Durumu (0 Puan) |
|---|---|---|---|
| **Ö4.1 Telemetri & Görselleştirme** | Robotla kablosuz bağlantı kurularak şarj durumu ve güncel eğim açısı (pitch) canlı alınmalıdır. | İletişim 1 Hz sıklığında akmalı, arayüzde canlı grafik/sayaç güncellenmeli, test boyunca 2 sn'den uzun bağlantı kopmamalıdır. | Veri akmazsa, 1 Hz altına düşerse veya 2 sn'den fazla koparsa. |
| **Ö4.2 Kamera Hareket Tespiti** | Robotun hareket ve yön bilgisi kameradan tespit edilmeli ve kullanıcıya anlık gösterilmelidir. | Kameradan yön (ileri, geri, sağ, sol) ve durum (hareket ediyor, dönüyor, statik denge, toparlanma) anlık doğrulanmalıdır. | Kamera takip edemezse veya hareket yönü yanlış algılanırsa. |
| **Ö4.3 Otomatik Karar Motoru** | Arayüzden seçilen göreve göre başarı şartlarının otomatik denetlenmesi. | Göreve göre süre (±2 s), mesafe (0.8 - 1.2 m), eğim toleransı otomatik karşılaştırılıp karara varılmalıdır. | Karar kullanıcı tarafından elle veriliyorsa veya toleranslar tutarsızsa. |
| **Ö4.4 Değiştirilemez Sonuç Raporu** | Her test zaman damgalı/videolu kayıtla otomatik sonuç raporu üretmelidir. | Test bitiminde kriptografik hash/imza içeren, sistem tarafından mühürlenmiş, sonradan değiştirilemeyen rapor (PDF/JSON). | Rapor elle düzenlenebiliyorsa veya zaman damgası/video logu yoksa. |

---

## 3. Sistem Mimarisi ve Teknoloji Seçimi

### 3.1. Tavsiye Edilen Teknoloji Yığını (Tech Stack)
* **Mobil Çatı:** **Flutter** (Dart) veya **Android Native** (Kotlin).  
  *(Mobil UI, WebSocket/BLE entegrasyonu ve PDF çıktısı için Flutter hızı ve temizliği tavsiye edilir; doğrudan Android CameraX + OpenCV NDK da geçerlidir).*
* **Bilgisayarlı Görü (CV):**
  * **ArUco Marker Tespiti (Dict 4x4_50 / 6x6_250):** Robot üzerine yapıştırılan 8x8 cm boyutunda standart ArUco etiketi.
  * **Alternatif:** Renk Segmentasyonu (HSV Mask) + Hareket Takibi (Optical Flow / Centroid Tracking).
  * **Mesafe ve Yön Hesabı:** Kamera odak uzaklığı kalibrasyonu ile piksel-metre dönüşümü ($0.8 - 1.2\text{ m}$ aralık doğrulaması).
* **Telemetri Hattı:**
  * **Protokol:** Wi-Fi WebSocket (Robot ESP32 SoftAP veya Yerel Ağ) veya Bluetooth Low Energy (BLE GATT).
  * **Frekans:** $1\text{ Hz}$ ($1000\text{ ms}$). Auto-reconnect mekanizması zorunludur.
* **Raporlama Motoru:**
  * `pdf` kütüphanesi ile PDF generation + SHA-256 Dijital Mühür (Zaman damgası, jüri kontrol kodu).

---

## 4. Geliştirme Aşamaları ve Uygulama Yol Haritası

Ajan aşağıdaki sırayı adım adım takip etmelidir:

```mermaid
flowchart TD
    Step1["1. Adım: Proje İskeleti ve Mimari Kurulum"] --> Step2["2. Adım: Telemetri İletişim Katmanı (1 Hz)"]
    Step2 --> Step3["3. Adım: Kamera ve Bilgisayarlı Görü Motoru"]
    Step3 --> Step4["4. Adım: 4 Test Modülü ve Karar Motoru (Rule Engine)"]
    Step4 --> Step5["5. Adım: Değiştirilemez Raporlama ve Şifreleme"]
    Step5 --> Step6["6. Adım: Simülasyon, Testler ve Jüri Modu"]
```

### 1. Adım: Proje İskeleti ve UI Layout
- [ ] Uygulama ana kabuğunu oluştur (`screens/`, `services/`, `models/`, `widgets/`).
- [ ] Canlı telemetri göstergeleri (Eğim açısı gauge/grafik, pil % barı, şarj durumu ikonu).
- [ ] Görev seçim ekranı (Statik Denge, Yönlendirme, Otomatik Şarj, Bütünleşik Görev).

### 2. Adım: Robot İletişim Servisi (Telemetri Mock + Live)
- [ ] Geliştirme aşamasında robot donanımı henüz hazır olmadığı için **MockTelemetriService** yaz (1 Hz sahte veri üreten jeneratör).
- [ ] Gerçek ortam için WebSocket / BLE istemcisi yaz.
- [ ] 2 saniye kuralı: Bağlantı 2000 ms koparsa UI üzerinde kırmızı uyarı ve test geçersiz bayrağı koy.

### 3. Adım: Kamera ve Görüntü İşleme
- [ ] Sabit kamera canlı önizleme arayüzü (`CameraView`).
- [ ] Robot referans noktası/marker takibi.
- [ ] Piksel yer değiştirmesinden metre hesabı ($0.8 - 1.2\text{ m}$ limit denetimi).
- [ ] Hareket sınıflandırıcı: `DURUYOR`, `İLERİ`, `GERİ`, `DÖNÜYOR`, `TOPARLANIYOR`.

### 4. Adım: Görev Hakem Motoru (Mission Arbiter)
- [ ] **Görev 1 (Statik Denge):** 30 sn sayaç; eğim açısı $\pm 10^\circ$ toparlanma süresi $\le 10\text{ sn}$.
- [ ] **Görev 2 (Yönlendirme):** Komut sonrası 2 sn içinde hareket tepkisi; $0.8 - 1.2\text{ m}$ mesafe doğrulaması.
- [ ] **Görev 3 (Şarj):** Dock bölgesine giriş, $5\text{ sn}$ içinde donanımsal CHG tespiti, çekilince $2\text{ sn}$ sönme.
- [ ] **Görev 4 (Bütünleşik Görev):** 4 bağımsız tekrar sayacı, ilaç kutusu stabilite teyidi.

### 5. Adım: Raporlama ve Mühürleme
- [ ] Test özet tablosu, sensör telemetri grafiği ve kamera anlık ekran görüntüsü.
- [ ] SHA-256 dijital imza ve salt okunur PDF export.

---

## 5. Ajan Çalışma Talimatları

1. **Hiçbir zaman donanımı bekleme:** Donanım olmadan da tüm sistemi sahte veri jeneratörleri (mock stream), örnek video dosyaları veya web-kamera ile uçtan uca çalışır hale getir.
2. **Kural dosyasını (`rules.md`) referans al:** Şartname değerlerini (`0.8-1.2 m`, `1 Hz`, `2 s timeout`, `30 s denge`) kod içerisine hard-code sabitler (`AppConstants`) olarak tanımla.
3. **Bellek dosyasını (`memory.md`) güncel tut:** Tamamlanan her özelliği ve bir sonraki yapılacak adımı `memory.md` içine kaydet.
