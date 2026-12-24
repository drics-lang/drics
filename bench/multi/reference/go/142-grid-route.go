package main

import (
	"container/heap"
	"errors"
	"fmt"
)

type Route struct {
	cost  int
	moves string
}

type gridItem struct{ d, r, c int }
type gridPQ []gridItem

func (p gridPQ) Len() int            { return len(p) }
func (p gridPQ) Less(i, j int) bool  { return p[i].d < p[j].d }
func (p gridPQ) Swap(i, j int)       { p[i], p[j] = p[j], p[i] }
func (p *gridPQ) Push(x interface{}) { *p = append(*p, x.(gridItem)) }
func (p *gridPQ) Pop() interface{} {
	o := *p
	x := o[len(o)-1]
	*p = o[:len(o)-1]
	return x
}

func gridCheck(grid []string) error {
	w := 0
	if len(grid) > 0 {
		w = len(grid[0])
	}
	for _, row := range grid {
		if len(row) != w {
			return errors.New("ragged grid")
		}
	}
	s, g := 0, 0
	for r, row := range grid {
		for c := 0; c < len(row); c++ {
			ch := row[c]
			switch {
			case ch == 'S':
				s++
			case ch == 'G':
				g++
			case ch == '#' || (ch >= '1' && ch <= '9'):
			default:
				return fmt.Errorf("bad cell at %d,%d", r, c)
			}
		}
	}
	if s != 1 {
		return errors.New("need one S")
	}
	if g != 1 {
		return errors.New("need one G")
	}
	return nil
}

func cellCost(ch byte) int {
	if ch == 'S' || ch == 'G' {
		return 1
	}
	return int(ch - '0')
}

func route_costs(grid []string) ([][]int, error) {
	if err := gridCheck(grid); err != nil {
		return nil, err
	}
	h, w := len(grid), len(grid[0])
	dist := make([][]int, h)
	gr, gc := 0, 0
	for r := range dist {
		dist[r] = make([]int, w)
		for c := range dist[r] {
			dist[r][c] = -1
			if grid[r][c] == 'G' {
				gr, gc = r, c
			}
		}
	}
	dist[gr][gc] = 0
	pq := &gridPQ{{0, gr, gc}}
	dirs := [][2]int{{1, 0}, {-1, 0}, {0, 1}, {0, -1}}
	for pq.Len() > 0 {
		it := heap.Pop(pq).(gridItem)
		if it.d > dist[it.r][it.c] {
			continue
		}
		nd := it.d + cellCost(grid[it.r][it.c])
		for _, d := range dirs {
			rr, cc := it.r+d[0], it.c+d[1]
			if rr >= 0 && rr < h && cc >= 0 && cc < w && grid[rr][cc] != '#' {
				if dist[rr][cc] == -1 || nd < dist[rr][cc] {
					dist[rr][cc] = nd
					heap.Push(pq, gridItem{nd, rr, cc})
				}
			}
		}
	}
	return dist, nil
}

func cheapest_route(grid []string) (Route, error) {
	dist, err := route_costs(grid)
	if err != nil {
		return Route{}, err
	}
	h, w := len(grid), len(grid[0])
	r, c := 0, 0
	for i := 0; i < h; i++ {
		for j := 0; j < w; j++ {
			if grid[i][j] == 'S' {
				r, c = i, j
			}
		}
	}
	if dist[r][c] < 0 {
		return Route{}, errors.New("no route")
	}
	total := dist[r][c]
	moves := []byte{}
	type mv struct {
		m      byte
		dr, dc int
	}
	order := []mv{{'D', 1, 0}, {'L', 0, -1}, {'R', 0, 1}, {'U', -1, 0}}
	for grid[r][c] != 'G' {
		for _, m := range order {
			rr, cc := r+m.dr, c+m.dc
			if rr >= 0 && rr < h && cc >= 0 && cc < w && dist[rr][cc] >= 0 &&
				cellCost(grid[rr][cc])+dist[rr][cc] == dist[r][c] {
				moves = append(moves, m.m)
				r, c = rr, cc
				break
			}
		}
	}
	return Route{total, string(moves)}, nil
}
