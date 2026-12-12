# RULES.MD — Şartname Kuralları, Teknik Kısıtlar ve Hakem Kriterleri

> **Kaynak:** Yıldız Teknik Üniversitesi EEF Çok Disiplinli Tasarım Projesi (ÇDTP) 2026-2027 Güz Dönemi Şartnamesi (Sürüm 1.0)  
> **Uygulama Alanı:** Modül D Mobil Değerlendirme Uygulaması & Hakem Algoritmaları  
> **Yetkili:** Mert Danacı (Bilgisayar Mühendisliği)

---

## 1. Altın Kurallar (Değiştirilemez Teknik Kısıtlar)

Aşağıdaki maddeler şartnamenin kırmızı çizgileridir. Kod yazılırken ve test algoritmaları kurulurken bu kurallar **asla esnetilemez**:

1. **Yalnızca 2 Tekerlek:** Robot sadece 2 tekerlek üzerinde dengelenir. Üçüncü bir destek, sarhoş tekerlek veya kızak kullanılamaz.
2. **Pasif Dik Duramama Şartı:** Robot enerjisizken pasif olarak dik kalamaz; $\pm 10^\circ$ bırakıldığında 5 saniye içinde devrilmelidir.
3. **Maksimum Gerilim:** Ana sistem beslemesi en fazla $24\text{ V DC}$ olabilir.
4. **Donanımsal Şarj Göstergesi:** Şarj durumu robot veya istasyon üzerinde doğrudan şarj entegresinin donanımsal `CHG / STAT` bacağıyla yanmalıdır. **Yazılımla LED yakmak kesinlikle yasaktır.**
5. **Hazır Kit Yasağı:** Hazır demonte robot kiti kullanılamaz; standart açık pazar komponentleri kullanılmalıdır.
6. **Değerlendirme Bütünlüğü:** Final testi başladıktan sonra firmware, kontrol kazancı, parametre veya kablolama değişikliği yapılamaz.

---

## 2. Mobil Uygulama (Modül D) Teknik Şartname Maddeleri (Madde 5.2)

Mobil uygulama geliştirilirken aşağıdaki isterler doğrudan implemente edilmelidir:

### 2.1. Telemetri ve İletişim Kuralları
* **Ölçüm Frekansı:** Robot ile telefon arasındaki telemetri akışı **tam 1 Hz sıklığında** ($1000\text{ ms} \pm 100\text{ ms}$) olmalıdır.
* **Maksimum İletişim Kopma Süresi:** Test sırasında kablosuz bağlantı **2 saniyeden uzun süre kesilmemelidir** ($\Delta t \le 2.0\text{ sn}$). İletişim 2 saniyeyi aştığı anda test "Geçersiz / Bağlantı Hatası" durumuna düşer.
* **Gerekli Telemetri Alanları:**
  1. `pitch_angle` (Gövde eğim açısı, derece cinsinden)
  2. `battery_level` (Batarya şarj yüzdesi, % cinsinden)
  3. `charging_status` (Donanımsal şarj algılandı mı: `true` / `false`)
  4. `robot_state` (Denge durumu: `IDLE`, `BALANCING`, `MOVING`, `RECOVERING`, `FALLEN`)

### 2.2. Kamera ve Bilgisayarlı Görü Kuralları
* **Sabit Kamera İlkesi:** Telefon, robotun çalışma alanını geniş açıdan görecek şekilde **sabit bir stand/tripod** üzerinde durur; hareket ettirilmez.
* **Hareket Durumu Tespiti:** Kamera görüntüsünden robotun anlık hareket sınıfı tespit edilmelidir:
  * `STATİK DENGE` (Hareketsiz dik durma)
  * `İLERİ HAREKET`
  * `GERİ HAREKET`
  * `SAĞA DÖNÜŞ` / `SOLA DÖNÜŞ`
  * `TOPARLANMA` (Dengeye geri gelme hamlesi)
* **Mesafe Ölçüm Bandı:** İleri ve geri hareket görevlerinde kat edilen mesafe **0.8 metre ile 1.2 metre aralığında** ($0.8\text{ m} \le d \le 1.2\text{ m}$) olmalıdır. Bu aralık dışındaki mesafeler başarısız sayılır.

---

## 3. Otomatik Değerlendirme ve Hakem Karar Matrisi

Ajanın yazacağı `MissionEvaluator` sınıfı şu mantıksal kurallarla karar vermelidir:

