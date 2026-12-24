from functools import reduce


def main():
    xs = list(range(200000))
    total = 0
    for r in range(5):
        k = r + 3
        ys = list(map(lambda x: x * k + 1, xs))
        zs = list(filter(lambda y: y % 3 != 0, ys))
        total += reduce(lambda acc, z: (acc + z) % 1000000007, zs, 0)
    print(total)


main()
