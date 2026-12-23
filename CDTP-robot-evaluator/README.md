# robot_evaluator — Mobil Hakem Uygulaması (Modül D)

YTÜ EEF ÇDTP Grup 27'nin iki tekerlekli hasta destek robotunu telefon kamerası ve Wi-Fi telemetrisiyle izleyen, Görev 1–4 için otomatik GEÇTİ/KALDI kararı veren ve imzalı PDF rapor üreten Android uygulaması.

**Yapı:** ince Flutter arayüzü (`lib/`) + saf Rust çekirdek (`rust_core/`), aralarında `dart:ffi`.

## Nereden başlamalı?
| İhtiyaç | Dosya |
|---|---|
| Yapay zeka ajanı kuralları | [AGENTS.md](./AGENTS.md) |
| Güncel mimari ve proje durumu | [memory_graph/INDEX.md](./memory_graph/INDEX.md) |
| Şartname kuralları | [rules.md](./rules.md) |
| Derleme ve test komutları | [memory_graph/subgraphs/build_ops.md](./memory_graph/subgraphs/build_ops.md) |
| Robot ve eldiven yazılımı | [../README.md](../README.md) |

## Kurulum (yeni bilgisayar)
1. Git, Flutter (Dart `^3.13.7`), Android SDK + NDK, Rust + `cargo-ndk`, Python 3 kurun.
2. Depoyu Türkçe karakter ve boşluk içermeyen bir yola klonlayın (örn. `C:\dev\`).
3. `flutter pub get` çalıştırın; `android/local.properties` bu sırada yeniden oluşur.
4. Telefona kurulum: `.\build_and_install.ps1`. Hazır `librobot_core.so` depodadır; Rust kodu değiştiyse `-RebuildRust` ekleyin.

## Test
```powershell
cd rust_core; cargo test; cargo build --release; cd ..
flutter analyze; flutter test
py memory_graph/graph_tool.py --verify
```