### Görev 1: Statik Denge ve Temel Hareket (Modül A)
| Alt Madde | Şartname Kriteri | Başarı (PASS) Koşulu |
|---|---|---|
| **Test 1.1** | Statik Denge | Sayaç $\ge 30.0\text{ sn}$ ve bu süre boyunca gövde devrilmedi ($\vert\text{pitch}\vert < 15^\circ$) |
| **Test 1.2** | İleri Hareket & Durma | Kat edilen mesafe $0.8\text{ m} \le d \le 1.2\text{ m}$ ve hareket bitiminde en az $3.0\text{ sn}$ durdu |
| **Test 1.3** | Geri Hareket & Durma | Kat edilen mesafe $0.8\text{ m} \le d \le 1.2\text{ m}$ ve başlangıç noktasına dönüş sonrası $\ge 3.0\text{ sn}$ durdu |
| **Test 1.4** | İki Yönlü Toparlanma | $+10^\circ$ ve $-10^\circ$ harici eğim darbesinden sonra en geç $10.0\text{ sn}$ içinde dik konuma geri döndü |

### Görev 2: Giyilebilir Eldiven Komut Doğrulama (Modül B)
* **Komutlar:** İleri, Geri, Sola Dön, Sağa Dön, Dur.
* **Tepki Süresi Kuralı:** Giyilebilir eldivenden komut geldikten sonra robot en geç **2.0 saniye içinde** fiziksel harekete başlamalıdır.
* **Açı / Mesafe Kriteri:**
  * İleri / Geri komutlarında yaklaşık $0.5\text{ m}$ yer değiştirme.
  * Dönüş komutlarında yaklaşık $90^\circ$ gövde dönüşü ($\pm 20^\circ$ tolerans).
  * Dur komutundan sonra robot dengesini kaybetmeden durmalıdır.

### Görev 3: Otomatik Şarj Doğrulama (Modül C)
* **Yaklaşma Bölgesi:** Şarj istasyonuna göre $30\text{ cm}$ yarıçap ve $90^\circ$ koni açısı.
* **Zamanlama Kriterleri:**
  1. İstasyon bölgesine girdikten sonra en geç **5 saniye içinde** şarj başlamalı (`CHG` sinyali yanmalı).
  2. Robot istasyondan çekildiğinde en geç **2 saniye içinde** `CHG` göstergesi sönmeli.
  3. Robot tekrar yerine konduğunda en geç **5 saniye içinde** gösterge yeniden yanmalıdır.

### Görev 4: Bütünleşik Görev ve Tekrarlanabilirlik (Modül E)
* Standart ilaç kutusu robot şasisi üzerinde taşınır.
* Görev akışı: $5\text{ sn}$ bekleme $\to$ $1\text{ m}$ ilerleme ve dönüş $\to$ dock'a yaklaşma $\to$ otomatik şarj.
* Kutu hiçbir aşamada düşmemeli veya devrilmemelidir.
* **Tekrarlanabilirlik:** 4 bağımsız denemenin her biri 5 puan üzerinden değerlendirilir ($4 \times 5 = 20$ puan).

---

## 4. Değiştirilemez Rapor Güvenlik Kuralları (Ölçüt 4.4)

Test tamamlandıktan sonra oluşturulacak rapor için kurallar:
1. **İçerik:**
   * Test başlangıç ve bitiş zaman damgaları (ISO 8601).
   * Seçilen test görevi ve anlık telemetri log özeti (min, max, ortalama eğim açısı, batarya durumu).
   * Kamera ile ölçülen toplam süre (tolerans $\pm 2\text{ sn}$) ve kat edilen mesafe.
   * Net karar: **BAŞARILI (PASS)** veya **BAŞARISIZ (FAIL)**.
2. **Kriptografik Bütünlük (Anti-Tamper):**
   * Rapor verileri birleştirilerek SHA-256 özeti (hash) hesaplanır:
     $$\text{Hash} = \text{SHA-256}(\text{TestId} + \text{Timestamp} + \text{Result} + \text{Metrics})$$
   * Bu hash raporun altına dijital mühür olarak basılır ve yerel SQLite/Hive veritabanına "Salt Okunur (Read-Only)" olarak işlenir.
   * Kullanıcı arayüzünde sonucu sonradan "Geçti" olarak değiştirecek hiçbir buton, düzenleme alanı veya yetki bulunamaz.

---

## 5. Kod Standartları ve Hata Yönetimi

1. **İletişim Zaman Aşımı Koruması (Watchdog):**  
   Son telemetri paketi ile şimdiki zaman farkı $t_{\text{now}} - t_{\text{last}} > 2000\text{ ms}$ ise `telemetryLost` bayrağı tetiklenmeli.
2. **Görüntü İşleme Düşük FPS Koruması:**  
   Kamera işleme hızı en az $15\text{ FPS}$ olmalı; telefon donanımını aşırı ısıtmamak için gereksiz çözünürlük yerine $640 \times 480$ veya $1280 \times 720$ çözünürlük tercih edilmelidir.
3. **Piksel - Metre Kalibrasyon Güvencesi:**  
   Kamera görüntüsündeki referans işaretçinin bilinen fiziksel boyutu (örn: 8 cm ArUco kenarı) üzerinden piksel başına santimetre ($s = \frac{\text{gerçek boyut}}{\text{piksel boyutu}}$) dinamik hesaplanmalıdır.
