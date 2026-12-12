# Alt-Graf: Derleme, `subst`, Rust NDK, Test ve Android Operasyonları (`build_ops`)

> **Kapsam:** `build_and_install.ps1`, `telefona_kur.bat`, `android/gradle.properties`, `pubspec.yaml`, `rust_core/Cargo.toml`, `android/app/src/main/AndroidManifest.xml`, `rust_core/tests/core_tests.rs`, `test/models_and_constants_test.dart`.

---

## Derleme ve Test Akışı

```mermaid
flowchart LR
    BAT["telefona_kur.bat"] --> PS["build_and_install.ps1"]
    PS -->|"subst P: + FLUTTER_WINDOWS=false"| NDK["cargo ndk -t arm64-v8a build --release"]
    NDK --> SO["android/app/src/main/jniLibs/arm64-v8a/librobot_core.so"]
    PS -->|"kotlin.incremental=false"| FL["flutter build apk (--release|--debug) --target-platform android-arm64"]
    SO --> FL
    FL --> ADB["adb install -r -d + am start MainActivity"]
```

---

## Komut Referansı (Windows `ç` Yolu Uyumlu)

- **Tek Tıkla / Hızlı Release APK + Telefona Kurulum:**
  `.\telefona_kur.bat` veya `.\build_and_install.ps1`
- **Tam Rust + Release APK + ADB Kurulum:**
  `.\build_and_install.ps1 -RebuildRust`
- **Seçenekler:** `-Clean` (temiz derleme), `-DebugBuild`, `-NoInstall` (yalnızca APK), `-NoLaunch`, `-Device <serial>`
- **Rust Çekirdek Birim & Entegrasyon Testleri:**
  `cargo test` (`mobil uygulama/rust_core/` içinde — Rust kendi başına çalışır)
- **Windows Test DLL Derlemesi (`test/rust_ffi_bridge_test.dart` için):**
  `cargo build --release` → `rust_core/target/release/robot_core.dll`
- **Flutter Analyze & Test (mutlaka `subst` ASCII sürücü ile):**
  ```powershell
  subst P: "c:\Users\Hyperionias\Desktop\çok disiplinli PROJE\mobil uygulama"
  Push-Location P:\; flutter analyze; flutter test; Pop-Location
  subst P: /D
  ```
- **Graf Hafıza Doğrulaması:**
  `py memory_graph/graph_tool.py --verify`

---

## Düğüm Kuralları
- **`pubspec.yaml`:** Bağımlılıklar minimalist tutulur (`ffi`, `intl`, `path_provider`, `share_plus`, `camera`). `opencv_dart`, `pdf`, `cryptography`, `crypto` geri eklenmeyecektir.
- **`rust_core/Cargo.toml`:** `crate-type = ["cdylib", "rlib"]` korunur (`kornia-apriltag 0.2.0`, `tokio 1.42`, `krilla 0.6`, `ed25519-dalek 2.1`).
- **`android/gradle.properties`:** `android.overridePathCheck=true` ve `subst P:` ile `C:\...\Pub\Cache` arasındaki Kotlin çapraz-kök hatasını önleyen `kotlin.incremental=false` korunur.
- **`AndroidManifest.xml`:** `CAMERA`, `android.hardware.camera.autofocus` (`required=false`), `INTERNET`, `ACCESS_NETWORK_STATE`, `WAKE_LOCK` ve `<application android:usesCleartextTraffic="true">` (ESP32 SoftAP WS/HTTP için) korunur.
- **Kapsam Dışı Klasörler:** `../yedek_mobil_2026-11-01/` (1 Kasım yedeği) ve içteki `mobil uygulama/.dart_tool` kalıntısı aktif kod değildir.
