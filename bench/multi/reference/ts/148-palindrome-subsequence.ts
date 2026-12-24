// dp[i][j] is the longest palindromic subsequence of s.slice(i, j).
function table(s: string): Int32Array[] {
  const n = s.length;
  const dp = Array.from({ length: n + 1 }, () => new Int32Array(n + 1));
  for (let i = n - 1; i >= 0; i--) {
    dp[i][i + 1] = 1;
    for (let j = i + 2; j <= n; j++) {
      dp[i][j] = s[i] === s[j - 1] ? dp[i + 1][j - 1] + 2 : Math.max(dp[i + 1][j], dp[i][j - 1]);
    }
  }
  return dp;
}

export function palindrome_length(s: string): number {
  return s.length === 0 ? 0 : table(s)[0][s.length];
}

export function best_palindrome(s: string): string {
  if (s.length === 0) return "";
  const dp = table(s);
  let i = 0, j = s.length;
  const left: string[] = [];
  let mid = "";
  while (i < j) {
    const need = dp[i][j];
    for (let code = 97; code < 123; code++) {
      const ch = String.fromCharCode(code);
      const p = s.indexOf(ch, i);
      if (p < 0 || p >= j) continue;
      const q = s.lastIndexOf(ch, j - 1);
      if (p < q && dp[p + 1][q] + 2 === need) {
        left.push(ch);
        i = p + 1;
        j = q;
        break;
      }
      if (need === 1) {
        mid = ch;
        i = j;
        break;
      }
    }
  }
  return left.join("") + mid + [...left].reverse().join("");
}
