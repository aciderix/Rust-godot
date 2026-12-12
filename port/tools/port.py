#!/usr/bin/env python3
"""
port.py - the single entry point of the Godot -> Rust porting pipeline.

Every agent / session uses this tool. It never needs network access and
only uses the Python standard library (plus clang for `symbols`).

  python3 port/tools/port.py brief            # where are we? what next? (run first, every session)
  python3 port/tools/port.py scan             # regenerate the inventory of the C++ engine
  python3 port/tools/port.py status           # regenerate port/STATUS.md from facts
  python3 port/tools/port.py next [-n 20]     # units that can be started now
  python3 port/tools/port.py show <unit>      # everything about one unit
  python3 port/tools/port.py claim <unit> --by <who> [--note ...] [--force] [--override-gate]
  python3 port/tools/port.py release <unit>
  python3 port/tools/port.py symbols <unit>   # generate the symbol checklist (clang AST)
  python3 port/tools/port.py coverage <unit>  # symbols / C++ tests still missing in Rust
  python3 port/tools/port.py verify <unit>    # run the parity tests, write evidence
  python3 port/tools/port.py verify --stale   # the same for every ported unit whose evidence is stale
  python3 port/tools/port.py check            # consistency gate (CI, hooks); exit 1 on violation
  python3 port/tools/port.py statusline       # one-line progress (Claude Code status line)
  python3 port/tools/port.py impact <rev>     # what a newer C++ commit (fetched locally) changes for the port

Unit status is never written by hand. It is DERIVED:
  todo         nothing exists
  claimed      port/claims/<slug>.toml exists (someone is on it)
  in_progress  Rust code carries `@godot-unit: <unit>` but the symbol checklist is not fully covered
  ported       every symbol of port/units/<slug>/symbols.json is covered in Rust
               (`@godot-symbol:` or justified `@godot-na:`), every C++ TEST_CASE mapped
  verified     ported + fresh evidence (port/units/<slug>/evidence.json) whose hashes match
               the current Rust sources, symbol checklist and goldens, with 0 failures
An in_progress unit is also "waiting" (ADR-0019) when everything it misses is declared
`@godot-wait: <id> -- <unit>` / `@godot-stub: <unit> -- ...` for units of its own
implementation cycle that are not ported yet: it is not finished, but the units of its
cycle that depend on it may start. When every unit it waited for is ported, it is listed
"to resume". A wait may name the symbols it needs, `<unit>{<symbol>; <symbol>}`: that unit
is then awaited only until these symbols are covered (ADR-0029). The evidence of a unit also
covers the Rust files of the units of its cycle it depends on that are not ported (ADR-0029).
A unit listed in port/gates.toml under an ADR that is not accepted yet is "held back"
(ADR-0021): it is never proposed as ready and `claim` refuses it without --override-gate.
See port/RULES.md.
"""

from __future__ import annotations

import argparse
import datetime as _dt
import hashlib
import json
import os
import re
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PORT = ROOT / "port"
INV = PORT / "inventory"
UNITS_DIR = PORT / "units"
CLAIMS = PORT / "claims"
RUST = ROOT / "rust"
STATUS_MD = PORT / "STATUS.md"
GATES = PORT / "gates.toml"
DECISIONS = PORT / "decisions"

ENGINE_DIRS = ["core", "servers", "scene", "main", "editor", "modules", "drivers", "platform"]
TEST_DIRS = ["tests"]
CPP_EXT = {".h", ".hpp", ".hh", ".cpp", ".cc", ".c", ".inc", ".mm", ".m"}
SHADER_EXT = {".glsl"}
GLUE_EXT = {".java", ".kt", ".kts", ".js", ".mjs", ".swift", ".gradle"}
BUILD_NAMES = {"SCsub", "SConstruct"}
SKIP_DIR_PARTS = {"__pycache__", ".git", "thirdparty", "build", ".gradle", "node_modules", "bin"}

LAYER_ORDER = ["core", "servers", "scene", "modules", "drivers", "platform", "editor", "main"]
STATUS_ORDER = ["todo", "claimed", "in_progress", "ported", "verified"]

MARK_UNIT = re.compile(r"@godot-unit:\s*([\w./+-]+)")
MARK_SYMBOL = re.compile(r"@godot-symbol:\s*(.+?)\s*(?:\*/)?$")
MARK_NA = re.compile(r"@godot-na:\s*(.+?)\s+--\s+(.*)$")
MARK_TEST = re.compile(r"@godot-test:\s*(.+?)\s*$")
ADR_REF = re.compile(r"ADR-\d{4}")
PLACEHOLDER_RE = re.compile(r"\b(todo|unimplemented)!\s*\(|\bFIXME\b|\bXXX\b|@godot-stub")
# In comments only the explicit markers count (prose may mention `todo!()`).
PLACEHOLDER_COMMENT_RE = re.compile(r"\bFIXME\b|\bXXX\b|@godot-stub")
# ADR-0019: `@godot-wait: <id> -- <unit>[, <unit>…] [: reason]` and
# `@godot-stub: <unit>[, <unit>…] -- <explanation>` (unit ids always contain a `/`).
# ADR-0029: an awaited unit may carry the symbols needed, `<unit>{<symbol>; <symbol>…}` (no
# symbol id contains `{`, `}` or `;`).
UNIT_ID = r"[\w.+-]+(?:/[\w.+-]+)+"
WAIT_ITEM = rf"{UNIT_ID}(?:\s*\{{[^{{}}]*\}})?"
MARK_WAIT = re.compile(r"@godot-wait:\s*(.+?)\s+--\s+(.*)$")
WAIT_UNITS = re.compile(rf"^({WAIT_ITEM}(?:\s*,\s*{WAIT_ITEM})*)(?:\s*(?::|--|\().*)?$")
WAIT_ITEM_RE = re.compile(rf"({UNIT_ID})\s*(?:\{{([^{{}}]*)\}})?")
STUB_WAIT = re.compile(rf"@godot-stub:\s*({UNIT_ID}(?:\s*,\s*{UNIT_ID})*)\s+--\s")
# ADR-0021: first word of an ADR's status line ("Statut : **Proposé** — …" -> "Proposé").
ADR_STATUS = re.compile(r"^Statut\s*:\s*\**\s*(\w+)", re.M)


# --------------------------------------------------------------------------- helpers

def slug(unit: str) -> str:
    return unit.replace("/", "__")


def rel(p: Path) -> str:
    return p.relative_to(ROOT).as_posix()


def now() -> str:
    return _dt.datetime.now(_dt.timezone.utc).replace(microsecond=0).isoformat()


def sha256_files(paths) -> str:
    h = hashlib.sha256()
    for p in sorted(set(paths), key=lambda x: str(x)):
        p = Path(p)
        h.update(rel(p).encode())
        h.update(b"\0")
        if p.exists():
            h.update(p.read_bytes())
        h.update(b"\0")
    return h.hexdigest()


def reference_commit() -> str:
    try:
        import tomllib

        return tomllib.loads(read_text(PORT / "reference.toml"))["godot_commit"]
    except Exception:
        return "unknown"


def reference_version() -> str:
    try:
        import tomllib

        return tomllib.loads(read_text(PORT / "reference.toml"))["version"]
    except Exception:
        return "unknown"


def git_head() -> str:
    try:
        return subprocess.check_output(["git", "-C", str(ROOT), "rev-parse", "HEAD"], text=True).strip()
    except Exception:
        return "unknown"


def load_json(p: Path, default=None):
    if not p.exists():
        return default
    return json.loads(p.read_text(encoding="utf-8"))


def dump_json(p: Path, data) -> None:
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(json.dumps(data, indent=1, sort_keys=True, ensure_ascii=False) + "\n", encoding="utf-8")


def read_text(p: Path) -> str:
    try:
        return p.read_text(encoding="utf-8", errors="replace")
    except Exception:
        return ""


def count_loc(text: str) -> int:
    return sum(1 for line in text.splitlines() if line.strip())


def parse_toml_simple(text: str) -> dict:
    """Tiny TOML subset reader (key = "string" | int | true/false) - avoids deps for py<3.11."""
    try:
        import tomllib  # type: ignore

        return tomllib.loads(text)
    except ModuleNotFoundError:
        out = {}
        for line in text.splitlines():
            line = line.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            k, v = line.split("=", 1)
            v = v.strip()
            if v.startswith('"'):
                v = v.strip('"')
            elif v in ("true", "false"):
                v = v == "true"
            out[k.strip()] = v
        return out


# --------------------------------------------------------------------------- classification

def component_of(path: str) -> tuple[str, str]:
    """Return (layer, component) for a repo-relative path."""
    parts = path.split("/")
    top = parts[0]
    if top in ("core", "servers", "scene", "editor"):
        if len(parts) == 2:
            return top, f"{top}/_root"
        return top, f"{top}/{parts[1]}"
    if top == "main":
        return "main", "main"
    if top == "modules":
        if len(parts) == 2:
            return "modules", "modules/_root"
        sub = ""
        if len(parts) > 3 and parts[2] in ("editor", "tests"):
            sub = ":" + parts[2]
        if sub == ":editor":
            return "editor", f"modules/{parts[1]}{sub}"
        return "modules", f"modules/{parts[1]}{sub}"
    if top in ("drivers", "platform"):
        if len(parts) == 2:
            return top, f"{top}/_root"
        return top, f"{top}/{parts[1]}"
    if top == "tests":
        return "tests", "tests"
    return "other", top


def unit_of(path: str) -> str:
    p = path
    for suf in (".compat.inc", ".gen.h", ".glsl.gen.h"):
        if p.endswith(suf):
            return p[: -len(suf)]
    base, ext = os.path.splitext(p)
    return base


def kind_of(path: str) -> str | None:
    name = os.path.basename(path)
    ext = os.path.splitext(name)[1]
    if name in BUILD_NAMES or (ext == ".py"):
        return "build"
    if ext in CPP_EXT:
        return "cpp"
    if ext in SHADER_EXT:
        return "shader"
    if ext in GLUE_EXT:
        return "glue"
    return None


_GIT_FILES = None


def walk(dirs):
    """Tracked files only (generated *.gen.h etc. from a local build are ignored)."""
    global _GIT_FILES
    if _GIT_FILES is None:
        try:
            out = subprocess.check_output(["git", "-C", str(ROOT), "ls-files", "-z"], text=True)
            _GIT_FILES = [x for x in out.split("\0") if x]
        except Exception:
            _GIT_FILES = []
    if _GIT_FILES:
        for f in _GIT_FILES:
            parts = f.split("/")
            if parts[0] in dirs and not (set(parts[:-1]) & SKIP_DIR_PARTS):
                yield ROOT / f
        return
    for d in dirs:
        base = ROOT / d
        if not base.exists():
            continue
        for dirpath, dirnames, filenames in os.walk(base):
            dirnames[:] = sorted(x for x in dirnames if x not in SKIP_DIR_PARTS)
            for f in sorted(filenames):
                yield Path(dirpath) / f


