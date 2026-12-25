# A tree is None (a leaf) or a pair (left, right).
def make(depth):
    if depth == 0:
        return (None, None)
    return (make(depth - 1), make(depth - 1))


def check(t):
    if t is None:
        return 0
    return 1 + check(t[0]) + check(t[1])


def main():
    max_depth = 13
    stretch = check(make(max_depth + 1))
    long_lived = make(max_depth)
    total = 0
    depth = 4
    iterations = 2 ** max_depth
    while depth <= max_depth:
        for _ in range(iterations):
            total += check(make(depth))
        iterations = iterations // 4
        depth += 2
    print(stretch, total, check(long_lived))


main()
