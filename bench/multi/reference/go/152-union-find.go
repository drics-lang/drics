package main

import (
	"fmt"
	"strconv"
	"strings"
)

func ufFind(parent []int, x int) int {
	root := x
	for parent[root] != root {
		root = parent[root]
	}
	for parent[x] != root {
		parent[x], x = root, parent[x]
	}
	return root
}

func run_sets(n int, commands []string) ([]string, error) {
	parent := make([]int, n)
	size := make([]int, n)
	for i := range parent {
		parent[i] = i
		size[i] = 1
	}
	sets := n
	out := []string{}
	arity := map[string]int{"union": 2, "same": 2, "size": 1, "count": 0}
	for ln0, line := range commands {
		ln := ln0 + 1
		w := strings.Split(line, " ")
		ar, ok := arity[w[0]]
		if !ok || len(w) != ar+1 {
			return nil, fmt.Errorf("line %d: bad command", ln)
		}
		args := []int{}
		for _, a := range w[1:] {
			good := len(a) >= 1 && len(a) <= 9
			for i := 0; i < len(a); i++ {
				if a[i] < '0' || a[i] > '9' {
					good = false
				}
			}
			if !good {
				return nil, fmt.Errorf("line %d: bad number", ln)
			}
			v, _ := strconv.Atoi(a)
			if v >= n {
				return nil, fmt.Errorf("line %d: out of range", ln)
			}
			args = append(args, v)
		}
		switch w[0] {
		case "union":
			a, b := ufFind(parent, args[0]), ufFind(parent, args[1])
			if a != b {
				if size[a] < size[b] {
					a, b = b, a
				}
				parent[b] = a
				size[a] += size[b]
				sets--
			}
		case "same":
			if ufFind(parent, args[0]) == ufFind(parent, args[1]) {
				out = append(out, "yes")
			} else {
				out = append(out, "no")
			}
		case "size":
			out = append(out, strconv.Itoa(size[ufFind(parent, args[0])]))
		default:
			out = append(out, strconv.Itoa(sets))
		}
	}
	return out, nil
}

func groups(n int, pairs [][]int) [][]int {
	if n < 0 {
		panic("precondition")
	}
	for _, p := range pairs {
		if len(p) != 2 || p[0] < 0 || p[0] >= n || p[1] < 0 || p[1] >= n {
			panic("precondition")
		}
	}
	parent := make([]int, n)
	for i := range parent {
		parent[i] = i
	}
	for _, p := range pairs {
		a, b := ufFind(parent, p[0]), ufFind(parent, p[1])
		if a < b {
			parent[b] = a
		} else if b < a {
			parent[a] = b
		}
	}
	pos := map[int]int{}
	out := [][]int{}
	for v := 0; v < n; v++ {
		r := ufFind(parent, v)
		k, ok := pos[r]
		if !ok {
			k = len(out)
			pos[r] = k
			out = append(out, []int{})
		}
		out[k] = append(out[k], v)
	}
	return out
}