INCLUDE_RE = re.compile(r'^\s*#\s*(?:include|import)\s*[<"]([^>"]+)[>"]', re.M)
TESTCASE_RE = re.compile(r'TEST_CASE(?:_TEMPLATE)?\s*\(\s*"((?:[^"\\]|\\.)*)"')
SUBCASE_RE = re.compile(r'SUBCASE\s*\(\s*"((?:[^"\\]|\\.)*)"')
GDCLASS_RE = re.compile(r"\bGDCLASS\s*\(\s*(\w+)\s*,\s*(\w+)\s*\)")
GDSOFTCLASS_RE = re.compile(r"\bGDSOFTCLASS\s*\(\s*(\w+)\s*,\s*(\w+)\s*\)")
TYPE_DECL_RE = re.compile(r"^\s*(?:struct|class)\s+(?:\[\[nodiscard\]\]\s+)?(?:_NO_DISCARD_\s+)?(?:GODOT_\w+\s+)?(\w+)\s*(?:final\s*)?[:{]", re.M)


GENERIC_TEST_TAGS = {"SceneTree", "Node", "Editor", "Modules", "Oracle", "Viewport", "Object"}
GUARD_TOKENS = ("TOOLS_ENABLED", "TESTS_ENABLED", "DEBUG_ENABLED", "MODULE_", "_ENABLED")
COND_RE = re.compile(r"^\s*#\s*(if|ifdef|ifndef|elif|else|endif)\b(.*)$")


def includes_with_guards(text: str):
    """Yield (include, guard) where guard is the innermost feature condition (e.g. TOOLS_ENABLED) or ''."""
    stack = []
    for line in text.splitlines():
        m = COND_RE.match(line)
        if m:
            d, cond = m.group(1), m.group(2)
            if d in ("if", "ifdef", "ifndef"):
                neg = d == "ifndef" or cond.strip().startswith("!")
                tok = next((t for t in ("TOOLS_ENABLED", "TESTS_ENABLED") if t in cond), "")
                stack.append(("" if neg else tok))
            elif d in ("elif", "else"):
                if stack:
                    stack[-1] = ""
            elif d == "endif":
                if stack:
                    stack.pop()
            continue
        mi = INCLUDE_RE.match(line)
        if mi:
            guard = next((g for g in reversed(stack) if g), "")
            yield mi.group(1), guard


def doc_classes():
    """Return {class_name: {file, methods, members, signals, constants}} from the XML class reference."""
    out = {}
    files = list((ROOT / "doc" / "classes").glob("*.xml"))
    files += list((ROOT / "modules").glob("*/doc_classes/*.xml"))
    files += list((ROOT / "platform").glob("*/doc_classes/*.xml"))
    for f in sorted(files):
        t = read_text(f)
        m = re.search(r'<class name="([^"]+)"', t)
        if not m:
            continue
        out[m.group(1)] = {
            "file": rel(f),
            "methods": len(re.findall(r"<method name=", t)),
            "members": len(re.findall(r"<member name=", t)),
            "signals": len(re.findall(r"<signal name=", t)),
            "constants": len(re.findall(r"<constant name=", t)),
            "operators": len(re.findall(r"<operator name=", t)),
            "constructors": len(re.findall(r"<constructor name=", t)),
        }
    return out


# --------------------------------------------------------------------------- scan

