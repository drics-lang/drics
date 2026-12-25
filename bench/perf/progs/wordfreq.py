def main():
    syl = ["ka", "lo", "mi", "ne", "ru", "sa", "to", "vi"]
    words = []
    seed = 11
    for _ in range(200000):
        seed = (seed * 1103515245 + 12345) % 2147483648
        r = seed // 65536
        c = (r // 64) % 10
        w = syl[r % 8] + syl[(r // 8) % 8]
        if c < 8:
            w = w + syl[c]
        words.append(w)
    text = " ".join(words)
    counts = {}
    for w in text.split():
        counts[w] = counts.get(w, 0) + 1
    checksum = 0
    best = 0
    for w in sorted(counts):
        n = counts[w]
        checksum = (checksum * 31 + n) % 1000000007
        best = max(best, n)
    print(len(counts), best, checksum)


main()
