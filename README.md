# İki Tekerlekli Ev İçi Hasta Destek Robotu — Grup 27

YTÜ EEF ÇDTP, 2026-2027 Güz. Robot iki teker üzerinde dengede durur, eldiven komutlarıyla ilaç kutusu taşır ve şarj istasyonuna kendisi yanaşır. Telefon uygulaması görevi kamerayla izleyip GEÇTİ/KALDI raporu üretir. **Son güncelleme: 24 Aralık 2026.**

## 1. Klasörler
| Klasör | Ne yapar | Çalıştığı yer |
|---|---|---|
| [`twip_firmware/`](./twip_firmware) | Denge (200 Hz LQR), hareket, IR ile yanaşma, Wi-Fi | Robot, ESP32 (`esp32dev`) |
| [`cdtp_eldiven/`](./cdtp_eldiven) | El sırtı, işaret ve orta parmak IMU'larından 5 komut üretir | Eldiven, ESP32-C3 |
| [`CDTP-robot-evaluator/`](./CDTP-robot-evaluator) | Kamera + telemetri ile hakemlik ve rapor | Android telefon |

```text
Eldiven --ESP-NOW, kanal 1--> Robot --Wi-Fi 8080, 1 Hz telemetri--> Telefon
                                ^                                      |
                          IR + CHG (istasyon)          Kamera: robottaki AprilTag ID 0
```

## 2. Robot yazılımı birleştirildi
Robot ekibinin 23 Aralık sürümündeki motor, enkoder ve denge kodu, bu depodaki `wifi_link` ile birleştirildi. **Yalnız bu sürüm kullanılmalıdır:** ekibin ayrı kopyasında uygulama bağlantısı yoktur.

- PC'de sahte donanımla derlendi ve uygulamanın gerçek çekirdeğiyle sınandı.
- 24 Aralık: robot eldivenin alıcısı oldu; ESP32 derlemesi başarılı, eldiven kararı `Alici.ino` ile PC'de birebir aynı.
- **Karta yüklenmedi, gerçek eldiven ve robotla denenmedi.** Sıradaki adımlar: [`YAPILACAKLAR.txt`](./twip_firmware/YAPILACAKLAR.txt).

## 3. Robot yazılımı
| Dosya | Görev |
|---|---|
| `include/config.h` | Pinler, zamanlar, motor sabitleri, LQR kazançları, Wi-Fi ayarları |
| `src/main.cpp` | Durum makinesi, komut uygulama, telemetri zamanlaması; `BENCH_TEST_B14` tezgâh modu |
| `src/imu_estimator.*` | MPU6050, tamamlayıcı filtre ile eğim |
| `src/encoder_odom.*` | Teker konumu, hız ve dönüş açısı |
| `src/lqr_controller.*` | Denge + yön kontrolü, yumuşak (5. derece) hareket yörüngesi |
| `src/motor_driver.*` | Torktan voltaja, BTS7960B PWM |
| `src/ir_docking.*` | İki IR alıcıyla hizalanma, donanımsal `CHG` okuma |
| `src/telemetry.*` | USB seri komutlar ve durum satırı |
| `src/wifi_link.*` | SoftAP, WebSocket/TCP sunucu, HMAC, ESP-NOW alımı |
| `src/glove_receiver.*` | Eldiven paketinin doğrulanması ve yön kararı |

- **Durumlar:** `IDLE` → (0.5 s dik) → `BALANCE` → `DOCKING` → `CHARGING`. Eğim 14°'yi aşınca, IMU kopunca veya döngü 15 ms'yi geçince `FAULT`; çıkış yalnız `RESET` iledir.
- **Hareket:** ileri/geri 0.5 m (~2.5 s), dönüş 90° (~1.5 s). Telemetride pozitif yaw = SOL.
- **USB seri (115200):** `f`/`b` ±0.5 m, `g`/`h` ±1 m, `l`/`k` sol/sağ 90°, `x` dur (denge sürer), `d` yanaş, `c` yakala, `r` sıfırla, **`e` motoru kes**.
- **Derleme:** `twip_firmware` içinde `pio run -t upload`.

## 4. Eldiven
Bilek aşağı = İLERİ, bilek yukarı = GERİ, yalnız işaret = SOL, yalnız orta = SAĞ (hepsi 30°+), düz el veya yumruk = DUR. 50°'de öncelik kuralı devreye girer. 250 ms geçerli paket gelmezse robot durur. Kurallar: [`ENTEGRASYON.txt`](./cdtp_eldiven/ENTEGRASYON.txt), klasör düzeni: [`BENIOKU.txt`](./cdtp_eldiven/BENIOKU.txt).

- **Alıcı robotun kendisidir.** Ayrı alıcı ESP kullanılmaz ve çalıştırılmamalıdır: robot onun MAC adresini üstlenir (`config.h` → `GloveConfig`), eldiven koduna dokunulmaz.
- Her jest **bir** hareket başlatır (0.5 m veya 90°). Jest bırakılınca robot durur.

## 5. Açık işler
1. Birleşik sürümü ESP32'ye yükleyip tezgâhta ve eldivenle denemek (§2).
2. Gerçek robot + telefon + AprilTag ile uçtan uca saha testi.
3. Batarya yüzdesi: bu depoda ölçüm kapalı (`ENABLE_VBAT_ADC 0`), uygulamaya hep %0 gider.
4. ~1 m sürüş: eldiven komutu 0.5 m sürer, Görev 1 ise 0.8–1.2 m ister.
5. Eldiven boş elde `DUR` yollar, jest erken bırakılınca hareket yarıda kesilir. Jest hareket bitene kadar tutulmalıdır (~2.5 s / 1.5 s).
6. Tezgâh kalibrasyonu: `V_COMP` ve sol enkoder yönü.

Uygulama tarafının ayrıntısı: [`CONTRACTS_AND_DECISIONS.md`](./CDTP-robot-evaluator/memory_graph/CONTRACTS_AND_DECISIONS.md).
