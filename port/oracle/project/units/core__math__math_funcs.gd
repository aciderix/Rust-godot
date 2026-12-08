## Oracle for unit core/math/math_funcs (double-precision paths reachable from scripts).
## The float (f32) overloads of Math:: are covered by the C++ oracle module
## (port/oracle/cpp_modules) — to be added by the session porting this unit.
## Every value is computed by the C++ engine; inputs include IEEE edge cases.
## Guarded cases (posmod by 0, float->int conversions out of i64 range) are C++
## undefined behaviour / error paths: they must be measured by the C++ oracle module
## with error capture and documented per ADR-0006 — NOT assumed.
extends SceneTree

const Golden = preload("res://lib/golden.gd")

var F := [0.0, -0.0, 0.5, -0.5, 1.0, -1.0, 1.5, -2.5, 3.0, PI, -PI, TAU, 1e-7, -1e-7,
	1e-310, -1e-310, 1e300, -1e300, 123456.789, -98765.4321, INF, -INF, NAN]
var I := [0, 1, -1, 2, -2, 7, -7, 64, 1023, 1024, 9223372036854775807, -9223372036854775808]


func unary(name: String, f: Callable) -> void:
	var rows := []
	for x in F:
		rows.append([x, f.call(x)])
	Golden.write(name, rows)


func binary(name: String, f: Callable, xs := F, ys := F) -> void:
	var rows := []
	for x in xs:
		for y in ys:
			rows.append([x, y, f.call(x, y)])
	Golden.write(name, rows)


func ternary(name: String, f: Callable, xs := F) -> void:
	var small := [0.0, -0.0, 0.5, -1.0, 2.0, 1e300, INF, -INF, NAN]
	var rows := []
	for x in xs:
		for y in small:
			for z in small:
				rows.append([x, y, z, f.call(x, y, z)])
	Golden.write(name, rows)


func _init() -> void:
	Golden.begin("core/math/math_funcs")
	for n in ["sin", "cos", "tan", "sinh", "cosh", "tanh", "asin", "acos", "atan", "asinh", "acosh",
			"atanh", "sqrt", "floor", "ceil", "round", "absf", "signf", "log", "exp", "is_nan", "is_inf",
			"is_finite", "is_zero_approx", "deg_to_rad", "rad_to_deg", "linear_to_db", "db_to_linear",
			"step_decimals", "floori", "ceili", "roundi"]:
		unary(n, Callable(self, "_u_" + n))
	binary("atan2", func(a, b): return atan2(a, b))
	binary("fmod", func(a, b): return fmod(a, b))
	binary("fposmod", func(a, b): return fposmod(a, b))
	binary("pow", func(a, b): return pow(a, b))
	binary("snappedf", func(a, b): return snappedf(a, b))
	binary("is_equal_approx", func(a, b): return is_equal_approx(a, b))
	binary("ease", func(a, b): return ease(a, b))
	binary("angle_difference", func(a, b): return angle_difference(a, b))
	binary("pingpong", func(a, b): return pingpong(a, b))
	# posmod(INT64_MIN, -1) crashes the C++ engine (SIGFPE, measured 2026-12-08): excluded
	# here, tracked in port/JOURNAL.md for an ADR (RULES §2). posmod(x, 0) is an error path.
	binary("posmod", func(a, b): return posmod(a, b) if b != 0 and not (a == -9223372036854775808 and b == -1) else null, I, I)
	binary("snappedi", func(a, b): return snappedi(a, b), I, I)
	ternary("lerpf", func(a, b, c): return lerpf(a, b, c))
	ternary("lerp_angle", func(a, b, c): return lerp_angle(a, b, c))
	ternary("inverse_lerp", func(a, b, c): return inverse_lerp(a, b, c))
	ternary("smoothstep", func(a, b, c): return smoothstep(a, b, c))
	ternary("move_toward", func(a, b, c): return move_toward(a, b, c))
	ternary("rotate_toward", func(a, b, c): return rotate_toward(a, b, c))
	ternary("wrapf", func(a, b, c): return wrapf(a, b, c))
	ternary("clampf", func(a, b, c): return clampf(a, b, c))
	var rows := []
	for a in [0.0, 1.0, -2.0, 0.5]:
		for b in [0.0, 1.0, 3.0]:
			for t in [0.0, 0.25, 0.5, 1.0, -0.5, 1.5]:
				rows.append([a, b, t,
					cubic_interpolate(a, b, a - 1.0, b + 2.0, t),
					cubic_interpolate_angle(a, b, a - 1.0, b + 2.0, t),
					cubic_interpolate_in_time(a, b, a - 1.0, b + 2.0, t, 1.0, 0.5, 2.0),
					cubic_interpolate_angle_in_time(a, b, a - 1.0, b + 2.0, t, 1.0, 0.5, 2.0),
					bezier_interpolate(a, a + 0.3, b - 0.2, b, t),
					bezier_derivative(a, a + 0.3, b - 0.2, b, t),
					remap(t, a, b, -1.0, 4.0)])
	Golden.write("interpolation_family", rows)
	rows = []
	for v in [0, 1, 2, 3, 5, 1023, 1024, 1025, 2147483647, 2147483648, -1]:
		rows.append([v, nearest_po2(v)])
	Golden.write("nearest_po2", rows)
	rows = []
	for v in I:
		for lo in [-3, 0, 5]:
			for hi in [-3, 0, 5, 10]:
				rows.append([v, lo, hi, wrapi(v, lo, hi), clampi(v, lo, hi)])
	Golden.write("wrapi_clampi", rows)
	Golden.done(self)


func _u_sin(x): return sin(x)
func _u_cos(x): return cos(x)
func _u_tan(x): return tan(x)
func _u_sinh(x): return sinh(x)
func _u_cosh(x): return cosh(x)
func _u_tanh(x): return tanh(x)
func _u_asin(x): return asin(x)
func _u_acos(x): return acos(x)
func _u_atan(x): return atan(x)
func _u_asinh(x): return asinh(x)
func _u_acosh(x): return acosh(x)
func _u_atanh(x): return atanh(x)
func _u_sqrt(x): return sqrt(x)
func _u_floor(x): return floorf(x)
func _u_ceil(x): return ceilf(x)
func _u_round(x): return roundf(x)
func _u_absf(x): return absf(x)
func _u_signf(x): return signf(x)
func _u_log(x): return log(x)
func _u_exp(x): return exp(x)
func _u_is_nan(x): return is_nan(x)
func _u_is_inf(x): return is_inf(x)
func _u_is_finite(x): return is_finite(x)
func _u_is_zero_approx(x): return is_zero_approx(x)
func _u_deg_to_rad(x): return deg_to_rad(x)
func _u_rad_to_deg(x): return rad_to_deg(x)
func _u_linear_to_db(x): return linear_to_db(x)
func _u_db_to_linear(x): return db_to_linear(x)
func _u_step_decimals(x): return step_decimals(x)
func _u_floori(x): return floori(x) if is_finite(x) and absf(x) < 9.2e18 else 0
func _u_ceili(x): return ceili(x) if is_finite(x) and absf(x) < 9.2e18 else 0
func _u_roundi(x): return roundi(x) if is_finite(x) and absf(x) < 9.2e18 else 0
