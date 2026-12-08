#pragma once

// Standalone C++ oracle: for header-only / constexpr / inline engine code that
// needs no running engine. The program includes the REAL Godot headers, is
// compiled with the exact flags of the engine build (taken from
// compile_commands.json by port/oracle/run.py --cpp-standalone), and prints one
// golden document per line on stdout; run.py writes them to port/golden/<slug>/.
//
// Encoding contract identical to port/oracle/cpp_modules/port_oracle/tests/port_oracle.h,
// port/oracle/project/lib/golden.gd and rust/crates/gd-parity/src/lib.rs
// (floats: little-endian hex bits in "v", informative decimal in "s").
//
// Never link engine objects here: if a case needs a non-inline engine function,
// write it in the C++ oracle module instead (port/oracle/cpp_modules).

#include "core/math/math_defs.h"
#include "core/version.h"

#include <cinttypes>
#include <cstdio>
#include <cstring>
#include <initializer_list>
#include <string>
#include <vector>

namespace PortOracleSA {

struct Val {
	std::string json;
};

inline std::string escape(const std::string &p_utf8) {
	std::string r = "\"";
	for (unsigned char c : p_utf8) {
		switch (c) {
			case '"':
				r += "\\\"";
				break;
			case '\\':
				r += "\\\\";
				break;
			case '\n':
				r += "\\n";
				break;
			case '\r':
				r += "\\r";
				break;
			case '\t':
				r += "\\t";
				break;
			default:
				if (c < 0x20) {
					char b[8];
					snprintf(b, sizeof(b), "\\u%04x", c);
					r += b;
				} else {
					r += char(c);
				}
		}
	}
	return r + "\"";
}

inline Val tagged(const char *p_t, const std::string &p_v_json) {
	return Val{ std::string("{\"t\":\"") + p_t + "\",\"v\":" + p_v_json + "}" };
}

inline Val enc_bool(bool p_v) { return tagged("bool", p_v ? "true" : "false"); }

inline Val enc_int(int64_t p_v) {
	char b[32];
	snprintf(b, sizeof(b), "%" PRId64, p_v);
	return tagged("int", escape(b));
}

inline Val enc_uint(uint64_t p_v) {
	char b[32];
	snprintf(b, sizeof(b), "%" PRIu64, p_v);
	return tagged("int", escape(b));
}

inline Val enc_float(double p_v) {
	uint8_t b[8];
	static_assert(sizeof(double) == 8);
	memcpy(b, &p_v, 8); // little-endian hosts only (oracle runs on x86_64/arm64)
	char hex[17];
	for (int i = 0; i < 8; i++) {
		snprintf(hex + 2 * i, 3, "%02x", b[i]);
	}
	char s[40];
	snprintf(s, sizeof(s), "%.17g", p_v);
	return Val{ std::string("{\"t\":\"float\",\"v\":\"") + hex + "\",\"s\":" + escape(s) + "}" };
}

inline std::string utf8(const std::u32string &p_s) {
	std::string r;
	for (char32_t c : p_s) {
		if (c < 0x80) {
			r += char(c);
		} else if (c < 0x800) {
			r += char(0xC0 | (c >> 6));
			r += char(0x80 | (c & 0x3F));
		} else if (c < 0x10000) {
			r += char(0xE0 | (c >> 12));
			r += char(0x80 | ((c >> 6) & 0x3F));
			r += char(0x80 | (c & 0x3F));
		} else {
			r += char(0xF0 | (c >> 18));
			r += char(0x80 | ((c >> 12) & 0x3F));
			r += char(0x80 | ((c >> 6) & 0x3F));
			r += char(0x80 | (c & 0x3F));
		}
	}
	return r;
}

inline Val enc_string(const std::string &p_utf8) { return tagged("String", escape(p_utf8)); }

inline Val enc_list(const std::vector<Val> &p_items) {
	std::string r = "[";
	for (size_t i = 0; i < p_items.size(); i++) {
		r += (i ? "," : "") + p_items[i].json;
	}
	return tagged("Array", r + "]");
}

inline Val enc_list(std::initializer_list<Val> p_items) { return enc_list(std::vector<Val>(p_items)); }

inline void write(const char *p_unit, const char *p_case, const Val &p_value) {
	printf("{\"unit\":%s,\"case\":%s,\"engine\":%s,\"precision\":\"%s\",\"source\":\"cpp_standalone\",\"value\":%s}\n",
			escape(p_unit).c_str(), escape(p_case).c_str(), escape(GODOT_VERSION_FULL_BUILD).c_str(),
			sizeof(real_t) == 8 ? "double" : "single", p_value.json.c_str());
}

} // namespace PortOracleSA
