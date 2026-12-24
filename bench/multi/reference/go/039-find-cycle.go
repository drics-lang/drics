package main

type Cycle struct {
	tail   int
	length int
}

func find_cycle(start int, f func(int) int) Cycle {
	at := map[int]int{}
	x, i := start, 0
	for {
		if k, ok := at[x]; ok {
			return Cycle{tail: k, length: i - k}
		}
		at[x] = i
		x = f(x)
		i++
	}
}
