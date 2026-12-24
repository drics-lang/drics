package main

func fixed_point(f func(int) int, start int, limit int) *int {
	v := start
	for i := 0; i < limit; i++ {
		w := f(v)
		if w == v {
			return &v
		}
		v = w
	}
	return nil
}
