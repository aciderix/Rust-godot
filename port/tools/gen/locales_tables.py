import re, sys
src = open(sys.argv[1] + "/core/string/locales.h", encoding="utf-8").read()
out = []
names = []
lit = r'(nullptr|U?"[^"]*")'
def rust_entry(tok):
    if tok == "nullptr":
        return "None"
    if tok.startswith('U"'):
        cps = ", ".join(hex(ord(c)) for c in tok[2:-1])
        return f"Some(&[{cps}])"
    return "Some(" + tok + ")"
for m in re.finditer(r"static const char \*(\w+)\[\]\[(\d)\] = \{(.*?)\n\};", src, re.S):
    name, width, body = m.group(1), int(m.group(2)), m.group(3)
    rows = []
    for rm in re.finditer(r"\{([^{}]*)\}", body):
        toks = re.findall(lit, rm.group(1))
        assert len(toks) == width, (name, rm.group(0))
        rows.append("[" + ", ".join(rust_entry(t) for t in toks) + "]")
    names.append((name, len(rows)))
    out.append(f"// @godot-symbol: {name}\npub static {name}: [[Option<&str>; {width}]; {len(rows)}] = [")
    out += ["    " + r + "," for r in rows]
    out.append("];\n")
m = re.search(r"\} num_system_data\[\] = \{(.*?)\n\};", src, re.S)
rows = []
for rm in re.finditer(r"\{([^{}]*)\}", m.group(1)):
    toks = re.findall(lit, rm.group(1))
    assert len(toks) == 5, rm.group(0)
    e = [rust_entry(t) for t in toks]
    rows.append(f"    NumSystemData {{\n        locales: {e[0]},\n        digits: {e[1]},\n        percent_sign: {e[2]},\n        exp_l: {e[3]},\n        exp_u: {e[4]},\n    }},")
out.append(f"// @godot-symbol: num_system_data\npub static num_system_data: [NumSystemData; {len(rows)}] = [")
out += rows
out.append("];")
open(sys.argv[2], "w", encoding="utf-8").write("\n".join(out) + "\n")
print(names, "num_system_data", len(rows))
