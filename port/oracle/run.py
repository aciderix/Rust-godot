#!/usr/bin/env python3
"""Run the C++ reference engine (oracle) to (re)generate goldens.

  python3 port/oracle/run.py <unit>        # e.g. core/error/error_list
  python3 port/oracle/run.py --all
  python3 port/oracle/run.py --cpp-tests "[Vector2]*"   # run the original doctest cases
  python3 port/oracle/run.py --cpp-oracle core/typedefs # C++ oracle module cases "[Oracle][<unit>]*"
                                                        # (binary built with custom_modules=port/oracle/cpp_modules)
  python3 port/oracle/run.py --cpp-standalone core/math/math_funcs_binary
        # standalone C++ program port/oracle/standalone/<slug>.cpp, for header-only code:
        # compiled with the engine's own flags (compile_commands.json), no engine relink.

Goldens land in port/golden/<slug>/ and are committed. They are NEVER edited by hand.
The oracle binary is the C++ engine built from the pinned reference commit
(see port/oracle/README.md); override with GODOT_ORACLE=/path/to/godot.
"""
import argparse
import glob
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PROJECT = ROOT / "port/oracle/project"
GOLDEN = ROOT / "port/golden"


def oracle_bin() -> str:
    env = os.environ.get("GODOT_ORACLE")
    if env:
        return env
    cands = sorted(glob.glob(str(ROOT / "bin/godot.linuxbsd.editor*.x86_64")))
    cands = [c for c in cands if not c.endswith((".llvm", ".san"))]
    if not cands:
        sys.exit("oracle binary not found: build it (port/oracle/README.md) or set GODOT_ORACLE")
    return cands[0]


