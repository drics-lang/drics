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
    s = start
    nxt = {Light.RED: Light.GREEN, Light.GREEN: Light.YELLOW, Light.YELLOW: Light.RED, Light.OFF: Light.OFF}
    for e in events:
        if e == Event.TICK:
            s = nxt[s]
        elif e == Event.FAULT:
            s = Light.OFF
        elif s == Light.OFF:
            s = Light.RED
    return s
