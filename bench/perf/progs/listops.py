def main():
    stack = []
    total = 0
    i = 0
    while i < 2000000:
        stack.append(i % 1000)
        if i % 3 == 2:
            total += stack.pop()
        i += 1
    snapshot = list(stack)
    j = 0
    while j < 600000:
        stack[j] = 0
        total += snapshot[j]
        j += 1
    while len(stack) > 0:
        total += stack.pop()
    print(total, len(snapshot), len(stack))


main()
