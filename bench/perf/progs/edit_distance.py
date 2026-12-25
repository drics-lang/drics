def generate(n, seed):
    letters = ["a", "c", "g", "t"]
    parts = []
    for _ in range(n):
        seed = (seed * 1103515245 + 12345) % 2147483648
        parts.append(letters[(seed // 65536) % 4])
    return "".join(parts)


def main():
    a = generate(900, 1)
    b = generate(850, 2)
    n = len(a)
    m = len(b)
    table = [list(range(m + 1))]
    for i in range(1, n + 1):
        prev = table[i - 1]
        row = [i]
        for j in range(1, m + 1):
            cost = 0 if a[i - 1] == b[j - 1] else 1
            row.append(min(min(prev[j] + 1, row[j - 1] + 1), prev[j - 1] + cost))
        table.append(row)
    checksum = 0
    for i in range(n + 1):
        checksum = (checksum * 31 + table[i][m]) % 1000000007
    print(table[n][m], checksum)


main()