def cmd_scan(args):
    files = {}
    for p in walk(ENGINE_DIRS + TEST_DIRS):
        r = rel(p)
        k = kind_of(r)
        if k is None:
            continue
        files[r] = k

    all_paths = set(files)
    # thirdparty index: path-suffix -> library
    tp_root = ROOT / "thirdparty"
    tp_index = {}
    tp_libs = {}
    if tp_root.exists():
        for lib in sorted(x for x in tp_root.iterdir() if x.is_dir()):
            loc = 0
            nfiles = 0
            for dirpath, dirnames, filenames in os.walk(lib):
                for f in filenames:
                    fp = Path(dirpath) / f
                    r = fp.relative_to(lib).as_posix()
                    if os.path.splitext(f)[1] in CPP_EXT | {".hpp", ".cxx"}:
                        nfiles += 1
                        loc += count_loc(read_text(fp))
                        tp_index.setdefault(r, lib.name)
                        # also index trailing sub-paths ("hb.h", "zstd/zstd.h"...)
                        segs = r.split("/")
                        for i in range(1, len(segs)):
                            tp_index.setdefault("/".join(segs[i:]), lib.name)
            tp_libs[lib.name] = {"files": nfiles, "loc": loc, "used_by": set()}

    # textual fragments (*.inc included by another file) belong to their includer
    by_unit_files = defaultdict(list)
    for path in files:
        by_unit_files[unit_of(path)].append(path)
    inc_only = {u for u, fl in by_unit_files.items() if all(f.endswith(".inc") for f in fl)}
    alias = {}
    for path, kind in sorted(files.items()):
        if kind != "cpp" or path.endswith(".inc"):
            continue
        for inc in INCLUDE_RE.findall(read_text(ROOT / path)):
            for cand in (inc, os.path.normpath(os.path.join(os.path.dirname(path), inc)).replace("\\", "/")):
                cu = unit_of(cand)
                if cand in files and cu in inc_only and cu not in alias:
                    alias[cu] = unit_of(path)

    def uof(path):
        u = unit_of(path)
        seen = set()
        while u in alias and u not in seen:
            seen.add(u)
            u = alias[u]
        return u

    units = {}
    tests = []
    for path, kind in sorted(files.items()):
        layer, comp = component_of(path)
        text = read_text(ROOT / path)
        loc = count_loc(text)
        is_test = layer == "tests" or comp.endswith(":tests") or "/tests/" in path
        if is_test and kind == "cpp":
            cases = TESTCASE_RE.findall(text)
            subcases = SUBCASE_RE.findall(text)
            incs = INCLUDE_RE.findall(text)
            tests.append({"file": path, "test_cases": cases, "subcases": len(subcases), "includes": incs, "loc": loc})
            continue
        if is_test:
            continue
        u = uof(path)
        rec = units.setdefault(
            u,
            {
                "unit": u,
                "layer": layer,
                "component": comp,
                "files": [],
                "kind": kind,
                "loc": 0,
                "deps": set(),
                "deps_iface": set(),
                "deps_impl": set(),
                "deps_tools": set(),
                "thirdparty": set(),
                "classes": [],
                "types": [],
            },
        )
        rec["files"].append(path)
        rec["loc"] += loc
        if kind == "cpp" and rec["kind"] != "cpp":
            rec["kind"] = "cpp"
        if kind in ("cpp", "shader"):
            is_header = path.endswith((".h", ".hpp", ".hh", ".inc"))
            for inc, guard in includes_with_guards(text):
                target = None
                cand_local = os.path.normpath(os.path.join(os.path.dirname(path), inc)).replace("\\", "/")
                if inc in all_paths:
                    target = inc
                elif cand_local in all_paths:
                    target = cand_local
                if target:
                    tu = uof(target)
                    if tu != u:
                        rec["deps"].add(tu)
                        if guard:
                            rec["deps_tools"].add(tu)
                        elif is_header:
                            rec["deps_iface"].add(tu)
                        else:
                            rec["deps_impl"].add(tu)
                    continue
                key = inc[len("thirdparty/"):] if inc.startswith("thirdparty/") else inc
                lib = None
                if inc.startswith("thirdparty/"):
                    lib = key.split("/")[0]
                elif key in tp_index:
                    lib = tp_index[key]
                if lib and lib in tp_libs:
                    rec["thirdparty"].add(lib)
                    tp_libs[lib]["used_by"].add(comp)
            if path.endswith((".h", ".hpp")):
                rec["classes"] += [c for c, _ in GDCLASS_RE.findall(text)] + [c for c, _ in GDSOFTCLASS_RE.findall(text)]
                rec["types"] += TYPE_DECL_RE.findall(text)

    # drop deps on units that are only build scripts etc.
    for u in units.values():
        for key in ("deps", "deps_iface", "deps_impl", "deps_tools"):
            u[key] = sorted(d for d in u[key] if d in units)
        # a dependency is "tools-only" only if it is never included unguarded
        u["deps_tools"] = sorted(set(u["deps_tools"]) - set(u["deps_iface"]) - set(u["deps_impl"]))
        u["thirdparty"] = sorted(u["thirdparty"])
        u["classes"] = sorted(set(u["classes"]))
        u["types"] = sorted(set(u["types"]))

    # --- API surface: map documented classes to units
    docs = doc_classes()
    class_owner = {}
    for u in units.values():
        for c in u["classes"]:
            class_owner.setdefault(c, u["unit"])
    for u in units.values():
        if u["layer"] in ("core",):
            for c in u["types"]:
                if c in docs:
                    class_owner.setdefault(c, u["unit"])
    unmapped_docs = []
    for c, d in docs.items():
        owner = class_owner.get(c)
        if owner:
            units[owner].setdefault("api", []).append(c)
        else:
            unmapped_docs.append(c)
    for u in units.values():
        api = sorted(set(u.get("api", [])))
        u["api"] = api
        u["api_items"] = sum(
            docs[c]["methods"] + docs[c]["members"] + docs[c]["signals"] + docs[c]["constants"] + docs[c]["operators"] + docs[c]["constructors"]
            for c in api
        )
        del u["types"]

    # --- tests: map each C++ test file to units (heuristics + port/test_map.toml overrides)
    try:
        import tomllib

        test_overrides = tomllib.loads(read_text(PORT / "test_map.toml")).get("files", {})
    except Exception:
        test_overrides = {}
    unit_by_basename = defaultdict(list)
    for u in units:
        unit_by_basename[os.path.basename(u)].append(u)
    for t in tests:
        base = os.path.basename(t["file"])
        base = os.path.splitext(base)[0]
        name = base[5:] if base.startswith("test_") else base
        targets = []
        inc_units = []
        for inc in t["includes"]:
            iu = unit_of(inc)
            if iu in units:
                inc_units.append(iu)
        for iu in inc_units:
            if os.path.basename(iu) == name:
                targets.append(iu)
        if not targets and name in unit_by_basename:
            targets = unit_by_basename[name][:1]
        if not targets:
            # module tests: tests/test_xxx.h inside modules/<m>/tests -> same module, best basename match
            for iu in inc_units:
                if name in os.path.basename(iu) or os.path.basename(iu) in name:
                    targets.append(iu)
                    break
        if not targets:
            # map "[ClassName] ..." tags to the unit declaring that class
            for case in t["test_cases"]:
                for tag in re.findall(r"\[([A-Za-z0-9_]+)\]", case):
                    if tag in GENERIC_TEST_TAGS:
                        continue
                    owner = class_owner.get(tag)
                    if owner:
                        targets.append(owner)
        if not targets:
            normal = name.replace("_", "")
            for iu in inc_units:
                if os.path.basename(iu).replace("_", "") == normal:
                    targets.append(iu)
        manual = test_overrides.get(t["file"])
        if manual is not None:
            targets = list(manual)
            t["override"] = True
        t["units"] = sorted(set(targets))
        del t["includes"]
    for u in units.values():
        u["cpp_tests"] = []
    for t in tests:
        for tu in t["units"]:
            units[tu]["cpp_tests"].append(t["file"])

    # --- porting graph -------------------------------------------------------
    # Edge u -> d when u needs d. Editor-only includes (#ifdef TOOLS_ENABLED) are
    # excluded, and so are "upward" edges (a lower layer reaching into a higher
    # one, e.g. core -> scene): those are LAYER INVERSIONS, ported as explicit
    # hooks (see port/ROADMAP.md §4) and listed in inventory/layer_inversions.json.
    inversions = []
    graph = {}
    for k, u in units.items():
        g = set()
        for kind in ("deps_iface", "deps_impl"):
            for d in u[kind]:
                if layer_rank(units[d]["layer"]) > layer_rank(u["layer"]):
                    inversions.append({"from": k, "to": d, "kind": kind[5:], "from_layer": u["layer"], "to_layer": units[d]["layer"]})
                else:
                    g.add(d)
        graph[k] = sorted(g)
        u["port_deps"] = graph[k]

    # implementation cycles: units in one SCC must be ported "together"
    # (in the same crate, ordered by their interface graph)
    usccs = tarjan(graph)
    scc_id = {}
    for i, sc in enumerate(usccs):
        for x in sc:
            scc_id[x] = i
    cond = defaultdict(set)
    for k, deps in graph.items():
        for d in deps:
            if scc_id[d] != scc_id[k]:
                cond[scc_id[k]].add(scc_id[d])
    level = {}

    def lvl(i):
        if i in level:
            return level[i]
        level[i] = 0
        level[i] = 1 + max((lvl(j) for j in cond[i]), default=-1)
        return level[i]

    for i in range(len(usccs)):
        lvl(i)
    # interface-only cycles (header graph) - must be designed together
    iscc = tarjan({k: [d for d in u["deps_iface"] if layer_rank(units[d]["layer"]) <= layer_rank(u["layer"])] for k, u in units.items()})
    for sc in iscc:
        for x in sc:
            units[x]["iface_cycle"] = sorted(sc) if len(sc) > 1 else []
    # interface depth inside each implementation cycle (order of work inside a cycle)
    idepth = {}

    def idep(x, seen=()):
        if x in idepth:
            return idepth[x]
        idepth[x] = 0
        same = [d for d in units[x]["deps_iface"] if scc_id.get(d) == scc_id[x] and d not in units[x]["iface_cycle"]]
        idepth[x] = 1 + max((idep(d) for d in same), default=-1)
        return idepth[x]

    for k, u in units.items():
        sc = usccs[scc_id[k]]
        u["wave"] = level[scc_id[k]]
        u["impl_cycle"] = scc_id[k] if len(sc) > 1 else None
        u["impl_cycle_size"] = len(sc)
        u["iface_depth"] = idep(k)

    impl_cycles = []
    for i, sc in enumerate(usccs):
        if len(sc) > 1:
            impl_cycles.append({
                "id": i, "wave": level[i], "size": len(sc), "loc": sum(units[x]["loc"] for x in sc),
                "components": dict(sorted(Counter(units[x]["component"] for x in sc).items())),
                "units": sorted(sc, key=lambda x: (units[x]["iface_depth"], x)),
            })
    impl_cycles.sort(key=lambda c: -c["loc"])

    # --- components (aggregates; also the crate proposal)
    comps = {}
    for u in units.values():
        c = comps.setdefault(
            u["component"],
            {"component": u["component"], "layer": u["layer"], "units": 0, "loc": 0, "deps": defaultdict(int),
             "thirdparty": set(), "api_items": 0, "min_wave": 10**9, "max_wave": 0, "cpp_test_files": set()},
        )
        c["units"] += 1
        c["loc"] += u["loc"]
        c["api_items"] += u["api_items"]
        c["thirdparty"].update(u["thirdparty"])
        c["min_wave"] = min(c["min_wave"], u["wave"])
        c["max_wave"] = max(c["max_wave"], u["wave"])
        c["cpp_test_files"].update(u["cpp_tests"])
        for d in u["port_deps"]:
            dc = units[d]["component"]
            if dc != u["component"]:
                c["deps"][dc] += 1
    csccs = tarjan({k: list(v["deps"]) for k, v in comps.items()})
    crates = []
    for sc in csccs:
        layer = comps[sc[0]]["layer"]
        crates.append({"components": sorted(sc), "layer": layer, "loc": sum(comps[c]["loc"] for c in sc)})
    crates.sort(key=lambda c: (layer_rank(c["layer"]), -c["loc"]))
    for k, v in comps.items():
        v["deps"] = dict(sorted(v["deps"].items()))
        v["thirdparty"] = sorted(v["thirdparty"])
        v["cpp_test_files"] = len(v["cpp_test_files"])
        v["crate_group"] = next(i for i, c in enumerate(crates) if k in c["components"])

    waves = defaultdict(lambda: {"units": 0, "loc": 0, "layers": Counter()})
    for u in units.values():
        w = waves[u["wave"]]
        w["units"] += 1
        w["loc"] += u["loc"]
        w["layers"][u["layer"]] += u["loc"]
    waves = {k: {"units": v["units"], "loc": v["loc"], "layers": dict(v["layers"])} for k, v in sorted(waves.items())}

    for v in tp_libs.values():
        v["used_by"] = sorted(v["used_by"])

    summary = {
        "generated": now(),
        "godot_commit": reference_commit(),
        "units": len(units),
        "loc": sum(u["loc"] for u in units.values()),
        "by_layer": {},
        "by_kind": defaultdict(lambda: {"units": 0, "loc": 0}),
        "cpp_test_files": len(tests),
        "cpp_test_cases": sum(len(t["test_cases"]) for t in tests),
        "cpp_subcases": sum(t["subcases"] for t in tests),
        "doc_classes": len(docs),
        "doc_api_items": sum(d["methods"] + d["members"] + d["signals"] + d["constants"] + d["operators"] + d["constructors"] for d in docs.values()),
        "unmapped_doc_classes": sorted(unmapped_docs),
        "unmapped_cpp_tests": sorted(t["file"] for t in tests if not t["units"] and t["test_cases"] and not t.get("override")),
        "thirdparty_libs": len(tp_libs),
        "thirdparty_loc": sum(v["loc"] for v in tp_libs.values()),
        "gdscript_script_tests": len(list((ROOT / "modules/gdscript/tests/scripts").rglob("*.gd"))),
    }
    for u in units.values():
        b = summary["by_layer"].setdefault(u["layer"], {"units": 0, "loc": 0})
        b["units"] += 1
        b["loc"] += u["loc"]
        summary["by_kind"][u["kind"]]["units"] += 1
        summary["by_kind"][u["kind"]]["loc"] += u["loc"]
    summary["by_kind"] = dict(summary["by_kind"])

    for u in units.values():
        u["files"] = sorted(u["files"])
    dump_json(INV / "units.json", dict(sorted(units.items())))
    dump_json(INV / "components.json", dict(sorted(comps.items())))
    dump_json(INV / "graph.json", {"impl_cycles": impl_cycles, "crate_groups": crates, "waves": waves,
                                   "iface_cycles": sorted({tuple(u["iface_cycle"]) for u in units.values() if u["iface_cycle"]})})
    dump_json(INV / "layer_inversions.json", sorted(inversions, key=lambda x: (x["from_layer"], x["from"], x["to"])))
    dump_json(INV / "tests_cpp.json", sorted(tests, key=lambda t: t["file"]))
    dump_json(INV / "thirdparty.json", dict(sorted(tp_libs.items())))
    dump_json(INV / "doc_classes.json", docs)
    dump_json(INV / "summary.json", summary)
    print(f"scan: {summary['units']} units, {summary['loc']} LOC, {len(comps)} components, "
          f"{len(waves)} waves, {len(impl_cycles)} impl cycles, {len(inversions)} layer inversions, {summary['cpp_test_cases']} C++ TEST_CASEs, {len(docs)} documented classes")


def layer_rank(layer: str) -> int:
    return {"core": 0, "servers": 1, "scene": 2, "modules": 3, "drivers": 3, "platform": 4, "editor": 5, "main": 6}.get(layer, 9)


def tarjan(graph: dict) -> list[list[str]]:
    sys.setrecursionlimit(100000)
    index = {}
    low = {}
    on = set()
    stack = []
    out = []
    counter = [0]

    def strong(v):
        index[v] = low[v] = counter[0]
        counter[0] += 1
        stack.append(v)
        on.add(v)
        for w in graph.get(v, ()):
            if w not in graph:
                continue
            if w not in index:
                strong(w)
                low[v] = min(low[v], low[w])
            elif w in on:
                low[v] = min(low[v], index[w])
        if low[v] == index[v]:
            comp = []
            while True:
                w = stack.pop()
                on.discard(w)
                comp.append(w)
                if w == v:
                    break
            out.append(comp)

    for v in sorted(graph):
        if v not in index:
            strong(v)
    return out


# --------------------------------------------------------------------------- state (derived)

def load_inventory():
    units = load_json(INV / "units.json")
    if units is None:
        sys.exit("inventory missing: run `python3 port/tools/port.py scan` first")
    return units


def rust_files():
    if not RUST.exists():
        return []
    out = []
    for dirpath, dirnames, filenames in os.walk(RUST):
        dirnames[:] = [d for d in dirnames if d not in ("target", ".git")]
        for f in filenames:
            if f.endswith(".rs"):
                out.append(Path(dirpath) / f)
    return sorted(out)


