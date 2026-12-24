import assert from "node:assert";

export interface Game {
  start: number;
  target: number;
  win_percent: number;
  max_rounds: number;
}

export interface RuinStats {
  wins: number;
  losses: number;
  unfinished: number;
  rounds: number;
  final_state: number;
}

export function minstd_next(state: number): number {
  assert(1 <= state && state < 2147483647);
  return (state * 48271) % 2147483647;
}

export function simulate_ruin(seed: number, trials: number, g: Game): RuinStats {
  assert(1 <= seed && seed < 2147483647 && trials >= 0 && 0 < g.start && g.start < g.target
    && 0 <= g.win_percent && g.win_percent <= 100 && g.max_rounds >= 0);
  const st: RuinStats = { wins: 0, losses: 0, unfinished: 0, rounds: 0, final_state: seed };
  let state = seed;
  for (let t = 0; t < trials; t++) {
    let coins = g.start, rounds = 0;
    while (coins > 0 && coins < g.target && rounds < g.max_rounds) {
      state = minstd_next(state);
      coins += state % 100 < g.win_percent ? 1 : -1;
      rounds++;
    }
    st.rounds += rounds;
    if (coins === g.target) st.wins++;
    else if (coins === 0) st.losses++;
    else st.unfinished++;
  }
  st.final_state = state;
  return st;
}
