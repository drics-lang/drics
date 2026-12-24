from dataclasses import dataclass
from enum import Enum, auto


class Grade(Enum):
    A = auto()
    B = auto()
    C = auto()
    D = auto()
    F = auto()


@dataclass
class Student:
    name: str
    score: int


def letter_grades(students: list[Student]) -> dict[str, Grade]:
    out: dict[str, Grade] = {}
    for s in students:
        if s.score < 0 or s.score > 100:
            raise ValueError(f"bad score for {s.name}")
        if s.name in out:
            raise ValueError(f"duplicate {s.name}")
        if s.score >= 90:
            g = Grade.A
        elif s.score >= 80:
            g = Grade.B
        elif s.score >= 70:
            g = Grade.C
        elif s.score >= 60:
            g = Grade.D
        else:
            g = Grade.F
        out[s.name] = g
    return out
