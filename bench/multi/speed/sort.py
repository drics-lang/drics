def main():
    xs = []
    x = 12345
    for _ in range(200000):
        x = x * 48271 % 2147483647
        xs.append(x)
    ys = sorted(xs)
    print(ys[0], ys[100000], ys[199999])


main()
