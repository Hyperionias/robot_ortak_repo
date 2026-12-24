# AI Ajan Kuralları — `robot_ortak_repo`

Bu depo üç yazılım içerir. Önce [README.md](./README.md) dosyasını, sonra yalnız çalışacağın klasörün belgesini oku.

| Klasör | İçerik | Belge |
|---|---|---|
| `CDTP-robot-evaluator/` | Mobil hakem uygulaması (Flutter + Rust) | `CDTP-robot-evaluator/AGENTS.md` (**bu klasörde bağlayıcı**) |
| `twip_firmware/` | Robotun ESP32 yazılımı (PlatformIO) | `README.md` §3 |
| `cdtp_eldiven/` | Eldiven ESP32-C3 yazılımı (Arduino) | `cdtp_eldiven/BENIOKU.txt` |

## Kurallar
1. **Başlarken** `git pull`, **bitirince** commit + push. Birden fazla kişi ve cihaz bu depoyu kullanır.
2. **Uygulama kodu** `CDTP-robot-evaluator` adlı ayrı depoda da aynıdır. Birinde yapılan değişikliği diğerine taşı.
3. **Ortak sözleşmeler tek taraflı değiştirilmez:**
   - Uygulama ↔ robot: `twip_firmware/src/wifi_link.cpp` ↔ `CDTP-robot-evaluator/rust_core/src/{transport,security,models}.rs`
   - Eldiven ↔ robot: `cdtp_eldiven/Eldiven/Ortak.h` ↔ `twip_firmware/src/glove_receiver.*` (54 bayt paket, CRC16) ve `config.h` `GloveConfig` (MAC adresleri); ESP-NOW kanalı `1`. **`cdtp_eldiven/Eldiven/` sabittir, değiştirilmez;** uyum robot tarafında yapılır
4. **Sözleşme, pin, sabit veya açık iş değişince** `README.md` güncellenir; uygulama klasöründe ayrıca `memory_graph/` güncellenir ve `py memory_graph/graph_tool.py --verify` `0` döner.
5. **Robot ekibinden gelen `twip_firmware` kopyasını doğrudan üzerine yazma.** Ayrı kopyada `wifi_link` yoktur; üzerine yazmak uygulama bağlantısını siler. Buradaki birleşik sürüm temel alınır.
6. Denenmemiş kontrol değerini "doğrulandı" diye yazma; ölçümün kaynağını belirt.
