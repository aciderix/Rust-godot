// Standalone C++ oracle for core/templates/pair (comparison operators, incl. NaN).
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/pair

#include "port_oracle_sa.h"

#include "core/templates/pair.h"

#include <cmath>

using namespace PortOracleSA;

static const double D[] = { -1.0, 0.0, -0.0, 1.0, NAN };
static const int64_t I[] = { -1, 0, 1 };

template <typename T>
static Val ops(const T &a, const T &b, Val (*enc)(const T &)) {
	return enc_list({ enc(a), enc(b), enc_bool(a == b), enc_bool(a != b), enc_bool(a < b), enc_bool(a <= b), enc_bool(a > b), enc_bool(a >= b) });
}

static Val enc_pd(const Pair<double, double> &p) { return enc_list({ enc_float(p.first), enc_float(p.second) }); }
static Val enc_pi(const Pair<int64_t, int64_t> &p) { return enc_list({ enc_int(p.first), enc_int(p.second) }); }
static Val enc_kd(const KeyValue<double, double> &p) { return enc_list({ enc_float(p.key), enc_float(p.value) }); }

int main() {
	std::vector<Val> pd, pi, kd, sort_pd, sort_kd;
	for (double a1 : D) {
		for (double a2 : D) {
			for (double b1 : D) {
				for (double b2 : D) {
					Pair<double, double> a(a1, a2), b(b1, b2);
					pd.push_back(ops(a, b, enc_pd));
					sort_pd.push_back(enc_list({ enc_pd(a), enc_pd(b), enc_bool(PairSort<double, double>()(a, b)) }));
					KeyValue<double, double> ka(a1, a2), kb(b1, b2);
					kd.push_back(ops(ka, kb, enc_kd));
					sort_kd.push_back(enc_list({ enc_kd(ka), enc_kd(kb), enc_bool(KeyValueSort<double, double>()(ka, kb)) }));
				}
			}
		}
	}
	for (int64_t a1 : I) {
		for (int64_t a2 : I) {
			for (int64_t b1 : I) {
				for (int64_t b2 : I) {
					pi.push_back(ops(Pair<int64_t, int64_t>(a1, a2), Pair<int64_t, int64_t>(b1, b2), enc_pi));
				}
			}
		}
	}
	write("core/templates/pair", "pair_f64_ops", enc_list(pd));
	write("core/templates/pair", "pair_i64_ops", enc_list(pi));
	write("core/templates/pair", "keyvalue_f64_ops", enc_list(kd));
	write("core/templates/pair", "pair_sort_f64", enc_list(sort_pd));
	write("core/templates/pair", "keyvalue_sort_f64", enc_list(sort_kd));
	Pair<int64_t, double> def;
	write("core/templates/pair", "default", enc_list({ enc_int(def.first), enc_float(def.second), enc_bool(is_zero_constructible_v<Pair<int, float>>), enc_bool(is_zero_constructible_v<KeyValue<int, float>>) }));
	return 0;
}
