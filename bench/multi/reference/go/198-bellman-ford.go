package main

import (
	"errors"
	"fmt"
)

type Edge struct {
	src  int
	dst  int
	cost int
}

func shortest_paths(n int, edges []Edge, source int) ([]*int, error) {
	if source < 0 || source >= n {
		return nil, errors.New("bad source")
	}
	for i, e := range edges {
		if e.src < 0 || e.src >= n || e.dst < 0 || e.dst >= n {
			return nil, fmt.Errorf("bad edge %d", i)
		}
	}
	dist := make([]*int, n)
	zero := 0
	dist[source] = &zero
	for r := 1; r < n; r++ {
		changed := false
		for _, e := range edges {
			if dist[e.src] == nil {
				continue
			}
			c := *dist[e.src] + e.cost
			if dist[e.dst] == nil || c < *dist[e.dst] {
				v := c
				dist[e.dst] = &v
				changed = true
			}
		}
		if !changed {
			break
		}
	}
	for _, e := range edges {
		if dist[e.src] != nil && dist[e.dst] != nil && *dist[e.src]+e.cost < *dist[e.dst] {
			return nil, errors.New("negative cycle")
		}
	}
	return dist, nil
}
