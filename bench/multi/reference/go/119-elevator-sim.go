package main

type Call struct {
	at    int
	floor int
}

type Stop struct {
	tick  int
	floor int
}

func elevator_stops(start int, calls []Call) []Stop {
	last := -1
	for _, c := range calls {
		if c.at > last {
			last = c.at
		}
	}
	pending := map[int]bool{}
	floor, dir := start, 0
	stops := []Stop{}
	for t := 0; t <= last || len(pending) > 0; t++ {
		for _, c := range calls {
			if c.at == t {
				pending[c.floor] = true
			}
		}
		if pending[floor] {
			delete(pending, floor)
			stops = append(stops, Stop{tick: t, floor: floor})
			continue
		}
		if len(pending) == 0 {
			dir = 0
			continue
		}
		hasAbove, hasBelow := false, false
		above, below := 0, 0
		for f := range pending {
			if f > floor && (!hasAbove || f < above) {
				above, hasAbove = f, true
			}
			if f < floor && (!hasBelow || f > below) {
				below, hasBelow = f, true
			}
		}
		keep := (dir == 1 && hasAbove) || (dir == -1 && hasBelow)
		if !keep {
			switch {
			case hasAbove && hasBelow:
				if above-floor <= floor-below {
					dir = 1
				} else {
					dir = -1
				}
			case hasAbove:
				dir = 1
			default:
				dir = -1
			}
		}
		floor += dir
	}
	return stops
}
