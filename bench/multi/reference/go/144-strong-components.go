package main

import (
	"container/heap"
	"sort"
)

type sccItem struct{ key, comp int }
type sccPQ []sccItem

func (p sccPQ) Len() int            { return len(p) }
func (p sccPQ) Less(i, j int) bool  { return p[i].key < p[j].key }
func (p sccPQ) Swap(i, j int)       { p[i], p[j] = p[j], p[i] }
func (p *sccPQ) Push(x interface{}) { *p = append(*p, x.(sccItem)) }
func (p *sccPQ) Pop() interface{} {
	o := *p
	x := o[len(o)-1]
	*p = o[:len(o)-1]
	return x
}

func sccCheck(n int, edges [][]int) {
	if n < 0 {
		panic("precondition")
	}
	for _, e := range edges {
		if len(e) != 2 || e[0] < 0 || e[0] >= n || e[1] < 0 || e[1] >= n {
			panic("precondition")
		}
	}
}

// Kosaraju with iterative searches.
func sccIds(n int, edges [][]int) ([]int, int) {
	adj := make([][]int, n)
	radj := make([][]int, n)
	for _, e := range edges {
		adj[e[0]] = append(adj[e[0]], e[1])
		radj[e[1]] = append(radj[e[1]], e[0])
	}
	seen := make([]bool, n)
	post := []int{}
	type fr struct{ v, i int }
	for root := 0; root < n; root++ {
		if seen[root] {
			continue
		}
		seen[root] = true
		st := []fr{{root, 0}}
		for len(st) > 0 {
			top := &st[len(st)-1]
			if top.i < len(adj[top.v]) {
				w := adj[top.v][top.i]
				top.i++
				if !seen[w] {
					seen[w] = true
					st = append(st, fr{w, 0})
				}
			} else {
				post = append(post, top.v)
				st = st[:len(st)-1]
			}
		}
	}
	comp := make([]int, n)
	for i := range comp {
		comp[i] = -1
	}
	k := 0
	for i := n - 1; i >= 0; i-- {
		r := post[i]
		if comp[r] >= 0 {
			continue
		}
		comp[r] = k
		st := []int{r}
		for len(st) > 0 {
			v := st[len(st)-1]
			st = st[:len(st)-1]
			for _, w := range radj[v] {
				if comp[w] < 0 {
					comp[w] = k
					st = append(st, w)
				}
			}
		}
		k++
	}
	return comp, k
}

func sccOrdered(n int, edges [][]int) ([][]int, []int, []map[int]bool) {
	comp, k := sccIds(n, edges)
	members := make([][]int, k)
	for v := 0; v < n; v++ {
		members[comp[v]] = append(members[comp[v]], v)
	}
	indeg := make([]int, k)
	out := make([]map[int]bool, k)
	for i := range out {
		out[i] = map[int]bool{}
	}
	for _, e := range edges {
		a, b := comp[e[0]], comp[e[1]]
		if a != b && !out[a][b] {
			out[a][b] = true
			indeg[b]++
		}
	}
	pq := &sccPQ{}
	for c := 0; c < k; c++ {
		if indeg[c] == 0 {
			heap.Push(pq, sccItem{members[c][0], c})
		}
	}
	order := []int{}
	for pq.Len() > 0 {
		c := heap.Pop(pq).(sccItem).comp
		order = append(order, c)
		for d := range out[c] {
			indeg[d]--
			if indeg[d] == 0 {
				heap.Push(pq, sccItem{members[d][0], d})
			}
		}
	}
	return members, order, out
}

func strong_components(n int, edges [][]int) [][]int {
	sccCheck(n, edges)
	members, order, _ := sccOrdered(n, edges)
	res := [][]int{}
	for _, c := range order {
		res = append(res, members[c])
	}
	return res
}

func component_links(n int, edges [][]int) [][]int {
	sccCheck(n, edges)
	_, order, out := sccOrdered(n, edges)
	pos := make([]int, len(order))
	for i, c := range order {
		pos[c] = i
	}
	links := [][]int{}
	for a := range out {
		for b := range out[a] {
			links = append(links, []int{pos[a], pos[b]})
		}
	}
	sort.Slice(links, func(i, j int) bool {
		if links[i][0] != links[j][0] {
			return links[i][0] < links[j][0]
		}
		return links[i][1] < links[j][1]
	})
	return links
}
