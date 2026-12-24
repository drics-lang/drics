def main():
    total = 0
    for r in range(20):
        parts = []
        i = 0
        while i < 20000:
            parts.append("w" + str(i % 97) + "x")
            i += 1
        text = ",".join(parts)
        words = text.split(",")
        for w in words:
            total += len(w)
        total += len(text)
    print(total)


main()
