package main

import (
	"container/heap"
	"sort"
)

type Customer struct {
	arrive  int
	service int
	vip     bool
}

type Visit struct {
	start  int
	teller int
}

type pair struct{ a, b int }
type pairHeap []pair

func (h pairHeap) Len() int { return len(h) }
func (h pairHeap) Less(i, j int) bool {
	if h[i].a != h[j].a {
		return h[i].a < h[j].a
	}
	return h[i].b < h[j].b
}
func (h pairHeap) Swap(i, j int)       { h[i], h[j] = h[j], h[i] }
func (h *pairHeap) Push(x interface{}) { *h = append(*h, x.(pair)) }
func (h *pairHeap) Pop() interface{} {
	o := *h
	x := o[len(o)-1]
	*h = o[:len(o)-1]
	return x
}

func pairLess(x, y pair) bool { return x.a < y.a || (x.a == y.a && x.b < y.b) }

func bankRun(tellers, patience int, customers []Customer) ([]Visit, []int) {
	if tellers < 1 || patience < 0 {
		panic("precondition")
	}
	for _, c := range customers {
		if c.arrive < 0 || c.service < 1 {
			panic("precondition")
		}
	}
	order := make([]int, len(customers))
	for i := range order {
		order[i] = i
	}
	sort.SliceStable(order, func(x, y int) bool { return customers[order[x]].arrive < customers[order[y]].arrive })
	free := &pairHeap{}
	for i := 0; i < tellers; i++ {
		heap.Push(free, pair{i, 0})
	}
	busy := &pairHeap{} // (finish, teller)
	vips, regs := &pairHeap{}, &pairHeap{}
	out := make([]Visit, len(customers))
	used := make([]int, tellers)
	k := 0
	for k < len(order) || vips.Len()+regs.Len() > 0 {
		var t int
		hasT := false
		if k < len(order) {
			t, hasT = customers[order[k]].arrive, true
		}
		if vips.Len()+regs.Len() > 0 && busy.Len() > 0 && (!hasT || (*busy)[0].a < t) {
			t = (*busy)[0].a
		}
		for busy.Len() > 0 && (*busy)[0].a <= t {
			heap.Push(free, pair{heap.Pop(busy).(pair).b, 0})
		}
		for k < len(order) && customers[order[k]].arrive == t {
			i := order[k]
			if customers[i].vip {
				heap.Push(vips, pair{customers[i].arrive, i})
			} else {
				heap.Push(regs, pair{customers[i].arrive, i})
			}
			k++
		}
		for free.Len() > 0 && vips.Len()+regs.Len() > 0 {
			var best *pairHeap
			if vips.Len() > 0 {
				best = vips
			}
			if regs.Len() > 0 && t-(*regs)[0].a >= patience && (best == nil || pairLess((*regs)[0], (*vips)[0])) {
				best = regs
			}
			if best == nil {
				best = regs
			}
			i := heap.Pop(best).(pair).b
			tel := heap.Pop(free).(pair).a
			out[i] = Visit{t, tel}
			used[tel] += customers[i].service
			heap.Push(busy, pair{t + customers[i].service, tel})
		}
	}
	return out, used
}

func serve_bank(tellers int, patience int, customers []Customer) []Visit {
	v, _ := bankRun(tellers, patience, customers)
	return v
}

func teller_busy(tellers int, patience int, customers []Customer) []int {
	_, u := bankRun(tellers, patience, customers)
	return u
}
