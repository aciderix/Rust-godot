// Standalone C++ oracle for core/variant/method_ptrcall (pilot of ADR-0008, step 6): how
// PtrToArg encodes and decodes the scalar arguments and return values of a ptrcall (what
// GDExtension passes): the 8 bytes written by encode() into a buffer filled with 0xAB, and the
// value convert() reads from given bytes. Mirrored by
// rust/crates/gd-pilot-object/tests/method_bind.rs (ptrcall_encodings_match_cpp).
// Run: python3 port/oracle/run.py --cpp-standalone core/variant/method_ptrcall

#include "port_oracle_stream.h"

#include "core/variant/method_ptrcall.h"

#include <cstring>

using namespace PortOracleStream;

static const char *U = "core/variant/method_ptrcall";

template <typename T>
static void put_encoded(Out &o, T p_val) {
	uint8_t buf[8];
	memset(buf, 0xAB, sizeof(buf));
	PtrToArg<T>::encode(p_val, buf);
	for (int i = 0; i < 8; i++) {
		o.u(buf[i]);
	}
}

template <typename T>
static T convert_from(uint64_t p_bits) {
	alignas(8) uint8_t buf[8];
	memcpy(buf, &p_bits, sizeof(buf));
	return PtrToArg<T>::convert(buf);
}

static uint64_t bits_of(double p_d) {
	uint64_t b;
	memcpy(&b, &p_d, sizeof(b));
	return b;
}

static const uint64_t INTS[] = { 0, 1, 0xFFFFFFFFFFFFFFFFull, 0x7FFFFFFFull, 0x80000000ull, 0x1000004D2ull, 0x8000000000000000ull };

int main() {
	Out o(U);

	// bool: one byte (uint8_t); any non-zero byte reads as true.
	put_encoded<bool>(o, true);
	put_encoded<bool>(o, false);
	for (uint64_t b : { 0x0ull, 0x1ull, 0x2ull, 0xFFull, 0xFF00ull }) {
		o.b(convert_from<bool>(b));
	}

	// int32_t: as int64_t; read back truncated.
	for (int32_t v : { 0, 1, -1, INT32_MAX, INT32_MIN }) {
		put_encoded<int32_t>(o, v);
	}
	for (uint64_t b : INTS) {
		o.i(convert_from<int32_t>(b));
	}

	// int64_t: direct.
	for (int64_t v : { (int64_t)0, (int64_t)-2, INT64_MAX, INT64_MIN }) {
		put_encoded<int64_t>(o, v);
	}
	for (uint64_t b : INTS) {
		o.i(convert_from<int64_t>(b));
	}

	// float: as double; read back rounded to float.
	for (float v : { 1.5f, -0.1f, 3.4e38f, -0.0f }) {
		put_encoded<float>(o, v);
	}
	for (double d : { 0.1, 1e40, -0.0, 16777217.0 }) {
		o.d((double)convert_from<float>(bits_of(d)));
	}

	// double: direct.
	for (double v : { 0.1, -1e308, -0.0 }) {
		put_encoded<double>(o, v);
	}

	// ObjectID: as uint64_t.
	for (uint64_t v : { 0ull, 0x8000000000000005ull }) {
		put_encoded<ObjectID>(o, ObjectID(v));
	}
	for (uint64_t b : INTS) {
		o.u((uint64_t)convert_from<ObjectID>(b));
	}

	o.emit("encodings");
	return 0;
}