def scan_rust():
    """Collect markers from the Rust tree."""
    by_unit = defaultdict(lambda: {"files": set(), "symbols": set(), "na": {}, "tests": set(), "test_files": set(), "placeholders": [],
                                   "waits": {}, "stub_waits": {}})
    bad = []
    for p in rust_files():
        text = read_text(p)
        units_here = MARK_UNIT.findall(text)
        if not units_here:
            continue
        is_test = "/tests/" in rel(p) or p.name.startswith("parity_")
        for u in units_here:
            st = by_unit[u]
            (st["test_files"] if is_test else st["files"]).add(rel(p))
        for ln, line in enumerate(text.splitlines(), 1):
            is_comment = line.lstrip().startswith("//")
            if (PLACEHOLDER_COMMENT_RE if is_comment else PLACEHOLDER_RE).search(line):
                for u in units_here:
                    by_unit[u]["placeholders"].append(f"{rel(p)}:{ln}")
                m = STUB_WAIT.search(line)
                if m:
                    awaited = [x.strip() for x in m.group(1).split(",")]
                    for u in units_here:
                        by_unit[u]["stub_waits"][f"{rel(p)}:{ln}"] = awaited
            if "@godot-wait:" in line:
                m = MARK_WAIT.search(line)
                lm = WAIT_UNITS.match(m.group(2).strip()) if m else None
                if not lm:
                    bad.append(f"{rel(p)}:{ln}: malformed @godot-wait, expected "
                               f"`@godot-wait: <id> -- <unit>[{{<symbol>; …}}][, <unit>…] [: reason]` "
                               f"(ADR-0019, ADR-0029): {line.strip()}")
                else:
                    sym, awaited, syms = m.group(1).strip(), [], {}
                    for im in WAIT_ITEM_RE.finditer(lm.group(1)):
                        awaited.append(im.group(1))
                        if im.group(2) is not None:
                            syms[im.group(1)] = [x.strip() for x in im.group(2).split(";") if x.strip()]
                    for u in units_here:
                        first = by_unit[u]["waits"].get(sym)
                        if first:
                            bad.append(f"{rel(p)}:{ln}: second @godot-wait for '{sym}' (first at {first['where']}): "
                                       "list every awaited unit on one line (ADR-0019)")
                        else:
                            by_unit[u]["waits"][sym] = {"units": awaited, "syms": syms, "where": f"{rel(p)}:{ln}"}
            m = MARK_SYMBOL.search(line)
            if m:
                for u in units_here:
                    by_unit[u]["symbols"].add(m.group(1).strip())
            m = MARK_NA.search(line)
            if m:
                sym, why = m.group(1).strip(), m.group(2).strip()
                for u in units_here:
                    by_unit[u]["na"][sym] = why
                if not ADR_REF.search(why):
                    bad.append(f"{rel(p)}: @godot-na without ADR reference: {line.strip()}")
            m = MARK_TEST.search(line)
            if m:
                for u in units_here:
                    by_unit[u]["tests"].add(m.group(1).strip())
    return by_unit, bad


def load_claims():
    out = {}
    if CLAIMS.exists():
        for f in sorted(CLAIMS.glob("*.toml")):
            d = parse_toml_simple(read_text(f))
            if "unit" in d:
                out[d["unit"]] = d | {"_file": rel(f)}
    return out


_CASE_OVERRIDES = None


def case_overrides() -> dict:
    """`[cases]` of port/test_map.toml: `"<file>::<TEST_CASE>" = [units]`, for a file that
    tests several units (e.g. test_rid.cpp, whose `[RID_Owner]` case tests rid_owner)."""
    global _CASE_OVERRIDES
    if _CASE_OVERRIDES is None:
        try:
            import tomllib

            _CASE_OVERRIDES = tomllib.loads(read_text(PORT / "test_map.toml")).get("cases", {})
        except Exception:
            _CASE_OVERRIDES = {}
    return _CASE_OVERRIDES


def cpp_test_cases_for(unit: str, tests_index) -> list[str]:
    overrides = case_overrides()
    out = []
    for t in tests_index:
        for case in t["test_cases"]:
            owners = overrides.get(f"{t['file']}::{case}")
            if owners is not None:
                if unit in owners:
                    out.append(case)
            elif unit in t["units"]:
                out.append(case)
    return out


def evidence_dep_units(unit: str, units, ported) -> list[str]:
    """ADR-0029: the units of `unit`'s implementation cycle that it depends on (`deps` of the
    inventory) and that are not ported yet. Their Rust files belong to its evidence: their
    own coverage does not prove them. `ported` holds the units whose coverage is complete
    (ported or verified): the result never depends on evidence, so a cycle is no problem."""
    info = units.get(unit, {})
    cyc = info.get("impl_cycle")
    if cyc is None:
        return []
    return sorted(d for d in info.get("deps", [])
                  if d != unit and d in units and units[d].get("impl_cycle") == cyc and d not in ported)


def evidence_hash(unit: str, rs, dep_files=()) -> str:
    """Hash of everything a verification depends on: the unit's Rust sources and
    tests, the symbol checklist *content* (ids only, not its timestamp), the goldens, and
    (ADR-0029) `dep_files`, the Rust sources of the units of its cycle it depends on that
    are not ported yet."""
    s = slug(unit)
    paths = [ROOT / f for f in rs["files"] | rs["test_files"]]
    gold = PORT / "golden" / s
    if gold.exists():
        paths += sorted(gold.rglob("*"))
    paths += [ROOT / f for f in sorted(set(dep_files))]
    paths = [p for p in paths if p.is_file()]
    h = hashlib.sha256(sha256_files(paths).encode())
    syms = load_json(UNITS_DIR / s / "symbols.json")
    if syms:
        h.update("\n".join(sorted(x["id"] for x in syms["symbols"])).encode())
    return h.hexdigest()


def evidence_dep_files(unit: str, units, rust, ported) -> list[str]:
    """ADR-0029: the Rust source files (not tests) of `evidence_dep_units`."""
    out = set()
    for d in evidence_dep_units(unit, units, ported):
        if d in rust:
            out |= rust[d]["files"]
    return sorted(out)


def derive(units, tests_index=None):
    rust, bad = scan_rust()
    claims = load_claims()
    if tests_index is None:
        tests_index = load_json(INV / "tests_cpp.json", [])
    state = {}
    for u in units:
        rs = rust.get(u)
        s = slug(u)
        symfile = UNITS_DIR / s / "symbols.json"
        info = {"status": "todo", "missing_symbols": None, "missing_tests": None, "evidence": None}
        if u in claims:
            info["status"] = "claimed"
            info["claim"] = claims[u]
        if rs and (rs["files"] or rs["test_files"]):
            info["status"] = "in_progress"
            syms = load_json(symfile)
            if syms is not None:
                required = [x["id"] for x in syms["symbols"]]
                covered = rs["symbols"] | set(rs["na"])
                missing = [x for x in required if x not in covered]
                info["missing_symbols"] = missing
                want_tests = cpp_test_cases_for(u, tests_index)
                missing_t = [t for t in want_tests if t not in rs["tests"]]
                info["missing_tests"] = missing_t
                info["placeholders"] = rs["placeholders"]
                for sym, w in rs["waits"].items():
                    if sym in covered or sym in rs["tests"]:
                        bad.append(f"{w['where']}: '{sym}' is ported and declared waiting at the same time: remove its @godot-wait (ADR-0019)")
                    elif sym not in set(required) and sym not in want_tests:
                        bad.append(f"{w['where']}: @godot-wait on '{sym}', which is neither in the checklist nor a C++ TEST_CASE of {u} (ADR-0019)")
                if not missing and not missing_t and not rs["placeholders"]:
                    info["status"] = "ported"
        state[u] = info
    # Evidence, once the coverage of every unit is known (ADR-0029: the evidence of a unit
    # covers the units of its cycle it depends on that are not ported).
    ported = {u for u, info in state.items() if info["status"] == "ported"}
    for u in sorted(ported):
        info, rs = state[u], rust[u]
        ev = load_json(UNITS_DIR / slug(u) / "evidence.json")
        if ev:
            fresh = ev.get("hash") == evidence_hash(u, rs, evidence_dep_files(u, units, rust, ported))
            info["evidence"] = {"fresh": fresh, "passed": ev.get("passed"), "failed": ev.get("failed"), "date": ev.get("date")}
            if fresh and ev.get("failed") == 0 and ev.get("passed", 0) > 0:
                info["status"] = "verified"
    # markers pointing to unknown units
    for u in rust:
        if u not in units:
            bad.append(f"@godot-unit marker references unknown unit '{u}' in {sorted(rust[u]['files'] | rust[u]['test_files'])}")
    derive_waiting(units, state, rust, bad)
    for g in load_gates(units, bad):
        if not g["open"]:
            for u in g["units"]:
                state[u].setdefault("held", []).append(g["adr"])
    return state, bad, rust


def adr_file(adr):
    """The single port/decisions/ADR-NNNN-*.md file of 'ADR-NNNN', or None."""
    if not isinstance(adr, str) or not re.fullmatch(r"ADR-\d{4}", adr):
        return None
    files = sorted(DECISIONS.glob(f"{adr}-*.md"))
    return files[0] if len(files) == 1 else None


def load_gates(units, bad):
    """ADR-0021. port/gates.toml holds `[[gate]]` tables (`adr`, `reason`, `units`): units
    held back until a decision. A gate is open once the "Statut :" line of its ADR starts
    with "Accepté". Problems go to `bad` (errors of `check`). Returns the valid gates, each
    with `open` and the ADR `file`."""
    if not GATES.exists():
        return []
    try:
        import tomllib
    except ModuleNotFoundError:
        sys.exit("port/gates.toml needs Python >= 3.11 (tomllib)")
    try:
        data = tomllib.loads(read_text(GATES))
    except tomllib.TOMLDecodeError as e:
        bad.append(f"port/gates.toml: invalid TOML ({e}) (ADR-0021)")
        return []
    if set(data) - {"gate"}:
        bad.append(f"port/gates.toml: unknown top-level key(s) {sorted(set(data) - {'gate'})}: only [[gate]] tables (ADR-0021)")
    gates = data.get("gate", [])
    if not isinstance(gates, list):
        bad.append("port/gates.toml: 'gate' must be an array of tables ([[gate]]) (ADR-0021)")
        return []
    out = []
    for i, g in enumerate(gates, 1):
        where = f"port/gates.toml gate #{i}"
        if set(g) - {"adr", "reason", "units"}:
            bad.append(f"{where}: unknown key(s) {sorted(set(g) - {'adr', 'reason', 'units'})} (ADR-0021)")
        f = adr_file(g.get("adr"))
        if f is None:
            bad.append(f"{where}: 'adr' must name one existing port/decisions/ADR-NNNN-*.md, got {g.get('adr')!r} (ADR-0021)")
            continue
        adr, reason, us = g["adr"], g.get("reason"), g.get("units")
        if not isinstance(reason, str) or not reason.strip():
            bad.append(f"{where} ({adr}): 'reason' is missing (ADR-0021)")
        if not isinstance(us, list) or not us or not all(isinstance(u, str) for u in us):
            bad.append(f"{where} ({adr}): 'units' must be a non-empty list of unit ids (ADR-0021)")
            continue
        for u in us:
            if u not in units:
                bad.append(f"{where} ({adr}): unknown unit '{u}' (ADR-0021)")
        m = ADR_STATUS.search(read_text(f))
        status = m.group(1) if m else ""
        if status not in ("Accepté", "Proposé"):
            bad.append(f"{where}: status of {rel(f)} is neither 'Accepté' nor 'Proposé' "
                       "(replaced ADR? point the gate to the ADR in force) (ADR-0021)")
        out.append({"adr": adr, "reason": reason if isinstance(reason, str) else "",
                    "units": [u for u in us if u in units], "open": status == "Accepté", "file": rel(f)})
    return out


