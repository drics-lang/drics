package main

import (
	"container/heap"
	"sort"
)

type intHeap []int

func (h intHeap) Len() int            { return len(h) }
func (h intHeap) Less(i, j int) bool  { return h[i] < h[j] }
func (h intHeap) Swap(i, j int)       { h[i], h[j] = h[j], h[i] }
func (h *intHeap) Push(x interface{}) { *h = append(*h, x.(int)) }
func (h *intHeap) Pop() interface{} {
	o := *h
	x := o[len(o)-1]
	*h = o[:len(o)-1]
	return x
}

type busyRoom struct{ end, room int }
type busyHeap []busyRoom

func (h busyHeap) Len() int { return len(h) }
func (h busyHeap) Less(i, j int) bool {
	if h[i].end != h[j].end {
		return h[i].end < h[j].end
	}
	return h[i].room < h[j].room
}
func (h busyHeap) Swap(i, j int)       { h[i], h[j] = h[j], h[i] }
func (h *busyHeap) Push(x interface{}) { *h = append(*h, x.(busyRoom)) }
func (h *busyHeap) Pop() interface{} {
	o := *h
	x := o[len(o)-1]
	*h = o[:len(o)-1]
	return x
}

func assign_rooms(meetings [][]int) []int {
	for _, m := range meetings {
		if len(m) != 2 || m[0] < 0 || m[0] >= m[1] {
			panic("precondition")
		}
	}
	idx := make([]int, len(meetings))
	for i := range idx {
		idx[i] = i
	}
	sort.SliceStable(idx, func(a, b int) bool { return meetings[idx[a]][0] < meetings[idx[b]][0] })
	free := &intHeap{}
	busy := &busyHeap{}
	rooms := 0
	out := make([]int, len(meetings))
	for _, i := range idx {
		s, e := meetings[i][0], meetings[i][1]
		for busy.Len() > 0 && (*busy)[0].end <= s {
			heap.Push(free, heap.Pop(busy).(busyRoom).room)
		}
		var r int
		if free.Len() > 0 {
			r = heap.Pop(free).(int)
		} else {
			r = rooms
			rooms++
		}
		out[i] = r
		heap.Push(busy, busyRoom{e, r})
	}
	return out
}

func rooms_needed(meetings [][]int) int {
	best := -1
	for _, r := range assign_rooms(meetings) {
		if r > best {
			best = r
		}
	}
	return best + 1
}
