package main

import (
	"container/heap"
	"sort"
	"strconv"
	"strings"
)

type lfuEntry struct{ count, last, key int }
type lfuHeap []lfuEntry

func (h lfuHeap) Len() int { return len(h) }
func (h lfuHeap) Less(i, j int) bool {
	if h[i].count != h[j].count {
		return h[i].count < h[j].count
	}
	return h[i].last < h[j].last
}
func (h lfuHeap) Swap(i, j int)       { h[i], h[j] = h[j], h[i] }
func (h *lfuHeap) Push(x interface{}) { *h = append(*h, x.(lfuEntry)) }
func (h *lfuHeap) Pop() interface{} {
	o := *h
	x := o[len(o)-1]
	*h = o[:len(o)-1]
	return x
}

func lfuRun(capacity int, ops []string) ([]int, []int) {
	if capacity < 1 {
		panic("precondition")
	}
	val, cnt, last := map[int]int{}, map[int]int{}, map[int]int{}
	h := &lfuHeap{}
	out := []int{}
	for t, op := range ops {
		w := strings.Fields(op)
		k, _ := strconv.Atoi(w[1])
		if w[0] == "get" {
			v, ok := val[k]
			if !ok {
				out = append(out, -1)
				continue
			}
			out = append(out, v)
			cnt[k]++
		} else {
			if _, ok := val[k]; ok {
				cnt[k]++
			} else {
				if len(val) >= capacity {
					for {
						e := heap.Pop(h).(lfuEntry)
						if _, ok := val[e.key]; ok && cnt[e.key] == e.count && last[e.key] == e.last {
							delete(val, e.key)
							delete(cnt, e.key)
							delete(last, e.key)
							break
						}
					}
				}
				cnt[k] = 1
			}
			v, _ := strconv.Atoi(w[2])
			val[k] = v
		}
		last[k] = t
		heap.Push(h, lfuEntry{cnt[k], t, k})
	}
	keys := []int{}
	for k := range val {
		keys = append(keys, k)
	}
	sort.Slice(keys, func(i, j int) bool {
		a, b := keys[i], keys[j]
		if cnt[a] != cnt[b] {
			return cnt[a] < cnt[b]
		}
		return last[a] < last[b]
	})
	return out, keys
}

func lfu_gets(capacity int, ops []string) []int {
	o, _ := lfuRun(capacity, ops)
	return o
}

func lfu_order(capacity int, ops []string) []int {
	_, k := lfuRun(capacity, ops)
	return k
}