def derive_waiting(units, state, rust, bad):
    """ADR-0019. An in_progress unit is "waiting" when every symbol / C++ TEST_CASE it
    misses carries a valid `@godot-wait`, every placeholder is a `@godot-stub` naming its
    units, and each of these waits still has an awaited unit that is not ported. A wait
    is valid when its units exist, differ from the unit and belong to its implementation
    cycle. A wait whose units are all ported is lifted: the unit is "to resume".
    ADR-0029: an awaited unit cited with symbols (`<unit>{<symbol>; …}`) only counts until
    these symbols are covered there (and the unit holds no placeholder)."""
    done = {u for u, s in state.items() if s["status"] in ("ported", "verified")}
    checklists = {}

    def checklist(a):
        if a not in checklists:
            syms = load_json(UNITS_DIR / slug(a) / "symbols.json")
            checklists[a] = None if syms is None else {x["id"] for x in syms["symbols"]}
        return checklists[a]

    def symbols_ready(a, syms):
        """ADR-0029: every listed symbol of `a` is covered and `a` holds no placeholder (a
        `@godot-stub` may be the missing branch of a covered symbol)."""
        ra = rust.get(a)
        if not syms or not ra:
            return False
        covered = ra["symbols"] | set(ra["na"])
        return all(x in covered for x in syms) and not ra["placeholders"]

    for u, rs in rust.items():
        if u not in units:
            continue
        cyc = units[u].get("impl_cycle")
        invalid = set()
        decls_all = [(w["where"], w["units"], w.get("syms", {})) for w in rs["waits"].values()]
        decls_all += [(where, awaited, {}) for where, awaited in rs["stub_waits"].items()]
        for where, awaited, syms in decls_all:
            for a in awaited:
                why = None
                if a not in units:
                    why = f"unknown unit '{a}'"
                elif a == u:
                    why = "a unit cannot wait for itself"
                elif cyc is None or units[a].get("impl_cycle") != cyc:
                    why = (f"'{a}' is not in the implementation cycle of {u} "
                           "(higher layer: extension point, ADR-0004; otherwise it must be ported first)")
                elif a in syms:
                    cl = checklist(a)
                    if not syms[a]:
                        why = f"empty symbol list for '{a}' (ADR-0029)"
                    elif cl is None:
                        why = f"symbol-level wait on '{a}', which has no checklist: run `port.py symbols {a}` (ADR-0029)"
                    else:
                        unknown = [x for x in syms[a] if x not in cl]
                        if unknown:
                            why = f"'{unknown[0]}' is not in the checklist of {a} (ADR-0029)"
                if why:
                    bad.append(f"{where}: invalid wait (ADR-0019): {why}")
                    invalid.add(where)
        st = state[u]
        st["waiting"], st["waits_on"], st["resume"] = False, [], []
        if st["status"] != "in_progress" or st["missing_symbols"] is None:
            continue
        pending, resume, unexplained = set(), [], []
        decls = [(m, rs["waits"].get(m)) for m in st["missing_symbols"] + st["missing_tests"]]
        decls += [(p, {"units": rs["stub_waits"][p], "where": p} if p in rs["stub_waits"] else None) for p in st["placeholders"]]
        for item, w in decls:
            if not w or w["where"] in invalid:
                unexplained.append(item)
                continue
            syms = w.get("syms", {})
            left = [a for a in w["units"] if a not in done and not symbols_ready(a, syms.get(a))]
            if left:
                pending.update(left)
            else:
                resume.append(item)
        st["waits_on"] = sorted(pending)
        st["resume"] = resume
        st["waiting"] = bool(pending) and not resume and not unexplained


def wait_note(st) -> str:
    """ADR-0019 qualifier of an in_progress unit, for listings."""
    if st.get("resume"):
        return f"to resume: {len(st['resume'])} wait(s) lifted (ADR-0019)"
    if st.get("waiting"):
        return "waiting for " + ", ".join(st["waits_on"])
    return ""


# --------------------------------------------------------------------------- commands

def ready_units(units, state, include_held=False):
    """Units that can be started now.

    A unit is ready when every dependency of the porting graph (port_deps:
    same-or-lower layer, non editor-only) is ported/verified, except
    dependencies inside the same implementation cycle: there only the
    interface (header) dependencies must be ported — or "waiting" (ADR-0019:
    everything they miss waits for later units of the cycle) — so a cycle is
    worked through in interface order (`iface_depth`). A unit held back by a
    closed gate (port/gates.toml, ADR-0021) is never ready, unless
    `include_held` (to list what the gates hold back).
    """
    done = {u for u, s in state.items() if s["status"] in ("ported", "verified")}
    waiting = {u for u, s in state.items() if s.get("waiting")}
    out = []
    for u, rec in units.items():
        if state[u]["status"] != "todo" or rec["kind"] in ("build",):
            continue
        if state[u].get("held") and not include_held:
            continue
        cyc = rec.get("impl_cycle")
        icyc = set(rec.get("iface_cycle") or [])
        iface = set(rec["deps_iface"])
        blocking = False
        for d in rec["port_deps"]:
            if d in done or d in icyc:
                continue
            if cyc is not None and units[d].get("impl_cycle") == cyc and (d not in iface or d in waiting):
                continue
            blocking = True
            break
        if not blocking:
            out.append(u)

    def key(u):
        r = units[u]
        return (layer_rank(r["layer"]), r["kind"] != "cpp", r["wave"], r["iface_depth"], -len(r["cpp_tests"]), r["loc"])

    return sorted(out, key=key)


def cmd_next(args):
    units = load_inventory()
    state, _, _ = derive(units)
    ready = ready_units(units, state)
    comps = load_json(INV / "components.json", {})
    resume = [u for u, s in state.items() if s.get("resume")]
    if resume:
        print("To resume first (ADR-0019, ADR-0029: every unit they waited for, or every symbol they named, is now ported):")
        for u in resume:
            print(f"  {u:60s} {'; '.join(state[u]['resume'][:3])}")
        print()
    print(f"{len(ready)} units ready to start (all deps ported or waiting, ADR-0019). Top {args.n}:")
    for u in ready[: args.n]:
        r = units[u]
        cyc = f" impl-cycle={r['impl_cycle']}(size {r['impl_cycle_size']})" if r.get("impl_cycle") is not None else ""
        print(f"  wave {r['wave']:>2}  {u:60s} {r['loc']:>6} LOC  tests={len(r['cpp_tests'])}{cyc}")
    held = [u for u in ready_units(units, state, include_held=True) if state[u].get("held")]
    if held:
        print("\nHeld back (port/gates.toml, ADR-0021) — their dependencies are ready, but not the decision:")
        for u in held:
            print(f"  {u:60s} until {', '.join(state[u]['held'])} is accepted")
    inprog = [u for u, s in state.items() if s["status"] in ("claimed", "in_progress")]
    if inprog:
        print("\nIn progress / claimed:")
        for u in inprog:
            c = state[u].get("claim", {})
            print(f"  {u:60s} {state[u]['status']:12s} {c.get('by', '')} {wait_note(state[u])}".rstrip())


def cmd_show(args):
    units = load_inventory()
    u = args.unit
    if u not in units:
        cands = [x for x in units if args.unit in x]
        sys.exit(f"unknown unit {u!r}. Candidates: {cands[:20]}")
    state, _, rust = derive(units)
    r = units[u]
    print(json.dumps(r, indent=1))
    print("state:", json.dumps(state[u], indent=1))
    rev = [x for x, rr in units.items() if u in rr["deps"]]
    print(f"used by {len(rev)} units:", rev[:30])
    if u in rust:
        print("rust files:", sorted(rust[u]["files"]), "tests:", sorted(rust[u]["test_files"]))


def cmd_claim(args):
    units = load_inventory()
    if args.unit not in units:
        sys.exit(f"unknown unit {args.unit}")
    claims = load_claims()
    if args.unit in claims and not args.force:
        sys.exit(f"already claimed: {claims[args.unit]}")
    held = [g["adr"] for g in load_gates(units, []) if not g["open"] and args.unit in g["units"]]
    if held and not args.override_gate:
        sys.exit(f"{args.unit} is held back until {', '.join(held)} is accepted (port/gates.toml, ADR-0021). "
                 "Only the work that gets that ADR accepted (its pilot) claims it, with --override-gate "
                 "and the reason in port/JOURNAL.md.")
    CLAIMS.mkdir(parents=True, exist_ok=True)
    note = (args.note or "").replace('"', "'")
    override = f'gate_override = "{", ".join(held)}"\n' if held else ""
    (CLAIMS / f"{slug(args.unit)}.toml").write_text(
        f'unit = "{args.unit}"\nby = "{args.by}"\ndate = "{now()}"\nnote = "{note}"\n{override}', encoding="utf-8"
    )
    if held:
        print(f"held back until {', '.join(held)} is accepted: claim recorded as a gate override (ADR-0021).")
    print(f"claimed {args.unit} by {args.by}. Commit and push the claim file now so other sessions see it.")


def cmd_release(args):
    f = CLAIMS / f"{slug(args.unit)}.toml"
    if f.exists():
        f.unlink()
        print("released", args.unit)
    else:
        print("no claim for", args.unit)


# --------------------------------------------------------------------------- symbols (clang)

def compile_db():
    p = ROOT / "compile_commands.json"
    if not p.exists():
        return None
    db = {}
    for e in json.loads(p.read_text()):
        f = e["file"]
        f = os.path.relpath(os.path.join(e["directory"], f), ROOT).replace("\\", "/")
        db[f] = e
    return db


