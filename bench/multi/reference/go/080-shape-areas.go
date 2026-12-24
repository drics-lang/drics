package main

type Shape interface{ isShape() }

type Square struct{ side int }

type Rect struct{ width, height int }

type Tri struct{ base, height int }

func (Square) isShape() {}
func (Rect) isShape()   {}
func (Tri) isShape()    {}

func shapeArea(s Shape) int {
	switch x := s.(type) {
	case Square:
		return x.side * x.side
	case Rect:
		return x.width * x.height
	case Tri:
		return x.base * x.height / 2
	}
	return 0
}

func largest_index(shapes []Shape) *int {
	var best *int
	bestArea := 0
	for i, s := range shapes {
		a := shapeArea(s)
		if best == nil || a > bestArea {
			idx := i
			best = &idx
			bestArea = a
		}
	}
	return best
}
