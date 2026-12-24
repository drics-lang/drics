def _table(s):
    n = len(s)
    dp = [[0] * (n + 1) for _ in range(n + 1)]  # dp[i][j]: s[i:j]
    for i in range(n - 1, -1, -1):
        dp[i][i + 1] = 1
        for j in range(i + 2, n + 1):
            if s[i] == s[j - 1]:
                dp[i][j] = dp[i + 1][j - 1] + 2
            else:
                dp[i][j] = max(dp[i + 1][j], dp[i][j - 1])
    return dp


def palindrome_length(s: str) -> int:
    return _table(s)[0][len(s)] if s else 0


def best_palindrome(s: str) -> str:
    if not s:
        return ""
    dp = _table(s)
    i, j = 0, len(s)
    left, mid = [], ""
    while i < j:
        need = dp[i][j]
        for ch in "abcdefghijklmnopqrstuvwxyz":
            p = s.find(ch, i, j)
            if p < 0:
                continue
            q = s.rfind(ch, i, j)
            if p < q and dp[p + 1][q] + 2 == need:
                left.append(ch)
                i, j = p + 1, q
                break
            if need == 1:
                mid = ch
                i = j
                break
    return "".join(left) + mid + "".join(reversed(left))
