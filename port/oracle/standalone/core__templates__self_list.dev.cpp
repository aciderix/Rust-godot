// Standalone C++ oracle for core/templates/self_list, DEV_ENABLED build variant: a list
// must be empty on destruction (DEV_ASSERT in ~List, trap recorded in a forked child).
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/self_list
// oracle: defines -DDEV_ENABLED

#include "core__templates__self_list_oracle.h"

static void f_destroy_non_empty() {
	static int v = 1;
	static SelfList<int> e(&v); // outlives the list (the trap ends the process first)
	SelfList<int>::List *l = new SelfList<int>::List;
	l->add(&e);
	delete l;
}

int main() {
	// An empty list is destroyed silently.
	{
		int v = 1;
		SelfList<int> e(&v);
		SelfList<int>::List l;
		l.add(&e);
		l.remove(&e);
	}
	write(U, "dev_destroy_empty", take_calls());
	write(U, "dev_destroy_non_empty", in_child(f_destroy_non_empty));
	return 0;
}
