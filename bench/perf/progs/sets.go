// Go has no set type: a map[int64]struct{}, with union, intersection and difference as loops.
// Like map.go, it is a hash table.
package main

import "fmt"

type set map[int64]struct{}

func union(a, b set) set {
	out := set{}
	for v := range a {
		out[v] = struct{}{}
	}
	for v := range b {
		out[v] = struct{}{}
	}
	return out
}

func intersection(a, b set) set {
	out := set{}
	for v := range a {
		if _, ok := b[v]; ok {
			out[v] = struct{}{}
		}
	}
	return out
}

func difference(a, b set) set {
	out := set{}
	for v := range a {
		if _, ok := b[v]; !ok {
			out[v] = struct{}{}
		}
	}
	return out
}

func main() {
	seed := int64(9)
	var total, hits, commonSum int64
	for r := 0; r < 3; r++ {
		a := set{}
		b := set{}
		for k := 0; k < 40000; k++ {
			seed = (seed*1103515245 + 12345) % 2147483648
			a[(seed/16)%100000] = struct{}{}
			seed = (seed*1103515245 + 12345) % 2147483648
			b[(seed/16)%100000] = struct{}{}
		}
		u := union(a, b)
		x := intersection(a, b)
		d := difference(a, b)
		total += int64(len(u) + 3*len(x) + 7*len(d))
		for v := range x {
			commonSum += v
		}
		for v := int64(0); v < 100000; v++ {
			_, inA := a[v]
			_, inB := b[v]
			if inA && !inB {
				hits++
			}
		}
	}
	fmt.Println(total, hits, commonSum)
}
