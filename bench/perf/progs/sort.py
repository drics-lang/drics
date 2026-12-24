def main():
    total = 0
    seed = 42
    for r in range(4):
        xs = []
        i = 0
        while i < 200000:
            seed = (seed * 1103515245 + 12345) % 2147483648
            xs.append(seed % 1000000)
            i += 1
        ys = sorted(xs)
        total += ys[0] + ys[100000] + ys[199999]
    print(total)


main()
