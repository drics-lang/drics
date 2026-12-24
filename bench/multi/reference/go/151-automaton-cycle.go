package main

type Repeat struct {
	start  int
	period int
}

func caCheck(rule int, cells string) {
	if rule < 0 || rule > 255 || len(cells) == 0 {
		panic("precondition")
	}
	for i := 0; i < len(cells); i++ {
		if cells[i] != '#' && cells[i] != '.' {
			panic("precondition")
		}
	}
}

func caStep(rule int, cells string) string {
	n := len(cells)
	out := make([]byte, n)
	on := func(i int) int {
		if cells[(i+n)%n] == '#' {
			return 1
		}
		return 0
	}
	for i := 0; i < n; i++ {
		k := 4*on(i-1) + 2*on(i) + on(i+1)
		if rule>>k&1 == 1 {
			out[i] = '#'
		} else {
			out[i] = '.'
		}
	}
	return string(out)
}

func next_row(rule int, cells string) string {
	caCheck(rule, cells)
	return caStep(rule, cells)
}

func find_repeat(rule int, cells string) Repeat {
	caCheck(rule, cells)
	seen := map[string]int{}
	g, row := 0, cells
	for {
		if s, ok := seen[row]; ok {
			return Repeat{s, g - s}
		}
		seen[row] = g
		row = caStep(rule, row)
		g++
	}
}
