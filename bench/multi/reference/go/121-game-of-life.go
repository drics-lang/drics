package main

func life(grid []string, steps int) []string {
	if steps < 0 {
		panic("precondition: steps >= 0")
	}
	g := make([][]bool, len(grid))
	for r, row := range grid {
		for _, c := range row {
			g[r] = append(g[r], c == '#')
		}
	}
	h := len(g)
	for s := 0; s < steps; s++ {
		next := make([][]bool, h)
		for r := 0; r < h; r++ {
			w := len(g[r])
			next[r] = make([]bool, w)
			for c := 0; c < w; c++ {
				n := 0
				for dr := -1; dr <= 1; dr++ {
					for dc := -1; dc <= 1; dc++ {
						rr, cc := r+dr, c+dc
						if (dr != 0 || dc != 0) && rr >= 0 && rr < h && cc >= 0 && cc < w && g[rr][cc] {
							n++
						}
					}
				}
				next[r][c] = n == 3 || (g[r][c] && n == 2)
			}
		}
		g = next
	}
	out := make([]string, h)
	for r, row := range g {
		b := make([]byte, len(row))
		for c, alive := range row {
			if alive {
				b[c] = '#'
			} else {
				b[c] = '.'
			}
		}
		out[r] = string(b)
	}
	return out
}