def run_unit(slug: str) -> int:
    script = PROJECT / "units" / f"{slug}.gd"
    if not script.exists():
        print(f"no oracle script {script.relative_to(ROOT)}")
        return 1
    out = GOLDEN / slug
    cmd = [oracle_bin(), "--headless", "--path", str(PROJECT), "--script", f"res://units/{slug}.gd", "--", f"--out={out}"]
    try:
        res = subprocess.run(cmd, capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired as e:
        sys.stderr.write((e.stderr or b"")[-4000:].decode(errors="replace") if isinstance(e.stderr, bytes) else str(e.stderr)[-4000:])
        print(f"oracle TIMEOUT for {slug} (a script error usually leaves the engine running: check the log above)")
        return 1
    sys.stdout.write(res.stdout[-2000:])
    capture = "# oracle: capture-stderr" in script.read_text()
    if res.returncode != 0 or "SCRIPT ERROR" in res.stderr or (not capture and "ERROR:" in res.stderr):
        sys.stderr.write(res.stderr[-4000:])
        print(f"oracle FAILED for {slug} (rc={res.returncode})")
        return 1
    if capture:
        write_stderr_golden(slug, res.stderr, res.stdout)
    return 0


ERR_LINE = re.compile(r"^(ERROR|WARNING|SHADER ERROR): (.*)$")


def write_stderr_golden(slug: str, stderr: str, stdout: str):
    """Scripts marked `# oracle: capture-stderr` deliberately trigger engine errors:
    their `TYPE: message` lines (file/line/backtrace lines dropped: they name C++
    sources) become the golden `stderr_errors`, in order."""
    items = []
    for line in stderr.splitlines():
        m = ERR_LINE.match(line)
        if m:
            items.append({"t": "Array", "v": [{"t": "String", "v": m.group(1)}, {"t": "String", "v": m.group(2)}]})
    doc = {"unit": slug.replace("__", "/"), "case": "stderr_errors", "engine": "", "precision": "", "source": "gdscript_stderr",
           "value": {"t": "Array", "v": items}}
    first = re.search(r"Godot Engine v(\S+)", stdout + stderr)
    doc["engine"] = first.group(1) if first else "unknown"
    doc["precision"] = "single"
    out = GOLDEN / slug
    out.mkdir(parents=True, exist_ok=True)
    meta = [f"  {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}," for k, v in doc.items() if k != "value"]
    value = json.dumps(doc["value"], ensure_ascii=False, separators=(",", ":"))
    (out / "stderr_errors.json").write_text("{\n" + "\n".join(meta) + f'\n  "value": {value}\n}}\n')
    print(f"{slug}: stderr_errors.json ({len(items)} lines)")


def engine_flags(unit: str) -> list:
    """Compile flags of the engine build for `unit` (its own .cpp if compiled, else a
    sibling of the same directory, else core/os/os.cpp): same defines, includes,
    language standard and floating-point flags as the reference binary."""
    db = ROOT / "compile_commands.json"
    if not db.exists():
        sys.exit("compile_commands.json missing: python3 port/oracle/prebuilt.py install")
    entries = json.loads(db.read_text())

    def args(e):
        return e["arguments"] if "arguments" in e else shlex.split(e["command"])

    rel = {str(Path(e["file"])): e for e in entries}
    cands = [f"{unit}.cpp"]
    d = str(Path(unit).parent)
    cands += sorted(f for f in rel if str(Path(f).parent) == d)
    cands.append("core/os/os.cpp")
    e = next(rel[c] for c in cands if c in rel)
    out, skip = [], False
    for a in args(e)[1:]:
        if skip:
            skip = False
            continue
        if a in ("-o", "-c"):
            skip = a == "-o"
            continue
        if a.endswith((".cpp", ".cc", ".c")):
            continue
        out.append(a)
    return out


VARIANT_DEFINES_RE = re.compile(r"^// oracle: defines (.+)$", re.M)


def run_standalone(unit: str) -> int:
    """Compiles and runs port/oracle/standalone/<slug>.cpp and every variant
    <slug>.<variant>.cpp. A variant declares extra compiler defines with a line
    `// oracle: defines -DNAME ...` (e.g. a DEV_ENABLED build of a header whose
    macros depend on it); its cases must use their own names."""
    slug = unit.replace("/", "__")
    sdir = ROOT / "port/oracle/standalone"
    src = sdir / f"{slug}.cpp"
    if not src.exists():
        print(f"no standalone oracle {src.relative_to(ROOT)}")
        return 1
    srcs = [src, *sorted(sdir.glob(f"{slug}.*.cpp"))]
    n = 0
    for s in srcs:
        m = VARIANT_DEFINES_RE.search(s.read_text())
        extra = shlex.split(m.group(1)) if m else []
        with tempfile.TemporaryDirectory() as tmp:
            exe = Path(tmp) / slug
            cmd = ["g++", *engine_flags(unit), *extra, "-Werror", "-Iport/oracle/standalone", str(s), "-o", str(exe)]
            res = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
            if res.returncode != 0:
                sys.stderr.write(res.stderr[-6000:])
                print(f"standalone oracle {s.name} failed to compile/link (needs engine code? use the C++ oracle module)")
                return 1
            res = subprocess.run([str(exe)], cwd=ROOT, capture_output=True, text=True, timeout=300)
        if res.returncode != 0:
            sys.stderr.write(res.stderr[-4000:])
            print(f"standalone oracle {s.name} FAILED (rc={res.returncode})")
            return 1
        for line in res.stdout.splitlines():
            if not line.startswith("{"):
                continue
            doc = json.loads(line)
            if extra:
                doc["defines"] = " ".join(extra)
            out = GOLDEN / doc["unit"].replace("/", "__")
            out.mkdir(parents=True, exist_ok=True)
            # Readable metadata, compact value (goldens can hold 10^5+ items).
            meta = [f"  {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}," for k, v in doc.items() if k != "value"]
            value = json.dumps(doc["value"], ensure_ascii=False, separators=(",", ":"))
            (out / f"{doc['case']}.json").write_text("{\n" + "\n".join(meta) + f'\n  "value": {value}\n}}\n')
            n += 1
    print(f"{unit}: {n} golden(s) written")
    return 0 if n else 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("unit", nargs="?")
    ap.add_argument("--all", action="store_true")
    ap.add_argument("--cpp-tests", metavar="FILTER")
    ap.add_argument("--cpp-oracle", metavar="UNIT")
    ap.add_argument("--cpp-standalone", metavar="UNIT")
    a = ap.parse_args()
    if a.cpp_standalone:
        sys.exit(run_standalone(a.cpp_standalone))
    if a.cpp_tests:
        sys.exit(subprocess.call([oracle_bin(), "--headless", "--test", f"--test-case={a.cpp_tests}"]))
    if a.cpp_oracle:
        env = dict(os.environ, GODOT_ORACLE_OUT=str(GOLDEN))
        sys.exit(subprocess.call([oracle_bin(), "--headless", "--test", "--no-skip", f"--test-case=[Oracle][{a.cpp_oracle}]*"], cwd=ROOT, env=env))
    if a.all:
        rc = 0
        for s in sorted((PROJECT / "units").glob("*.gd")):
            rc |= run_unit(s.stem)
        sys.exit(rc)
    if not a.unit:
        ap.error("unit or --all")
    sys.exit(run_unit(a.unit.replace("/", "__")))


if __name__ == "__main__":
    main()
