package main

const fibModulus = 999983

// fibPair returns (F(n), F(n+1)) modulo fibModulus by fast doubling.
func fibPair(n int) (int, int) {
	if n == 0 {
		return 0, 1
	}
	a, b := fibPair(n / 2)
	c := a * ((2*b - a + fibModulus) % fibModulus) % fibModulus
	d := (a*a + b*b) % fibModulus
	if n%2 == 0 {
		return c, d
	}
	return d, (c + d) % fibModulus
}

func fib_mod(n int) int {
	f, _ := fibPair(n)
	return f
}
