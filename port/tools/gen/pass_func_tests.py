import sys
root = sys.argv[1]
macros = []
for n in range(0, 7):
    macros.append((f"PASS{n}R", n, True, False))
    macros.append((f"PASS{n}RC", n, True, True))
for n in range(0, 16):
    macros.append((f"PASS{n}", n, False, False))
macros.append(("PASS1C", 1, False, True))
macros.append(("PASS2C", 2, False, True))

# --- C++ oracle ---
cpp = ['''// Standalone C++ oracle for core/templates/pass_func: every PASS macro forwards to a base
// that logs its call and arguments (and returns a value for the R macros).
// Generated together with rust/crates/gd-core/tests/core__templates__pass_func.rs by
// port/tools/gen/pass_func_tests.py.
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/pass_func

#include "port_oracle_sa.h"

#include "core/templates/pass_func.h"

#include <string>

using namespace PortOracleSA;

struct Base {
	mutable std::vector<std::string> log;
''']
for name, n, ret, const in macros:
    m = name.lower()
    params = ", ".join(f"int a{i}" for i in range(1, n + 1))
    s = " + \",\" + ".join(f"std::to_string(a{i})" for i in range(1, n + 1)) if n else '""'
    total = " + ".join(f"a{i} * {i}" for i in range(1, n + 1)) if n else "0"
    rett = "int" if ret else "void"
    body = f'log.push_back(std::string("{m}(") + {s} + ")");'
    if ret:
        body += f" return {1000 * (n + 1)} + {total};"
    cpp.append(f"\t{rett} {m}({params}) const {{ {body} }}")
cpp.append("};\n\n#define PASSBASE base\nstruct Wrapper {\n\tBase *base;")
for name, n, ret, const in macros:
    m = name.lower()
    types = "".join(", int" for _ in range(n))
    if ret:
        cpp.append(f"\t{name}(int, {m}{types})")
    else:
        cpp.append(f"\t{name}({m}{types})")
cpp.append("};\n\nint main() {\n\tBase b;\n\tWrapper w{ &b };\n\tstd::vector<Val> rows;")
for name, n, ret, const in macros:
    m = name.lower()
    a = ", ".join(str(i * 7 % 23 + i) for i in range(1, n + 1))
    if ret:
        cpp.append(f"\trows.push_back(enc_int(w.{m}({a})));")
    else:
        cpp.append(f"\tw.{m}({a});\n\trows.push_back(enc_string(\"void\"));")
cpp.append("\tstd::vector<Val> log;\n\tfor (const std::string &s : b.log) {\n\t\tlog.push_back(enc_string(s));\n\t}")
cpp.append('\twrite("core/templates/pass_func", "forward", enc_list({ enc_list(rows), enc_list(log) }));\n\treturn 0;\n}')
open(f"{root}/port/oracle/standalone/core__templates__pass_func.cpp", "w").write("\n".join(cpp) + "\n")

# --- Rust test ---
rs = ['''//! Parity tests for unit core/templates/pass_func.
//! Golden: port/golden/core__templates__pass_func/ from the standalone C++ oracle
//! port/oracle/standalone/core__templates__pass_func.cpp, generated together with this file by
//! port/tools/gen/pass_func_tests.py:
//! every PASS macro forwards to a base that logs its call and arguments.
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/templates/pass_func
#![allow(clippy::too_many_arguments, clippy::useless_format, clippy::vec_init_then_push)]

use gd_parity::{as_int, as_list, as_string, golden, tag};
use std::cell::RefCell;

#[derive(Default)]
struct Base {
    log: RefCell<Vec<String>>,
}

#[allow(clippy::identity_op, clippy::erasing_op)]
impl Base {''']
for name, n, ret, const in macros:
    m = name.lower()
    recv = "&self" if const else "&mut self"
    params = "".join(f", a{i}: i32" for i in range(1, n + 1))
    fmt = ",".join("{}" for _ in range(n))
    fargs = "".join(f", a{i}" for i in range(1, n + 1))
    total = " + ".join(f"a{i} * {i}" for i in range(1, n + 1)) if n else "0"
    rett = " -> i32" if ret else ""
    body = f'self.log.borrow_mut().push(format!("{m}({fmt})"{fargs}));'
    if ret:
        body += f" {1000 * (n + 1)} + {total}"
    rs.append(f"    fn {m}({recv}{params}){rett} {{\n        {body}\n    }}")
rs.append("}\n\nstruct Wrapper {\n    base: Base,\n}\n\nimpl Wrapper {")
for name, n, ret, const in macros:
    m = name.lower()
    types = "".join(", i32" for _ in range(n))
    if ret:
        rs.append(f"    gd_core::{m}!(base => i32, {m}{types});")
    else:
        rs.append(f"    gd_core::{m}!(base => {m}{types});")
rs.append('}\n\n#[test]\nfn forward_matches_cpp() {\n    let mut w = Wrapper { base: Base::default() };\n    let mut rows: Vec<String> = Vec::new();')
for name, n, ret, const in macros:
    m = name.lower()
    a = ", ".join(str(i * 7 % 23 + i) for i in range(1, n + 1))
    if ret:
        rs.append(f"    rows.push(w.{m}({a}).to_string());")
    else:
        rs.append(f"    w.{m}({a});\n    rows.push(\"void\".to_owned());")
rs.append('''    let v = as_list(&golden("core/templates/pass_func", "forward")["value"]).clone();
    let exp: Vec<String> = as_list(&v[0])
        .iter()
        .map(|x| if tag(x) == "String" { as_string(x) } else { as_int(x).to_string() })
        .collect();
    assert_eq!(rows, exp);
    let log: Vec<String> = as_list(&v[1]).iter().map(as_string).collect();
    assert_eq!(*w.base.log.borrow(), log);
}''')
open(f"{root}/rust/crates/gd-core/tests/core__templates__pass_func.rs", "w").write("\n".join(rs) + "\n")
print(len(macros), "macros")
