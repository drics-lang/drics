package main

func common_prefix(words []string) *string {
	if len(words) == 0 {
		return nil
	}
	prefix := []rune(words[0])
	for _, w := range words[1:] {
		cs := []rune(w)
		k := 0
		for k < len(prefix) && k < len(cs) && prefix[k] == cs[k] {
			k++
		}
		prefix = prefix[:k]
	}
	s := string(prefix)
	return &s
}
