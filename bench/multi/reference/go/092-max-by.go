package main

func max_by(words []string, key func(string) int) *string {
	var best *string
	bestKey := 0
	for i := range words {
		k := key(words[i])
		if best == nil || k > bestKey {
			w := words[i]
			best, bestKey = &w, k
		}
	}
	return best
}
