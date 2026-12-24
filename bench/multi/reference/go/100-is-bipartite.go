package main

func is_bipartite(n int, edges [][]int) bool {
	adj := make([][]int, n)
	for _, e := range edges {
		if e[0] == e[1] {
			return false
		}
		adj[e[0]] = append(adj[e[0]], e[1])
		adj[e[1]] = append(adj[e[1]], e[0])
	}
	colour := make([]int, n)
	for i := range colour {
		colour[i] = -1
	}
	for s := 0; s < n; s++ {
		if colour[s] >= 0 {
			continue
		}
		colour[s] = 0
		queue := []int{s}
		for h := 0; h < len(queue); h++ {
			u := queue[h]
			for _, v := range adj[u] {
				if colour[v] < 0 {
					colour[v] = 1 - colour[u]
					queue = append(queue, v)
				} else if colour[v] == colour[u] {
					return false
				}
			}
		}
	}
	return true
}
