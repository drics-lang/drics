def main():
    seed = 9
    total = 0
    hits = 0
    common_sum = 0
    for _ in range(3):
        a = set()
        b = set()
        for _ in range(40000):
            seed = (seed * 1103515245 + 12345) % 2147483648
            a.add((seed // 16) % 100000)
            seed = (seed * 1103515245 + 12345) % 2147483648
            b.add((seed // 16) % 100000)
        u = a | b
        x = a & b
        d = a - b
        total += len(u) + 3 * len(x) + 7 * len(d)
        for v in x:
            common_sum += v
        for v in range(100000):
            if v in a and v not in b:
                hits += 1
    print(total, hits, common_sum)


main()
