def main():
    m = {}
    seed = 7
    i = 0
    while i < 200000:
        seed = (seed * 1103515245 + 12345) % 2147483648
        m[seed % 1000000] = i
        i += 1
    hits = 0
    total = 0
    seed = 7
    i = 0
    while i < 200000:
        seed = (seed * 1103515245 + 12345) % 2147483648
        k = (seed + i % 2) % 1000000
        if k in m:
            hits += 1
            total += m[k]
        i += 1
    print(len(m), hits, total)


main()
