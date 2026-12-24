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


_TICK_NEXT = {
    Light.RED: Light.GREEN,
    Light.GREEN: Light.YELLOW,
    Light.YELLOW: Light.RED,
    Light.OFF: Light.OFF,
}


def _step(state: Light, event: Event) -> Light:
    if event is Event.TICK:
        return _TICK_NEXT[state]
    if event is Event.FAULT:
        return Light.OFF
    if event is Event.REPAIR:
        return Light.RED if state is Light.OFF else state
    return state


def run_light(start: Light, events: list[Event]) -> Light:
    state = start
    for event in events:
        state = _step(state, event)
    return state


if __name__ == "__main__":
    assert run_light(Light.RED, [Event.TICK]) == Light.GREEN
    assert run_light(Light.RED, []) == Light.RED
    assert run_light(Light.GREEN, [Event.TICK, Event.TICK]) == Light.RED
    assert run_light(Light.YELLOW, [Event.FAULT, Event.TICK]) == Light.OFF
    assert run_light(Light.OFF, [Event.REPAIR]) == Light.RED
    assert run_light(Light.GREEN, [Event.REPAIR]) == Light.GREEN
    assert run_light(Light.OFF, [Event.TICK]) == Light.OFF
    assert run_light(Light.RED, [Event.FAULT, Event.REPAIR, Event.TICK]) == Light.GREEN
