// Standalone C++ oracle for core/templates/pass_func: every PASS macro forwards to a base
// that logs its call and arguments (and returns a value for the R macros).
// Generated together with rust/crates/gd-core/tests/core__templates__pass_func.rs by
// port/tools/gen/pass_func_tests.py.
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/pass_func

#include "port_oracle_sa.h"

#include "core/templates/pass_func.h"

#include <string>

using namespace PortOracleSA;

struct Base {
	mutable std::vector<std::string> log;

	int pass0r() const { log.push_back(std::string("pass0r(") + "" + ")"); return 1000 + 0; }
	int pass0rc() const { log.push_back(std::string("pass0rc(") + "" + ")"); return 1000 + 0; }
	int pass1r(int a1) const { log.push_back(std::string("pass1r(") + std::to_string(a1) + ")"); return 2000 + a1 * 1; }
	int pass1rc(int a1) const { log.push_back(std::string("pass1rc(") + std::to_string(a1) + ")"); return 2000 + a1 * 1; }
	int pass2r(int a1, int a2) const { log.push_back(std::string("pass2r(") + std::to_string(a1) + "," + std::to_string(a2) + ")"); return 3000 + a1 * 1 + a2 * 2; }
	int pass2rc(int a1, int a2) const { log.push_back(std::string("pass2rc(") + std::to_string(a1) + "," + std::to_string(a2) + ")"); return 3000 + a1 * 1 + a2 * 2; }
	int pass3r(int a1, int a2, int a3) const { log.push_back(std::string("pass3r(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + ")"); return 4000 + a1 * 1 + a2 * 2 + a3 * 3; }
	int pass3rc(int a1, int a2, int a3) const { log.push_back(std::string("pass3rc(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + ")"); return 4000 + a1 * 1 + a2 * 2 + a3 * 3; }
	int pass4r(int a1, int a2, int a3, int a4) const { log.push_back(std::string("pass4r(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + ")"); return 5000 + a1 * 1 + a2 * 2 + a3 * 3 + a4 * 4; }
	int pass4rc(int a1, int a2, int a3, int a4) const { log.push_back(std::string("pass4rc(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + ")"); return 5000 + a1 * 1 + a2 * 2 + a3 * 3 + a4 * 4; }
	int pass5r(int a1, int a2, int a3, int a4, int a5) const { log.push_back(std::string("pass5r(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + ")"); return 6000 + a1 * 1 + a2 * 2 + a3 * 3 + a4 * 4 + a5 * 5; }
	int pass5rc(int a1, int a2, int a3, int a4, int a5) const { log.push_back(std::string("pass5rc(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + ")"); return 6000 + a1 * 1 + a2 * 2 + a3 * 3 + a4 * 4 + a5 * 5; }
	int pass6r(int a1, int a2, int a3, int a4, int a5, int a6) const { log.push_back(std::string("pass6r(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + "," + std::to_string(a6) + ")"); return 7000 + a1 * 1 + a2 * 2 + a3 * 3 + a4 * 4 + a5 * 5 + a6 * 6; }
	int pass6rc(int a1, int a2, int a3, int a4, int a5, int a6) const { log.push_back(std::string("pass6rc(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + "," + std::to_string(a6) + ")"); return 7000 + a1 * 1 + a2 * 2 + a3 * 3 + a4 * 4 + a5 * 5 + a6 * 6; }
	void pass0() const { log.push_back(std::string("pass0(") + "" + ")"); }
	void pass1(int a1) const { log.push_back(std::string("pass1(") + std::to_string(a1) + ")"); }
	void pass2(int a1, int a2) const { log.push_back(std::string("pass2(") + std::to_string(a1) + "," + std::to_string(a2) + ")"); }
	void pass3(int a1, int a2, int a3) const { log.push_back(std::string("pass3(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + ")"); }
	void pass4(int a1, int a2, int a3, int a4) const { log.push_back(std::string("pass4(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + ")"); }
	void pass5(int a1, int a2, int a3, int a4, int a5) const { log.push_back(std::string("pass5(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + ")"); }
	void pass6(int a1, int a2, int a3, int a4, int a5, int a6) const { log.push_back(std::string("pass6(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + "," + std::to_string(a6) + ")"); }
	void pass7(int a1, int a2, int a3, int a4, int a5, int a6, int a7) const { log.push_back(std::string("pass7(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + "," + std::to_string(a6) + "," + std::to_string(a7) + ")"); }
	void pass8(int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8) const { log.push_back(std::string("pass8(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + "," + std::to_string(a6) + "," + std::to_string(a7) + "," + std::to_string(a8) + ")"); }
	void pass9(int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8, int a9) const { log.push_back(std::string("pass9(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + "," + std::to_string(a6) + "," + std::to_string(a7) + "," + std::to_string(a8) + "," + std::to_string(a9) + ")"); }
	void pass10(int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8, int a9, int a10) const { log.push_back(std::string("pass10(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + "," + std::to_string(a6) + "," + std::to_string(a7) + "," + std::to_string(a8) + "," + std::to_string(a9) + "," + std::to_string(a10) + ")"); }
	void pass11(int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8, int a9, int a10, int a11) const { log.push_back(std::string("pass11(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + "," + std::to_string(a6) + "," + std::to_string(a7) + "," + std::to_string(a8) + "," + std::to_string(a9) + "," + std::to_string(a10) + "," + std::to_string(a11) + ")"); }
	void pass12(int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8, int a9, int a10, int a11, int a12) const { log.push_back(std::string("pass12(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + "," + std::to_string(a6) + "," + std::to_string(a7) + "," + std::to_string(a8) + "," + std::to_string(a9) + "," + std::to_string(a10) + "," + std::to_string(a11) + "," + std::to_string(a12) + ")"); }
	void pass13(int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8, int a9, int a10, int a11, int a12, int a13) const { log.push_back(std::string("pass13(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + "," + std::to_string(a6) + "," + std::to_string(a7) + "," + std::to_string(a8) + "," + std::to_string(a9) + "," + std::to_string(a10) + "," + std::to_string(a11) + "," + std::to_string(a12) + "," + std::to_string(a13) + ")"); }
	void pass14(int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8, int a9, int a10, int a11, int a12, int a13, int a14) const { log.push_back(std::string("pass14(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + "," + std::to_string(a6) + "," + std::to_string(a7) + "," + std::to_string(a8) + "," + std::to_string(a9) + "," + std::to_string(a10) + "," + std::to_string(a11) + "," + std::to_string(a12) + "," + std::to_string(a13) + "," + std::to_string(a14) + ")"); }
	void pass15(int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8, int a9, int a10, int a11, int a12, int a13, int a14, int a15) const { log.push_back(std::string("pass15(") + std::to_string(a1) + "," + std::to_string(a2) + "," + std::to_string(a3) + "," + std::to_string(a4) + "," + std::to_string(a5) + "," + std::to_string(a6) + "," + std::to_string(a7) + "," + std::to_string(a8) + "," + std::to_string(a9) + "," + std::to_string(a10) + "," + std::to_string(a11) + "," + std::to_string(a12) + "," + std::to_string(a13) + "," + std::to_string(a14) + "," + std::to_string(a15) + ")"); }
	void pass1c(int a1) const { log.push_back(std::string("pass1c(") + std::to_string(a1) + ")"); }
	void pass2c(int a1, int a2) const { log.push_back(std::string("pass2c(") + std::to_string(a1) + "," + std::to_string(a2) + ")"); }
};

#define PASSBASE base
struct Wrapper {
	Base *base;
	PASS0R(int, pass0r)
	PASS0RC(int, pass0rc)
	PASS1R(int, pass1r, int)
	PASS1RC(int, pass1rc, int)
	PASS2R(int, pass2r, int, int)
	PASS2RC(int, pass2rc, int, int)
	PASS3R(int, pass3r, int, int, int)
	PASS3RC(int, pass3rc, int, int, int)
	PASS4R(int, pass4r, int, int, int, int)
	PASS4RC(int, pass4rc, int, int, int, int)
	PASS5R(int, pass5r, int, int, int, int, int)
	PASS5RC(int, pass5rc, int, int, int, int, int)
	PASS6R(int, pass6r, int, int, int, int, int, int)
	PASS6RC(int, pass6rc, int, int, int, int, int, int)
	PASS0(pass0)
	PASS1(pass1, int)
	PASS2(pass2, int, int)
	PASS3(pass3, int, int, int)
	PASS4(pass4, int, int, int, int)
	PASS5(pass5, int, int, int, int, int)
	PASS6(pass6, int, int, int, int, int, int)
	PASS7(pass7, int, int, int, int, int, int, int)
	PASS8(pass8, int, int, int, int, int, int, int, int)
	PASS9(pass9, int, int, int, int, int, int, int, int, int)
	PASS10(pass10, int, int, int, int, int, int, int, int, int, int)
	PASS11(pass11, int, int, int, int, int, int, int, int, int, int, int)
	PASS12(pass12, int, int, int, int, int, int, int, int, int, int, int, int)
	PASS13(pass13, int, int, int, int, int, int, int, int, int, int, int, int, int)
	PASS14(pass14, int, int, int, int, int, int, int, int, int, int, int, int, int, int)
	PASS15(pass15, int, int, int, int, int, int, int, int, int, int, int, int, int, int, int)
	PASS1C(pass1c, int)
	PASS2C(pass2c, int, int)
};

int main() {
	Base b;
	Wrapper w{ &b };
	std::vector<Val> rows;
	rows.push_back(enc_int(w.pass0r()));
	rows.push_back(enc_int(w.pass0rc()));
	rows.push_back(enc_int(w.pass1r(8)));
	rows.push_back(enc_int(w.pass1rc(8)));
	rows.push_back(enc_int(w.pass2r(8, 16)));
	rows.push_back(enc_int(w.pass2rc(8, 16)));
	rows.push_back(enc_int(w.pass3r(8, 16, 24)));
	rows.push_back(enc_int(w.pass3rc(8, 16, 24)));
	rows.push_back(enc_int(w.pass4r(8, 16, 24, 9)));
	rows.push_back(enc_int(w.pass4rc(8, 16, 24, 9)));
	rows.push_back(enc_int(w.pass5r(8, 16, 24, 9, 17)));
	rows.push_back(enc_int(w.pass5rc(8, 16, 24, 9, 17)));
	rows.push_back(enc_int(w.pass6r(8, 16, 24, 9, 17, 25)));
	rows.push_back(enc_int(w.pass6rc(8, 16, 24, 9, 17, 25)));
	w.pass0();
	rows.push_back(enc_string("void"));
	w.pass1(8);
	rows.push_back(enc_string("void"));
	w.pass2(8, 16);
	rows.push_back(enc_string("void"));
	w.pass3(8, 16, 24);
	rows.push_back(enc_string("void"));
	w.pass4(8, 16, 24, 9);
	rows.push_back(enc_string("void"));
	w.pass5(8, 16, 24, 9, 17);
	rows.push_back(enc_string("void"));
	w.pass6(8, 16, 24, 9, 17, 25);
	rows.push_back(enc_string("void"));
	w.pass7(8, 16, 24, 9, 17, 25, 10);
	rows.push_back(enc_string("void"));
	w.pass8(8, 16, 24, 9, 17, 25, 10, 18);
	rows.push_back(enc_string("void"));
	w.pass9(8, 16, 24, 9, 17, 25, 10, 18, 26);
	rows.push_back(enc_string("void"));
	w.pass10(8, 16, 24, 9, 17, 25, 10, 18, 26, 11);
	rows.push_back(enc_string("void"));
	w.pass11(8, 16, 24, 9, 17, 25, 10, 18, 26, 11, 19);
	rows.push_back(enc_string("void"));
	w.pass12(8, 16, 24, 9, 17, 25, 10, 18, 26, 11, 19, 27);
	rows.push_back(enc_string("void"));
	w.pass13(8, 16, 24, 9, 17, 25, 10, 18, 26, 11, 19, 27, 35);
	rows.push_back(enc_string("void"));
	w.pass14(8, 16, 24, 9, 17, 25, 10, 18, 26, 11, 19, 27, 35, 20);
	rows.push_back(enc_string("void"));
	w.pass15(8, 16, 24, 9, 17, 25, 10, 18, 26, 11, 19, 27, 35, 20, 28);
	rows.push_back(enc_string("void"));
	w.pass1c(8);
	rows.push_back(enc_string("void"));
	w.pass2c(8, 16);
	rows.push_back(enc_string("void"));
	std::vector<Val> log;
	for (const std::string &s : b.log) {
		log.push_back(enc_string(s));
	}
	write("core/templates/pass_func", "forward", enc_list({ enc_list(rows), enc_list(log) }));
	return 0;
}
