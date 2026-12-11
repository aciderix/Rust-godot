// Standalone C++ oracle for core/templates/self_list.
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/self_list
//
// Lists of SelfList<int> over `int vals[]`: each step records the owners' values in list
// order (forward through next(), backward through prev() from the last element), which
// elements are in a list, and the errors. Element addresses never appear: an element is
// identified by its value.

#include "core__templates__self_list_oracle.h"

static const int N = 8;
static int vals[N] = { 10, 11, 12, 13, 14, 15, 16, 17 };

static Val order(const SelfList<int>::List &p_list) {
	std::vector<Val> fwd, bwd;
	const SelfList<int> *last = nullptr;
	for (const SelfList<int> *e = p_list.first(); e; e = e->next()) {
		fwd.push_back(enc_int(*e->self()));
		last = e;
	}
	for (const SelfList<int> *e = last; e; e = e->prev()) {
		bwd.push_back(enc_int(*e->self()));
	}
	return enc_list({ enc_list(fwd), enc_list(bwd) });
}

static Val flags(SelfList<int> *p_els) {
	std::vector<Val> f;
	for (int i = 0; i < N; i++) {
		f.push_back(enc_bool(p_els[i].in_list()));
	}
	return enc_list(f);
}

// Rows [step, order of list, order of list2, in_list flags, errors].
static Val operations() {
	SelfList<int> els[N] = { &vals[0], &vals[1], &vals[2], &vals[3], &vals[4], &vals[5], &vals[6], &vals[7] };
	SelfList<int>::List list, list2;
	std::vector<Val> rows;
	auto row = [&](const char *p_step) {
		rows.push_back(enc_list({ enc_string(p_step), order(list), order(list2), flags(els), take_calls() }));
	};
	row("start");
	list.add(&els[0]);
	row("add 0");
	list.add(&els[1]);
	row("add 1");
	list.add_last(&els[2]);
	row("add_last 2");
	list.add(&els[3]);
	row("add 3");
	list.add(&els[1]);
	row("add 1 again");
	list.add_last(&els[2]);
	row("add_last 2 again");
	list2.add_last(&els[1]);
	row("list2.add_last 1 (in list)");
	list.remove(&els[0]);
	row("remove 0 (middle)");
	list.remove(&els[3]);
	row("remove 3 (first)");
	list.remove(&els[2]);
	row("remove 2 (last)");
	list.remove(&els[3]);
	row("remove 3 (not in a list)");
	list2.add(&els[4]);
	row("list2.add 4");
	list.remove(&els[4]);
	row("remove 4 (in list2)");
	els[4].remove_from_list();
	row("4.remove_from_list");
	els[4].remove_from_list();
	row("4.remove_from_list (not in a list)");
	els[1].remove_from_list();
	row("1.remove_from_list (last element)");
	for (int i = 0; i < N; i++) {
		list.add_last(&els[i]);
	}
	row("add_last all");
	list.clear();
	row("clear");
	list.clear();
	row("clear (empty)");
	{
		int v = 99;
		SelfList<int> tmp(&v);
		list.add(&els[5]);
		list.add(&tmp);
		list.add_last(&els[6]);
		row("add 5, tmp, add_last 6");
	}
	row("tmp destroyed");
	list.clear();
	row("clear");
	return enc_list(rows);
}

struct Item {
	int key;
	int id;
};

struct KeyLess {
	bool operator()(const Item &p_a, const Item &p_b) const { return p_a.key < p_b.key; }
};

struct Greater {
	bool operator()(const int &p_a, const int &p_b) const { return p_a > p_b; }
};

