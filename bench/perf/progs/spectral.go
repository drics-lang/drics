package main

import "fmt"

func a(i, j int64) float64 {
	return 1.0 / float64((i+j)*(i+j+1)/2+i+1)
}

func mulAv(v []float64, n int64) []float64 {
	var out []float64
	for i := int64(0); i < n; i++ {
		s := 0.0
		for j := int64(0); j < n; j++ {
			s += a(i, j) * v[j]
		}
		out = append(out, s)
	}
	return out
}

func mulAtv(v []float64, n int64) []float64 {
	var out []float64
	for i := int64(0); i < n; i++ {
		s := 0.0
		for j := int64(0); j < n; j++ {
			s += a(j, i) * v[j]
		}
		out = append(out, s)
	}
	return out
}

func main() {
	n := int64(150)
	u := make([]float64, n)
	for i := range u {
		u[i] = 1.0
	}
	var v []float64
	for range 10 {
		v = mulAtv(mulAv(u, n), n)
		u = mulAtv(mulAv(v, n), n)
	}
	var vbv, vv float64
	for i := int64(0); i < n; i++ {
		vbv += u[i] * v[i]
		vv += v[i] * v[i]
	}
	fmt.Println(int64(vbv / vv * 1000000000.0))
}
