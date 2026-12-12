// Standalone C++ oracle for core/string/locales: every entry of every table, sentinels
// included (a `nullptr` entry is `false`; a `char32_t` string the list of its code points).
// Run: python3 port/oracle/run.py --cpp-standalone core/string/locales

#include "port_oracle_sa.h"

#include "core/string/locales.h"

using namespace PortOracleSA;

static Val str(const char *p_s) {
	return p_s ? enc_string(p_s) : enc_bool(false);
}

static Val str32(const char32_t *p_s) {
	if (!p_s) {
		return enc_bool(false);
	}
	std::vector<Val> cps;
	for (const char32_t *c = p_s; *c; c++) {
		cps.push_back(enc_uint(*c));
	}
	return enc_list(cps);
}

template <size_t N, size_t W>
static Val table(const char *(&p_t)[N][W]) {
	std::vector<Val> rows;
	for (size_t i = 0; i < N; i++) {
		std::vector<Val> r;
		for (size_t j = 0; j < W; j++) {
			r.push_back(str(p_t[i][j]));
		}
		rows.push_back(enc_list(r));
	}
	return enc_list(rows);
}

int main() {
	const char *U = "core/string/locales";
	write(U, "locale_renames", table(locale_renames));
	write(U, "locale_scripts", table(locale_scripts));
	write(U, "country_renames", table(country_renames));
	write(U, "country_names", table(country_names));
	write(U, "language_list", table(language_list));
	write(U, "language_script_list", table(language_script_list));
	write(U, "locale_variants", table(locale_variants));
	write(U, "script_list", table(script_list));
	write(U, "plural_rules", table(plural_rules));
	std::vector<Val> ns;
	for (const NumSystemData &d : num_system_data) {
		ns.push_back(enc_list({ str(d.locales), str32(d.digits), str32(d.percent_sign), str32(d.exp_l), str32(d.exp_u) }));
	}
	write(U, "num_system_data", enc_list(ns));
	return 0;
}
