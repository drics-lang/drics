package main

func clamp(value int, low int, high int) int {
	if low > high {
		panic("precondition: low <= high")
	}
	if value < low {
		return low
	}
	if value > high {
		return high
	}
	return value
}
