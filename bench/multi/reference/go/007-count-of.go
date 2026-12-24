package main

func count_of(items []string, target string) int {
	n := 0
	for _, s := range items {
		if s == target {
			n++
		}
	}
	return n
}
