class Point:
    __slots__ = ("x", "y")

    def __init__(self, x, y):
        self.x = x
        self.y = y


def step(p, i):
    return Point(p.y, (p.x + p.y + i) % 1000003)


def main():
    p = Point(1, 2)
    total = 0
    i = 0
    while i < 1500000:
        p = step(p, i)
        total += p.x
        i += 1
    print(total, p.x, p.y)


main()
