package main

func minstd(seed int, count int) []int {
	if !(seed >= 1 && seed < 2147483647 && count >= 0) {
		panic("precondition: 1 <= seed < 2147483647 and count >= 0")
	}
	out := make([]int, 0, count)
	state := seed
	for i := 0; i < count; i++ {
		state = state * 48271 % 2147483647
		out = append(out, state)
	}
	return out
}
