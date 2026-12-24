from enum import Enum, auto


class Light(Enum):
    RED = auto()
    GREEN = auto()
    YELLOW = auto()
    OFF = auto()


class Event(Enum):
    TICK = auto()
    FAULT = auto()
    REPAIR = auto()


def _step(state: Light, event: Event) -> Light:
    """Return the state that follows `state` after handling `event`."""
    if event is Event.TICK:
        if state is Light.RED:
            return Light.GREEN
        if state is Light.GREEN:
            return Light.YELLOW
        if state is Light.YELLOW:
            return Light.RED
        return state
    if event is Event.FAULT:
        return Light.OFF
    if event is Event.REPAIR:
        return Light.RED if state is Light.OFF else state
    raise ValueError(f"unknown event: {event!r}")


def run_light(start: Light, events: list[Event]) -> Light:
    """Apply `events` in order to a light in state `start`; return the final state."""
    state = start
    for event in events:
        state = _step(state, event)
    return state


if __name__ == "__main__":
    assert run_light(Light.RED, [Event.TICK]) == Light.GREEN
    assert run_light(Light.RED, []) == Light.RED
    assert run_light(Light.GREEN, [Event.TICK, Event.TICK]) == Light.RED
    assert run_light(Light.OFF, [Event.TICK]) == Light.OFF
    assert run_light(Light.OFF, []) == Light.OFF
    assert run_light(Light.OFF, [Event.REPAIR]) == Light.RED
    assert run_light(Light.YELLOW, [Event.REPAIR]) == Light.YELLOW
    assert run_light(Light.OFF, [Event.FAULT]) == Light.OFF
    assert run_light(
        Light.GREEN, [Event.FAULT, Event.TICK, Event.REPAIR, Event.TICK]
    ) == Light.GREEN
    print("All tests passed.")
