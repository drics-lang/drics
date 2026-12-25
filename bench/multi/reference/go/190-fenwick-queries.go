package main

import "fmt"

type Query interface{ isQuery() }

type Add struct {
	index int
	delta int
}

type Assign struct {
	index int
	value int
}

type RangeSum struct {
	lo int
	hi int
}

func (Add) isQuery()      {}
func (Assign) isQuery()   {}
func (RangeSum) isQuery() {}

func run_queries(n int, queries []Query) ([]int, error) {
	tree := make([]int, n+1)
	vals := make([]int, n)
	ok := func(i int) bool { return i >= 0 && i < n }
	pref := func(i int) int {
		s := 0
		for ; i > 0; i -= i & -i {
			s += tree[i]
		}
		return s
	}
	out := []int{}
	for k, q := range queries {
		pos, d := 0, 0
		switch x := q.(type) {
		case RangeSum:
			if !ok(x.lo) || !ok(x.hi) {
				return nil, fmt.Errorf("bad index at %d", k)
			}
			if x.lo > x.hi {
				return nil, fmt.Errorf("bad range at %d", k)
			}
			out = append(out, pref(x.hi+1)-pref(x.lo))
			continue
		case Add:
			if !ok(x.index) {
				return nil, fmt.Errorf("bad index at %d", k)
			}
			pos, d = x.index, x.delta
		case Assign:
			if !ok(x.index) {
				return nil, fmt.Errorf("bad index at %d", k)
			}
			pos, d = x.index, x.value-vals[x.index]
		}
		vals[pos] += d
		for i := pos + 1; i <= n; i += i & -i {
			tree[i] += d
		}
	}
	return out, nil
}
