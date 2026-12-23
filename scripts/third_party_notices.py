#!/usr/bin/env python3
"""Write THIRD_PARTY_NOTICES.md: every Rust crate and npm package shipped in
the app, with its licence. Run from the repository root:

    python3 scripts/third_party_notices.py
"""
import json
import pathlib
import subprocess

root = pathlib.Path(__file__).resolve().parent.parent

meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--locked"], cwd=root))
workspace = set(meta["workspace_members"])
# Only crates actually linked into the app (normal dependencies, all targets).
resolve = {n["id"]: n for n in meta["resolve"]["nodes"]}
packages = {p["id"]: p for p in meta["packages"]}
app = next(i for i in workspace if packages[i]["name"] == "home-design-studio")
seen, stack = set(), [app]
while stack:
    pid = stack.pop()
    if pid in seen:
        continue
    seen.add(pid)
    for d in resolve[pid]["deps"]:
        if any(k["kind"] is None for k in d["dep_kinds"]):
            stack.append(d["pkg"])
crates = sorted(
    (packages[i]["name"], packages[i]["version"], packages[i].get("license") or "see crate")
    for i in seen if i not in workspace)

desktop = root / "apps" / "desktop"
tree = json.loads(subprocess.run(
    ["npm", "ls", "--omit=dev", "--all", "--json"], cwd=desktop,
    capture_output=True, text=True).stdout)
npm = {}
def walk(deps, base):
    for name, info in (deps or {}).items():
        pj = base / "node_modules" / name / "package.json"
        if not pj.exists():
            pj = desktop / "node_modules" / name / "package.json"
        if not pj.exists():
            continue  # optional peer dependency that is not installed or shipped
        lic = "unknown"
        if pj.exists():
            data = json.loads(pj.read_text())
            lic = data.get("license") or "unknown"
            if isinstance(lic, dict):
                lic = lic.get("type", "unknown")
            if lic == "unknown":
                # No licence field: name it from the LICENSE file's first line.
                for f in sorted(pj.parent.glob("LICEN[CS]E*")):
                    first = f.read_text(errors="ignore").strip().splitlines()[0]
                    for k in ("MIT", "ISC", "Apache", "BSD"):
                        if k in first:
                            lic = f"{k} (LICENSE file)"
                    break
        npm[(name, info.get("version", "?"))] = lic
        walk(info.get("dependencies"), base)
walk(tree.get("dependencies"), desktop)

out = ["# Third-party notices", "",
       "Home Design Studio itself is licensed under the PolyForm Noncommercial",
       "License 1.0.0 (see LICENSE.md). It includes the following software and",
       "data, which remain under their own licences; full licence texts are in",
       "each package (crates.io / npm) under the licence named here.", "",
       "## Data", "",
       "- **Helvetica and Helvetica-Bold glyph widths** (`crates/hds-export/src/metrics.rs`),",
       "  from Adobe's Core 14 AFM files: \"Copyright (c) 1985, 1987, 1989, 1990, 1997",
       "  Adobe Systems Incorporated. All Rights Reserved.\" Adobe permits use, copying",
       "  and distribution of these metrics for any purpose, provided the copyright",
       "  notice is retained. Helvetica is a trademark of Linotype-Hell AG and/or its",
       "  subsidiaries; PDFs name the standard font and do not embed it.", "",
       f"## Rust crates ({len(crates)})", "", "| Crate | Version | Licence |", "|---|---|---|"]
out += [f"| {n} | {v} | {l} |" for n, v, l in crates]
out += ["", f"## npm packages ({len(npm)})", "", "| Package | Version | Licence |", "|---|---|---|"]
out += [f"| {n} | {v} | {l} |" for (n, v), l in sorted(npm.items())]
(root / "THIRD_PARTY_NOTICES.md").write_text("\n".join(out) + "\n")
print(f"{len(crates)} crates, {len(npm)} npm packages")
