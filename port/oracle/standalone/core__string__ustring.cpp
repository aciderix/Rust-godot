// Standalone C++ oracle for core/string/ustring. Step (b), the base: strings from Latin-1 C
// strings and from code points, size and access, comparisons (with String, Span, char and
// char32_t C strings), concatenation, hashing, CharStringT, CharProxy, strlen / strnlen /
// str_compare, error messages, and random sequences on handles that share buffers. Step (c),
// search: find* / rfind* / findmk, begins_with / ends_with, contains*, count*, substr, match,
// subsequences, bigrams, similarity, with the int bounds of every position argument; and
// edition: insert, remove_char(s), replace / replacen / replace_first / replace_char(s), repeat, reverse, left /
// right, l/r/strip_edges, trim_*, l/rpad, quote / unquote, indent / dedent; and slices:
// get_slice_count / get_slice / get_slicec, split / rsplit / split_spaces, join. Step (d),
// numbers: num (all decimals), num_real, num_int64 / num_uint64 (all bases), itos / uitos /
// rtos, to_int / to_float of C strings and Strings, is_valid_*, pad_*, split_floats(_mk),
// hex_encode_buffer, md5, their error messages; num_scientific / rtoss (the real grisu2.h).
// Step (e): case conversions; natural and file comparisons (pairs, then sorts); paths
// (simplify_path, get_base_dir / get_file / get_extension / get_basename, path_to(_file),
// path_join, has_extension, is_*_path, is_valid_filename / validate_filename); escapes and
// identifiers (c_escape / c_unescape, json_escape, xml_escape, property_name_encode,
// validate_* / is_valid_*_identifier, validate_node_name, to_utf32_buffer, ETR / ETRN, sarray).
// Run: python3 port/oracle/run.py --cpp-standalone core/string/ustring
//
// The real core/string/ustring.cpp is compiled into the program, with memory.cpp and
// char_range.cpp (the Unicode tables of char_utils.h, a ported unit). What it
// references from units that are not ported yet (Variant, StringName, TranslationServer,
// RefCounted, Object, print_error, is_print_verbose_enabled) is defined below as abort():
// the cases never reach those
// paths, which wait in the port (ADR-0019). -ffunction-sections -Wl,--gc-sections drops
// the code that is not used. Engine errors are recorded. Strings holding any code point
// (surrogates, values above 0x10ffff, interior NULs) are built with utf32_unchecked. No case
// reads a character that resize_uninitialized leaves uninitialized (ADR-0025).
// The `char` of this build is signed (x86_64): the conversions of `char` to `char32_t` in
// str_compare sign-extend the bytes 0x80-0xff.
// Mirrored by rust/crates/gd-core/tests/core__string__ustring.rs.
// oracle: defines -fno-access-control -ffunction-sections -Wl,--gc-sections

#include "port_oracle_stream.h"

#include "core/os/memory.cpp"
#include "core/string/char_range.cpp"
#include "core/string/ustring.cpp"

#include "core/object/ref_counted.h"
#include "core/string/translation_server.h"

#include <cstdint>
#include <string>
#include <vector>

using namespace PortOracleStream;

static const char *U = "core/string/ustring";

// --- engine errors ------------------------------------------------------------------------

// [function, error, message, editor_notify, type] of every engine error.
static std::vector<Val> calls;

