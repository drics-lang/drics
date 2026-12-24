package main

import "fmt"

type Student struct {
	name  string
	score int
}

type Grade int

const (
	A Grade = iota
	B
	C
	D
	F
)

func letter_grades(students []Student) (map[string]Grade, error) {
	out := map[string]Grade{}
	for _, s := range students {
		if s.score < 0 || s.score > 100 {
			return nil, fmt.Errorf("bad score for %s", s.name)
		}
		if _, dup := out[s.name]; dup {
			return nil, fmt.Errorf("duplicate %s", s.name)
		}
		var g Grade
		switch {
		case s.score >= 90:
			g = A
		case s.score >= 80:
			g = B
		case s.score >= 70:
			g = C
		case s.score >= 60:
			g = D
		default:
			g = F
		}
		out[s.name] = g
	}
	return out, nil
}
