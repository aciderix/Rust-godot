#!/usr/bin/env python3
"""Prebuilt C++ reference engine (oracle) committed in the repository.

Building the oracle takes ~25 min on 4 cores; to avoid it, the build products
needed by the pipeline are committed under port/oracle/prebuilt/:

  godot.linuxbsd.editor.x86_64.xz.NN   the oracle binary (xz, split < 50 MB parts)
  build-tree.tar.xz                    compile_commands.json + every generated
                                       *.gen.h / *.gen.inc (needed by `port.py symbols`)
  MANIFEST.json                        sha256 of each artifact, reference commit, build command

  python3 port/oracle/prebuilt.py install   # restore bin/ + generated headers (idempotent, ~10 s)
  python3 port/oracle/prebuilt.py status    # is the installed oracle the committed one?
  python3 port/oracle/prebuilt.py pack      # after rebuilding the oracle: refresh the artifacts

The SessionStart hook runs `install` automatically. Never commit an oracle built from
a modified engine tree: only port/oracle/cpp_modules may differ (ADR-0001).
"""
import hashlib
import json
import lzma
import os
import subprocess
import sys
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PRE = ROOT / "port/oracle/prebuilt"
BIN_NAME = "godot.linuxbsd.editor.x86_64"
BIN = ROOT / "bin" / BIN_NAME
PART_SIZE = 45 * 1024 * 1024
BUILD_CMD = "scons platform=linuxbsd target=editor tests=yes compiledb=yes custom_modules=port/oracle/cpp_modules -j$(nproc)"


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def manifest():
    p = PRE / "MANIFEST.json"
    return json.loads(p.read_text()) if p.exists() else None


def generated_files():
    out = subprocess.check_output(["git", "-C", str(ROOT), "ls-files", "-o", "--exclude-standard", "-i", "--exclude-per-directory=.gitignore"], text=True)
    names = [l for l in out.splitlines() if (l.endswith(".gen.h") or l.endswith(".gen.inc")) and not l.startswith("bin/")]
    return sorted(names)


def pack():
    if not BIN.exists():
        sys.exit(f"{BIN} missing: build the oracle first ({BUILD_CMD})")
    PRE.mkdir(parents=True, exist_ok=True)
    for old in PRE.glob(BIN_NAME + ".xz.*"):
        old.unlink()
    print("compressing binary (xz -9e, a few minutes)…")
    xz = subprocess.run(["xz", "-T0", "-9e", "-c", str(BIN)], check=True, stdout=subprocess.PIPE).stdout
    parts = []
    for i in range(0, len(xz), PART_SIZE):
        name = f"{BIN_NAME}.xz.{i // PART_SIZE:02d}"
        (PRE / name).write_bytes(xz[i : i + PART_SIZE])
        parts.append(name)
    # build tree: compile_commands.json (directory made relative) + generated headers
    db = json.loads((ROOT / "compile_commands.json").read_text())
    for e in db:
        e["directory"] = "."
    tmp_db = PRE / "compile_commands.json"
    tmp_db.write_text(json.dumps(db))
    gens = generated_files()
    with tarfile.open(PRE / "build-tree.tar.xz", "w:xz", preset=9) as t:
        t.add(tmp_db, arcname="compile_commands.json")
        for g in gens:
            t.add(ROOT / g, arcname=g)
    tmp_db.unlink()
    m = {
        "binary": BIN_NAME,
        "binary_sha256": sha256(BIN),
        "parts": parts,
        "build_tree_sha256": sha256(PRE / "build-tree.tar.xz"),
        "generated_files": len(gens),
        "built_from_commit": subprocess.check_output(["git", "-C", str(ROOT), "rev-parse", "HEAD"], text=True).strip(),
        "version": subprocess.run([str(BIN), "--headless", "--version"], capture_output=True, text=True).stdout.strip(),
        "build_command": BUILD_CMD,
    }
    (PRE / "MANIFEST.json").write_text(json.dumps(m, indent=1) + "\n")
    print(json.dumps(m, indent=1))


def install(quiet=False):
    m = manifest()
    if m is None:
        if not quiet:
            print("no prebuilt oracle committed")
        return 1
    if not (BIN.exists() and sha256(BIN) == m["binary_sha256"]):
        data = b"".join((PRE / p).read_bytes() for p in m["parts"])
        BIN.parent.mkdir(parents=True, exist_ok=True)
        tmp = BIN.with_suffix(".tmp")
        tmp.write_bytes(lzma.decompress(data))
        if sha256(tmp) != m["binary_sha256"]:
            tmp.unlink()
            sys.exit("prebuilt oracle: checksum mismatch")
        tmp.chmod(0o755)
        os.replace(tmp, BIN)
        if not quiet:
            print(f"oracle installed: {BIN.relative_to(ROOT)} ({m['version']})")
    stamp = ROOT / "bin" / ".build-tree.sha256"
    if not ((ROOT / "compile_commands.json").exists() and stamp.exists() and stamp.read_text() == m["build_tree_sha256"]):
        with tarfile.open(PRE / "build-tree.tar.xz", "r:xz") as t:
            t.extractall(ROOT, filter="data")
        db = json.loads((ROOT / "compile_commands.json").read_text())
        for e in db:
            e["directory"] = str(ROOT)
        (ROOT / "compile_commands.json").write_text(json.dumps(db))
        stamp.write_text(m["build_tree_sha256"])
        if not quiet:
            print(f"build tree installed: compile_commands.json + {m['generated_files']} generated headers")
    return 0


def status():
    m = manifest()
    if m is None:
        print("no prebuilt oracle")
        return 1
    ok = BIN.exists() and sha256(BIN) == m["binary_sha256"]
    print(f"prebuilt oracle {m['version']} built from {m['built_from_commit'][:10]}: {'installed' if ok else 'NOT installed (run install)'}")
    return 0 if ok else 1


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "status"
    sys.exit({"pack": lambda: pack() or 0, "install": lambda: install("--quiet" in sys.argv), "status": status}[cmd]())
