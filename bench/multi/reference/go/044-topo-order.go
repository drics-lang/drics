package main

import (
	"container/heap"
	"errors"
	"sort"
	"strings"
)

type strHeap []string

func (h strHeap) Len() int           { return len(h) }
func (h strHeap) Less(i, j int) bool { return h[i] < h[j] }
func (h strHeap) Swap(i, j int)      { h[i], h[j] = h[j], h[i] }
func (h *strHeap) Push(x any)        { *h = append(*h, x.(string)) }
func (h *strHeap) Pop() any {
	old := *h
	x := old[len(old)-1]
	*h = old[:len(old)-1]
	return x
}

type Job struct {
	name string
	deps []string
}

func build_order(jobs []Job) ([]string, error) {
	known := map[string]bool{}
	for _, j := range jobs {
		if known[j.name] {
			return nil, errors.New("duplicate job: " + j.name)
		}
		known[j.name] = true
	}
	for _, j := range jobs {
		for _, d := range j.deps {
			if !known[d] {
				return nil, errors.New("unknown dependency: " + d + " of " + j.name)
			}
		}
	}
	indeg := map[string]int{}
	users := map[string][]string{}
	for _, j := range jobs {
		uniq := map[string]bool{}
		for _, d := range j.deps {
			if !uniq[d] {
				uniq[d] = true
				indeg[j.name]++
				users[d] = append(users[d], j.name)
			}
		}
	}
	h := &strHeap{}
	for _, j := range jobs {
		if indeg[j.name] == 0 {
			heap.Push(h, j.name)
		}
	}
	out := []string{}
	placed := map[string]bool{}
	for h.Len() > 0 {
		n := heap.Pop(h).(string)
		out = append(out, n)
		placed[n] = true
		for _, u := range users[n] {
			indeg[u]--
			if indeg[u] == 0 {
				heap.Push(h, u)
			}
		}
	}
	if len(out) < len(jobs) {
		rest := []string{}
		for _, j := range jobs {
			if !placed[j.name] {
				rest = append(rest, j.name)
			}
		}
		sort.Strings(rest)
		return nil, errors.New("cannot order: " + strings.Join(rest, ", "))
	}
	return out, nil
}