def cmd_symbols(args):
    """Extract the symbol checklist of a unit from clang's AST (declarations located in the unit's files)."""
    units = load_inventory()
    u = args.unit
    if u not in units:
        sys.exit(f"unknown unit {u}")
    rec = units[u]
    db = compile_db()
    if db is None:
        sys.exit("compile_commands.json missing: build the oracle once (see port/oracle/README.md)")
    unit_files = set(rec["files"])
    tu = next((f for f in rec["files"] if f in db), None)
    if tu is None:
        # header-only unit: the smallest translation unit of the nearest units that
        # include it (directly, else transitively through other header-only units)
        seen, frontier = {u}, [u]
        while frontier and tu is None:
            nxt = [x for x, r in units.items() if x not in seen and any(d in frontier for d in r["deps"])]
            seen.update(nxt)
            cands = [f for x in nxt for f in units[x]["files"] if f in db]
            cands.sort(key=lambda f: (ROOT / f).stat().st_size)
            tu = cands[0] if cands else None
            frontier = nxt
    if tu is None:
        sys.exit("no translation unit found in compile_commands.json for " + u)
    entry = db[tu]
    cmd = entry.get("arguments") or entry["command"].split()
    cmd = [c for c in cmd if c not in ("-c",)]
    out_i = [i for i, c in enumerate(cmd) if c == "-o"]
    for i in reversed(out_i):
        del cmd[i : i + 2]
    cmd = ["clang++"] + cmd[1:] + ["-fsyntax-only", "-Xclang", "-ast-dump=json", "-w", "-Wno-error"]
    cmd = [c for c in cmd if not c.startswith("-fno-gnu-unique") and c not in ("-fno-gnu-unique",)]
    res = subprocess.run(cmd, cwd=entry["directory"], capture_output=True, text=True)
    if not res.stdout:
        sys.exit("clang failed:\n" + res.stderr[-3000:])
    ast = json.loads(res.stdout)
    symbols = {}
    abs_unit = {str((ROOT / f).resolve()) for f in unit_files}
    cur_file = [None]

    def loc_file(node):
        """File of a node. Clang's JSON elides "file" when unchanged since the
        previously *printed* location (in output order: loc, then range.begin,
        range.end; each possibly split into spellingLoc/expansionLoc), so every
        printed location must be replayed. A declaration written through a macro
        (`_FORCE_INLINE_ ...`) belongs to the file of its expansion."""

        def visit_loc(l):
            if not l:
                return None
            if "spellingLoc" in l or "expansionLoc" in l:
                visit_loc(l.get("spellingLoc"))
                return visit_loc(l.get("expansionLoc"))
            if "file" in l:
                cur_file[0] = l["file"]
            return cur_file[0] if ("line" in l or "offset" in l or "file" in l) else None

        f = visit_loc(node.get("loc"))
        rng = node.get("range", {})
        visit_loc(rng.get("begin"))
        visit_loc(rng.get("end"))
        if f is None:
            return None
        return str((Path(entry["directory"]) / f).resolve())

    def sig(node):
        t = node.get("type", {}).get("qualType", "")
        m = re.search(r"\((.*)\)(.*)$", t)
        if not m:
            return "()"
        return f"({m.group(1)}){m.group(2)}"

    FUNC_KINDS = ("CXXMethodDecl", "FunctionDecl", "CXXConstructorDecl", "CXXDestructorDecl", "CXXConversionDecl", "FunctionTemplateDecl")

    def spec_name(node, f):
        """`X<args>` for an explicit/partial specialization, read from the source line."""
        line = node.get("loc", {}).get("line") or node.get("range", {}).get("begin", {}).get("line")
        name = node.get("name")
        if f and line:
            try:
                text = Path(f).read_text(encoding="utf-8", errors="replace").splitlines()[line - 1]
                m = re.search(re.escape(name) + r"\s*<", text)
                if m:
                    k, depth = m.end(), 1
                    while k < len(text) and depth:
                        depth += {"<": 1, ">": -1}.get(text[k], 0)
                        k += 1
                    return re.sub(r"\s+", " ", text[m.start() : k])
            except Exception:
                pass
        return f"{name}<specialization@L{line}>"

    def is_instantiation(node, f):
        """`template class X<T>;` / `extern template class X<T>;` (not `template <> class X<T> {...}`)."""
        line = node.get("loc", {}).get("line") or node.get("range", {}).get("begin", {}).get("line")
        if not (f and line):
            return False
        try:
            text = Path(f).read_text(encoding="utf-8", errors="replace").splitlines()[line - 1]
        except Exception:
            return False
        return re.match(r"\s*(extern\s+)?template\s+(class|struct)\b", text) is not None

    def visit(node, scope, record=True, parent_kind=None):
        """Walk EVERY node in output order (clang elides unchanged file names, so
        skipping a subtree would corrupt the location replay); `record` says
        whether declarations found here belong to the checklist."""
        kind = node.get("kind")
        f = loc_file(node)
        name = node.get("name")
        inside = record and f in abs_unit and not node.get("isImplicit")
        children = node.get("inner", [])
        child_scope, child_record = scope, record and not node.get("isImplicit")
        if kind == "NamespaceDecl":
            child_scope = scope + [name or "(anon)"]
        elif kind == "ClassTemplateSpecializationDecl":
            # implicit instantiation (child of the template) or explicit
            # instantiation (`template class X<T>;`, has previousDecl): same code as
            # the template -> not new symbols. Explicit full specialization -> symbol.
            if parent_kind == "ClassTemplateDecl" or node.get("previousDecl") or not node.get("completeDefinition") or is_instantiation(node, f):
                child_record = False
            else:
                q = "::".join(scope + [spec_name(node, f)])
                if inside:
                    symbols[q] = {"id": q, "kind": "specialization"}
                child_scope = scope + [spec_name(node, f)]
        elif kind == "ClassTemplatePartialSpecializationDecl":
            q = "::".join(scope + [spec_name(node, f)])
            if inside:
                symbols[q] = {"id": q, "kind": "partial_specialization"}
            child_scope = scope + [spec_name(node, f)]
        elif kind in ("CXXRecordDecl", "ClassTemplateDecl", "EnumDecl") and name:
            q = "::".join(scope + [name])
            is_template_body = parent_kind == "ClassTemplateDecl" and kind == "CXXRecordDecl"
            if inside and not is_template_body and (node.get("completeDefinition") or kind != "CXXRecordDecl"):
                symbols[q] = {"id": q, "kind": kind.replace("Decl", "").lower()}
            child_scope = scope if is_template_body else scope + [name]
        elif kind in FUNC_KINDS and name:
            q = "::".join(scope + [name])
            if kind == "FunctionTemplateDecl":
                inner = [c for c in children if c.get("kind") in FUNC_KINDS]
                sg = sig(inner[0]) if inner else "()"
            else:
                sg = sig(node)
            # declaration site only (out-of-line definitions have previousDecl)
            if inside and not node.get("previousDecl") and parent_kind != "FunctionTemplateDecl":
                ident = f"{q}{sg}"
                symbols[ident] = {"id": ident, "kind": kind.replace("Decl", "").replace("CXX", "").lower()}
            child_record = False  # parameters, bodies, local types: not API
        elif kind in ("FieldDecl", "VarDecl", "EnumConstantDecl", "TypedefDecl", "TypeAliasDecl") and name:
            if inside and not node.get("previousDecl"):
                q = "::".join(scope + [name])
                symbols[q] = {"id": q, "kind": kind.replace("Decl", "").lower()}
            child_record = False
        for c in children:
            visit(c, child_scope, child_record, kind)

    for c in ast.get("inner", []):
        visit(c, [])
    # Macros are part of a unit's API but absent from clang's AST: take every
    # #define of the unit's own files (all conditional variants share one id).
    for f in sorted(unit_files):
        for m in re.finditer(r"^[ \t]*#[ \t]*define[ \t]+(\w+)", read_text(ROOT / f), re.M):
            ident = f"#define {m.group(1)}"
            symbols.setdefault(ident, {"id": ident, "kind": "macro"})
    data = {
        "unit": u,
        "generated": now(),
        "godot_commit": reference_commit(),
        "translation_unit": tu,
        "note": "Every id must be covered in Rust by `@godot-symbol: <id>` or `@godot-na: <id> -- <reason citing ADR-xxxx>`.",
        "symbols": sorted(symbols.values(), key=lambda x: x["id"]),
    }
    dump_json(UNITS_DIR / slug(u) / "symbols.json", data)
    print(f"{len(symbols)} symbols -> {rel(UNITS_DIR / slug(u) / 'symbols.json')}")


def cmd_coverage(args):
    units = load_inventory()
    state, _, rust = derive(units)
    u = args.unit
    st = state[u]
    note = wait_note(st)
    print("status:", st["status"] + (f" ({note})" if note else ""))
    waits = rust[u]["waits"] if u in rust else {}

    def line(s):
        w = waits.get(s)
        if not w:
            return f"   {s}"
        aw = [a + (f"{{{len(w['syms'][a])} symbol(s)}}" if a in w.get("syms", {}) else "") for a in w["units"]]
        return f"   {s}   [waits for {', '.join(aw)}]"

    if st["missing_symbols"] is None:
        print("no symbols.json yet: run `port.py symbols", u + "`")
    else:
        print(f"missing symbols ({len(st['missing_symbols'])}):")
        for s in st["missing_symbols"]:
            print(line(s))
        print(f"missing C++ test cases ({len(st['missing_tests'])}):")
        for s in st["missing_tests"]:
            print(line(s))
        if st.get("placeholders"):
            print(f"placeholders ({len(st['placeholders'])}):")
            for p in st["placeholders"]:
                aw = rust[u]["stub_waits"].get(p)
                print(f"   {p}" + (f"   [@godot-stub waits for {', '.join(aw)}]" if aw else "   [not a wait: finish it]"))


# --------------------------------------------------------------------------- verify

def crate_of(path: str) -> str | None:
    p = ROOT / path
    for parent in p.parents:
        ct = parent / "Cargo.toml"
        if ct.exists() and parent != RUST:
            m = re.search(r'^name\s*=\s*"([^"]+)"', read_text(ct), re.M)
            if m:
                return m.group(1)
        if parent == RUST:
            break
    return None


def verify_unit(u, units, state, rust) -> bool:
    """Run the parity tests of a ported unit and write its evidence. True when they pass."""
    rs = rust[u]
    if not rs["test_files"]:
        print(f"verify {u}: no Rust parity test file carries `@godot-unit: {u}`")
        return False
    passed = failed = 0
    logs = []
    for tf in sorted(rs["test_files"]):
        crate = crate_of(tf)
        name = Path(tf).stem
        cmd = ["cargo", "test", "--manifest-path", str(RUST / "Cargo.toml"), "-p", crate, "--test", name, "--", "--include-ignored"]
        res = subprocess.run(cmd, capture_output=True, text=True)
        out = res.stdout + res.stderr
        logs.append(out[-4000:])
        for m in re.finditer(r"test result: \w+\. (\d+) passed; (\d+) failed", out):
            passed += int(m.group(1))
            failed += int(m.group(2))
        if res.returncode != 0 and failed == 0:
            failed += 1
    ported = {x for x, s in state.items() if s["status"] in ("ported", "verified")}
    deps = evidence_dep_units(u, units, ported)
    ev = {
        "unit": u,
        "date": now(),
        "repo_commit": git_head(),
        "passed": passed,
        "failed": failed,
        "test_files": sorted(rs["test_files"]),
        "cpp_tests_mapped": sorted(rs["tests"]),
        # ADR-0029: units of its cycle it depends on that are not ported; their Rust files
        # are part of the hash.
        "covers_unported_deps": deps,
        "hash": evidence_hash(u, rs, evidence_dep_files(u, units, rust, ported)),
    }
    dump_json(UNITS_DIR / slug(u) / "evidence.json", ev)
    print(f"verify {u}: {passed} passed, {failed} failed")
    if failed:
        print("\n".join(logs))
    return not failed


