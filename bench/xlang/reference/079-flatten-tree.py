from __future__ import annotations
from dataclasses import dataclass


@dataclass
class Leaf:
    value: int


@dataclass
class Node:
    children: list[Tree]


Tree = Leaf | Node


@dataclass
class LeafAt:
    value: int
    depth: int


def flatten(t: Tree) -> list[LeafAt]:
    out: list[LeafAt] = []

    def walk(x: Tree, d: int) -> None:
        if isinstance(x, Leaf):
            out.append(LeafAt(x.value, d))
        else:
            for c in x.children:
                walk(c, d + 1)

    walk(t, 0)
    return out
