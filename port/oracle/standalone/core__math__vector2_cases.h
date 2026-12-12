// Cases of the standalone oracles core__math__vector2{,.double}.cpp (not an oracle program
// itself): every Vector2 member and operator, on the inputs of port_oracle_stream.h, in
// real_t of the build (case names end in _f32 or _f64).
// Mirrored by rust/crates/gd-core/tests/core__math__vector2.rs.
#pragma once

#include "core__math__vector2_oracle.h"

static const char *U2 = "core/math/vector2";

template <size_t N, typename F>
static void v2_case(const char *p_name, F p_f, bool p_nan_class = true) {
	Out o(U2);
	o.nan_class = p_nan_class;
	for (const auto &a : real_tuples<real_t, N>()) {
		p_f(o, a);
	}
	o.emit(std::string(p_name) + real_suffix());
	calls.clear(); // the stream counts them; only exact cases record them
}

// Vectors of the edge pool crossed with a scalar pool: `s * v` for each C++ overload.
template <typename S, typename F>
static void v2_scalar_case(const char *p_name, const std::vector<S> &p_scalars, F p_f) {
	Out o(U2);
	for (const auto &a : tuples<real_t, 2>({}, edge_real(), 0, 0, rnd_real<real_t>)) {
		for (S s : p_scalars) {
			p_f(o, s, Vector2(a[0], a[1]));
		}
	}
	o.emit(std::string(p_name) + real_suffix());
	calls.clear(); // the stream counts them; only exact cases record them
}

// The cases whose engine errors depend on MATH_CHECKS (DEBUG_ENABLED): normalize warns
// about a non-finite vector. The release variants write them with the prefix "release_".
[[maybe_unused]] static void vector2_warning_cases(const std::string &p_prefix) {
	typedef Vector2 V;
	v2_case<2>((p_prefix + "normalized").c_str(), [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).normalized()); });
	v2_case<2>((p_prefix + "normalize").c_str(), [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		v.normalize();
		put_v(o, v);
	});
	v2_case<4>((p_prefix + "direction_to").c_str(), [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).direction_to(V(a[2], a[3]))); });
	{
		// The MATH_CHECKS warning of normalize (also reached through normalized and
		// direction_to): [function, error, message, editor_notify, type] per call.
		(void)take_calls();
		V v(NAN, 1);
		v.normalize();
		(void)V(1, INFINITY).normalized();
		(void)V(0, 0).direction_to(V(INFINITY, 0));
		(void)V(0, 0).normalized(); // zero: no warning
		write(U2, (p_prefix + "normalize_warning" + real_suffix()).c_str(), take_calls());
	}
	// The MATH_CHECKS error of slide and reflect (bounce: -reflect) when the normal is not
	// normalized: Vector2() is returned, the message prints the normal.
	v2_case<4>((p_prefix + "slide").c_str(), [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).slide(V(a[2], a[3]))); });
	v2_case<4>((p_prefix + "reflect").c_str(), [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).reflect(V(a[2], a[3]))); });
	v2_case<4>((p_prefix + "bounce").c_str(), [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).bounce(V(a[2], a[3]))); });
	{
		(void)take_calls();
		(void)V(1, 2).slide(V(3, 4));
		(void)V(1, 2).reflect(V(0.5, -0.25));
		(void)V(1, 2).bounce(V(NAN, INFINITY));
		(void)V(1, 2).slide(V(-0.0, 1e-30));
		(void)V(1, 2).reflect(V(1e30, -123.456));
		(void)V(1, 2).bounce(V(0.1, 1.0 / 3.0));
		(void)V(1, 2).slide(V(0, 1)); // normalized: no error
		(void)V(1, 2).reflect(V(0.6, 0.8)); // normalized: no error
		write(U2, (p_prefix + "plane_errors" + real_suffix()).c_str(), take_calls());
	}
}

