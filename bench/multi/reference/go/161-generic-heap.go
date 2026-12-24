package main

import "cmp"

// heap is a binary heap in a slice; before(a, b) is true when a belongs nearer the top.
type heap[T any] struct {
	items  []T
	before func(a, b T) bool
}

func (h *heap[T]) push(x T) {
	h.items = append(h.items, x)
	i := len(h.items) - 1
	for i > 0 {
		p := (i - 1) / 2
		if !h.before(h.items[i], h.items[p]) {
			break
		}
		h.items[i], h.items[p] = h.items[p], h.items[i]
		i = p
	}
}

func (h *heap[T]) pop() T {
	top := h.items[0]
	n := len(h.items) - 1
	h.items[0] = h.items[n]
	h.items = h.items[:n]
	i := 0
	for {
		l, r, b := 2*i+1, 2*i+2, i
		if l < n && h.before(h.items[l], h.items[b]) {
			b = l
		}
		if r < n && h.before(h.items[r], h.items[b]) {
			b = r
		}
		if b == i {
			break
		}
		h.items[i], h.items[b] = h.items[b], h.items[i]
		i = b
	}
	return top
}

func medians[T cmp.Ordered](xs []T) []T {
	lower := &heap[T]{before: func(a, b T) bool { return a > b }}
	upper := &heap[T]{before: func(a, b T) bool { return a < b }}
	out := make([]T, 0, len(xs))
	for _, x := range xs {
		if len(lower.items) == 0 || x <= lower.items[0] {
			lower.push(x)
		} else {
			upper.push(x)
		}
		if len(lower.items) > len(upper.items)+1 {
			upper.push(lower.pop())
		} else if len(upper.items) > len(lower.items) {
			lower.push(upper.pop())
		}
		out = append(out, lower.items[0])
	}
	return out
}

func running_medians_int(xs []int) []int { return medians(xs) }

func running_medians_str(xs []string) []string { return medians(xs) }
