package main

import "errors"

func spiral_order(grid [][]int) ([]int, error) {
	out := []int{}
	if len(grid) == 0 {
		return out, nil
	}
	w := len(grid[0])
	for _, r := range grid {
		if len(r) != w {
			return nil, errors.New("ragged grid")
		}
	}
	top, bottom, left, right := 0, len(grid)-1, 0, w-1
	for top <= bottom && left <= right {
		for c := left; c <= right; c++ {
			out = append(out, grid[top][c])
		}
		for r := top + 1; r <= bottom; r++ {
			out = append(out, grid[r][right])
		}
		if top < bottom {
			for c := right - 1; c >= left; c-- {
				out = append(out, grid[bottom][c])
			}
		}
		if left < right {
			for r := bottom - 1; r > top; r-- {
				out = append(out, grid[r][left])
			}
		}
		top, bottom, left, right = top+1, bottom-1, left+1, right-1
	}
	return out, nil
}
