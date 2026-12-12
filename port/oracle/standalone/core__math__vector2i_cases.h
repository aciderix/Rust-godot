// Cases of the standalone oracles core__math__vector2i{,.double}.cpp (not an oracle program
// itself): every Vector2i member and operator, on the inputs of
// port_oracle_stream.h. The integer cases come from the single-precision build; the cases
// that produce real_t (aspect, operator Vector2) come from both builds (_f32 / _f64).
// Mirrored by rust/crates/gd-core/tests/core__math__vector2i.rs.
#pragma once

#include "core__math__vector2_oracle.h"

static const char *U2I = "core/math/vector2i";

template <size_t N, typename F>
static void v2i_case(const std::string &p_name, F p_f) {
	Out o(U2I);
	for (const auto &a : i32_tuples<N>()) {
		p_f(o, a);
	}
	o.emit(p_name);
	calls.clear(); // the stream counts them; only exact cases record them
}

// Vectors of I32_EDGE^2 crossed with a scalar pool: `s * v` for each C++ overload.
template <typename S, typename F>
static void v2i_scalar_case(const char *p_name, const std::vector<S> &p_scalars, F p_f) {
	Out o(U2I);
	for (const auto &a : tuples<int32_t, 2>({}, I32_EDGE, 0, 0, rnd_int<int32_t>)) {
		for (S s : p_scalars) {
			p_f(o, s, Vector2i(a[0], a[1]));
		}
	}
	o.emit(p_name);
	calls.clear(); // the stream counts them; only exact cases record them
}

// The cases whose result is a real_t.
[[maybe_unused]] static void vector2i_real_cases() {
	typedef Vector2i V;
	v2i_case<2>("to_vector2" + real_suffix(), [](Out &o, const auto &a) { put_v(o, Vector2(V(a[0], a[1]))); });
	v2i_case<2>("aspect" + real_suffix(), [](Out &o, const auto &a) { o.put(V(a[0], a[1]).aspect()); });
}

