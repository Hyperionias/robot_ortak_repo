# UPDATE PROTOCOL — AI Ajanlar İçin Graf Hafıza İşletim Prosedürü

Bu protokol, `mobil uygulama/` üzerinde çalışan **her AI ajanın** uymak zorunda olduğu standart çalışma döngüsüdür.

---

## 1. Okuma Protokolü (Token Tasarrufu)
1. **Kod aramaya başlamadan önce** `memory_graph/INDEX.md` dosyasını oku.
2. Yapılacak işe göre yalnız **1 veya 2 ilgili alt-grafı** (`memory_graph/subgraphs/*.md`) aç.
3. Etkilenecek bağımlıları görmek için tek komut çalıştır:
   - `py memory_graph/graph_tool.py --query <dosya_veya_sembol>`
   - `py memory_graph/graph_tool.py --impact <dugum_id_veya_yol> --depth 2`
4. Yalnızca doğrudan düzenlenecek dosyaların ilgili satır aralıklarını oku.

---

## 2. Değişiklik → Graf Güncelleme Matrisi

| Yaptığın Değişiklik | Güncellenecek Graf Dosyaları |
|---|---|
| Yeni `.dart` veya `.rs` dosyası eklendi / silindi / taşındı | `graph.json` (`nodes` + `edges`) + ilgili `subgraphs/*.md` + `CHANGELOG_GRAPH.md` |
| Mevcut dosyada yeni sınıf/fonksiyon/değişmez eklendi veya mimari akış değişti | `graph.json` (`symbols` / `invariants` / `edges`) + ilgili `subgraphs/*.md` + `CHANGELOG_GRAPH.md` |
| `rust_core/src/ffi.rs` veya `lib/rust/robot_core_bridge.dart` C-ABI değişti | `graph.json` (`ffi_exports` + `nodes` + `edges`) + `subgraphs/ffi_bridge.md` + `CHANGELOG_GRAPH.md` |
| Şartname sabiti (`constants.rs` / `app_constants.dart`) veya hakem/protokol kuralı değişti | `subgraphs/arbiter_sim.md` veya `comms_security.md` + `CONTRACTS_AND_DECISIONS.md` + `CHANGELOG_GRAPH.md` |
| Yeni mimari karar veya bilinen doküman/kod farkı (drift) oluştu/çözüldü | `CONTRACTS_AND_DECISIONS.md` + `graph.json` (`status`) + `INDEX.md` (gerekiyorsa) + `CHANGELOG_GRAPH.md` |
| Derleme, izin (`AndroidManifest.xml`), bağımlılık (`pubspec.yaml`, `Cargo.toml`) değişti | `graph.json` + `subgraphs/build_ops.md` + `CHANGELOG_GRAPH.md` |

---

## 3. Zorunlu Doğrulama Kapısı (Verification Gate)
Her düzenleme setinin sonunda **mutlaka** çalıştır:
```powershell
py memory_graph/graph_tool.py --verify
```
*(Linux/macOS ortamında `python3 memory_graph/graph_tool.py --verify`.)*

Çıkış kodu **`0` değilse** iş bitmiş sayılmaz; eksik düğüm, kırık kenar veya eksik FFI export düzeltilmeden kullanıcıya yanıt verilmez.

---

## 4. Kurallar ve Altın Sınırlar
- `graph.json` içindeki `path` değerleri daima `mobil uygulama/` köküne göre **ileri eğik çizgi (`/`)** ile yazılır.
- `subgraphs/*.md` dosyaları kısa ve yüksek yoğunluklu tutulur (~70–130 satır); uzun kod blokları kopyalanmaz.
- `CHANGELOG_GRAPH.md` dosyasına daima **en üste** ekleme yapılır.
- `AGENTS.md` dosyaları Context Budget dostu (< 4 KB) kalmalıdır.
