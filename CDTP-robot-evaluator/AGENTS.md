# ZORUNLU AI AJAN PROTOKOLÜ — `mobil uygulama/`

Bu dosya `mobil uygulama/` projesi üzerinde çalışan **tüm AI ajanlar** (Antigravity/Gemini, Codex, Claude Code, Cursor vb.) için bağlayıcı çalışma sözleşmesidir.

## EMİR 1 — ÖNCE GRAF HAFIZASINDAN OKU (Token Tasarrufu)
1. Her görevin ilk adımında kod dosyalarını taramadan **ÖNCE** [memory_graph/INDEX.md](./memory_graph/INDEX.md) dosyasını oku.
2. İhtiyacın olan alan için `INDEX.md` yönlendirme tablosundan **yalnız 1–2 alt-graf** (`memory_graph/subgraphs/*.md`) aç veya bağımlılıkları tek komutla sorgula:
   - `py memory_graph/graph_tool.py --query <dosya_veya_sembol>`
   - `py memory_graph/graph_tool.py --impact <dugum_id_veya_yol> --depth 2`
3. Kod dosyalarını baştan sona değil, grafın işaret ettiği dosya ve satır aralıklarıyla sınırlı oku.

## EMİR 2 — HER DEĞİŞİKLİKTE GRAF HAFIZASINI GÜNCELLE
Kod, C-ABI FFI, şartname sabiti, protokol, Android/manifest, bağımlılık veya derleme akışı değiştiren **her görevde**, kullanıcıya son yanıtı vermeden **ÖNCE** şu güncellemeleri yapmak **ZORUNLUDUR**:
1. **`memory_graph/graph.json`:** Yeni/silinen/değişen dosya düğümleri (`nodes`), ilişkiler (`edges`), `ffi_exports` ve `last_updated` alanını güncelle.
2. **`memory_graph/subgraphs/*.md`:** Etkilenen alt-grafın tablo/diyagram/değişmezlerini güncelle.
3. **`memory_graph/CONTRACTS_AND_DECISIONS.md`:** Mimari karar (ADR) veya doküman-kod kayması (drift) değiştiyse güncelle.
4. **`memory_graph/CHANGELOG_GRAPH.md`:** En üste 2–4 satırlık kompakt delta kaydı ekle.

*(Ayrıntılı matris: [memory_graph/UPDATE_PROTOCOL.md](./memory_graph/UPDATE_PROTOCOL.md))*

## EMİR 3 — DOĞRULAMA KAPISI (Zorunlu Çıkış Kontrolü)
Her değişiklik sonunda aşağıdaki komutu çalıştırıp **`PASS` (çıkış kodu `0`)** almadan işi bitirme:
```powershell
py memory_graph/graph_tool.py --verify
```
*(Linux/macOS ortamında `python3 memory_graph/graph_tool.py --verify`.)*

## EMİR 4 — TEK YETKİLİ HAFIZA & MİMARİ KIRMIZI ÇİZGİLER
- **Tek Yetkili Hafıza:** Güncel mimari gerçekliği `memory_graph/` taşır; `agent.md` ve `memory.md` tarihsel referanstır.
- **İki Depo:** Uygulama kodu iki GitHub deposunda aynıdır: `CDTP-robot-evaluator` (kök) ve `robot_ortak_repo/CDTP-robot-evaluator/`. Birinde yapılan kod/hafıza değişikliğini diğerine de taşı. Yalnız ilkinde: `tools/robot_simulator/`, `PROJE_OZETI.md`. Yalnız ikincisinde: `twip_firmware/`, `cdtp_eldiven/`.
- **Cihaz Değiştirme:** İşe başlarken `git pull`, bitince commit + push; hafıza dosyaları güncellenmeden push etme.
- **Türkçe Yol (`ç`) Yasağı:** Windows'ta `flutter` / `gradle` / `ndk` komutlarını doğrudan `çok disiplinli PROJE` yolundan çalıştırma; `.\build_and_install.ps1` veya `subst P:` ASCII sürücüsü kullan.
- **Hakem Bütünlüğü:** Elle `forcePass` / skor değiştirme ekleme; gerçek (`vault`) ve simülasyon (`sim_vault`) kasalarını karıştırma; FFI stringlerini `robot_core_free_string` ile serbest bırakmayı unutma.
