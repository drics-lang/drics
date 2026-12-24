package main

func count_islands(grid [][]int) int {
	seen := make([][]bool, len(grid))
	for i := range grid {
		seen[i] = make([]bool, len(grid[i]))
	}
	n := 0
	for i := range grid {
		for j := range grid[i] {
			if grid[i][j] != 1 || seen[i][j] {
				continue
			}
			n++
			stack := [][2]int{{i, j}}
			seen[i][j] = true
			for len(stack) > 0 {
				c := stack[len(stack)-1]
				stack = stack[:len(stack)-1]
				for _, d := range [][2]int{{1, 0}, {-1, 0}, {0, 1}, {0, -1}} {
					r, k := c[0]+d[0], c[1]+d[1]
					if r >= 0 && r < len(grid) && k >= 0 && k < len(grid[r]) && grid[r][k] == 1 && !seen[r][k] {
						seen[r][k] = true
						stack = append(stack, [2]int{r, k})
					}
				}
			}
		}
	}
	return n
}
