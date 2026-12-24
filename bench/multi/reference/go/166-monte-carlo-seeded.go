package main

type Game struct {
	start       int
	target      int
	win_percent int
	max_rounds  int
}

type RuinStats struct {
	wins        int
	losses      int
	unfinished  int
	rounds      int
	final_state int
}

func minstd_next(state int) int {
	if state < 1 || state >= 2147483647 {
		panic("precondition failed: 1 <= state < 2147483647")
	}
	return state * 48271 % 2147483647
}

func simulate_ruin(seed int, trials int, g Game) RuinStats {
	if seed < 1 || seed >= 2147483647 || trials < 0 || g.start <= 0 || g.start >= g.target ||
		g.win_percent < 0 || g.win_percent > 100 || g.max_rounds < 0 {
		panic("precondition failed")
	}
	st := RuinStats{}
	state := seed
	for t := 0; t < trials; t++ {
		coins, rounds := g.start, 0
		for coins > 0 && coins < g.target && rounds < g.max_rounds {
			state = minstd_next(state)
			if state%100 < g.win_percent {
				coins++
			} else {
				coins--
			}
			rounds++
		}
		st.rounds += rounds
		switch coins {
		case g.target:
			st.wins++
		case 0:
			st.losses++
		default:
			st.unfinished++
		}
	}
	st.final_state = state
	return st
}
