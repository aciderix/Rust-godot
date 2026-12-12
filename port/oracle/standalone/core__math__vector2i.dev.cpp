// Standalone C++ oracle for core/math/vector2i, DEV_ENABLED variant: the DEV_ASSERT of both
// operator[] (traps recorded in forked children).
// Run: python3 port/oracle/run.py --cpp-standalone core/math/vector2i
// oracle: defines -DDEV_ENABLED -ffunction-sections -Wl,--gc-sections

#include "core__math__vector2_oracle.h"

static const char *U = "core/math/vector2i";

static void f_get_2() {
	const Vector2i v(1, 2);
	volatile int i = 2;
	(void)v[i];
}
static void f_get_neg() {
	const Vector2i v(1, 2);
	volatile int i = -1;
	(void)v[i];
}
static void f_set_2() {
	Vector2i v(1, 2);
	volatile int i = 2;
	v[i] = 3;
}

int main() {
	// Valid indices pass the check silently.
	Vector2i v(1, 2);
	v[0] = v[1];
	v[1] = 5;
	const Vector2i &c = v;
	write(U, "dev_ok", enc_list({ enc_int(c[0]), enc_int(c[Vector2i::AXIS_Y]), take_calls() }));
	write(U, "dev_index_get_2", in_child(f_get_2));
	write(U, "dev_index_get_neg", in_child(f_get_neg));
	write(U, "dev_index_set_2", in_child(f_set_2));
	return 0;
}