// Rows [case, values in order after the sort].
static Val sorting() {
	std::vector<Val> rows;
	auto values = [](const SelfList<int>::List &p_list) {
		std::vector<Val> out;
		for (const SelfList<int> *e = p_list.first(); e; e = e->next()) {
			out.push_back(enc_int(*e->self()));
		}
		return enc_list(out);
	};
	{
		int v[] = { 3, 2, 5, 1, 4, 2, 9, 0, -1, 7 };
		SelfList<int> e[10] = { &v[0], &v[1], &v[2], &v[3], &v[4], &v[5], &v[6], &v[7], &v[8], &v[9] };
		SelfList<int>::List l;
		for (SelfList<int> &x : e) {
			l.add_last(&x);
		}
		l.sort();
		rows.push_back(enc_list({ enc_string("sort"), values(l) }));
		l.sort_custom<Greater>();
		rows.push_back(enc_list({ enc_string("sort_custom<Greater>"), values(l) }));
		l.clear();
	}
	{
		int v = 5;
		SelfList<int> e(&v);
		SelfList<int>::List l;
		l.sort();
		rows.push_back(enc_list({ enc_string("sort (empty)"), values(l) }));
		l.add(&e);
		l.sort();
		rows.push_back(enc_list({ enc_string("sort (one)"), values(l) }));
		l.clear();
	}
	{
		// Stability: equal keys keep their order.
		Item items[] = { { 2, 0 }, { 1, 1 }, { 2, 2 }, { 0, 3 }, { 1, 4 }, { 2, 5 }, { 0, 6 } };
		SelfList<Item> e[7] = { &items[0], &items[1], &items[2], &items[3], &items[4], &items[5], &items[6] };
		SelfList<Item>::List l;
		for (SelfList<Item> &x : e) {
			l.add_last(&x);
		}
		l.sort_custom<KeyLess>();
		std::vector<Val> out;
		for (SelfList<Item> *x = l.first(); x; x = x->next()) {
			out.push_back(enc_list({ enc_int(x->self()->key), enc_int(x->self()->id) }));
		}
		rows.push_back(enc_list({ enc_string("sort_custom<KeyLess> (stable)"), enc_list(out) }));
		l.clear();
	}
	return enc_list(rows);
}

// Iterators over [10, 11, 12, 13].
static Val iterators() {
	SelfList<int> els[4] = { &vals[0], &vals[1], &vals[2], &vals[3] };
	SelfList<int>::List list;
	for (SelfList<int> &x : els) {
		list.add_last(&x);
	}
	std::vector<Val> rows;
	std::vector<Val> fwd;
	for (SelfList<int>::List::Iterator it = list.begin(); it != list.end(); ++it) {
		fwd.push_back(enc_int(*it));
		*it += 100; // Iterator gives a mutable reference.
	}
	rows.push_back(enc_list({ enc_string("Iterator ++"), enc_list(fwd) }));
	std::vector<Val> cfwd;
	const SelfList<int>::List &clist = list;
	for (SelfList<int>::List::ConstIterator it = clist.begin(); it != clist.end(); ++it) {
		cfwd.push_back(enc_int(*it));
	}
	rows.push_back(enc_list({ enc_string("ConstIterator ++"), enc_list(cfwd) }));
	std::vector<Val> bwd;
	SelfList<int>::List::Iterator it(&els[3]);
	for (; it != list.end(); --it) {
		bwd.push_back(enc_int(*it.operator->()));
	}
	rows.push_back(enc_list({ enc_string("Iterator --"), enc_list(bwd) }));
	std::vector<Val> cbwd;
	SelfList<int>::List::ConstIterator cit(&els[3]);
	for (; cit != clist.end(); --cit) {
		cbwd.push_back(enc_int(*cit.operator->()));
	}
	rows.push_back(enc_list({ enc_string("ConstIterator --"), enc_list(cbwd) }));
	SelfList<int>::List::Iterator a(&els[1]), b(a), d;
	SelfList<int>::List::ConstIterator ca = a, cd;
	rows.push_back(enc_list({ enc_string("equality"), enc_list({ enc_bool(a == b), enc_bool(a != b), enc_bool(a == d), enc_bool(d == SelfList<int>::List::Iterator()), enc_bool(ca == SelfList<int>::List::ConstIterator(&els[1])), enc_bool(cd == SelfList<int>::List::ConstIterator()), enc_bool(ca != cd) }) }));
	list.clear();
	for (int i = 0; i < 4; i++) {
		vals[i] -= 100;
	}
	return enc_list(rows);
}

int main() {
	write(U, "operations", operations());
	write(U, "sorting", sorting());
	write(U, "iterators", iterators());
	return 0;
}
