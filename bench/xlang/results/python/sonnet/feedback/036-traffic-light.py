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


def run_light(start: Light, events: list[Event]) -> Light:
    ticks = {
        Light.RED: Light.GREEN,
        Light.GREEN: Light.YELLOW,
        Light.YELLOW: Light.RED,
        Light.OFF: Light.OFF,
    }
    state = start
    for event in events:
        if event is Event.TICK:
            state = ticks[state]
        elif event is Event.FAULT:
            state = Light.OFF
        elif event is Event.REPAIR and state is Light.OFF:
            state = Light.RED
    return state
