# CLAUDE.md — `mobil uygulama/` Zorunlu Ajan Kuralları

Bu repo için bağlayıcı kurallar [AGENTS.md](./AGENTS.md) içindedir. Özet zorunluluklar:

1. **İlk Okuma:** Herhangi bir kod aramadan önce `memory_graph/INDEX.md` ve ilgili 1–2 `memory_graph/subgraphs/*.md` dosyasını oku (`py memory_graph/graph_tool.py --query <terim>` kullan).
2. **Zorunlu Güncelleme:** Yaptığın her değişiklikten sonra `memory_graph/graph.json`, ilgili `subgraphs/*.md` ve `memory_graph/CHANGELOG_GRAPH.md` dosyalarını güncelle.
3. **Doğrulama:** Yanıtı bitirmeden önce `py memory_graph/graph_tool.py --verify` çalıştırıp `0` çıkış kodu al.
4. **Windows Derleme:** Yol `ç` içerdiğinden Flutter/Gradle/NDK işlerini `.\build_and_install.ps1` veya `subst P:` üzerinden çalıştır.
