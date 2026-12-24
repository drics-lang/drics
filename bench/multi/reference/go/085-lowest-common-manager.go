package main

func chainOf(managers map[string]string, name string) []string {
	known := false
	if _, ok := managers[name]; ok {
		known = true
	}
	for _, v := range managers {
		if v == name {
			known = true
		}
	}
	if !known {
		return nil
	}
	chain := []string{name}
	seen := map[string]bool{name: true}
	cur := name
	for {
		next, ok := managers[cur]
		if !ok {
			return chain
		}
		if seen[next] {
			return nil
		}
		seen[next] = true
		chain = append(chain, next)
		cur = next
	}
}

func lowest_common(managers map[string]string, a string, b string) *string {
	ca, cb := chainOf(managers, a), chainOf(managers, b)
	if ca == nil || cb == nil {
		return nil
	}
	inB := map[string]bool{}
	for _, p := range cb {
		inB[p] = true
	}
	for _, p := range ca {
		if inB[p] {
			found := p
			return &found
		}
	}
	return nil
}
