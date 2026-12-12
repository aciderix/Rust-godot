import re, sys
root = sys.argv[1]
out_dir = sys.argv[2]

# --- alt_codes ---
src = open(f"{root}/core/string/alt_codes.h").read()
def arr(name):
    m = re.search(name + r"\[256\] = \{(.*?)\};", src, re.S)
    vals = re.findall(r"0x[0-9a-fA-F]+", m.group(1))
    assert len(vals) == 256, (name, len(vals))
    return vals
lines = []
for name in ("alt_code_oem437", "alt_code_cp1252"):
    vals = arr(name)
    lines.append(f"// @godot-symbol: {name}\npub const {name}: [char32_t; 256] = [")
    for i in range(0, 256, 8):
        lines.append("    " + ", ".join(vals[i:i+8]) + ",")
    lines.append("];\n")
open(f"{out_dir}/alt_codes_tables.rs", "w").write("\n".join(lines))

# --- ucaps ---
src = open(f"{root}/core/string/ucaps.h").read()
ltu = int(re.search(r"#define LTU_LEN (\d+)", src).group(1))
utl = int(re.search(r"#define UTL_LEN (\d+)", src).group(1))
def pairs(name, n):
    m = re.search(r"static const int " + name + r"\[\w+\]\[2\] = \{(.*?)\n\};", src, re.S)
    ps = re.findall(r"\{\s*(0x[0-9a-fA-F]+|\d+)\s*,\s*(0x[0-9a-fA-F]+|\d+)\s*\}", m.group(1))
    assert len(ps) == n, (name, len(ps), n)
    return ps
lines = []
for name, n, ln in (("caps_table", ltu, "LTU_LEN"), ("reverse_caps_table", utl, "UTL_LEN")):
    ps = pairs(name, n)
    lines.append(f"// @godot-symbol: {name}\npub static {name}: [[i32; 2]; {ln}] = [")
    for i in range(0, n, 4):
        lines.append("    " + " ".join(f"[{a}, {b}]," for a, b in ps[i:i+4]))
    lines.append("];\n")
open(f"{out_dir}/ucaps_tables.rs", "w").write("\n".join(lines))
print("ltu", ltu, "utl", utl)
