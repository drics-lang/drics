package main

func shortest_steps(grid []string) *int {
	h := len(grid)
	if h == 0 {
		return nil
	}
	w := len(grid[0])
	dist := make([]int, h*w)
	for i := range dist {
		dist[i] = -1
	}
	queue := []int{}
	for r := 0; r < h; r++ {
		for c := 0; c < w; c++ {
			if grid[r][c] == 'S' {
				dist[r*w+c] = 0
				queue = append(queue, r*w+c)
			}
		}
	}
	moves := [4][2]int{{1, 0}, {-1, 0}, {0, 1}, {0, -1}}
	for head := 0; head < len(queue); head++ {
		cell := queue[head]
		r, c := cell/w, cell%w
		if grid[r][c] == 'E' {
			d := dist[cell]
			return &d
		}
		for _, m := range moves {
			nr, nc := r+m[0], c+m[1]
			if nr < 0 || nc < 0 || nr >= h || nc >= w || grid[nr][nc] == '#' {
				continue
			}
			k := nr*w + nc
			if dist[k] < 0 {
				dist[k] = dist[cell] + 1
				queue = append(queue, k)
			}
		}
	}
	return nil
}
