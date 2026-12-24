package main

func char_histogram(text string) map[string]int {
	counts := map[string]int{}
	for _, c := range text {
		if c == ' ' || c == '\n' {
			continue
		}
		if c >= 'A' && c <= 'Z' {
			c += 'a' - 'A'
		}
		counts[string(c)]++
	}
	return counts
}
