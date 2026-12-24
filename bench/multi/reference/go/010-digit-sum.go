package main

func digit_sum(n int) int {
	if n < 0 {
		n = -n
	}
	s := 0
	for n > 0 {
		s += n % 10
		n /= 10
	}
	if s < 0 {
		panic("postcondition: result >= 0")
	}
	return s
}