def cmd_verify(args):
    units = load_inventory()
    state, bad, rust = derive(units)
    if args.stale:
        if args.unit:
            sys.exit("verify: give a unit or --stale, not both")
        todo = sorted(u for u, st in state.items() if st["status"] == "ported" and u in rust and rust[u]["test_files"])
        if not todo:
            print("verify --stale: every ported unit is verified")
            return
        failures = [u for u in todo if not verify_unit(u, units, state, rust)]
        print(f"verify --stale: {len(todo) - len(failures)}/{len(todo)} unit(s) verified")
        if failures:
            sys.exit("failed: " + ", ".join(failures))
        return
    u = args.unit
    if not u:
        sys.exit("verify: give a unit, or --stale for every ported unit whose evidence is stale or missing")
    st = state[u]
    if st["status"] not in ("ported", "verified"):
        sys.exit(f"{u} is '{st['status']}': cover every symbol and C++ test first (port.py coverage {u})")
    if not verify_unit(u, units, state, rust):
        sys.exit(1)


# --------------------------------------------------------------------------- status

def bar(frac, width=20):
    n = int(round(frac * width))
    return "█" * n + "░" * (width - n)


def build_status(units, state):
    summary = load_json(INV / "summary.json", {})
    comps = load_json(INV / "components.json", {})
    tot_loc = sum(r["loc"] for r in units.values()) or 1
    by_status = defaultdict(lambda: [0, 0])
    for u, r in units.items():
        s = state[u]["status"]
        by_status[s][0] += 1
        by_status[s][1] += r["loc"]
    done_loc = by_status["verified"][1]
    lines = []
    A = lines.append
    A("# STATUS — Godot → Rust port")
    A("")
    A("> GENERATED by `python3 port/tools/port.py status`. Never edit by hand.")
    A("> Status is derived from facts (inventory, Rust markers, symbol checklists, evidence). See `port/RULES.md`.")
    A("")
    A(f"- Reference C++ commit: `{summary.get('godot_commit', '?')}` (Godot {reference_version()})")
    A(f"- Inventory: **{len(units)} units**, **{summary.get('loc', 0):,} LOC** (non-blank, excl. thirdparty), "
      f"{len(comps)} components, {summary.get('cpp_test_cases', 0)} C++ TEST_CASEs, "
      f"{summary.get('gdscript_script_tests', 0)} GDScript script tests, {summary.get('doc_classes', 0)} documented classes "
      f"({summary.get('doc_api_items', 0):,} API items)")
    A(f"- Thirdparty: {summary.get('thirdparty_libs', 0)} libraries, {summary.get('thirdparty_loc', 0):,} LOC (see `port/THIRDPARTY.md`)")
    A("")
    A(f"## Overall: {100 * done_loc / tot_loc:.2f}% verified (by LOC)")
    A("")
    A("| status | units | LOC |")
    A("|---|---:|---:|")
    for s in STATUS_ORDER:
        A(f"| {s} | {by_status[s][0]} | {by_status[s][1]:,} |")
    A("")
    # per layer
    A("## By layer")
    A("")
    A("| layer | units | LOC | verified LOC | progress |")
    A("|---|---:|---:|---:|---|")
    layers = defaultdict(lambda: [0, 0, 0])
    for u, r in units.items():
        L = layers[r["layer"]]
        L[0] += 1
        L[1] += r["loc"]
        if state[u]["status"] == "verified":
            L[2] += r["loc"]
    for l in LAYER_ORDER:
        if l in layers:
            n, loc, v = layers[l]
            A(f"| {l} | {n} | {loc:,} | {v:,} | `{bar(v / (loc or 1))}` {100 * v / (loc or 1):.1f}% |")
    A("")
    if summary.get("unmapped_cpp_tests"):
        A("## ⚠ C++ test files mapped to no unit (fix port/test_map.toml)")
        A("")
        for f in summary["unmapped_cpp_tests"]:
            A(f"- `{f}`")
        A("")
    # active work
    active = [u for u in units if state[u]["status"] in ("claimed", "in_progress", "ported")]
    A("## Active work")
    A("")
    if not active:
        A("_Nothing in progress._")
    else:
        A("| unit | status | by | missing symbols | missing C++ tests | wait (ADR-0019) |")
        A("|---|---|---|---:|---:|---|")
        for u in sorted(active):
            st = state[u]
            ms = "-" if st["missing_symbols"] is None else len(st["missing_symbols"])
            mt = "-" if st["missing_tests"] is None else len(st["missing_tests"])
            A(f"| `{u}` | {st['status']} | {st.get('claim', {}).get('by', '')} | {ms} | {mt} | {wait_note(st)} |")
    A("")
    # verified list
    ver = sorted(u for u in units if state[u]["status"] == "verified")
    A(f"## Verified units ({len(ver)})")
    A("")
    A(", ".join(f"`{u}`" for u in ver) if ver else "_None yet._")
    A("")
    gates = load_gates(units, [])
    if gates:
        A("## Held back until a decision (`port/gates.toml`, ADR-0021)")
        A("")
        A("| ADR | gate | units | reason |")
        A("|---|---|---|---|")
        for g in gates:
            gate = "open: remove the entry" if g["open"] else "closed"
            A(f"| {g['adr']} | {gate} | {', '.join(f'`{u}`' for u in g['units'])} | {g['reason']} |")
        A("")
    # next
    ready = ready_units(units, state)
    A(f"## Ready to start now ({len(ready)} units; first 25 by wave)")
    A("")
    A("| wave | unit | LOC | C++ test files |")
    A("|---:|---|---:|---:|")
    for u in ready[:25]:
        r = units[u]
        A(f"| {r['wave']} | `{u}` | {r['loc']} | {len(r['cpp_tests'])} |")
    A("")
    # waves
    A("## Progress by layer and wave")
    A("")
    A("Wave = topological level in the porting graph (0 = no dependency). Work goes layer by layer")
    A("(core → servers → scene → modules/drivers → platform → editor → main), lowest wave first. See `port/ROADMAP.md`.")
    A("")
    A("| layer | wave | units | LOC | verified |")
    A("|---|---:|---:|---:|---:|")
    agg = defaultdict(lambda: [0, 0, 0])
    for u, r in units.items():
        a = agg[(r["layer"], r["wave"])]
        a[0] += 1
        a[1] += r["loc"]
        if state[u]["status"] == "verified":
            a[2] += r["loc"]
    for (l, w), (n, loc, v) in sorted(agg.items(), key=lambda kv: (layer_rank(kv[0][0]), kv[0][1])):
        A(f"| {l} | {w} | {n} | {loc:,} | {100 * v / (loc or 1):.1f}% |")
    A("")
    return "\n".join(lines) + "\n"


THIRDPARTY_MD = PORT / "THIRDPARTY.md"


def build_thirdparty():
    inv = load_json(INV / "thirdparty.json", {})
    try:
        import tomllib

        dec = tomllib.loads(read_text(PORT / "thirdparty.toml"))
    except Exception:
        dec = {}
    L = []
    A = L.append
    A("# THIRDPARTY — bibliothèques tierces")
    A("")
    A("> GENERATED by `python3 port/tools/port.py status` from `port/inventory/thirdparty.json` + `port/thirdparty.toml`.")
    A("> Policy: `port/decisions/ADR-0007-tiers.md`. Edit decisions in `port/thirdparty.toml` only.")
    A("")
    tot = sum(v["loc"] for v in inv.values())
    done = sum(v["loc"] for k, v in inv.items() if dec.get(k, {}).get("status") == "done")
    A(f"**{len(inv)} libraries, {tot:,} LOC — done (parity proven): {done:,} LOC.**")
    A("")
    A("| library | LOC | used by | strategy | status | candidate | ADR |")
    A("|---|---:|---|---|---|---|---|")
    for k, v in sorted(inv.items(), key=lambda kv: -kv[1]["loc"]):
        d = dec.get(k, {})
        used = ", ".join(v["used_by"][:4]) + (" …" if len(v["used_by"]) > 4 else "")
        A(f"| {k} | {v['loc']:,} | {used} | {d.get('strategy', 'undecided')} | {d.get('status', 'todo')} | {d.get('candidate', '')} | {d.get('adr', '')} |")
    return "\n".join(L) + "\n"


def cmd_status(args):
    units = load_inventory()
    state, bad, _ = derive(units)
    text = build_status(units, state)
    if args.check:
        cur = read_text(STATUS_MD)
        strip = lambda t: "\n".join(t.splitlines())
        if strip(cur) != strip(text):
            print("port/STATUS.md is stale: run `python3 port/tools/port.py status`")
            sys.exit(1)
        print("STATUS.md up to date")
        return
    STATUS_MD.write_text(text, encoding="utf-8")
    THIRDPARTY_MD.write_text(build_thirdparty(), encoding="utf-8")
    if not args.quiet:
        print("wrote", rel(STATUS_MD), "and", rel(THIRDPARTY_MD))


def cmd_brief(args):
    """Short orientation for a fresh session (used by the SessionStart hook)."""
    units = load_json(INV / "units.json")
    if units is None:
        print("[port] inventory missing — run: python3 port/tools/port.py scan")
        return
    state, bad, _ = derive(units)
    tot = sum(r["loc"] for r in units.values()) or 1
    cnt = defaultdict(int)
    loc = defaultdict(int)
    for u, r in units.items():
        cnt[state[u]["status"]] += 1
        loc[state[u]["status"]] += r["loc"]
    print("=== Godot→Rust port: briefing ===")
    print("Rules: port/RULES.md (mandatory) · Map: port/ROADMAP.md · Status: port/STATUS.md · Journal: port/JOURNAL.md")
    print("Progress: " + ", ".join(f"{s}={cnt[s]}" for s in STATUS_ORDER) + f" · verified {100 * loc['verified'] / tot:.2f}% of {tot:,} LOC")
    act = [(u, state[u]) for u in units if state[u]["status"] in ("claimed", "in_progress", "ported")]
    if act:
        print("Active:")
        for u, st in act[:15]:
            note = wait_note(st)
            print(f"  - {u} [{st['status']}] {st.get('claim', {}).get('by', '')}" + (f" — {note}" if note else ""))
    ready = ready_units(units, state)
    print(f"Ready to start ({len(ready)}): " + ", ".join(ready[:8]) + (" …" if len(ready) > 8 else ""))
    held = [u for u in units if state[u].get("held")]
    if held:
        adrs = sorted({a for u in held for a in state[u]["held"]})
        print(f"Held back until {', '.join(adrs)} is accepted (port/gates.toml, ADR-0021; never claim them): "
              + ", ".join(held[:5]) + (f" … ({len(held)} units)" if len(held) > 5 else ""))
    if bad:
        print(f"WARNING: {len(bad)} pipeline violations — run port.py check")
    print("Workflow: skill `port-unit` (.claude/skills/port-unit/SKILL.md)")
    # Injected so that a new session, or a session after context compaction, has the
    # core rules, the hand-over notes and the next step in context (this hook runs on
    # startup, resume, clear and compact). Hook output over ~10 KB is NOT injected (only
    # a 2 KB preview): the whole brief is kept under BRIEF_BUDGET, rules first.
    BRIEF_BUDGET = 9000
    extra = []
    rules = PORT / "RULES.md"
    if rules.exists():
        txt = read_text(rules)
        a, b = txt.find("\n## 1."), txt.find("\n## 3.")
        core = txt[a + 1 : b if b > 0 else len(txt)].rstrip() if a >= 0 else txt
        extra.append("\n=== port/RULES.md §1-2 (non-negotiable; read the whole file) ===\n" + core)
    claims = [(u, st["claim"]) for u, st in act if st.get("claim", {}).get("note")]
    if claims:
        extra.append("\n=== Hand-over notes of active claims (port/claims/*.toml) ===\n"
                     + "\n".join(f"- {u}: {c['note']}" for u, c in claims))
    j = PORT / "JOURNAL.md"
    if j.exists():
        text = read_text(j)
        idx = text.rfind("\n## ")
        if idx >= 0:
            entry = text[idx + 1 :].rstrip()
            title = entry.splitlines()[0][3:]
            k = entry.find("Prochaine étape")
            nxt = entry[entry.rfind("\n", 0, k) + 1 :] if k >= 0 else ""
            extra.append(f"\n=== Last journal entry: {title} (port/JOURNAL.md) ===\n" + nxt)
    used = 2000  # header above
    for block in extra:
        if used + len(block) > BRIEF_BUDGET:
            print(f"\n[brief truncated to stay injectable: read {block.strip().splitlines()[0]}]")
            break
        print(block)
        used += len(block)