void _err_print_error(const char *p_function, const char *, int, const char *p_error, bool p_editor_notify, ErrorHandlerType p_type) {
	error_count++;
	calls.push_back(enc_list({ enc_string(p_function), enc_string(p_error), enc_string(""), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_print_error(const char *p_function, const char *, int, const char *p_error, const char *p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	error_count++;
	calls.push_back(enc_list({ enc_string(p_function), enc_string(p_error), enc_string(p_message), enc_bool(p_editor_notify), enc_int(p_type) }));
}
void _err_print_error(const char *p_function, const char *p_file, int p_line, const char *p_error, const String &p_message, bool p_editor_notify, ErrorHandlerType p_type) {
	_err_print_error(p_function, p_file, p_line, p_error, p_message.utf8().get_data(), p_editor_notify, p_type);
}
// The text of core/error/error_macros.cpp.
void _err_print_index_error(const char *p_function, const char *p_file, int p_line, int64_t p_index, int64_t p_size, const char *p_index_str, const char *p_size_str, const char *p_message, bool p_editor_notify, bool p_fatal) {
	std::string err = std::string(p_fatal ? "FATAL: " : "") + "Index " + p_index_str + " = " + std::to_string(p_index) + " is out of bounds (" + p_size_str + " = " + std::to_string(p_size) + ").";
	_err_print_error(p_function, p_file, p_line, err.c_str(), p_message, p_editor_notify, ERR_HANDLER_ERROR);
}
void _err_flush_stdout() {}

static Val take_calls() {
	Val v = enc_list(calls);
	calls.clear();
	error_count = 0;
	return v;
}

// --- code of units that are not ported: never reached by the cases ------------------------

void print_error(const String &) { abort(); }
// WARN_VERBOSE of LocalVector::reserve (through _replace_common): never reached, push_back
// only reserves more than the size.
bool is_print_verbose_enabled() { abort(); }
void StringName::unref() { abort(); }
StringName::StringName(const String &, bool) { abort(); }
void Variant::_clear_internal() { abort(); }
Variant::operator int() const { abort(); }
Variant::operator String() const { abort(); }
Variant::operator int64_t() const { abort(); }
Variant::operator double() const { abort(); }
Variant::operator char32_t() const { abort(); }
Variant::operator Vector4() const { abort(); }
Variant::Variant(uint32_t) { abort(); }
Variant::Variant(const String &) { abort(); }
bool predelete_handler(Object *) { abort(); }
bool RefCounted::reference() { abort(); }
bool RefCounted::unreference() { abort(); }
StringName TranslationServer::translate(const StringName &, const StringName &) const { abort(); }
StringName TranslationDomain::translate(const StringName &, const StringName &) const { abort(); }

// --- inputs (the Rust test holds the same tables) -----------------------------------------

// Code point strings (built with utf32_unchecked).
static const std::vector<std::vector<char32_t>> POOL = {
	{},
	{ 0x61 },
	{ 0x41 },
	{ 0x62 },
	{ 0x61, 0x62 },
	{ 0x61, 0x62, 0x63 },
	{ 0x61, 0x62, 0x64 },
	{ 0x41, 0x42, 0x43 },
	{ 0x61, 0x42, 0x63 },
	{ 0x48, 0x65, 0x6c, 0x6c, 0x6f },
	{ 0x68, 0x65, 0x6c, 0x6c, 0x6f },
	{ 0x48, 0x45, 0x4c, 0x4c, 0x4f },
	{ 0x61, 0x62, 0xe9 },
	{ 0xe9 },
	{ 0xc9 },
	{ 0xff },
	{ 0x80 },
	{ 0x7f },
	{ 0x416 },
	{ 0x436 },
	{ 0x4e2d },
	{ 0x1f600 },
	{ 0xfffd },
	{ 0xd7ff },
	{ 0xd800 },
	{ 0xdfff },
	{ 0xe000 },
	{ 0x10ffff },
	{ 0x110000 },
	{ 0xffffffff },
	{ 0x80000000 },
	{ 0x7fffffff },
	{ 0x61, 0, 0x62 },
	{ 0x61, 0, 0x63 },
	{ 0, 0x61 },
	{ 0x61, 0 },
	{ 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x6b, 0x6c, 0x6d, 0x6e, 0x6f, 0x70 },
	{ 0x5f, 0x2e, 0x20, 0x7e },
	{ 0x7a, 0x5a },
	{ 0x1e9e },
	{ 0xdf },
	{ 0x130 },
	{ 0x131 },
};

// Latin-1 C strings.
static const char *const CPOOL[] = {
	"",
	"a",
	"A",
	"b",
	"ab",
	"abc",
	"abd",
	"ABC",
	"aBc",
	"Hello",
	"hello",
	"ab\xe9",
	"\xe9",
	"\xc9",
	"\xff",
	"\x80",
	"\x7f",
	"\x01",
	"zZ",
	"_. ~",
	"abcdefghijklmnop",
};
static const int NCPOOL = sizeof(CPOOL) / sizeof(CPOOL[0]);

// Byte buffers with a length (NULs included).
static const std::vector<std::vector<uint8_t>> BYTES = {
	{},
	{ 0x61 },
	{ 0x61, 0, 0x62 },
	{ 0 },
	{ 0xff },
	{ 0x80, 0x7f },
	{ 0xe9, 0x61, 0, 0xe9 },
	{ 0x48, 0x65, 0x6c, 0x6c, 0x6f, 0x20, 0x57, 0x6f, 0x72, 0x6c, 0x64 },
};

// 32-bit C strings (wchar_t of this build, and char32_t), terminated inside the array.
static const std::vector<std::vector<uint32_t>> WIDE = {
	{ 0 },
	{ 0x61, 0 },
	{ 0x61, 0x62, 0, 0x63, 0 },
	{ 0x7fffffff, 0 },
	{ 0x80000000, 0xffffffff, 0 },
	{ 0x1f600, 0xd800, 0 },
	{ 0x48, 0x65, 0x6c, 0x6c, 0x6f, 0 },
};

// 16-bit C strings, terminated inside the array.
static const std::vector<std::vector<char16_t>> C16 = {
	{ 0 },
	{ 0x61, 0 },
	{ 0x61, 0x62, 0x63, 0 },
	{ 0xd800, 0xdc00, 0x61, 0 },
	{ 0xffff, 0 },
	{ 0x78, 0, 0x79, 0 },
	{ 0xe9, 0 },
};

// Random code points (random sequences).
static const char32_t ALPHA[] = { 0x61, 0x62, 0x41, 0x42, 0x30, 0x5f, 0xe9, 0xc9, 0xff, 0x416, 0x436, 0x1f600, 0xd800, 0x110000, 0xffffffff, 0 };
// Random bytes of C strings (no NUL).
static const char BALPHA[] = { 'a', 'b', 'A', 'B', '0', '_', '\xe9', '\xc9', '\xff', '\x80', '\x01' };

// Typed copies of a WIDE entry (no access through a pointer of another type).
static std::vector<wchar_t> as_wchar(const std::vector<uint32_t> &p_w) {
	return std::vector<wchar_t>(p_w.begin(), p_w.end());
}
static std::vector<char32_t> as_char32(const std::vector<uint32_t> &p_w) {
	return std::vector<char32_t>(p_w.begin(), p_w.end());
}

static String mk(const std::vector<char32_t> &p_cp) {
	return String::utf32_unchecked(Span<char32_t>(p_cp.data(), p_cp.size()));
}

// --- output helpers -----------------------------------------------------------------------

// size(), then every character of the buffer (its terminating 0 included).
static void put_str(Out &o, const String &p_s) {
	o.i(p_s.size());
	for (int i = 0; i < p_s.size(); i++) {
		o.u(p_s.ptr()[i]);
	}
}
template <typename T>
static void put_cs(Out &o, const CharStringT<T> &p_s) {
	o.i(p_s.size());
	for (int i = 0; i < p_s.size(); i++) {
		o.i(p_s.ptr()[i]);
	}
}

// --- cases --------------------------------------------------------------------------------

static Val layout() {
	return enc_list({
			enc_uint(sizeof(String)),
			enc_uint(sizeof(CharString)),
			enc_uint(sizeof(Char16String)),
			enc_int(String::npos),
			enc_uint(String::_null),
			enc_uint(String::_replacement_char),
			enc_bool(String::EMPTY.is_empty()),
			enc_int(String::EMPTY.size()),
			enc_bool(is_zero_constructible_v<String>),
			enc_bool(is_zero_constructible_v<CharString>),
			enc_bool(is_zero_constructible_v<Char16String>),
			enc_uint(sizeof(wchar_t)),
			enc_int(MAX_DECIMALS),
	});
}

static void case_base() {
	Out o(U);
	for (const std::vector<char32_t> &cp : POOL) {
		String s = mk(cp);
		const String &c = s;
		o.i(c.size());
		o.i(c.length());
		o.b(c.is_empty());
		o.u(c.hash());
		o.u(c.hash64());
		o.b(c.is_valid_string());
		for (int i = 0; i <= c.size(); i++) {
			o.u(c[i]);
		}
		o.u(c.get_data()[0]);
		o.u(c.span().size());
		for (int i = -1; i <= c.length(); i++) {
			o.u(c.unicode_at(i));
		}
		String copy = s;
		o.b(copy == s);
		o.b(copy.ptr() == s.ptr());
	}
	o.emit("base");
	calls.clear();
}

static void case_compare() {
	Out o(U);
	for (const std::vector<char32_t> &a : POOL) {
		for (const std::vector<char32_t> &b : POOL) {
			String sa = mk(a);
			String sb = mk(b);
			o.b(sa == sb);
			o.b(sa != sb);
			o.b(sa < sb);
			o.b(sa <= sb);
			o.b(sa > sb);
			o.b(sa >= sb);
			o.i(sa.casecmp_to(sb));
			o.i(sa.nocasecmp_to(sb));
			o.b(sa == sb.span());
			o.b(sa == sb.get_data());
			o.b(sa != sb.get_data());
			o.b(sa < sb.get_data());
			o.b(NoCaseComparator()(sa, sb));
		}
	}
	o.emit("compare");
}

static void case_compare_cstr() {
	Out o(U);
	for (const std::vector<char32_t> &a : POOL) {
		for (int k = 0; k < NCPOOL; k++) {
			const char *c = CPOOL[k];
			String sa = mk(a);
			o.b(sa == c);
			o.b(sa != c);
			o.b(c == sa);
			o.b(c != sa);
			o.b(sa < c);
		}
	}
	o.emit("compare_cstr");
}

static void case_cstr() {
	Out o(U);
	for (int k = 0; k < NCPOOL; k++) {
		String s(CPOOL[k]);
		put_str(o, s);
		String t = mk(POOL[k % POOL.size()]);
		t = CPOOL[k];
		put_str(o, t);
	}
	String n((const char *)nullptr);
	put_str(o, n);
	String m("abc");
	m = (const char *)nullptr;
	put_str(o, m);
	o.emit("cstr");
}

static void case_concat() {
	Out o(U);
	for (const std::vector<char32_t> &a : POOL) {
		for (const std::vector<char32_t> &b : POOL) {
			String sa = mk(a);
			String sb = mk(b);
			String r1 = sa + sb;
			put_str(o, r1);
			String r2 = sa;
			r2 += sb;
			put_str(o, r2);
			o.b(r2.ptr() == sb.ptr());
			put_str(o, sa);
		}
	}
	for (const std::vector<char32_t> &a : POOL) {
		for (int k = 0; k < NCPOOL; k++) {
			const char *c = CPOOL[k];
			String sa = mk(a);
			put_str(o, sa + c);
			put_str(o, c + sa);
			String r = sa;
			r += c;
			put_str(o, r);
		}
		String sa = mk(a);
		put_str(o, sa + (const char *)nullptr);
		put_str(o, (const char *)nullptr + sa);
		String r = sa;
		r += (const char *)nullptr;
		put_str(o, r);
	}
	o.emit("concat");
}

static void case_hash() {
	Out o(U);
	for (int k = 0; k < NCPOOL; k++) {
		o.u(String::hash(CPOOL[k]));
		o.u(CharString(CPOOL[k]).hash());
	}
	for (const std::vector<uint8_t> &b : BYTES) {
		o.u(String::hash((const char *)b.data(), (int)b.size()));
	}
	for (const std::vector<uint32_t> &w : WIDE) {
		const std::vector<wchar_t> ww = as_wchar(w);
		const std::vector<char32_t> w32 = as_char32(w);
		o.u(String::hash(ww.data()));
		o.u(String::hash(ww.data(), (int)ww.size()));
		o.u(String::hash(w32.data()));
		o.u(String::hash(w32.data(), (int)w32.size()));
	}
	o.emit("hash");
}

static void case_c_strings() {
	Out o(U);
	for (const std::vector<char16_t> &a : C16) {
		o.u(strlen(a.data()));
		for (size_t clip = 0; clip < 6; clip++) {
			o.u(strnlen(a.data(), clip));
		}
	}
	for (const std::vector<uint32_t> &w : WIDE) {
		const std::vector<wchar_t> ww = as_wchar(w);
		const std::vector<char32_t> w32 = as_char32(w);
		o.u(strlen(w32.data()));
		o.u(strlen(ww.data()));
		for (size_t clip = 0; clip < 6; clip++) {
			o.u(strnlen(w32.data(), clip));
			o.u(strnlen(ww.data(), clip));
		}
	}
	for (int i = 0; i < NCPOOL; i++) {
		for (int j = 0; j < NCPOOL; j++) {
			o.i(str_compare(CPOOL[i], CPOOL[j]));
		}
	}
	for (const std::vector<uint32_t> &w : WIDE) {
		const std::vector<char32_t> wv = as_char32(w);
		const char32_t *w32 = wv.data();
		for (int k = 0; k < NCPOOL; k++) {
			o.i(str_compare(w32, CPOOL[k]));
			o.i(str_compare(CPOOL[k], w32));
		}
		for (const std::vector<char16_t> &a : C16) {
			o.i(str_compare(a.data(), w32));
			o.i(str_compare(w32, a.data()));
		}
		for (const std::vector<uint32_t> &v : WIDE) {
			o.i(str_compare(w32, as_char32(v).data()));
		}
	}
	for (const std::vector<char16_t> &a : C16) {
		for (const std::vector<char16_t> &b : C16) {
			o.i(str_compare(a.data(), b.data()));
		}
		for (int k = 0; k < NCPOOL; k++) {
			o.i(str_compare(a.data(), CPOOL[k]));
		}
	}
	o.emit("c_strings");
}

static void case_charstring() {
	Out o(U);
	for (int k = 0; k < NCPOOL; k++) {
		CharString cs(CPOOL[k]);
		const CharString &c = cs;
		o.i(c.size());
		o.i(c.length());
		o.b(c.is_empty());
		o.u(c.hash());
		for (int i = 0; i <= c.size(); i++) {
			o.i(c[i]);
		}
		o.i(c.get_data()[0]);
		o.u(c.span().size());
		CharString t = cs;
		t += 'x';
		t += '\xe9';
		t += '\0';
		put_cs(o, t);
		put_cs(o, cs);
		o.u(t.hash());
	}
	for (int i = 0; i < NCPOOL; i++) {
		for (int j = 0; j < NCPOOL; j++) {
			CharString a(CPOOL[i]);
			CharString b(CPOOL[j]);
			o.b(a == b);
			o.b(a != b);
			o.b(a < b);
		}
	}
	CharString n((const char *)nullptr);
	put_cs(o, n);
	CharString m("abc");
	m = (const char *)nullptr;
	put_cs(o, m);
	CharString e;
	e = "xyz";
	put_cs(o, e);
	// A string that starts with a NUL character, against the empty string.
	CharString z;
	z += '\0';
	CharString empty;
	put_cs(o, z);
	o.b(z < empty);
	o.b(empty < z);
	o.b(z == empty);
	for (const std::vector<char16_t> &a : C16) {
		Char16String s(a.data());
		put_cs(o, s);
		const Char16String &c = s;
		o.i(c[c.size()]);
		Char16String t = s;
		t += (char16_t)0x263a;
		put_cs(o, t);
		for (const std::vector<char16_t> &b : C16) {
			Char16String u(b.data());
			o.b(s == u);
			o.b(s != u);
			o.b(s < u);
		}
	}
	o.emit("charstring");
}

static void case_access() {
	Out o(U);
	for (const std::vector<char32_t> &cp : POOL) {
		String s = mk(cp);
		for (int i = 0; i < s.length(); i++) {
			String t = s;
			t.remove_at(i);
			put_str(o, t);
			put_str(o, s);
		}
		String t = s;
		if (t.length() > 0) {
			t.set(0, U'Z');
			o.u(t.get(0));
		}
		put_str(o, t);
		put_str(o, s);
		t.clear();
		put_str(o, t);
	}
	String r;
	o.i(r.resize_uninitialized(4));
	r.set(0, 'a');
	r.set(1, 'b');
	r.set(2, 'c');
	r.set(3, 0);
	put_str(o, r);
	o.i(r.resize_uninitialized(2));
	r.set(1, 0);
	put_str(o, r);
	o.i(r.resize_uninitialized(0));
	put_str(o, r);
	o.emit("access");
}

static void case_proxy() {
	Out o(U);
	String a = "Kugar Sane";
	a[0] = 'S';
	a[6] = 'C';
	put_str(o, a);
	o.u(a[1]);
	String b = a;
	b[0] = a[6];
	put_str(o, a);
	put_str(o, b);
	o.u(b[b.size()]);
	o.i(&b[3] - b.ptr());
	CharProxy<char32_t> p = b[2];
	CharProxy<char32_t> q = p;
	q = U'Q';
	o.u(p);
	p = q;
	o.u(q);
	put_str(o, b);
	String e;
	o.u(e[0]);
	CharString cs("abc");
	cs[1] = 'X';
	CharString cs2 = cs;
	cs2[0] = cs[2];
	put_cs(o, cs);
	put_cs(o, cs2);
	o.i(cs[cs.size()]);
	o.i(&cs[2] - cs.ptr());
	o.emit("proxy");
}

static Val error_messages() {
	calls.clear();
	error_count = 0;
	String s("abc");
	std::vector<Val> r;
	r.push_back(enc_uint(s.unicode_at(-1)));
	r.push_back(enc_uint(s.unicode_at(3)));
	String e;
	r.push_back(enc_uint(e.unicode_at(0)));
	s.remove_at(5);
	s.set(-1, 'x');
	r.push_back(enc_int(s.resize_uninitialized(-1)));
	CharString cs("abc");
	cs.set(4, 'x');
	r.push_back(enc_int(cs.resize_uninitialized(-2)));
	r.push_back(take_calls());
	return enc_list(r);
}

// --- step (c): search --------------------------------------------------------------------

// Strings to search in and to search for (code points).
static const std::vector<std::vector<char32_t>> SPOOL = {
	{},
	{ 0x61 },
	{ 0x41 },
	{ 0x61, 0x62 },
	{ 0x61, 0x42 },
	{ 0x62, 0x61 },
	{ 0x61, 0x62, 0x61, 0x62 },
	{ 0x61, 0x62, 0x61, 0x62, 0x61, 0x62 },
	{ 0x61, 0x62, 0x63, 0x61, 0x62, 0x63 },
	{ 0x61, 0x61, 0x61 },
	{ 0x41, 0x61, 0x41 },
	{ 0x68, 0x65, 0x6c, 0x6c, 0x6f, 0x20, 0x77, 0x6f, 0x72, 0x6c, 0x64 },
	{ 0x48, 0x65, 0x6c, 0x6c, 0x6f, 0x20, 0x57, 0x6f, 0x72, 0x6c, 0x64 },
	{ 0x6c, 0x6f },
	{ 0x68, 0xe9, 0x6c, 0x6c, 0x6f },
	{ 0x48, 0xc9, 0x4c, 0x4c, 0x4f },
	{ 0xe9 },
	{ 0x436 },
	{ 0x416 },
	{ 0x61, 0, 0x62 },
	{ 0, 0x62 },
	{ 0x1f600, 0x61, 0x1f600 },
	{ 0x78, 0x2e, 0x79 },
	{ 0x22, 0x61, 0x22 },
	{ 0x27, 0x27 },
	{ 0x22 },
};

// Latin-1 C strings to search for.
static const char *const SCPOOL[] = { "", "a", "A", "b", "ab", "AB", "ba", "aba", "l", "lo", "LO", "o w", "\xe9", "\xe9l", "\xc9", "xyz", "\"" };
static const int NSCPOOL = sizeof(SCPOOL) / sizeof(SCPOOL[0]);

static const int FROMS[] = { INT32_MIN, -100, -6, -3, -2, -1, 0, 1, 2, 3, 5, 6, 100, INT32_MAX };

static const char32_t SCHARS[] = { 0x61, 0x41, 0x62, 0x6c, 0xe9, 0x416, 0x1f600, 0, 0xffffffe9 };

// Wildcard patterns.
static const std::vector<std::vector<char32_t>> PATTERNS = {
	{},
	{ 0x2a },
	{ 0x3f },
	{ 0x61, 0x2a },
	{ 0x2a, 0x62 },
	{ 0x61, 0x3f, 0x62 },
	{ 0x2a, 0x2e, 0x2a },
	{ 0x68, 0x2a, 0x64 },
	{ 0x48, 0x2a, 0x44 },
	{ 0x3f, 0x65, 0x6c, 0x6c, 0x6f, 0x2a },
	{ 0x2a, 0x2a, 0x61 },
	{ 0x78, 0x3f, 0x79 },
	{ 0x61, 0x62, 0x61, 0x62 },
	{ 0x2a, 0xc9, 0x2a },
};

static void case_search() {
	Out o(U);
	for (const std::vector<char32_t> &a : SPOOL) {
		String sa = mk(a);
		for (const std::vector<char32_t> &b : SPOOL) {
			String sb = mk(b);
			for (int from : FROMS) {
				o.i(sa.find(sb, from));
				o.i(sa.findn(sb, from));
				o.i(sa.rfind(sb, from));
				o.i(sa.rfindn(sb, from));
			}
		}
		for (int k = 0; k < NSCPOOL; k++) {
			for (int from : FROMS) {
				o.i(sa.find(SCPOOL[k], from));
				o.i(sa.findn(SCPOOL[k], from));
				o.i(sa.rfind(SCPOOL[k], from));
				o.i(sa.rfindn(SCPOOL[k], from));
			}
		}
		for (char32_t c : SCHARS) {
			for (int from : FROMS) {
				o.i(sa.find_char(c, from));
				o.i(sa.rfind_char(c, from));
			}
		}
	}
	o.emit("search");
}

static void case_predicates() {
	Out o(U);
	for (const std::vector<char32_t> &a : SPOOL) {
		String sa = mk(a);
		for (const std::vector<char32_t> &b : SPOOL) {
			String sb = mk(b);
			o.b(sa.begins_with(sb));
			o.b(sa.ends_with(sb));
			o.b(sa.is_enclosed_in(sb));
			o.b(sa.is_subsequence_of(sb));
			o.b(sa.is_subsequence_ofn(sb));
			o.b(sa.contains(sb));
			o.b(sa.containsn(sb));
			o.f(sa.similarity(sb));
		}
		for (int k = 0; k < NSCPOOL; k++) {
			o.b(sa.begins_with(SCPOOL[k]));
			o.b(sa.ends_with(SCPOOL[k]));
			o.b(sa.contains(SCPOOL[k]));
			o.b(sa.containsn(SCPOOL[k]));
		}
		o.b(sa.begins_with((const char *)nullptr));
		o.b(sa.ends_with((const char *)nullptr));
		for (char32_t c : SCHARS) {
			o.b(sa.contains_char(c));
		}
		o.b(sa.is_quoted());
		o.b(sa.is_lowercase());
		for (const std::vector<char32_t> &p : PATTERNS) {
			String sp = mk(p);
			o.b(sa.match(sp));
			o.b(sa.matchn(sp));
		}
		Vector<String> bg = sa.bigrams();
		o.i(bg.size());
		for (int i = 0; i < bg.size(); i++) {
			put_str(o, bg[i]);
		}
	}
	for (const std::vector<char32_t> &p : POOL) {
		String sp = mk(p);
		o.b(sp.is_lowercase());
	}
	o.emit("predicates");
}

static const int BOUNDS[] = { INT32_MIN, -1, 0, 1, 2, 3, 4, 6, 11, 100, INT32_MAX };

static void case_count() {
	Out o(U);
	for (const std::vector<char32_t> &a : SPOOL) {
		String sa = mk(a);
		for (int from : BOUNDS) {
			for (int to : BOUNDS) {
				for (const std::vector<char32_t> &b : SPOOL) {
					String sb = mk(b);
					o.i(sa.count(sb, from, to));
					o.i(sa.countn(sb, from, to));
				}
				for (int k = 0; k < NSCPOOL; k++) {
					o.i(sa.count(SCPOOL[k], from, to));
					o.i(sa.countn(SCPOOL[k], from, to));
				}
			}
		}
	}
	o.emit("count");
}

static void case_substr() {
	Out o(U);
	for (const std::vector<char32_t> &a : SPOOL) {
		String sa = mk(a);
		for (int from : FROMS) {
			for (int chars : FROMS) {
				// `p_from + p_chars` past INT_MAX reads past the buffer (ADR-0024: the Rust
				// test asserts its panic).
				if (from > 0 && from < sa.length() && chars > INT32_MAX - from) {
					continue;
				}
				String r = sa.substr(from, chars);
				put_str(o, r);
				o.b(r.ptr() == sa.ptr());
			}
		}
	}
	o.emit("substr");
}

static void case_findmk() {
	Out o(U);
	std::vector<Vector<String>> key_sets;
	key_sets.push_back(Vector<String>());
	for (size_t i = 0; i < SPOOL.size(); i++) {
		Vector<String> keys;
		keys.push_back(mk(SPOOL[i]));
		keys.push_back(mk(SPOOL[(i * 7 + 3) % SPOOL.size()]));
		keys.push_back(mk(SPOOL[(i * 5 + 1) % SPOOL.size()]));
		key_sets.push_back(keys);
	}
	for (const std::vector<char32_t> &a : SPOOL) {
		String sa = mk(a);
		for (const Vector<String> &keys : key_sets) {
			for (int from : FROMS) {
				int key = -7;
				o.i(sa.findmk(keys, from, &key));
				o.i(key);
				o.i(sa.findmk(keys, from));
			}
		}
	}
	o.emit("findmk");
}

// --- step (c): edition -------------------------------------------------------------------

// Replacement strings (code points) and C strings.
static const std::vector<std::vector<char32_t>> WITH = { {}, { 0x78 }, { 0x58, 0x59, 0x5a }, { 0xe9, 0x1f600 } };
static const char *const WITH_C[] = { "", "x", "XYZ", "\xe9" };
static const char32_t WITH_CHARS[] = { 0x78, 0xe9, 0x1f600, 0 };
static const int REPEATS[] = { INT32_MIN, -1, 0, 1, 2, 3, 5, 7 };
static const int PADS[] = { INT32_MIN + 1000, -1, 0, 3, 5, 8, 12, 20 };

// Multi-line and whitespace strings (indent, dedent, strip_edges).
static const std::vector<std::vector<char32_t>> LINES = {
	{},
	{ 0x0a },
	{ 0x61, 0x0a, 0x62 },
	{ 0x20, 0x20, 0x61, 0x0a, 0x20, 0x20, 0x62 },
	{ 0x20, 0x20, 0x61, 0x0a, 0x20, 0x20, 0x20, 0x20, 0x62, 0x0a, 0x20, 0x20, 0x63 },
	{ 0x09, 0x61, 0x0a, 0x09, 0x62, 0x0a },
	{ 0x20, 0x20, 0x61, 0x0a, 0x0a, 0x20, 0x20, 0x62 },
	{ 0x0a, 0x20, 0x20, 0x78, 0x0a },
	{ 0x20, 0x20, 0x61, 0x0a, 0x20, 0x62 },
	{ 0x20, 0x0a, 0x20, 0x20, 0x61 },
	{ 0x20, 0x61, 0x20 },
	{ 0x09, 0x0a, 0x61, 0x20, 0x62, 0x0d, 0x0a },
	{ 0x20, 0x20, 0x20 },
	{ 0x01, 0x61, 0x1f },
	{ 0x20, 0x7f, 0x20 },
	{ 0x20, 0xa0, 0x61, 0x3000 },
};
static const std::vector<std::vector<char32_t>> PREFIXES = { {}, { 0x09 }, { 0x3e, 0x20 }, { 0x1f600 } };

static void put_edit_common(Out &o, const String &sa) {
	for (int at : FROMS) {
		put_str(o, sa.insert(at, mk(WITH[2])));
	}
	put_str(o, sa.insert(1, String()));
	for (char32_t c : SCHARS) {
		put_str(o, sa.remove_char(c));
	}
	for (const std::vector<char32_t> &b : SPOOL) {
		put_str(o, sa.remove_chars(mk(b)));
		put_str(o, sa.lstrip(mk(b)));
		put_str(o, sa.rstrip(mk(b)));
		put_str(o, sa.trim_prefix(mk(b)));
		put_str(o, sa.trim_suffix(mk(b)));
		for (const std::vector<char32_t> &w : WITH) {
			put_str(o, sa.replace_first(mk(b), mk(w)));
		}
		for (char32_t w : WITH_CHARS) {
			put_str(o, sa.replace_chars(mk(b), w));
		}
	}
	for (int k = 0; k < NSCPOOL; k++) {
		put_str(o, sa.remove_chars(SCPOOL[k]));
		put_str(o, sa.trim_prefix(SCPOOL[k]));
		put_str(o, sa.trim_suffix(SCPOOL[k]));
		for (const char *w : WITH_C) {
			put_str(o, sa.replace_first(SCPOOL[k], w));
		}
		for (char32_t w : WITH_CHARS) {
			put_str(o, sa.replace_chars(SCPOOL[k], w));
		}
	}
	put_str(o, sa.trim_prefix((const char *)nullptr));
	put_str(o, sa.trim_suffix((const char *)nullptr));
	for (char32_t k : SCHARS) {
		for (char32_t w : WITH_CHARS) {
			put_str(o, sa.replace_char(k, w));
		}
	}
	for (int n : REPEATS) {
		put_str(o, sa.repeat(n));
	}
	put_str(o, sa.reverse());
	for (int n : FROMS) {
		put_str(o, sa.left(n));
		put_str(o, sa.right(n));
	}
	for (int n : PADS) {
		for (const std::vector<char32_t> &w : WITH) {
			put_str(o, sa.lpad(n, mk(w)));
			put_str(o, sa.rpad(n, mk(w)));
		}
	}
	for (const std::vector<char32_t> &q : WITH) {
		put_str(o, sa.quote(mk(q)));
	}
	put_str(o, sa.quote());
	put_str(o, sa.unquote());
	for (int l = 0; l < 2; l++) {
		for (int r = 0; r < 2; r++) {
			put_str(o, sa.strip_edges(l, r));
		}
	}
	for (const std::vector<char32_t> &p : PREFIXES) {
		put_str(o, sa.indent(mk(p)));
	}
	put_str(o, sa.dedent());
	o.i(error_count);
}

static void case_edit() {
	Out o(U);
	for (const std::vector<char32_t> &a : SPOOL) {
		put_edit_common(o, mk(a));
	}
	for (const std::vector<char32_t> &a : LINES) {
		put_edit_common(o, mk(a));
	}
	o.emit("edit");
	calls.clear();
}

static Val edit_errors() {
	calls.clear();
	error_count = 0;
	String s("abc");
	std::vector<Val> r;
	r.push_back(enc_string(s.replace_char('a', 0).utf8().get_data()));
	r.push_back(enc_string(s.replace_chars(String("ab"), 0).utf8().get_data()));
	r.push_back(enc_string(s.replace_chars("ab", 0).utf8().get_data()));
	r.push_back(enc_int(s.repeat(-1).size()));
	r.push_back(take_calls());
	return enc_list(r);
}

// --- step (c): replace (LocalVector) ------------------------------------------------------

static void case_replace() {
	Out o(U);
	for (int pool = 0; pool < 2; pool++) {
		for (const std::vector<char32_t> &a : pool ? LINES : SPOOL) {
			String sa = mk(a);
			for (const std::vector<char32_t> &b : SPOOL) {
				for (const std::vector<char32_t> &w : WITH) {
					put_str(o, sa.replace(mk(b), mk(w)));
					put_str(o, sa.replacen(mk(b), mk(w)));
				}
			}
			for (int k = 0; k < NSCPOOL; k++) {
				for (const char *w : WITH_C) {
					put_str(o, sa.replace(SCPOOL[k], w));
					put_str(o, sa.replacen(SCPOOL[k], w));
				}
				put_str(o, sa.replace(SCPOOL[k], (const char *)nullptr));
				put_str(o, sa.replacen(SCPOOL[k], (const char *)nullptr));
			}
		}
	}
	o.emit("replace");
}

// --- step (c): slices --------------------------------------------------------------------

// Strings to split (code points).
static const std::vector<std::vector<char32_t>> SLPOOL = {
	{},
	{ 0x61 },
	{ 0x61, 0x62, 0x63 },
	{ 0x61, 0x2c, 0x62, 0x2c, 0x2c, 0x63 },
	{ 0x2c, 0x61, 0x2c },
	{ 0x2c, 0x2c },
	{ 0x61, 0x2c, 0x20, 0x62, 0x2c, 0x20, 0x63 },
	{ 0x20, 0x61, 0x20, 0x20, 0x62, 0x20 },
	{ 0x61, 0x20, 0x62, 0x09, 0x63, 0x0a, 0x64 },
	{ 0x09, 0x0a, 0x20 },
	{ 0x61, 0, 0x2c, 0x62 },
	{ 0xe9, 0x2c, 0x436, 0x2c, 0x1f600 },
	{ 0x61, 0x62, 0x61, 0x62 },
};
static const std::vector<std::vector<char32_t>> SPLITTERS = { {}, { 0x2c }, { 0x2c, 0x20 }, { 0x61 }, { 0x61, 0x62 }, { 0x62 }, { 0x20 }, { 0x2c, 0x2c }, { 0xe9 }, { 0 } };
static const char *const SPLITTERS_C[] = { "", ",", ", ", "a", "ab", " ", "\xe9" };
static const int MAXSPLITS[] = { INT32_MIN, -1, 0, 1, 2, 5 };
static const char32_t SLICE_CHARS[] = { 0x2c, 0x20, 0x61, 0 };

static void put_vec(Out &o, const Vector<String> &p_v) {
	o.i(p_v.size());
	for (int i = 0; i < p_v.size(); i++) {
		put_str(o, p_v[i]);
	}
}

static void case_slices() {
	Out o(U);
	for (const std::vector<char32_t> &a : SLPOOL) {
		String sa = mk(a);
		for (const std::vector<char32_t> &sp : SPLITTERS) {
			String ss = mk(sp);
			o.i(sa.get_slice_count(ss));
			for (int i = -1; i < 7; i++) {
				put_str(o, sa.get_slice(ss, i));
			}
			for (int allow = 0; allow < 2; allow++) {
				for (int m : MAXSPLITS) {
					put_vec(o, sa.split(ss, allow, m));
					put_vec(o, sa.rsplit(ss, allow, m));
				}
			}
		}
		for (const char *sp : SPLITTERS_C) {
			o.i(sa.get_slice_count(sp));
			for (int i = -1; i < 7; i++) {
				put_str(o, sa.get_slice(sp, i));
			}
			for (int allow = 0; allow < 2; allow++) {
				for (int m : MAXSPLITS) {
					put_vec(o, sa.split(sp, allow, m));
					put_vec(o, sa.rsplit(sp, allow, m));
				}
			}
		}
		o.i(sa.get_slice_count((const char *)nullptr));
		put_str(o, sa.get_slice((const char *)nullptr, 0));
		for (char32_t c : SLICE_CHARS) {
			for (int i = -1; i < 5; i++) {
				put_str(o, sa.get_slicec(c, i));
			}
		}
		for (int m : MAXSPLITS) {
			put_vec(o, sa.split_spaces(m));
		}
		for (const std::vector<char32_t> &sep : WITH) {
			String ssep = mk(sep);
			Vector<String> parts;
			put_str(o, ssep.join(parts));
			parts.push_back(sa);
			put_str(o, ssep.join(parts));
			parts.push_back(String("x"));
			put_str(o, ssep.join(parts));
			parts.push_back(String());
			parts.push_back(sa);
			put_str(o, ssep.join(parts));
		}
	}
	o.emit("slices");
}

// --- step (d): numbers -------------------------------------------------------------------

static const int DECIMALS[] = { -100, -1, 0, 1, 2, 3, 5, 9, 10, 14, 15, 20, 31, 32, 33, 100 };
static const int BASES[] = { -1, 0, 1, 2, 3, 8, 10, 16, 36, 37 };

// The doubles of the number cases: the shared pool, a few more, random bit patterns and random
// decimal-looking values (the Rust test draws the same ones).
static std::vector<double> number_doubles() {
	std::vector<double> ds = pool_d();
	for (double d : { 9223372036854775808.0, -9223372036854775808.0, 9223372036854774784.0, 9007199254740993.0, 1e22, 1e23,
				 0.3, 2.675, 1e308, -1.7976931348623157e308, 123456789012345678.0, 0.000001234, 1e15 + 0.3, 1e-300, 99.99999999999999 }) {
		ds.push_back(d);
	}
	// Just below and above the powers of ten (log10 close to an integer).
	for (int k = -5; k <= 22; k++) {
		const double p10 = std::pow(10.0, k);
		ds.push_back(std::nextafter(p10, 0.0));
		ds.push_back(std::nextafter(p10, INFINITY));
	}
	Rng r(4242);
	for (int i = 0; i < 300; i++) {
		ds.push_back(dbits(r.next()));
	}
	std::vector<double> pd = pool_d();
	for (int i = 0; i < 300; i++) {
		ds.push_back(rnd_real(r, pd));
	}
	return ds;
}

static std::vector<float> number_floats() {
	std::vector<float> fs = pool_f();
	for (float f : { 9223372036854775808.0f, -9223372036854775808.0f, 16777216.0f, 0.1f, 1e10f, 123.456f }) {
		fs.push_back(f);
	}
	// Just below and above the powers of ten (log10f close to an integer).
	for (int k = -3; k <= 12; k++) {
		const float p10 = (float)std::pow(10.0, k);
		fs.push_back(std::nextafter(p10, 0.0f));
		fs.push_back(std::nextafter(p10, INFINITY));
	}
	Rng r(4343);
	for (int i = 0; i < 200; i++) {
		fs.push_back(fbits((uint32_t)r.next()));
	}
	return fs;
}

static std::vector<int64_t> number_ints() {
	std::vector<int64_t> v(I64.begin(), I64.end());
	for (int64_t x : { (int64_t)10, (int64_t)99, (int64_t)100, (int64_t)-10, (int64_t)255, (int64_t)-255, (int64_t)1000000007, (int64_t)-999999999999999999 }) {
		v.push_back(x);
	}
	return v;
}

static void case_numbers() {
	Out o(U);
	for (double d : number_doubles()) {
		for (int dec : DECIMALS) {
			put_str(o, String::num(d, dec));
		}
		put_str(o, String::num_real(d, true));
		put_str(o, String::num_real(d, false));
		put_str(o, rtos(d));
	}
	for (float f : number_floats()) {
		put_str(o, String::num_real(f, true));
		put_str(o, String::num_real(f, false));
	}
	for (int64_t v : number_ints()) {
		for (int base : BASES) {
			for (int cap = 0; cap < 2; cap++) {
				put_str(o, String::num_int64(v, base, cap));
				put_str(o, String::num_uint64((uint64_t)v, base, cap));
			}
		}
		put_str(o, itos(v));
		put_str(o, uitos((uint64_t)v));
		o.u(String::num_characters(v));
	}
	o.emit("numbers");
	calls.clear();
}

// Latin-1 strings to parse. No exponent here makes built_in_strtod reach INT_MIN (its C++
// loop then never ends): see the Rust test of that case (ADR-0024).
static const char *const PARSE[] = { "", "0", "1", "-1", "+1", "--5", "-+5", "+-5", "007", "123abc", "abc123", "1a2b3c",
	"12.5", "-12.5", ".5", "5.", "-.5", "1e5", "1E5", "1e-5", "1e+5", "-1.5e-3", "1e", "1e+", "e5", " 42", "\t\n 3.25",
	"  -7", "1.2.3", "0x1F", "0b101", "9223372036854775807", "9223372036854775808", "-9223372036854775808",
	"-9223372036854775809", "99999999999999999999", "-99999999999999999999", "123456789012345678901234567890",
	"0.000000000000000000000000000001", "1e308", "1e309", "1e-324", "1e-400", "1e500", "1e600", "4.9e-324",
	"2.2250738585072014e-308", "1.7976931348623157e308", "1e2147483647", "1e-2147483647", "1e4294967296",
	"1e4294967306", "3.14159265358979323846264338327950288", "12345678901234567890.5", "1-2", "-0", "+.e1", ".", "-",
	"+", "1 2", "\xb2", "\xe9", "12,5", "1;2 4", "1.2;2.3 4.5", " -2.0        5", ",,1,,", "10.10", "-3.5", "abc.de",
	"+12.", "0012.34000", "123456789012345678", "0.123456789012345678", "999999999999999999", "1e511", "1e-511", "1e512",
	"1e+-5", "1e--5", "1e-+5", "1e+5e", "12.50", "0.1234567890123456789e3" };
static const int NPARSE = sizeof(PARSE) / sizeof(PARSE[0]);
static const int PADS_D[] = { -5, -1, 0, 1, 2, 3, 5, 10 };

static void case_parse() {
	Out o(U);
	for (int k = 0; k < NPARSE; k++) {
		const char *c = PARSE[k];
		const int len = (int)strlen(c);
		for (int l : { -1, 0, 2, len }) {
			if (l <= len) {
				o.i(String::to_int(c, l));
			}
		}
		o.d(String::to_float(c));
		String s(c);
		const char32_t *end = nullptr;
		o.d(String::to_float(s.get_data(), &end));
		o.i(end - s.get_data());
		o.d(String::to_float(s.get_data()));
		std::vector<wchar_t> w;
		for (int i = 0; i <= len; i++) {
			w.push_back((wchar_t)(uint8_t)c[i]);
		}
		const wchar_t *wend = nullptr;
		o.d(String::to_float(w.data(), &wend));
		o.i(wend - w.data());
		o.d(s.to_float());
		o.b(s.is_numeric());
		o.b(s.is_valid_int());
		o.b(s.is_valid_hex_number(false));
		o.b(s.is_valid_hex_number(true));
		o.b(s.is_valid_float());
		for (int d : PADS_D) {
			put_str(o, s.pad_decimals(d));
			put_str(o, s.pad_zeros(d));
		}
		for (const char *sp : { ",", ";", " ", "" }) {
			for (int allow = 0; allow < 2; allow++) {
				Vector<double> fl = s.split_floats(String(sp), allow);
				o.i(fl.size());
				for (int i = 0; i < fl.size(); i++) {
					o.d(fl[i]);
				}
			}
		}
		Vector<String> keys;
		keys.push_back(";");
		keys.push_back(" ");
		for (int allow = 0; allow < 2; allow++) {
			Vector<float> fl = s.split_floats_mk(keys, allow);
			o.i(fl.size());
			for (int i = 0; i < fl.size(); i++) {
				o.f(fl[i]);
			}
		}
	}
	const uint8_t bytes[16] = { 0x00, 0x01, 0x10, 0x7f, 0x80, 0xab, 0xcd, 0xef, 0xff, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde };
	for (int n : { 0, 1, 3, 16 }) {
		put_str(o, String::hex_encode_buffer(bytes, n));
	}
	put_str(o, String::md5(bytes));
	o.emit("parse");
	calls.clear();
}

static void case_scientific() {
	Out o(U);
	std::vector<double> ds = number_doubles();
	Rng r(4444);
	for (int i = 0; i < 3000; i++) {
		ds.push_back(dbits(r.next()));
	}
	for (double d : ds) {
		put_str(o, String::num_scientific(d));
		put_str(o, rtoss(d));
	}
	std::vector<float> fs = number_floats();
	for (int i = 0; i < 3000; i++) {
		fs.push_back(fbits((uint32_t)r.next()));
	}
	for (float f : fs) {
		put_str(o, String::num_scientific(f));
	}
	o.emit("scientific");
}

static Val number_errors() {
	calls.clear();
	error_count = 0;
	std::vector<Val> r;
	r.push_back(enc_int(String::num_int64(5, 1).size()));
	r.push_back(enc_int(String::num_int64(5, 37).size()));
	r.push_back(enc_int(String::num_uint64(5, 0).size()));
	r.push_back(enc_int(String::to_int("9223372036854775808")));
	r.push_back(enc_int(String::to_int("-9223372036854775809")));
	r.push_back(enc_int(String::to_int("x123456789012345678901-")));
	r.push_back(enc_float(String::to_float("1e600")));
	r.push_back(take_calls());
	return enc_list(r);
}

// --- step (e): case ----------------------------------------------------------------------

// Strings for the case conversions (no NUL inside: after one, to_lower / to_upper leave the
// rest of the buffer uninitialized, ADR-0025).
static const char32_t *const CASES[] = { U"", U" ", U"_", U"-", U"a", U"A", U"HelloWorld", U"helloWorld",
	U"hello_world", U"HELLO_WORLD", U"Hello World", U"hello-world", U"  leading and trailing  ", U"HTTPServer",
	U"Mixed123Numbers45and6", U"2D3D", U"PascalCase", U"camelCase", U"snake_case_string", U"kebab-case-string",
	U"ÉtéÀÏ", U"straße", U"ΣΑΣ", U"ǅungla", U"İstanbul", U"ı", U"ŉ", U"ﬀ", U"😀Emoji😀", U"a1b2c3", U"ABC1def",
	U"abc_DEF-ghi jkl", U"__init__", U"--x--", U"\tTab\tSeparated", U"Node2D", U"AnimationPlayer3D", U"XMLHttpRequest",
	U"already lower", U"ALL CAPS", U"123", U"2aa", U"2Aa", U"aA", U"A2", U"a2", U"AAa", U"Ǆǅǆ", U"ꞫꞬ", U"𐐀𐐨",
	U" nbsp　ideographic", U"x̀y", U"словоСлово_слово слово", U"λέξηΛέξη_λέξη λέξη", U"բառԲառ_բառ բառ",
	U"АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ", U"абвгдеёжзийклмнопрстуфхцчшщъыьэюя", U"2db", U"HTML5 Html5 html5 html_5",
	U"Node2D Node2d NODE2D NODE_2D node_2d", U"Node2DPosition", U"Number2Digits", U"bytes2var", U"linear2db", U"vector3",
	U"sha256", U"PascalPascalCase", U"snake_snake_case", U"kebab-kebab-case", U"sha256sum", U"cat2dog", U"function(name)",
	U"snake_case_function(snake_case_arg)", U"snake_case_function( snake_case_arg )", U"kebab-case-function( kebab-case-arg )",
	U"kebab_case_function( kebab_case_arg )", U"RichTextLabel", U"get_property_list", U"get_camera_2d", U"_physics_process",
	U"Test TEST test" };

static void case_case() {
	Out o(U);
	for (const char32_t *c : CASES) {
		String s = String::utf32_unchecked(Span<char32_t>(c, strlen(c)));
		put_str(o, s.to_upper());
		put_str(o, s.to_lower());
		put_str(o, s.capitalize());
		put_str(o, s.to_camel_case());
		put_str(o, s.to_pascal_case());
		put_str(o, s.to_snake_case());
		put_str(o, s.to_kebab_case());
	}
	for (const std::vector<char32_t> &cp : SPOOL) {
		bool has_nul = false;
		for (char32_t c : cp) {
			has_nul = has_nul || c == 0;
		}
		if (has_nul) {
			continue;
		}
		String s = mk(cp);
		put_str(o, s.to_upper());
		put_str(o, s.to_lower());
		put_str(o, s.capitalize());
		put_str(o, s.to_snake_case());
	}
	for (char32_t c = 0; c < 0x2000; c++) {
		o.u(String::char_uppercase(c));
		o.u(String::char_lowercase(c));
	}
	for (char32_t c : { 0x10400u, 0x10428u, 0x1E900u, 0x1E922u, 0xD800u, 0x110000u, 0xFFFFFFFFu, 0x80000000u }) {
		o.u(String::char_uppercase(c));
		o.u(String::char_lowercase(c));
	}
	o.emit("case");
}

// Natural and file comparisons: every ordered pair of NATURAL and NATURAL_CP (strings holding
// a NUL or a value from 0x80000000 up), then all of them sorted by Vector::sort_custom with
// NaturalNoCaseComparator and FileNoCaseComparator.
static const char32_t *const NATURAL[] = { U"", U".", U"..", U"...", U".a", U".b", U".A", U"..a", U".1", U".10", U".2",
	U".img10.png", U"a.", U"a.b", U"a..b", U"_", U"__", U"_a", U"__a", U"_b", U"_A", U"_.", U"._", U"_1", U"_10", U"_2",
	U"_img2.png", U"a_b", U"a_", U"__init__", U"_-", U"-_", U"0", U"00", U"000", U"1", U"01", U"001", U"2", U"10", U"010",
	U"9", U"09", U"99", U"100", U"a", U"A", U"b", U"B", U"z", U"Z", U"[", U"`", U"~", U" ", U"!", U"/", U":", U"a b", U"ab",
	U"aB", U"Ab", U"a1", U"a01", U"a001", U"a2", U"a10", U"a1b", U"a01b", U"a1c", U"a10b", U"a9", U"a09", U"A1", U"a0",
	U"a00", U"a0b", U"1a", U"01a", U"1b", U"10a", U"1.5", U"1.05", U"1.10", U"x123y", U"x0123y", U"x124", U"x123", U"x1234",
	U"x12a3", U"x12b3", U"img1.png", U"img2.png", U"img10.png", U"img12.png", U"img3.png", U"Img2.png", U"IMG10.PNG",
	U"img02.png", U"file_1", U"file_01", U"file-1", U"file 1", U"File1", U"file1", U"file1_", U"file1.txt",
	U"18446744073709551616", U"18446744073709551615", U"99999999999999999999999", U"0000000000000000000001", U"4294967296",
	U"2147483648", U"é", U"É", U"e", U"E", U"ж", U"Ж", U"ß", U"ẞ", U"i", U"I", U"İ", U"ı", U"٣", U"a٣", U"a3", U"１", U"😀",
	U"😀1", U"😀01", U"ǅ", U"ǆ", U"Ǆ" };
static const std::vector<std::vector<char32_t>> NATURAL_CP = {
	{ 0x80000000 },
	{ 0xffffffff },
	{ 0x7fffffff },
	{ 0x110000 },
	{ 0xd800 },
	{ 0x61, 0, 0x62 },
	{ 0, 0x61 },
	{ 0x61, 0x80000000 },
	{ 0x61, 0x31, 0, 0x32 },
	{ 0x2e, 0, 0x2e },
	{ 0x5f, 0x80000000 },
	{ 0x5f, 0 },
	{ 0x2e, 0x2e, 0 },
};

static void case_natural() {
	Out o(U);
	Vector<String> all;
	for (const char32_t *c : NATURAL) {
		all.push_back(String::utf32_unchecked(Span<char32_t>(c, strlen(c))));
	}
	for (const std::vector<char32_t> &cp : NATURAL_CP) {
		all.push_back(mk(cp));
	}
	for (int i = 0; i < all.size(); i++) {
		for (int j = 0; j < all.size(); j++) {
			const String &a = all[i];
			const String &b = all[j];
			o.i(a.naturalcasecmp_to(b));
			o.i(a.naturalnocasecmp_to(b));
			o.i(a.filecasecmp_to(b));
			o.i(a.filenocasecmp_to(b));
			o.b(NaturalNoCaseComparator()(a, b));
			o.b(FileNoCaseComparator()(a, b));
		}
	}
	Vector<String> natural = all;
	natural.sort_custom<NaturalNoCaseComparator>();
	put_vec(o, natural);
	Vector<String> file = all;
	file.sort_custom<FileNoCaseComparator>();
	put_vec(o, file);
	o.emit("natural");
}

// Paths: every function of one path on PATHS (the inputs of the C++ test case "[String] Path
// functions" included), path_to / path_to_file / path_join on every ordered pair of DIRS, and
// path_join of PATHS with JOIN_FILES. has_extension with C strings of ASCII only (a byte from
// 0x80 up is sign-extended by operator==(const char *) on this build).
static const char32_t *const PATHS[] = { U"", U"/", U"\\", U"//", U"\\\\", U"///", U"a", U".", U"..", U"...", U"./", U"../",
	U"a/b", U"a/b/", U"a//b", U"a///b//", U"a/./b", U"a/../b", U"a/b/../../..", U"/a/../..", U"/../a", U"/./a/.",
	U"a\\b\\..\\c", U"res://", U"res://a/../b", U"res://../../texture.png", U"res://folder/../folder/../texture.png",
	U"res://folder/sub/../../texture.png", U"res://a//b", U"res:///a", U"user://a/b/c.png", U"res://a::b", U"res://a.tres::1",
	U"res:/a", U"res:a", U"http://example.com/a/b.html", U"ht-tp://x/y", U"1a://b", U"://x", U"é://x", U"a:b", U"C:/", U"C:\\",
	U"C:", U"C:/a/b", U"c:\\a\\b\\", U"C:/a:/b", U"a/C:/b", U"C:\\a/b", U"//server/share/dir/file.txt", U"\\\\server\\share\\file",
	U"\\\\server", U"//server", U"//server/", U"//server/share", U"\\\\server/share\\x", U"/a/b.c/d", U"/a/b.c/d.e.f",
	U"file.tar.gz", U".hidden", U"a/.hidden", U"noext", U"dir.d/noext", U"dir.d\\noext", U"trailing.", U"a.b\\c", U"x/y.Z",
	U"x.PNG", U"x.png", U"x.pNg", U"x.png/", U"é/ü.é", U"😀/😀.😀", U" a ", U"a b", U"a\tb", U"\ta", U"x:y", U"a?b", U"a*b",
	U"a\"b", U"a|b", U"a%b", U"a<b", U"a>b", U"test.tscn", U"test://.xscn", U"?tes*t.scn", U"  ", U"C:\\Godot\\project\\test.tscn",
	U"/Godot/project/test.xscn", U"../Godot/project/test.scn", U"Godot\\test.doc", U"C:\\test.", U"res://test", U"user://test",
	U"/.test", U"res://test.png", U"res://test.PNG", U"res://test.png/README", U"res://test.", U"a.tar.GZ" };
static const char32_t *const DIRS[] = { U"", U".", U"..", U"/", U"/a", U"/a/", U"/a/b", U"/a/b/c", U"/a/c", U"/x/y", U"//a",
	U"/a//b/", U"a", U"a/b", U"a/b/c", U"a/c", U"b", U"../a", U"./a", U"res://", U"res://a", U"res://a/b", U"res://a/b/",
	U"res://a/c", U"res://x/y/z", U"res://a/../b", U"user://", U"user://a", U"user://a/b", U"C:/", U"C:/a", U"C:/a/b",
	U"C:\\a\\c", U"D:/a", U"c:/a", U"//server/share", U"//server/share/a", U"http://x/a", U"/a/b/file.txt", U"res://a/file.png",
	U"res://b/c/file.png", U"user://file", U"C:/a/file.txt", U"file.txt", U"a\\b" };
static const char32_t *const JOIN_FILES[] = { U"", U"f", U"/f", U"f/", U"a/b.txt", U"\\f", U"..", U"é" };
static const char *const EXTS_C[] = { "png", "PNG", "", "gz", "tar.gz", "c", "tscn", "test", "z" };
static const char32_t *const EXTS[] = { U"png", U"PNG", U"", U"gz", U"tar.gz", U"c", U"tscn", U"test", U"z", U"é", U"😀" };

static String u32str(const char32_t *p_c) {
	return String::utf32_unchecked(Span<char32_t>(p_c, strlen(p_c)));
}

static void case_paths() {
	Out o(U);
	for (const char32_t *c : PATHS) {
		const String s = u32str(c);
		o.b(s.is_network_share_path());
		put_str(o, s.simplify_path());
		o.b(s.is_absolute_path());
		o.b(s.is_relative_path());
		o.b(s.is_resource_file());
		put_str(o, s.get_base_dir());
		put_str(o, s.get_file());
		put_str(o, s.get_extension());
		put_str(o, s.get_basename());
		o.b(s.is_valid_filename());
		put_str(o, s.validate_filename());
		for (const char *e : EXTS_C) {
			o.b(s.has_extension(e));
		}
		for (const char32_t *e : EXTS) {
			o.b(s.has_extension(u32str(e)));
		}
		for (const char32_t *f : JOIN_FILES) {
			put_str(o, s.path_join(u32str(f)));
		}
	}
	for (const char32_t *a : DIRS) {
		for (const char32_t *b : DIRS) {
			const String sa = u32str(a);
			const String sb = u32str(b);
			put_str(o, sa.path_to(sb));
			put_str(o, sa.path_to_file(sb));
			put_str(o, sa.path_join(sb));
		}
	}
	o.emit("paths");
}

// Escapes and identifiers: every function of the family on ESCAPES and ESCAPES_CP (NULs
// inside, values above 0x10ffff), the inputs of the C++ test cases included; lower_case and
// _humanize_digits (file-static) on ranges; get_invalid_node_name_characters, ETR / ETRN,
// sarray.
static const char32_t *const ESCAPES[] = { U"", U" ", U"a", U"A", U"_", U"1", U"!", U"~", U"=", U";", U"[", U"]", U"\"",
	U"'", U"\\", U"&", U"<", U">", U"?", U"\a", U"\b", U"\f", U"\n", U"\r", U"\t", U"\v", U"\\a", U"\\b", U"\\f", U"\\n",
	U"\\r", U"\\t", U"\\v", U"\\'", U"\\\"", U"\\\\", U"\\\\n", U"\\\\\\n", U"\\x", U"x\\", U"\\\\\\", U"\\1\a2\b\f3\n45\r6\t7\v8\'9\?0\"",
	U"&amp;", U"&lt;&gt;", U"&quot;&apos;", U"\"Test\" <test@test&'test'>", U"a=b", U"key;value", U"[section]", U"with space",
	U"tab\there", U"line\nbreak", U"é", U"😀", U"a😀", U"_a", U"a1", U"1a", U"_1", U"A_B_c9", U"a b", U"a-b", U"a.b", U"$x",
	U"Name with spaces", U"12345", U"Invalid characters:@*#&世界", U"Name with kana ゴドツ",
	U"Name with invalid characters :.@%removed!", U"ゴドツ", U"世界", U"ℕ", U"a·b", U"·a", U"٣a", U"a٣", U"ǅ", U"Ⅻ", U"a\u200db",
	U"\u200da", U"é1", U"1é", U"a:b", U"a@b", U"a/b", U"a%b", U"a\"b", U"...", U"%%", U"@" };
static const std::vector<std::vector<char32_t>> ESCAPES_CP = {
	{ 0x7f },
	{ 0x20, 0x21, 0x7e },
	{ 0x80 },
	{ 0x80000000 },
	{ 0xffffffff },
	{ 0x110000 },
	{ 0xd800 },
	{ 0x61, 0, 0x62 },
	{ 0x61, 0, 0x3d },
	{ 0x3d, 0, 0x61 },
	{ 0x2e, 0, 0x2e },
	{ 0x61, 0, 0x2e },
	{ 0, 0x2e },
	{ 0x5c, 0, 0x6e },
	{ 0x31, 0x80000000 },
};

static void put_bytes(Out &o, const Vector<uint8_t> &p_v) {
	o.i(p_v.size());
	for (int i = 0; i < p_v.size(); i++) {
		o.u(p_v[i]);
	}
}

static void escape_row(Out &o, const String &s) {
	put_str(o, s.c_escape());
	put_str(o, s.c_escape_multiline());
	put_str(o, s.c_unescape());
	put_str(o, s.c_escape().c_unescape());
	put_str(o, s.json_escape());
	put_str(o, s.xml_escape(false));
	put_str(o, s.xml_escape(true));
	const String pne = s.property_name_encode();
	put_str(o, pne);
	o.b(pne.ptr() == s.ptr());
	put_str(o, s.validate_ascii_identifier());
	put_str(o, s.validate_unicode_identifier());
	const String vnn = s.validate_node_name();
	put_str(o, vnn);
	o.b(vnn.ptr() == s.ptr());
	o.b(s.is_valid_ascii_identifier());
	o.b(s.is_valid_unicode_identifier());
	o.b(s.is_valid_identifier());
	put_bytes(o, s.to_utf32_buffer());
	put_str(o, ETR(s, s));
	for (int n : { -1, 0, 1, 2 }) {
		put_str(o, ETRN(s, String("plural"), n, String("context")));
	}
}

static void case_escapes() {
	Out o(U);
	for (const char32_t *c : ESCAPES) {
		escape_row(o, u32str(c));
	}
	for (const std::vector<char32_t> &cp : ESCAPES_CP) {
		escape_row(o, mk(cp));
	}
	for (char32_t c = 0; c < 0x200; c++) {
		o.u(lower_case(c));
	}
	for (char32_t c : { 0x10400u, 0xD800u, 0x110000u, 0x7FFFFFFFu, 0x80000000u, 0xFFFFFFFFu }) {
		o.u(lower_case(c));
	}
	for (int n : { INT32_MIN, -1, 0, 1, 99, 100, 101, 1023, 1024, 1025, INT32_MAX }) {
		o.i(_humanize_digits(n));
	}
	put_str(o, String::get_invalid_node_name_characters(false));
	put_str(o, String::get_invalid_node_name_characters(true));
	put_vec(o, sarray("a"));
	put_vec(o, sarray("a", String("bc"), "", "d"));
	o.emit("escapes");
}

// --- random sequences on 4 String and 2 CharString handles ------------------------------

static String rnd_string(Rng &r) {
	std::vector<char32_t> cp;
	int len = r.next() % 7;
	for (int i = 0; i < len; i++) {
		cp.push_back(ALPHA[r.next() % (sizeof(ALPHA) / sizeof(ALPHA[0]))]);
	}
	return mk(cp);
}

static std::string rnd_cstr(Rng &r) {
	std::string s;
	int len = r.next() % 6;
	for (int i = 0; i < len; i++) {
		s.push_back(BALPHA[r.next() % sizeof(BALPHA)]);
	}
	return s;
}

static void random_op(Out &o, String *h, CharString *c, Rng &r) {
	int op = r.next() % 16;
	int x = r.next() % 4;
	int y = r.next() % 4;
	o.i(op);
	switch (op) {
		case 0:
			h[x] = rnd_string(r);
			break;
		case 1: {
			std::string cs = rnd_cstr(r);
			h[x] = cs.c_str();
		} break;
		case 2:
			h[x] = h[y];
			break;
		case 3: {
			// Through a copy: `h[x] += h[x]` would read the buffer that it reallocates (UB).
			String t = h[y];
			h[x] += t;
		} break;
		case 4:
			h[x] = h[x] + h[y];
			break;
		case 5: {
			std::string cs = rnd_cstr(r);
			h[x] += cs.c_str();
		} break;
		case 6: {
			std::string cs = rnd_cstr(r);
			h[x] = cs.c_str() + h[y];
		} break;
		case 7: {
			int len = h[x].length();
			if (len > 0) {
				int i = r.next() % len;
				h[x].set(i, ALPHA[r.next() % (sizeof(ALPHA) / sizeof(ALPHA[0]))]);
			}
		} break;
		case 8: {
			int len = h[x].length();
			if (len > 0) {
				h[x].remove_at(r.next() % len);
			}
		} break;
		case 9: {
			int len = h[x].length();
			if (len > 0) {
				int i = r.next() % len;
				int j = h[y].length() > 0 ? (int)(r.next() % h[y].length()) : h[y].size();
				char32_t v = h[y][j];
				h[x][i] = v;
			}
		} break;
		case 10:
			h[x].clear();
			break;
		case 11:
			o.b(h[x] == h[y]);
			o.b(h[x] < h[y]);
			o.i(h[x].casecmp_to(h[y]));
			o.i(h[x].nocasecmp_to(h[y]));
			break;
		case 12: {
			std::string cs = rnd_cstr(r);
			o.b(h[x] == cs.c_str());
			o.b(h[x] < cs.c_str());
		} break;
		case 13: {
			std::string cs = rnd_cstr(r);
			c[x % 2] = cs.c_str();
		} break;
		case 14:
			c[x % 2] += BALPHA[r.next() % sizeof(BALPHA)];
			break;
		case 15:
			c[x % 2] = c[y % 2];
			o.b(c[0] == c[1]);
			o.b(c[0] < c[1]);
			break;
	}
	for (int k = 0; k < 4; k++) {
		put_str(o, h[k]);
		o.u(h[k].hash());
		o.u(h[k]._cowdata._ptr ? h[k]._cowdata._get_refcount()->get() : 0);
		o.u(h[k]._cowdata.capacity());
	}
	for (int k = 0; k < 2; k++) {
		put_cs(o, c[k]);
		o.u(c[k]._cowdata._ptr ? c[k]._cowdata._get_refcount()->get() : 0);
	}
	o.i(error_count);
}

static void random_case(const char *p_name, int p_steps, uint64_t p_seed) {
	Out o(U);
	{
		String h[4];
		CharString c[2];
		Rng r(p_seed);
		for (int s = 0; s < p_steps; s++) {
			random_op(o, h, c, r);
		}
	}
	o.emit(p_name);
	calls.clear();
}

int main() {
	write(U, "layout", layout());
	case_base();
	case_compare();
	case_compare_cstr();
	case_cstr();
	case_concat();
	case_hash();
	case_c_strings();
	case_charstring();
	case_access();
	case_proxy();
	write(U, "error_messages", error_messages());
	case_search();
	case_predicates();
	case_count();
	case_substr();
	case_findmk();
	case_edit();
	write(U, "edit_errors", edit_errors());
	case_slices();
	case_replace();
	case_numbers();
	case_parse();
	write(U, "number_errors", number_errors());
	case_scientific();
	case_case();
	case_natural();
	case_paths();
	case_escapes();
	random_case("random", 3000, 1203);
	return 0;
}