[[maybe_unused]] static void vector2i_cases() {
	typedef Vector2i V;
	// --- one vector ---
	v2i_case<2>("length_squared", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).length_squared()); });
	v2i_case<2>("length", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).length()); });
	v2i_case<2>("abs", [](Out &o, const auto &a) { put_vi(o, V(a[0], a[1]).abs()); });
	v2i_case<2>("sign", [](Out &o, const auto &a) { put_vi(o, V(a[0], a[1]).sign()); });
	v2i_case<2>("neg", [](Out &o, const auto &a) { put_vi(o, -V(a[0], a[1])); });
	// operator String(): "(" + itos(x) + ", " + itos(y) + ")".
	v2i_case<2>("to_string", [](Out &o, const auto &a) { put_str(o, (String)V(a[0], a[1])); });
	v2i_case<2>("axis_index", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		o.put((int64_t)v.min_axis_index());
		o.put((int64_t)v.max_axis_index());
	});
	v2i_case<2>("hash", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).hash()); });
	v2i_case<2>("hasher", [](Out &o, const auto &a) { o.put(HashMapHasherDefault::hash(V(a[0], a[1]))); });
	v2i_case<2>("index", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		const V &c = v;
		o.put(c[0]);
		o.put(c[1]);
		v[0] = a[1];
		v[1] = a[0];
		put_vi(o, v);
		v[V::AXIS_X] = a[0];
		put_vi(o, v);
	});
	v2i_case<2>("width_height", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		o.put(v.width);
		o.put(v.height);
		v.width = a[1];
		v.height = a[0];
		put_vi(o, v);
	});

	// --- two vectors ---
	v2i_case<4>("add", [](Out &o, const auto &a) { put_vi(o, V(a[0], a[1]) + V(a[2], a[3])); });
	v2i_case<4>("sub", [](Out &o, const auto &a) { put_vi(o, V(a[0], a[1]) - V(a[2], a[3])); });
	v2i_case<4>("mul", [](Out &o, const auto &a) { put_vi(o, V(a[0], a[1]) * V(a[2], a[3])); });
	// Division by zero is not guarded by the C++ (SIGFPE): such rows are skipped ("Z").
	v2i_case<4>("div", [](Out &o, const auto &a) {
		if (a[2] == 0 || a[3] == 0) {
			o.tok("Z");
			return;
		}
		put_vi(o, V(a[0], a[1]) / V(a[2], a[3]));
	});
	v2i_case<4>("rem", [](Out &o, const auto &a) {
		if (a[2] == 0 || a[3] == 0) {
			o.tok("Z");
			return;
		}
		put_vi(o, V(a[0], a[1]) % V(a[2], a[3]));
	});
	v2i_case<4>("add_assign", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		v += V(a[2], a[3]);
		put_vi(o, v);
	});
	v2i_case<4>("sub_assign", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		v -= V(a[2], a[3]);
		put_vi(o, v);
	});
	v2i_case<4>("eq_ne", [](Out &o, const auto &a) {
		V l(a[0], a[1]), r(a[2], a[3]);
		o.put(l == r);
		o.put(l != r);
	});
	v2i_case<4>("relational", [](Out &o, const auto &a) {
		V l(a[0], a[1]), r(a[2], a[3]);
		o.put(l < r);
		o.put(l > r);
		o.put(l <= r);
		o.put(l >= r);
	});
	v2i_case<4>("min", [](Out &o, const auto &a) { put_vi(o, V(a[0], a[1]).min(V(a[2], a[3]))); });
	v2i_case<4>("max", [](Out &o, const auto &a) { put_vi(o, V(a[0], a[1]).max(V(a[2], a[3]))); });
	v2i_case<4>("distance_to", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).distance_to(V(a[2], a[3]))); });
	v2i_case<4>("distance_squared_to", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).distance_squared_to(V(a[2], a[3]))); });
	v2i_case<4>("snapped", [](Out &o, const auto &a) { put_vi(o, V(a[0], a[1]).snapped(V(a[2], a[3]))); });
	v2i_case<4>("comparator", [](Out &o, const auto &a) { o.put(HashMapComparatorDefault<V>::compare(V(a[0], a[1]), V(a[2], a[3]))); });
	v2i_case<4>("clampi", [](Out &o, const auto &a) { put_vi(o, V(a[0], a[1]).clampi(a[2], a[3])); });

	// --- a vector and a scalar ---
	v2i_case<3>("mul_s", [](Out &o, const auto &a) { put_vi(o, V(a[0], a[1]) * a[2]); });
	v2i_case<3>("div_s", [](Out &o, const auto &a) {
		if (a[2] == 0) {
			o.tok("Z");
			return;
		}
		put_vi(o, V(a[0], a[1]) / a[2]);
	});
	v2i_case<3>("rem_s", [](Out &o, const auto &a) {
		if (a[2] == 0) {
			o.tok("Z");
			return;
		}
		put_vi(o, V(a[0], a[1]) % a[2]);
	});
	v2i_case<3>("mul_assign_s", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		v *= a[2];
		put_vi(o, v);
	});
	v2i_case<3>("div_assign_s", [](Out &o, const auto &a) {
		if (a[2] == 0) {
			o.tok("Z");
			return;
		}
		V v(a[0], a[1]);
		v /= a[2];
		put_vi(o, v);
	});
	v2i_case<3>("rem_assign_s", [](Out &o, const auto &a) {
		if (a[2] == 0) {
			o.tok("Z");
			return;
		}
		V v(a[0], a[1]);
		v %= a[2];
		put_vi(o, v);
	});
	v2i_case<3>("mini", [](Out &o, const auto &a) { put_vi(o, V(a[0], a[1]).mini(a[2])); });
	v2i_case<3>("maxi", [](Out &o, const auto &a) { put_vi(o, V(a[0], a[1]).maxi(a[2])); });
	v2i_case<3>("snappedi", [](Out &o, const auto &a) { put_vi(o, V(a[0], a[1]).snappedi(a[2])); });

	// --- more arguments ---
	v2i_case<6>("clamp", [](Out &o, const auto &a) { put_vi(o, V(a[0], a[1]).clamp(V(a[2], a[3]), V(a[4], a[5]))); });

	// --- scalar * vector: each overload converts its scalar to int32_t (float and double:
	// out of range and NaN give this build's value, UB in C++, ADR-0016 §4) ---
	v2i_scalar_case("smul_int32", I32, [](Out &o, int32_t s, const V &v) { put_vi(o, s * v); });
	v2i_scalar_case("smul_int64", I64, [](Out &o, int64_t s, const V &v) { put_vi(o, s * v); });
	v2i_scalar_case("smul_float", pool_f(), [](Out &o, float s, const V &v) {
		volatile float vs = s;
		put_vi(o, vs * v);
	});
	v2i_scalar_case("smul_double", pool_d(), [](Out &o, double s, const V &v) {
		volatile double vs = s;
		put_vi(o, vs * v);
	});

	// --- exact records ---
	{
		typedef std::underlying_type_t<V::Axis> AxisT;
		write(U2I, "layout", enc_list({
				enc_uint(sizeof(V)),
				enc_uint(alignof(V)),
				enc_uint(offsetof(V, x)),
				enc_uint(offsetof(V, y)),
				enc_uint(offsetof(V, width)),
				enc_uint(offsetof(V, height)),
				enc_uint(sizeof(AxisT)),
				enc_bool(std::is_signed_v<AxisT>),
				enc_int(V::AXIS_X),
				enc_int(V::AXIS_Y),
				enc_int(V::AXIS_COUNT),
				enc_list({ enc_int(V::LEFT.x), enc_int(V::LEFT.y) }),
				enc_list({ enc_int(V::RIGHT.x), enc_int(V::RIGHT.y) }),
				enc_list({ enc_int(V::UP.x), enc_int(V::UP.y) }),
				enc_list({ enc_int(V::DOWN.x), enc_int(V::DOWN.y) }),
				enc_list({ enc_int(V().x), enc_int(V().y) }),
				enc_bool(is_zero_constructible<V>::value),
		}));
	}
}
