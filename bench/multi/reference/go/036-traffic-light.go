package main

type Light int

const (
	Red Light = iota
	Green
	Yellow
	Off
)

type Event int

const (
	Tick Event = iota
	Fault
	Repair
)

func run_light(start Light, events []Event) Light {
	s := start
	for _, e := range events {
		switch e {
		case Tick:
			switch s {
			case Red:
				s = Green
			case Green:
				s = Yellow
			case Yellow:
				s = Red
			}
		case Fault:
			s = Off
		case Repair:
			if s == Off {
				s = Red
			}
		}
	}
	return s
}
