package main

import "sort"

type Edge struct {
	u int
	v int
	w int
}

func mst_weight(n int, edges []Edge) *int {
	es := append([]Edge(nil), edges...)
	sort.SliceStable(es, func(i, j int) bool { return es[i].w < es[j].w })
	parent := make([]int, n)
	for i := range parent {
		parent[i] = i
	}
	find := func(x int) int {
		for parent[x] != x {
			parent[x] = parent[parent[x]]
			x = parent[x]
		}
		return x
	}
	total, parts := 0, n
	for _, e := range es {
		a, b := find(e.u), find(e.v)
		if a != b {
			parent[a] = b
			total += e.w
			parts--
		}
	}
	if parts > 1 {
		return nil
	}
	return &total
}
