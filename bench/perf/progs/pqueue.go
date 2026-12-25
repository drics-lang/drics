package main

import (
	"container/heap"
	"fmt"
)

type event struct{ t, id int64 }

// eventHeap is a min-heap of events by (t, id), for container/heap.
type eventHeap []event

func (h eventHeap) Len() int { return len(h) }
func (h eventHeap) Less(i, j int) bool {
	return h[i].t < h[j].t || (h[i].t == h[j].t && h[i].id < h[j].id)
}
func (h eventHeap) Swap(i, j int) { h[i], h[j] = h[j], h[i] }
func (h *eventHeap) Push(x any)   { *h = append(*h, x.(event)) }
func (h *eventHeap) Pop() any {
	old := *h
	n := len(old)
	x := old[n-1]
	*h = old[:n-1]
	return x
}

func main() {
	h := &eventHeap{}
	seed := int64(3)
	nextID := int64(0)
	for nextID < 1000 {
		seed = (seed*1103515245 + 12345) % 2147483648
		heap.Push(h, event{(seed / 65536) % 1000, nextID})
		nextID++
	}
	var checksum, last int64
	for s := 0; s < 150_000; s++ {
		e := heap.Pop(h).(event)
		checksum = (checksum + e.t*(e.id%7+1)) % 1000000007
		last = e.t
		seed = (seed*1103515245 + 12345) % 2147483648
		heap.Push(h, event{e.t + 1 + (seed/65536)%1000, nextID})
		nextID++
	}
	fmt.Println(checksum, last, h.Len())
}
