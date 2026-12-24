package main

func seeded_shuffle(items []string, seed int) []string {
	if seed < 1 || seed >= 2147483647 {
		panic("precondition: 1 <= seed < 2147483647")
	}
	xs := append([]string{}, items...)
	state := seed
	for i := len(xs) - 1; i >= 1; i-- {
		state = state * 48271 % 2147483647
		j := state % (i + 1)
		xs[i], xs[j] = xs[j], xs[i]
	}
	return xs
}
