#[derive(Debug, Clone, PartialEq)]
struct Game {
    start: i64,
    target: i64,
    win_percent: i64,
    max_rounds: i64,
}

#[derive(Debug, Clone, PartialEq)]
struct RuinStats {
    wins: i64,
    losses: i64,
    unfinished: i64,
    rounds: i64,
    final_state: i64,
}

fn minstd_next(state: i64) -> i64 {
    assert!(1 <= state && state < 2147483647);
    state * 48271 % 2147483647
}

fn simulate_ruin(seed: i64, trials: i64, g: &Game) -> RuinStats {
    assert!(1 <= seed && seed < 2147483647 && trials >= 0 && 0 < g.start && g.start < g.target);
    assert!(0 <= g.win_percent && g.win_percent <= 100 && g.max_rounds >= 0);
    let mut st = RuinStats { wins: 0, losses: 0, unfinished: 0, rounds: 0, final_state: seed };
    let mut state = seed;
    for _ in 0..trials {
        let (mut coins, mut rounds) = (g.start, 0);
        while coins > 0 && coins < g.target && rounds < g.max_rounds {
            state = minstd_next(state);
            coins += if state % 100 < g.win_percent { 1 } else { -1 };
            rounds += 1;
        }
        st.rounds += rounds;
        if coins == g.target {
            st.wins += 1;
        } else if coins == 0 {
            st.losses += 1;
        } else {
            st.unfinished += 1;
        }
    }
    st.final_state = state;
    st
}