def cmd_statusline(args):
    """One line for the Claude Code status line (.claude/settings.json)."""
    try:
        sys.stdin.read() if not sys.stdin.isatty() else None
    except Exception:
        pass
    units = load_json(INV / "units.json")
    if units is None:
        print("godot→rust: run port.py scan")
        return
    state, bad, _ = derive(units)
    tot = sum(r["loc"] for r in units.values()) or 1
    ver = sum(r["loc"] for u, r in units.items() if state[u]["status"] == "verified")
    nver = sum(1 for s in state.values() if s["status"] == "verified")
    act = sum(1 for s in state.values() if s["status"] in ("claimed", "in_progress", "ported"))
    warn = f" ⚠ {len(bad)} violations" if bad else ""
    print(f"godot→rust {100 * ver / tot:.2f}% · {nver}/{len(units)} verified · {act} active{warn}")


def cmd_check(args):
    units = load_inventory()
    state, bad, rust = derive(units)
    errors = list(bad)
    for f in load_json(INV / "summary.json", {}).get("unmapped_cpp_tests", []):
        errors.append(f"C++ test file {f} is mapped to no unit: add it to port/test_map.toml")
    # claims must reference real units
    for u, c in load_claims().items():
        if u not in units:
            errors.append(f"claim for unknown unit {u} ({c['_file']})")
    # evidence that went stale is a warning: the status already fell back to "ported"
    warnings = []
    for u, st in state.items():
        ev = st.get("evidence")
        if ev and not ev["fresh"]:
            warnings.append(f"stale evidence for {u}: Rust sources/goldens changed since last verify -> rerun `port.py verify {u}`")
        if st.get("placeholders") and st["status"] == "in_progress" and st["missing_symbols"] == [] and st["missing_tests"] == []:
            warnings.append(f"{u}: all symbols covered but placeholders remain: {st['placeholders'][:5]}")
        if st.get("resume"):
            warnings.append(f"{u}: wait lifted for {st['resume'][:5]} — every unit it waited for is ported, or the symbols "
                            "it named are covered: resume it (ADR-0019, ADR-0029)")
        if st.get("held") and st["status"] != "todo" and not st.get("claim", {}).get("gate_override"):
            warnings.append(f"{u} is {st['status']} but held back until {', '.join(st['held'])} is accepted "
                            "(port/gates.toml, ADR-0021): only that ADR's pilot works on it (claim --override-gate)")
    for g in load_gates(units, []):
        if g["open"]:
            warnings.append(f"gate {g['adr']} is open ({g['file']} is accepted): remove its entry from port/gates.toml (ADR-0021)")
    for w in warnings:
        print("  warning:", w)
    # N/A symbols must exist in the checklist
    for u, rs in rust.items():
        syms = load_json(UNITS_DIR / slug(u) / "symbols.json")
        if syms:
            ids = {x["id"] for x in syms["symbols"]}
            for s in list(rs["symbols"]) + list(rs["na"]):
                if s not in ids:
                    errors.append(f"{u}: Rust marker references unknown symbol '{s}'")
    if "\n".join(read_text(THIRDPARTY_MD).splitlines()) != "\n".join(build_thirdparty().splitlines()):
        if args.fix:
            THIRDPARTY_MD.write_text(build_thirdparty(), encoding="utf-8")
        else:
            errors.append("port/THIRDPARTY.md is stale: run `python3 port/tools/port.py status`")
    # STATUS.md freshness
    text = build_status(units, state)
    if "\n".join(read_text(STATUS_MD).splitlines()) != "\n".join(text.splitlines()):
        if args.fix:
            STATUS_MD.write_text(text, encoding="utf-8")
            print("STATUS.md regenerated")
        else:
            errors.append("port/STATUS.md is stale: run `python3 port/tools/port.py status`")
    if errors:
        print(f"check: {len(errors)} problem(s)")
        for e in errors:
            print("  -", e)
        sys.exit(1)
    print("check: OK")


# --------------------------------------------------------------------------- main

def cmd_impact(args):
    """Impact of moving the C++ reference to `args.rev` (a commit already in the local git,
    e.g. a fetched `upstream/master` or tag): changed files mapped to units, by status.
    Needs no network: fetch the official repository first (ADR-0001, ADR-0023)."""
    import subprocess
    import tomllib

    base = args.base or tomllib.loads(read_text(PORT / "reference.toml"))["godot_commit"]

    def git(*a):
        r = subprocess.run(["git", "-C", str(ROOT), *a], capture_output=True, text=True)
        if r.returncode != 0:
            sys.exit(f"git {' '.join(a)} failed: {r.stderr.strip()}")
        return r.stdout

    target = git("rev-parse", args.rev).strip()
    if subprocess.run(["git", "-C", str(ROOT), "merge-base", "--is-ancestor", base, target]).returncode != 0:
        print(f"warning: the reference {base[:12]} is not an ancestor of {target[:12]}")
    merges = git("log", "--first-parent", "--format=%h %cs %s", f"{base}..{target}").splitlines()
    rows = []
    for line in git("diff", "--name-status", base, target).splitlines():
        parts = line.split("\t")
        rows.append((parts[0], parts[1:]))
    units = load_json(INV / "units.json")
    file2unit = {f: u for u, d in units.items() for f in d.get("files", [])}
    tests = {t["file"]: t["units"] for t in load_json(INV / "tests_cpp.json", [])}
    state, _, _ = derive(units)
    touched = defaultdict(list)
    unmapped = []
    by_top = Counter()
    for status, paths in rows:
        hits = []
        for path in paths:
            by_top[path.split("/")[0]] += 1
            if path in file2unit:
                hits.append(file2unit[path])
            for tu in tests.get(path, []):
                hits.append(tu)
        if hits:
            for u in sorted(set(hits)):
                touched[u].append(f"{status} {' -> '.join(paths)}")
        else:
            unmapped.append(f"{status} {' -> '.join(paths)}")
    print(f"reference {base[:12]} -> {target[:12]}: {len(merges)} first-parent commits, {len(rows)} files changed")
    if any("version.py" in p for _, ps in rows for p in ps):
        print(git("diff", base, target, "--", "version.py").strip() or "version.py changed")
    print("files by top folder:", ", ".join(f"{k} {v}" for k, v in by_top.most_common()))
    order = ["verified", "ported", "in_progress", "claimed", "todo"]
    for st in order:
        us = sorted(u for u in touched if state.get(u, {}).get("status", "todo") == st)
        what = {"verified": "must be re-verified (evidence) after the move",
                "ported": "must be reviewed and verified",
                "in_progress": "the work in progress must follow the change",
                "claimed": "warn the claimer",
                "todo": "nothing to redo (port the new C++)"}[st]
        print(f"\n{st} units touched: {len(us)} ({what})")
        if st != "todo" or args.all:
            for u in us:
                print(f"  {u}")
                for f in touched[u]:
                    print(f"      {f}")
        elif us:
            core = [u for u in us if u.startswith("core/")]
            print("  core:", ", ".join(core) if core else "none")
    print(f"\nfiles outside the inventory (new units, docs, tests data, build…): {len(unmapped)}")
    for f in unmapped if args.all else unmapped[:30]:
        print(f"  {f}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("scan").set_defaults(fn=cmd_scan)
    p = sub.add_parser("status")
    p.add_argument("--check", action="store_true")
    p.add_argument("--quiet", action="store_true")
    p.set_defaults(fn=cmd_status)
    sub.add_parser("brief").set_defaults(fn=cmd_brief)
    p = sub.add_parser("next")
    p.add_argument("-n", type=int, default=20)
    p.set_defaults(fn=cmd_next)
    p = sub.add_parser("show")
    p.add_argument("unit")
    p.set_defaults(fn=cmd_show)
    p = sub.add_parser("claim")
    p.add_argument("unit")
    p.add_argument("--by", required=True)
    p.add_argument("--note")
    p.add_argument("--force", action="store_true", help="overwrite an existing claim")
    p.add_argument("--override-gate", action="store_true",
                   help="claim a unit held back by port/gates.toml (ADR-0021): only for the work that gets its ADR accepted")
    p.set_defaults(fn=cmd_claim)
    p = sub.add_parser("release")
    p.add_argument("unit")
    p.set_defaults(fn=cmd_release)
    p = sub.add_parser("symbols")
    p.add_argument("unit")
    p.set_defaults(fn=cmd_symbols)
    p = sub.add_parser("coverage")
    p.add_argument("unit")
    p.set_defaults(fn=cmd_coverage)
    p = sub.add_parser("verify")
    p.add_argument("unit", nargs="?")
    p.add_argument("--stale", action="store_true",
                   help="verify every ported unit whose evidence is stale or missing (ADR-0029)")
    p.set_defaults(fn=cmd_verify)
    sub.add_parser("statusline").set_defaults(fn=cmd_statusline)
    p = sub.add_parser("impact")
    p.add_argument("rev", help="a newer C++ commit present in the local git (fetch it first)")
    p.add_argument("--base", help="the reference commit (default: port/reference.toml)")
    p.add_argument("--all", action="store_true", help="list every touched todo unit and unmapped file")
    p.set_defaults(fn=cmd_impact)
    p = sub.add_parser("check")
    p.add_argument("--fix", action="store_true", help="regenerate STATUS.md instead of failing on it")
    p.set_defaults(fn=cmd_check)
    args = ap.parse_args()
    args.fn(args)


if __name__ == "__main__":
    main()
