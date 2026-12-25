import sys

# Python 3.11+ refuses to turn an int of more than 4300 digits into text unless told to.
sys.set_int_max_str_digits(0)


def main():
    n = 20000
    f = 1
    for i in range(1, n + 1):
        f = f * i
    digits = str(f)
    total = 0
    for c in digits:
        total += ord(c) - 48
    print(len(digits), total)


main()
