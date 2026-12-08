// Standalone C++ oracle for core/templates/sort_list (stable merge sort of an
// intrusive doubly-linked list, possibly a sub-range of a larger list).
// Run: python3 port/oracle/run.py --cpp-standalone core/templates/sort_list

#include "port_oracle_sa.h"

#include "core/templates/sort_list.h"

#include <cmath>

using namespace PortOracleSA;

struct Node {
	double key = 0;
	int id = 0;
	Node *prev = nullptr;
	Node *next = nullptr;
};

using Sorter = SortList<Node, double, &Node::key, &Node::prev, &Node::next>;

struct Greater {
	bool operator()(const double &a, const double &b) const { return a > b; }
};
using SorterDesc = SortList<Node, double, &Node::key, &Node::prev, &Node::next, Greater>;

// Builds a list of keys, sorts [from, to] (inclusive indices), returns the full list
// order as ids plus forward/backward link consistency and the returned head/tail ids.
template <typename S>
static Val run(const std::vector<double> &p_keys, int p_from, int p_to) {
	std::vector<Node> nodes(p_keys.size());
	for (size_t i = 0; i < nodes.size(); i++) {
		nodes[i].key = p_keys[i];
		nodes[i].id = int(i);
		nodes[i].prev = i ? &nodes[i - 1] : nullptr;
		nodes[i].next = i + 1 < nodes.size() ? &nodes[i + 1] : nullptr;
	}
	Node *head = nodes.empty() ? nullptr : &nodes[p_from];
	Node *tail = nodes.empty() ? nullptr : &nodes[p_to];
	S sorter;
	sorter.sort(head, tail);
	Node *first = head;
	while (first && first->prev) {
		first = first->prev;
	}
	std::vector<Val> order;
	Node *last = nullptr;
	for (Node *n = first; n; n = n->next) {
		order.push_back(enc_int(n->id));
		last = n;
	}
	std::vector<Val> back;
	for (Node *n = last; n; n = n->prev) {
		back.push_back(enc_int(n->id));
	}
	std::vector<Val> keys;
	for (double k : p_keys) {
		keys.push_back(enc_float(k));
	}
	return enc_list({ enc_list(keys), enc_int(p_from), enc_int(p_to), enc_list(order), enc_list(back), enc_int(head ? head->id : -1), enc_int(tail ? tail->id : -1) });
}

int main() {
	std::vector<std::vector<double>> lists = {
		{},
		{ 1 },
		{ 2, 1 },
		{ 1, 2, 3, 4 },
		{ 4, 3, 2, 1 },
		{ 3, 1, 2, 1, 3, 2, 1 },
		{ 5, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8, 9, 7, 9, 3, 2, 3, 8, 4 },
		{ 1, 1, 1, 0, 0, 0, 2, 2, 2 },
		{ 1, NAN, 0, NAN, -1, 2 },
		{ 0.0, -0.0, 0.0, -0.0 },
	};
	std::vector<Val> asc, desc, sub;
	for (const auto &l : lists) {
		const int n = int(l.size());
		asc.push_back(run<Sorter>(l, 0, n ? n - 1 : 0));
		desc.push_back(run<SorterDesc>(l, 0, n ? n - 1 : 0));
		for (int a = 0; a < n; a++) {
			for (int b = a; b < n; b++) {
				sub.push_back(run<Sorter>(l, a, b));
			}
		}
	}
	write("core/templates/sort_list", "sort_full_ascending", enc_list(asc));
	write("core/templates/sort_list", "sort_full_descending", enc_list(desc));
	write("core/templates/sort_list", "sort_sub_ranges", enc_list(sub));
	return 0;
}
