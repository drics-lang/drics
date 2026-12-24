package main

import "sort"

type Ladder struct {
	steps int
	ways  int
}

func ladderDiff1(a, b string) bool {
	if len(a) != len(b) {
		return false
	}
	d := 0
	for i := 0; i < len(a); i++ {
		if a[i] != b[i] {
			d++
		}
	}
	return d == 1
}

func one_letter_moves(word string, words []string) []string {
	set := map[string]bool{}
	for _, w := range words {
		if ladderDiff1(word, w) {
			set[w] = true
		}
	}
	out := []string{}
	for w := range set {
		out = append(out, w)
	}
	sort.Strings(out)
	return out
}

func ladder(start string, goal string, words []string) Ladder {
	if start == goal {
		return Ladder{1, 1}
	}
	pool := map[string]bool{}
	for _, w := range words {
		if len(w) == len(start) {
			pool[w] = true
		}
	}
	if !pool[goal] {
		return Ladder{0, 0}
	}
	dist := map[string]int{start: 1}
	ways := map[string]int{start: 1}
	frontier := []string{start}
	for len(frontier) > 0 {
		if _, ok := dist[goal]; ok {
			break
		}
		next := []string{}
		for _, u := range frontier {
			b := []byte(u)
			for i := range b {
				orig := b[i]
				for ch := byte('a'); ch <= 'z'; ch++ {
					if ch == orig {
						continue
					}
					b[i] = ch
					v := string(b)
					if pool[v] {
						if _, ok := dist[v]; !ok {
							dist[v] = dist[u] + 1
							ways[v] = 0
							next = append(next, v)
						}
						if dist[v] == dist[u]+1 {
							ways[v] += ways[u]
						}
					}
				}
				b[i] = orig
			}
		}
		frontier = next
	}
	if d, ok := dist[goal]; ok {
		return Ladder{d, ways[goal]}
	}
	return Ladder{0, 0}
}
