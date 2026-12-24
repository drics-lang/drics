package main

func first_repeated(items []string) *string {
	seen := map[string]bool{}
	for _, s := range items {
		if seen[s] {
			return &s
		}
		seen[s] = true
	}
	return nil
}
