"""Writes the licences of the Rust libraries built into the release's programs, as one text file.

    python third_party.py OUT.txt [--target x86_64-pc-windows-msvc]

Reads both Cargo workspaces (app: quickRS, the repo's root: quickrs-cli) and takes every library that ends up in a
program, with the licence files its author shipped. Fails if one has none and isn't listed in FALLBACK.
"""
import argparse
import glob
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
WORDS = ("LICEN", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE")
# libraries published without their licence file -> where the same text is: (library, None) for another library by
# the same licence, or (None, file here)
FALLBACK = {
    "alloc-stdlib": ("alloc-no-stdlib", None),
    "realfft": (None, "licences/realfft.txt"),
    "selectors": ("cssparser", None),
    "webview2-com": (None, "licences/webview2-com.txt"),
    "webview2-com-sys": (None, "licences/webview2-com.txt"),
}
FALLBACK_PREFIX = {"dasp": ("asio-sys", None)}  # Apache-2.0


def packages(workspace, root, target):
    out = subprocess.run(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target],
        cwd=workspace, check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout
    meta = json.loads(out)
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    pkgs = {p["id"]: p for p in meta["packages"]}
    todo = [i for i, p in pkgs.items() if p["name"] == root]
    seen = set()
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        for d in nodes[i]["deps"]:
            macro = any("proc-macro" in t["kind"] for t in pkgs[d["pkg"]]["targets"])
            if not macro and any(k["kind"] is None for k in d["dep_kinds"]):
                todo.append(d["pkg"])
    return [pkgs[i] for i in seen]


def texts(pkg):
    folder = os.path.dirname(pkg["manifest_path"])
    files = [f for f in glob.glob(os.path.join(folder, "*")) + glob.glob(os.path.join(folder, "LICENSES", "*"))
             if os.path.isfile(f) and any(w in os.path.basename(f).upper() for w in WORDS)
             or os.path.isfile(f) and os.path.basename(os.path.dirname(f)) == "LICENSES"]
    return [read(f) for f in sorted(files)]


def read(path):
    with open(path, encoding="utf-8", errors="replace") as f:
        return f.read().replace("\r\n", "\n").strip()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--target", default="x86_64-pc-windows-msvc")
    a = ap.parse_args()
    every = {}
    for workspace, root in ((os.path.join(ROOT, "app"), "quickrs-webui"), (ROOT, "qrs-cli")):
        for p in packages(workspace, root, a.target):
            every[(p["name"], p["version"])] = p
    own = {"quickrs-webui", "qrs-cli", "qrs-formats", "qrs-analysis", "qrs-audio", "qrs-library"}
    libs = [p for k, p in sorted(every.items()) if p["name"] not in own]
    by_name = {p["name"]: p for p in libs}
    groups, missing = {}, []
    for p in libs:
        found = texts(p)
        if not found:
            where = FALLBACK.get(p["name"]) or next(
                (w for pre, w in FALLBACK_PREFIX.items() if p["name"].startswith(pre)), None)
            if where and where[0] in by_name:
                found = texts(by_name[where[0]])
            elif where and where[1]:
                found = [read(os.path.join(HERE, where[1]))]
        if not found:
            missing.append(f"{p['name']} {p['version']} ({p['license']})")
        for t in found:
            groups.setdefault(t, []).append(f"{p['name']} {p['version']}")
    if missing:
        sys.exit("no licence text for: " + ", ".join(missing))
    line = "=" * 100
    with open(a.out, "w", encoding="utf-8", newline="\r\n") as f:
        f.write("The Rust libraries built into quickRS.exe and quickrs-cli.exe\n\n"
                "Each library's source is at https://crates.io/crates/<name>/<version>, unchanged, except asio-sys,\n"
                "which is changed: its source is in vendor/asio-sys in quickRS's own source. That is also where to get\n"
                "the source of those under the MPL-2.0.\n\n")
        for p in libs:
            f.write(f"  {p['name']} {p['version']}: {p['license'] or 'see its text below'}\n")
        for t, names in groups.items():
            f.write(f"\n\n{line}\n{', '.join(names)}\n{line}\n\n{t}\n")
    print(f"{len(libs)} libraries, {len(groups)} texts")


main()
