package main

type Car struct {
	at   int
	lane string
}

var trafficNames = []string{"NS green", "NS yellow", "EW green", "EW yellow"}

func trafficRun(green_ns, green_ew, yellow int, cars []Car, ticks int) ([]int, []string) {
	if green_ns < 1 || green_ew < 1 || yellow < 1 || ticks < 0 {
		panic("precondition")
	}
	lanes := map[string]int{"N": 0, "S": 1, "E": 2, "W": 3}
	for _, c := range cars {
		if _, ok := lanes[c.lane]; !ok || c.at < 0 {
			panic("precondition")
		}
	}
	length := []int{green_ns, yellow, green_ew, yellow}
	arrivals := map[int][]int{}
	for i, c := range cars {
		arrivals[c.at] = append(arrivals[c.at], i)
	}
	var q [4][]int
	left := make([]int, len(cars))
	for i := range left {
		left[i] = -1
	}
	log := []string{}
	phase, remaining := 0, green_ns
	for t := 0; t < ticks; t++ {
		for _, i := range arrivals[t] {
			l := lanes[cars[i].lane]
			q[l] = append(q[l], i)
		}
		log = append(log, trafficNames[phase])
		road, other := 0, 2
		if phase == 2 {
			road, other = 2, 0
		}
		green := phase == 0 || phase == 2
		if green {
			for _, l := range []int{road, road + 1} {
				if len(q[l]) > 0 {
					left[q[l][0]] = t
					q[l] = q[l][1:]
				}
			}
		}
		remaining--
		change := remaining == 0
		if green && !change && len(q[road]) == 0 && len(q[road+1]) == 0 &&
			(len(q[other]) > 0 || len(q[other+1]) > 0) {
			change = true
		}
		if change {
			phase = (phase + 1) % 4
			remaining = length[phase]
		}
	}
	return left, log
}

func traffic(green_ns int, green_ew int, yellow int, cars []Car, ticks int) []int {
	l, _ := trafficRun(green_ns, green_ew, yellow, cars, ticks)
	return l
}

func light_log(green_ns int, green_ew int, yellow int, cars []Car, ticks int) []string {
	_, g := trafficRun(green_ns, green_ew, yellow, cars, ticks)
	return g
}