[[maybe_unused]] static void vector2_cases() {
	typedef Vector2 V;
	vector2_warning_cases("");
	// --- one vector ---
	v2_case<2>("length", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).length()); });
	v2_case<2>("length_squared", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).length_squared()); });
	v2_case<2>("is_normalized", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).is_normalized()); });
	v2_case<2>("inverse", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).inverse()); });
	v2_case<2>("angle", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).angle()); });
	v2_case<2>("abs", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).abs()); }, false);
	v2_case<2>("orthogonal", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).orthogonal()); }, false);
	v2_case<2>("neg", [](Out &o, const auto &a) { put_v(o, -V(a[0], a[1])); }, false);
	v2_case<2>("sign", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).sign()); }, false);
	v2_case<2>("floor", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).floor()); });
	v2_case<2>("ceil", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).ceil()); });
	v2_case<2>("round", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).round()); });
	v2_case<2>("is_zero_approx", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).is_zero_approx()); });
	v2_case<2>("is_finite", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).is_finite()); });
	v2_case<2>("axis_index", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		o.put((int64_t)v.min_axis_index());
		o.put((int64_t)v.max_axis_index());
	});
	v2_case<2>("aspect", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).aspect()); });
	v2_case<2>("hash", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).hash()); });
	v2_case<2>("hasher", [](Out &o, const auto &a) { o.put(HashMapHasherDefault::hash(V(a[0], a[1]))); });
	v2_case<2>("to_vector2i", [](Out &o, const auto &a) {
		// Out of range and NaN: the value of this build (UB in C++, ADR-0016 §4).
		volatile real_t x = a[0], y = a[1];
		put_vi(o, Vector2i(V(x, y)));
	});
	v2_case<2>("limit_length_default", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).limit_length()); });
	v2_case<2>("index", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		const V &c = v;
		o.put(c[0]);
		o.put(c[1]);
		v[0] = a[1];
		v[1] = a[0];
		put_v(o, v);
		v[V::AXIS_X] = a[0];
		put_v(o, v);
	}, false);
	v2_case<2>("width_height", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		o.put(v.width);
		o.put(v.height);
		v.width = a[1];
		v.height = a[0];
		put_v(o, v);
	}, false);
	v2_case<2>("zero", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		v.zero();
		put_v(o, v);
	}, false);
	v2_case<1>("from_angle", [](Out &o, const auto &a) { put_v(o, V::from_angle(a[0])); });

	// --- two vectors ---
	v2_case<4>("add", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]) + V(a[2], a[3])); });
	v2_case<4>("sub", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]) - V(a[2], a[3])); });
	v2_case<4>("mul", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]) * V(a[2], a[3])); });
	v2_case<4>("div", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]) / V(a[2], a[3])); });
	v2_case<4>("add_assign", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		v += V(a[2], a[3]);
		put_v(o, v);
	});
	v2_case<4>("sub_assign", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		v -= V(a[2], a[3]);
		put_v(o, v);
	});
	v2_case<4>("mul_assign_v", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		v *= V(a[2], a[3]);
		put_v(o, v);
	});
	v2_case<4>("div_assign_v", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		v /= V(a[2], a[3]);
		put_v(o, v);
	});
	v2_case<4>("eq_ne", [](Out &o, const auto &a) {
		V l(a[0], a[1]), r(a[2], a[3]);
		o.put(l == r);
		o.put(l != r);
	});
	v2_case<4>("relational", [](Out &o, const auto &a) {
		V l(a[0], a[1]), r(a[2], a[3]);
		o.put(l < r);
		o.put(l > r);
		o.put(l <= r);
		o.put(l >= r);
	});
	v2_case<4>("min", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).min(V(a[2], a[3]))); }, false);
	v2_case<4>("max", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).max(V(a[2], a[3]))); }, false);
	v2_case<4>("distance_to", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).distance_to(V(a[2], a[3]))); });
	v2_case<4>("distance_squared_to", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).distance_squared_to(V(a[2], a[3]))); });
	v2_case<4>("angle_to", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).angle_to(V(a[2], a[3]))); });
	v2_case<4>("angle_to_point", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).angle_to_point(V(a[2], a[3]))); });
	v2_case<4>("dot", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).dot(V(a[2], a[3]))); });
	v2_case<4>("cross", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).cross(V(a[2], a[3]))); });
	v2_case<4>("posmodv", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).posmodv(V(a[2], a[3]))); });
	v2_case<4>("project", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).project(V(a[2], a[3]))); });
	v2_case<4>("snapped", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).snapped(V(a[2], a[3]))); });
	v2_case<4>("is_equal_approx", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).is_equal_approx(V(a[2], a[3]))); });
	v2_case<4>("is_same", [](Out &o, const auto &a) { o.put(V(a[0], a[1]).is_same(V(a[2], a[3]))); });
	v2_case<4>("comparator", [](Out &o, const auto &a) { o.put(HashMapComparatorDefault<V>::compare(V(a[0], a[1]), V(a[2], a[3]))); });
	v2_case<4>("clampf", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).clampf(a[2], a[3])); }, false);

	// --- a vector and a scalar ---
	v2_case<3>("mul_s", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]) * a[2]); });
	v2_case<3>("div_s", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]) / a[2]); });
	v2_case<3>("mul_assign_s", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		v *= a[2];
		put_v(o, v);
	});
	v2_case<3>("div_assign_s", [](Out &o, const auto &a) {
		V v(a[0], a[1]);
		v /= a[2];
		put_v(o, v);
	});
	v2_case<3>("minf", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).minf(a[2])); }, false);
	v2_case<3>("maxf", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).maxf(a[2])); }, false);
	v2_case<3>("posmod", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).posmod(a[2])); });
	v2_case<3>("snappedf", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).snappedf(a[2])); });
	v2_case<3>("limit_length", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).limit_length(a[2])); });
	v2_case<3>("rotated", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).rotated(a[2])); });

	// --- more arguments ---
	v2_case<5>("plane_project", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).plane_project(a[2], V(a[3], a[4]))); });
	v2_case<5>("move_toward", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).move_toward(V(a[2], a[3]), a[4])); });
	v2_case<5>("lerp", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).lerp(V(a[2], a[3]), a[4])); });
	v2_case<5>("slerp", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).slerp(V(a[2], a[3]), a[4])); });
	v2_case<6>("clamp", [](Out &o, const auto &a) { put_v(o, V(a[0], a[1]).clamp(V(a[2], a[3]), V(a[4], a[5]))); }, false);
	v2_case<9>("cubic_interpolate", [](Out &o, const auto &a) {
		put_v(o, V(a[0], a[1]).cubic_interpolate(V(a[2], a[3]), V(a[4], a[5]), V(a[6], a[7]), a[8]));
	});
	v2_case<9>("bezier_interpolate", [](Out &o, const auto &a) {
		put_v(o, V(a[0], a[1]).bezier_interpolate(V(a[2], a[3]), V(a[4], a[5]), V(a[6], a[7]), a[8]));
	});
	v2_case<9>("bezier_derivative", [](Out &o, const auto &a) {
		put_v(o, V(a[0], a[1]).bezier_derivative(V(a[2], a[3]), V(a[4], a[5]), V(a[6], a[7]), a[8]));
	});
	v2_case<12>("cubic_interpolate_in_time", [](Out &o, const auto &a) {
		put_v(o, V(a[0], a[1]).cubic_interpolate_in_time(V(a[2], a[3]), V(a[4], a[5]), V(a[6], a[7]), a[8], a[9], a[10], a[11]));
	});

	// --- operator String(): "(" + String::num_real(x, true) + ", " + String::num_real(y, true) + ")" ---
	v2_case<2>("to_string", [](Out &o, const auto &a) { put_str(o, (String)V(a[0], a[1])); });

	// --- scalar * vector: each overload converts its scalar to real_t ---
	v2_scalar_case("smul_float", pool_f(), [](Out &o, float s, const V &v) { put_v(o, s * v); });
	v2_scalar_case("smul_double", pool_d(), [](Out &o, double s, const V &v) { put_v(o, s * v); });
	v2_scalar_case("smul_int32", I32, [](Out &o, int32_t s, const V &v) { put_v(o, s * v); });
	v2_scalar_case("smul_int64", I64, [](Out &o, int64_t s, const V &v) { put_v(o, s * v); });

	// --- exact records ---
	{
		// Layout, constants and the type of the unscoped enum.
		typedef std::underlying_type_t<V::Axis> AxisT;
		write(U2, (std::string("layout") + real_suffix()).c_str(), enc_list({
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
				enc_list({ real_bits(V::LEFT.x), real_bits(V::LEFT.y) }),
				enc_list({ real_bits(V::RIGHT.x), real_bits(V::RIGHT.y) }),
				enc_list({ real_bits(V::UP.x), real_bits(V::UP.y) }),
				enc_list({ real_bits(V::DOWN.x), real_bits(V::DOWN.y) }),
				enc_list({ real_bits(V().x), real_bits(V().y) }),
				enc_bool(is_zero_constructible<V>::value),
		}));
	}
}
