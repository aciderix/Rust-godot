#!/usr/bin/env python3
"""Benchmarks of the pilot of ADR-0008, step 5: ObjectDB::get_instance in C++ (real
object.cpp, engine flags) and the Rust handles (gd-pilot-object, release build). Prints
nanoseconds per operation; run it several times, timings vary with the machine."""
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "port/oracle"))
import run  # noqa: E402  (engine_flags)

src = ROOT / "port/pilot/bench/objectdb_get_instance.cpp"
flags = run.engine_flags("core/object/object")
with tempfile.TemporaryDirectory() as tmp:
    out = Path(tmp) / "bench_objectdb_get_instance"
    subprocess.run(["g++", *flags, "-fno-access-control", "-ffunction-sections", "-Wl,--gc-sections",
                    str(src), "-o", str(out)], cwd=ROOT, check=True)
    for _ in range(3):
        subprocess.run([str(out)], check=True)
for _ in range(3):
    subprocess.run(["cargo", "run", "-q", "--release", "-p", "gd-pilot-object", "--example", "bench_handles"],
                   cwd=ROOT / "rust", check=True)
