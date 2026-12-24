package main

type Edge struct {
	from int
	to   int
	cost int
}

type Route struct {
	cost int
	path []int
}

func cheapest_path(n int, edges []Edge, start int, goal int) *Route {
	if n <= 0 || start < 0 || start >= n || goal < 0 || goal >= n {
		panic("precondition: n > 0 and 0 <= start, goal < n")
	}
	for _, e := range edges {
		if e.from < 0 || e.from >= n || e.to < 0 || e.to >= n || e.cost < 0 {
			panic("precondition: every edge is in range with cost >= 0")
		}
	}
	// Best (cost, edges) from every node to goal, by Dijkstra on the reversed graph.
	const inf = int(^uint(0) >> 1)
	cost, hops := make([]int, n), make([]int, n)
	done := make([]bool, n)
	for i := range cost {
		cost[i], hops[i] = inf, inf
	}
	cost[goal], hops[goal] = 0, 0
	into := make([][]Edge, n)
	out := make([][]Edge, n)
	for _, e := range edges {
		into[e.to] = append(into[e.to], e)
		out[e.from] = append(out[e.from], e)
	}
	less := func(c1, h1, c2, h2 int) bool { return c1 < c2 || (c1 == c2 && h1 < h2) }
	for {
		u := -1
		for v := 0; v < n; v++ {
			if !done[v] && cost[v] != inf && (u < 0 || less(cost[v], hops[v], cost[u], hops[u])) {
				u = v
			}
		}
		if u < 0 {
			break
		}
		done[u] = true
		for _, e := range into[u] {
			c, h := cost[u]+e.cost, hops[u]+1
			if cost[e.from] == inf || less(c, h, cost[e.from], hops[e.from]) {
				cost[e.from], hops[e.from] = c, h
			}
		}
	}
	if cost[start] == inf {
		return nil
	}
	path := []int{start}
	for u := start; u != goal; {
		next := -1
		for _, e := range out[u] {
			if cost[e.to] != inf && cost[e.to]+e.cost == cost[u] && hops[e.to]+1 == hops[u] && (next < 0 || e.to < next) {
				next = e.to
			}
		}
		u = next
		path = append(path, u)
	}
	return &Route{cost: cost[start], path: path}
}
