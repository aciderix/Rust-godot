// Standalone C++ oracle for core/string/char_utils (+ the tables of core/string/char_range).
// Run: python3 port/oracle/run.py --cpp-standalone core/string/char_utils
//
// Exhaustive: every predicate is evaluated on every code point 0..=0x10FFFF and on
// out-of-range 32-bit values; the result is encoded as the list of inclusive
// [start, end] ranges where the predicate is true.

#include "port_oracle_sa.h"

#include "core/string/char_utils.h"

// The extern tables are defined in this engine source file (header-only build
// of the oracle: compile it in rather than linking the engine).
#include "core/string/char_range.cpp"

using namespace PortOracleSA;

static const uint32_t EXTRA[] = { 0x110000u, 0x1fffffu, 0x7fffffffu, 0x80000000u, 0xfffffffeu, 0xffffffffu };

static void dump(const char *p_name, bool (*p_f)(char32_t)) {
	std::vector<Val> ranges;
	bool in = false;
	uint32_t start = 0;
	for (uint32_t c = 0; c <= 0x110000u; c++) {
		const bool v = c < 0x110000u && p_f(char32_t(c));
		if (v && !in) {
			start = c;
			in = true;
		} else if (!v && in) {
			ranges.push_back(enc_list({ enc_uint(start), enc_uint(c - 1) }));
			in = false;
		}
	}
	std::vector<Val> extra;
	for (uint32_t c : EXTRA) {
		extra.push_back(enc_list({ enc_uint(c), enc_bool(p_f(char32_t(c))) }));
	}
	write("core/string/char_utils", p_name, enc_list({ enc_list(ranges), enc_list(extra) }));
}

#define DUMP(m_f) dump(#m_f, [](char32_t p_c) -> bool { return m_f(p_c); })

int main() {
	DUMP(is_unicode_identifier_start);
	DUMP(is_unicode_identifier_continue);
	DUMP(is_unicode_upper_case);
	DUMP(is_unicode_lower_case);
	DUMP(is_unicode_letter);
	DUMP(is_ascii_upper_case);
	DUMP(is_ascii_lower_case);
	DUMP(is_digit);
	DUMP(is_hex_digit);
	DUMP(is_binary_digit);
	DUMP(is_ascii_alphabet_char);
	DUMP(is_ascii_alphanumeric_char);
	DUMP(is_ascii_identifier_char);
	DUMP(is_symbol);
	DUMP(is_control);
	DUMP(is_whitespace);
	DUMP(is_linebreak);
	DUMP(is_punct);
	DUMP(is_underscore);
	DUMP(is_hyphen);
	std::string up(hex_char_table_upper, 16), lo(hex_char_table_lower, 16);
	write("core/string/char_utils", "hex_char_tables", enc_list({ enc_string(up), enc_string(lo) }));
	write("core/string/char_utils", "table_sizes", enc_list({ enc_int(xid_start_size), enc_int(xid_continue_size), enc_int(uppercase_letter_size), enc_int(lowercase_letter_size), enc_int(unicode_letter_size) }));
	return 0;
}
