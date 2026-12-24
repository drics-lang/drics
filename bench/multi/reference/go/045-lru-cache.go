package main

import (
	"container/list"
	"fmt"
	"strconv"
	"strings"
)

type lruEntry struct{ key, value int }

func parseNum(s string) (int, bool) {
	d := s
	if len(d) > 0 && (d[0] == '+' || d[0] == '-') {
		d = d[1:]
	}
	if d == "" {
		return 0, false
	}
	for _, c := range d {
		if c < '0' || c > '9' {
			return 0, false
		}
	}
	v, err := strconv.Atoi(s)
	return v, err == nil
}

func lru(capacity int, ops []string) ([]int, error) {
	if capacity <= 0 {
		panic("precondition: capacity > 0")
	}
	order := list.New()
	at := map[int]*list.Element{}
	out := []int{}
	for i, op := range ops {
		n := i + 1
		ws := strings.Fields(op)
		if len(ws) == 0 {
			return nil, fmt.Errorf("op %d: empty op", n)
		}
		if ws[0] != "put" && ws[0] != "get" {
			return nil, fmt.Errorf("op %d: unknown command: %s", n, ws[0])
		}
		if (ws[0] == "put" && len(ws) != 3) || (ws[0] == "get" && len(ws) != 2) {
			return nil, fmt.Errorf("op %d: wrong number of arguments", n)
		}
		k, ok := parseNum(ws[1])
		if !ok {
			return nil, fmt.Errorf("op %d: bad number: %s", n, ws[1])
		}
		if ws[0] == "get" {
			if e, ok := at[k]; ok {
				order.MoveToFront(e)
				out = append(out, e.Value.(*lruEntry).value)
			} else {
				out = append(out, -1)
			}
			continue
		}
		v, ok := parseNum(ws[2])
		if !ok {
			return nil, fmt.Errorf("op %d: bad number: %s", n, ws[2])
		}
		if e, ok := at[k]; ok {
			e.Value.(*lruEntry).value = v
			order.MoveToFront(e)
		} else {
			at[k] = order.PushFront(&lruEntry{k, v})
			if order.Len() > capacity {
				last := order.Back()
				order.Remove(last)
				delete(at, last.Value.(*lruEntry).key)
			}
		}
	}
	return out, nil
}
