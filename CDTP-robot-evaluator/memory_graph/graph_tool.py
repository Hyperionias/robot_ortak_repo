#!/usr/bin/env python3
"""
YTÜ ÇDTP Grup 27 (Modül D) — Graf Tabanlı Hafıza Doğrulama ve Sorgu Aracı.
Sıfır dış bağımlılık (yalnız Python standart kütüphanesi).

Kullanım:
  py memory_graph/graph_tool.py --verify
  py memory_graph/graph_tool.py --stats
  py memory_graph/graph_tool.py --query <terim>
  py memory_graph/graph_tool.py --impact <dugum_id_veya_yol> [--depth 2]
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import Counter, defaultdict, deque
from pathlib import Path
from typing import Any

# Windows PowerShell'de Türkçe karakterlerin güvenli basılması için UTF-8
if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
if hasattr(sys.stderr, "reconfigure"):
    sys.stderr.reconfigure(encoding="utf-8", errors="replace")

GRAPH_DIR = Path(__file__).resolve().parent
REPO_ROOT = GRAPH_DIR.parent
GRAPH_PATH = GRAPH_DIR / "graph.json"

FFI_FN_RE = re.compile(
    r'pub\s+unsafe\s+extern\s+"C"\s+fn\s+(robot_core_\w+)',
    re.MULTILINE,
)


def load_graph() -> dict[str, Any]:
    if not GRAPH_PATH.exists():
        print(f"HATA: {GRAPH_PATH} bulunamadı.", file=sys.stderr)
        sys.exit(1)
    with GRAPH_PATH.open("r", encoding="utf-8") as f:
        return json.load(f)


def discover_source_files() -> set[str]:
    roots = [
        ("lib", "*.dart"),
        ("test", "*.dart"),
        ("rust_core/src", "*.rs"),
        ("rust_core/tests", "*.rs"),
    ]
    found: set[str] = set()
    for rel_dir, pattern in roots:
        base = REPO_ROOT / rel_dir
        if not base.exists():
            continue
        for path in base.rglob(pattern):
            if path.is_file():
                found.add(path.relative_to(REPO_ROOT).as_posix())
    return found


def extract_ffi_symbols() -> set[str]:
    ffi_file = REPO_ROOT / "rust_core" / "src" / "ffi.rs"
    if not ffi_file.exists():
        return set()
    text = ffi_file.read_text(encoding="utf-8")
    return set(FFI_FN_RE.findall(text))


def cmd_verify(graph: dict[str, Any]) -> int:
    errors: list[str] = []

    for key in ("schema_version", "project", "subgraphs", "ffi_exports", "nodes", "edges"):
        if key not in graph:
            errors.append(f"Eksik üst düzey alan: {key}")
    if errors:
        for e in errors:
            print(f"[HATA] {e}", file=sys.stderr)
        return 1

    nodes = graph["nodes"]
    edges = graph["edges"]
    subgraphs = graph["subgraphs"]
    ffi_exports = graph["ffi_exports"]

    node_by_id: dict[str, dict[str, Any]] = {}
    registered_paths: set[str] = set()

    for idx, node in enumerate(nodes):
        nid = node.get("id")
        npath = node.get("path")
        cluster = node.get("cluster")
        if not nid or not npath:
            errors.append(f"Düğüm #{idx} id veya path eksik")
            continue
        if nid in node_by_id:
            errors.append(f"Tekrarlayan düğüm id: {nid}")
        node_by_id[nid] = node
        registered_paths.add(npath)

        full_path = REPO_ROOT / npath
        if not full_path.exists():
            errors.append(f"Diskte bulunmayan düğüm yolu: {nid} -> {npath}")

        if cluster not in subgraphs:
            errors.append(f"Geçersiz alt-graf kümesi ({nid}): {cluster}")

    for sg_id, sg_meta in subgraphs.items():
        sg_path = GRAPH_DIR / sg_meta.get("path", "")
        if not sg_path.exists():
            errors.append(f"Alt-graf dosyası bulunamadı ({sg_id}): {sg_path}")

    for idx, edge in enumerate(edges):
        src = edge.get("from")
        dst = edge.get("to")
        rel = edge.get("relation")
        if src not in node_by_id:
            errors.append(f"Kırık kenar #{idx} (from bulunamadı): {src} -> {dst}")
        if dst not in node_by_id:
            errors.append(f"Kırık kenar #{idx} (to bulunamadı): {src} -> {dst}")
        if not rel:
            errors.append(f"Kenar #{idx} relation alanı boş: {src} -> {dst}")

    disk_sources = discover_source_files()
    missing_sources = sorted(disk_sources - registered_paths)
    if missing_sources:
        errors.append(
            f"graph.json'a eklenmemiş {len(missing_sources)} kaynak dosyası var:\n  - "
            + "\n  - ".join(missing_sources)
        )

    actual_ffi = extract_ffi_symbols()
    graph_ffi = {item.get("c_symbol") for item in ffi_exports if item.get("c_symbol")}
    missing_ffi = sorted(actual_ffi - graph_ffi)
    extra_ffi = sorted(graph_ffi - actual_ffi)
    if missing_ffi:
        errors.append(f"ffi_exports içinde eksik C-ABI sembolleri: {', '.join(missing_ffi)}")
    if extra_ffi:
        errors.append(f"ffi.rs içinde olmayan hayalet C-ABI sembolleri: {', '.join(extra_ffi)}")

    if errors:
        print("DOĞRULAMA BAŞARISIZ:", file=sys.stderr)
        for err in errors:
            print(f"  * {err}", file=sys.stderr)
        return 1

    print(
        f"PASS: {len(nodes)} düğüm ({len(disk_sources)} kaynak dosya %100 kapsamlı), "
        f"{len(edges)} kenar, {len(subgraphs)} alt-graf, {len(graph_ffi)} FFI sembolü doğrulandı."
    )
    return 0


def cmd_stats(graph: dict[str, Any]) -> int:
    nodes = graph["nodes"]
    edges = graph["edges"]
    by_cluster = Counter(n["cluster"] for n in nodes)
    by_layer = Counter(n["layer"] for n in nodes)
    by_rel = Counter(e["relation"] for e in edges)

    print(f"Proje: {graph['project']['name']} | Güncelleme: {graph['last_updated']}")
    print(f"Toplam: {len(nodes)} düğüm | {len(edges)} kenar | {len(graph['ffi_exports'])} FFI | {len(graph['subgraphs'])} alt-graf")
    print("Kümeler:", ", ".join(f"{k}={v}" for k, v in sorted(by_cluster.items())))
    print("Katmanlar:", ", ".join(f"{k}={v}" for k, v in sorted(by_layer.items())))
    print("İlişkiler:", ", ".join(f"{k}={v}" for k, v in sorted(by_rel.items())))
    return 0


def resolve_nodes(graph: dict[str, Any], term: str) -> list[dict[str, Any]]:
    q = term.lower().strip()
    exact = [n for n in graph["nodes"] if n["id"].lower() == q or n["path"].lower() == q]
    if exact:
        return exact
    matches = []
    for n in graph["nodes"]:
        haystack = " ".join(
            [
                n["id"],
                n["path"],
                n["cluster"],
                n.get("summary", ""),
                " ".join(n.get("symbols", [])),
            ]
        ).lower()
        if q in haystack:
            matches.append(n)
    return matches


def cmd_query(graph: dict[str, Any], term: str) -> int:
    matches = resolve_nodes(graph, term)
    if not matches:
        print(f"Eşleşen düğüm bulunamadı: {term}")
        return 1

    outgoing = defaultdict(list)
    incoming = defaultdict(list)
    for e in graph["edges"]:
        outgoing[e["from"]].append(e)
        incoming[e["to"]].append(e)

    for n in matches[:8]:
        nid = n["id"]
        sg_path = graph["subgraphs"][n["cluster"]]["path"]
        print(f"[{nid}] {n['path']} (alt-graf: memory_graph/{sg_path})")
        print(f"  Özet: {n['summary']}")
        if n.get("symbols"):
            print(f"  Semboller: {', '.join(n['symbols'][:10])}")
        if n.get("invariants"):
            print(f"  Kurallar: {' | '.join(n['invariants'])}")
        in_e = incoming[nid]
        out_e = outgoing[nid]
        if in_e:
            print("  Gelen (<-): " + "; ".join(f"{e['from']} ({e['relation']})" for e in in_e[:8]))
        if out_e:
            print("  Giden (->): " + "; ".join(f"{e['to']} ({e['relation']})" for e in out_e[:8]))
    if len(matches) > 8:
        print(f"... +{len(matches) - 8} ek eşleşme (daha spesifik terim kullanın)")
    return 0


def cmd_impact(graph: dict[str, Any], target: str, max_depth: int) -> int:
    seeds = resolve_nodes(graph, target)
    if not seeds:
        print(f"Başlangıç düğümü bulunamadı: {target}")
        return 1

    rev = defaultdict(list)
    fwd = defaultdict(list)
    for e in graph["edges"]:
        rev[e["to"]].append((e["from"], e["relation"]))
        fwd[e["from"]].append((e["to"], e["relation"]))

    node_map = {n["id"]: n for n in graph["nodes"]}

    for seed in seeds[:3]:
        sid = seed["id"]
        print(f"Etki Analizi: {sid} ({seed['path']}) [derinlik={max_depth}]")
        visited = {sid}
        q: deque[tuple[str, int, str]] = deque([(sid, 0, "kök")])
        while q:
            cur, d, via = q.popleft()
            if d > 0:
                n = node_map[cur]
                print(f"  {'  ' * (d - 1)}L{d} {cur} [{n['path']}] <- {via}")
            if d >= max_depth:
                continue
            for nxt, rel in rev[cur]:
                if nxt not in visited:
                    visited.add(nxt)
                    q.append((nxt, d + 1, f"kullanan:{rel}"))
            for nxt, rel in fwd[cur]:
                if nxt not in visited:
                    visited.add(nxt)
                    q.append((nxt, d + 1, f"bağımlı:{rel}"))
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Robot Evaluator Graf Hafıza Aracı")
    parser.add_argument("--verify", action="store_true", help="Graf tutarlılığını ve %%100 kapsamı doğrula")
    parser.add_argument("--stats", action="store_true", help="Graf istatistiklerini yazdır")
    parser.add_argument("--query", type=str, help="Düğüm, yol veya sembol ara")
    parser.add_argument("--impact", type=str, help="Değişiklik etki analizini göster")
    parser.add_argument("--depth", type=int, default=2, help="Etki analizi BFS derinliği (varsayılan 2)")
    args = parser.parse_args()

    graph = load_graph()
    if args.verify:
        return cmd_verify(graph)
    if args.stats:
        return cmd_stats(graph)
    if args.query:
        return cmd_query(graph, args.query)
    if args.impact:
        return cmd_impact(graph, args.impact, args.depth)

    parser.print_help()
    return 0


if __name__ == "__main__":
    sys.exit(main())
