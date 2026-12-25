def generate(n):
    parts = []
    seed = 5
    for i in range(n):
        seed = (seed * 1103515245 + 12345) % 2147483648
        r = seed // 65536
        flag = ("true", "false", "null")[r % 3]
        parts.append("{\"id\": " + str(i) + ", \"v\":" + str(seed % 100000) + ",\"s\": \"w"
                     + str(r % 97) + "\", \"ok\":" + flag + ", \"t\": [" + str(r % 10) + ","
                     + str(r % 1000) + "]}")
    return "[" + ", ".join(parts) + "]"


def main():
    text = generate(15000)
    n = len(text)
    tokens = strings = str_len = numbers = num_sum = words = 0
    i = 0
    while i < n:
        c = text[i]
        if c == " ":
            i += 1
        elif c == "\"":
            i += 1
            start = i
            while text[i] != "\"":
                i += 1
            str_len += i - start
            i += 1
            strings += 1
            tokens += 1
        elif "0" <= c <= "9":
            v = 0
            while i < n and "0" <= text[i] <= "9":
                v = v * 10 + (ord(text[i]) - 48)
                i += 1
            numbers += 1
            num_sum = (num_sum + v) % 1000000007
            tokens += 1
        elif "a" <= c <= "z":
            while i < n and "a" <= text[i] <= "z":
                i += 1
            words += 1
            tokens += 1
        else:
            tokens += 1
            i += 1
    print(n, tokens, strings, str_len, numbers, num_sum, words)


main()
