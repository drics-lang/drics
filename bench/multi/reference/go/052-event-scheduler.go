package main

import (
	"container/heap"
	"fmt"
)

type Event struct {
	time int
	name string
}

type pending struct {
	e   Event
	seq int
}

type evHeap []pending

func (h evHeap) Len() int { return len(h) }
func (h evHeap) Less(i, j int) bool {
	return h[i].e.time < h[j].e.time || (h[i].e.time == h[j].e.time && h[i].seq < h[j].seq)
}
func (h evHeap) Swap(i, j int) { h[i], h[j] = h[j], h[i] }
func (h *evHeap) Push(x any)   { *h = append(*h, x.(pending)) }
func (h *evHeap) Pop() any {
	old := *h
	x := old[len(old)-1]
	*h = old[:len(old)-1]
	return x
}

func simulate(start []Event, handler func(Event) []Event, limit int) ([]string, error) {
	if limit <= 0 {
		panic("precondition: limit > 0")
	}
	h := &evHeap{}
	seq := 0
	for _, e := range start {
		heap.Push(h, pending{e, seq})
		seq++
	}
	log := []string{}
	taken := 0
	for h.Len() > 0 {
		if taken == limit {
			return nil, fmt.Errorf("stopped after %d events", limit)
		}
		e := heap.Pop(h).(pending).e
		taken++
		log = append(log, fmt.Sprintf("%d %s", e.time, e.name))
		for _, f := range handler(e) {
			if f.time < e.time {
				return nil, fmt.Errorf("%s at %d schedules %s at %d in the past", e.name, e.time, f.name, f.time)
			}
			heap.Push(h, pending{f, seq})
			seq++
		}
	}
	return log, nil
}
