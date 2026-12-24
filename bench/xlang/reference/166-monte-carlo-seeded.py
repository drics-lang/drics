from dataclasses import dataclass


@dataclass
class Game:
    start: int
    target: int
    win_percent: int
    max_rounds: int


@dataclass
class RuinStats:
    wins: int
    losses: int
    unfinished: int
    rounds: int
    final_state: int


def minstd_next(state: int) -> int:
    assert 1 <= state < 2147483647
    return state * 48271 % 2147483647


def simulate_ruin(seed: int, trials: int, g: Game) -> RuinStats:
    assert 1 <= seed < 2147483647 and trials >= 0 and 0 < g.start < g.target
    assert 0 <= g.win_percent <= 100 and g.max_rounds >= 0
    st = RuinStats(0, 0, 0, 0, seed)
    state = seed
    for _ in range(trials):
        coins, rounds = g.start, 0
        while 0 < coins < g.target and rounds < g.max_rounds:
            state = minstd_next(state)
            coins += 1 if state % 100 < g.win_percent else -1
            rounds += 1
        st.rounds += rounds
        if coins == g.target:
            st.wins += 1
        elif coins == 0:
            st.losses += 1
        else:
            st.unfinished += 1
    st.final_state = state
    return st
