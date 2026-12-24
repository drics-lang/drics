package main

func flowRun(n int, edges [][]int, source int, sink int) (int, []bool) {
	if !(n >= 2 && source >= 0 && source < n && sink >= 0 && sink < n && source != sink) {
		panic("precondition")
	}
	for _, e := range edges {
		if len(e) != 3 || e[0] < 0 || e[0] >= n || e[1] < 0 || e[1] >= n || e[2] < 0 {
			panic("precondition")
		}
	}
	to, capa := []int{}, []int{}
	adj := make([][]int, n)
	for _, e := range edges {
		u, v, c := e[0], e[1], e[2]
		if u == v {
			continue
		}
		adj[u] = append(adj[u], len(to))
		to = append(to, v)
		capa = append(capa, c)
		adj[v] = append(adj[v], len(to))
		to = append(to, u)
		capa = append(capa, 0)
	}
	total := 0
	for {
		prev := make([]int, n)
		seen := make([]bool, n)
		seen[source] = true
		q := []int{source}
		for h := 0; h < len(q) && !seen[sink]; h++ {
			u := q[h]
			for _, e := range adj[u] {
				if capa[e] > 0 && !seen[to[e]] {
					seen[to[e]] = true
					prev[to[e]] = e
					q = append(q, to[e])
				}
			}
		}
		if !seen[sink] {
			return total, seen
		}
		f := -1
		for v := sink; v != source; v = to[prev[v]^1] {
			if f < 0 || capa[prev[v]] < f {
				f = capa[prev[v]]
			}
		}
		for v := sink; v != source; v = to[prev[v]^1] {
			capa[prev[v]] -= f
			capa[prev[v]^1] += f
		}
		total += f
	}
}

func max_flow(n int, edges [][]int, source int, sink int) int {
	t, _ := flowRun(n, edges, source, sink)
	return t
}

func min_cut(n int, edges [][]int, source int, sink int) []int {
	_, seen := flowRun(n, edges, source, sink)
	out := []int{}
	for v := 0; v < n; v++ {
		if seen[v] {
			out = append(out, v)
		}
	}
	return out
}
