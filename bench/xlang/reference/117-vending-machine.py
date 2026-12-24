from dataclasses import dataclass
from enum import Enum, auto


@dataclass
class VmEvent:
    kind: str
    amount: int


class VmState(Enum):
    IDLE = auto()
    COLLECTING = auto()
    SOLD_OUT = auto()


@dataclass
class Vending:
    state: VmState
    credit: int
    stock: int
    returned: int


def run_vending(price: int, stock: int, events: list[VmEvent]) -> Vending:
    m = Vending(VmState.SOLD_OUT if stock == 0 else VmState.IDLE, 0, stock, 0)
    for n, e in enumerate(events):
        if e.kind == "coin":
            if e.amount not in (5, 10, 25):
                raise ValueError(f"bad coin at {n}")
            if m.state == VmState.SOLD_OUT:
                m.returned += e.amount
            else:
                m.credit += e.amount
                m.state = VmState.COLLECTING
        elif e.kind == "buy":
            if m.state == VmState.COLLECTING and m.credit >= price:
                m.stock -= 1
                m.returned += m.credit - price
                m.credit = 0
                m.state = VmState.SOLD_OUT if m.stock == 0 else VmState.IDLE
        elif e.kind == "refund":
            m.returned += m.credit
            m.credit = 0
            if m.state == VmState.COLLECTING:
                m.state = VmState.IDLE
        elif e.kind == "restock":
            if e.amount < 1:
                raise ValueError(f"bad restock at {n}")
            m.stock += e.amount
            if m.state == VmState.SOLD_OUT:
                m.state = VmState.IDLE
        else:
            raise ValueError(f"unknown event at {n}")
    return m
