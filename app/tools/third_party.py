"""Writes THIRD_PARTY.txt: every library in the Windows build and its licence texts.

Developers only. Run in the app folder after the dependencies change: python tools/third_party.py
"""

import json
import pathlib
import subprocess


def cargo(*args):
    return subprocess.check_output(["cargo", *args, "--locked"], encoding="utf-8")


# cargo tree says what really goes into the program; cargo metadata also lists libraries that stay switched off
tree = cargo("tree", "--target", "x86_64-pc-windows-msvc", "-e", "normal", "--prefix", "none", "--format", "{p}")
inside = {(name, version.removeprefix("v")) for name, version, *_ in (line.split() for line in tree.splitlines() if line)}
meta = json.loads(cargo("metadata", "--format-version", "1"))
root = meta["resolve"]["root"]
used = sorted((p for p in meta["packages"] if p["id"] != root and (p["name"], p["version"]) in inside), key=lambda p: (p["name"].lower(), p["version"]))

texts, without = {}, []
for p in used:
    folder = pathlib.Path(p["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")))
    if p["license_file"] and (folder / p["license_file"]).is_file():
        files.append(folder / p["license_file"])
    if not files:
        without.append(p["name"])
    for f in files:
        text = f.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()
        texts.setdefault(text, set()).add(p["name"])

out = ["The Aquadimension Neptunia app contains these open source libraries. Their license texts follow the list.", ""]
out += [f"{p['name']} {p['version']}  {p['license'] or 'see license file'}  {p['repository'] or ''}".rstrip() for p in used]
for text, names in sorted(texts.items(), key=lambda t: (sorted(t[1]), t[0])):
    out += ["", "=" * 100, "Applies to: " + ", ".join(sorted(names)), "", text]
pathlib.Path("THIRD_PARTY.txt").write_text("\n".join(out) + "\n", encoding="utf-8", newline="\n")
print(f"{len(used)} libraries, {len(texts)} license texts; no license file in the package: {', '.join(without) or 'none'}")
