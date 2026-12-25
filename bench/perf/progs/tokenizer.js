// (seed * 1103515245 + 12345) % 2^31 without losing precision in doubles.
function next(seed) {
  const hi = (seed * 16838) % 2147483648;
  const lo = seed * 20077;
  return ((hi * 65536) % 2147483648 + lo + 12345) % 2147483648;
}

function generate(n) {
  const parts = [];
  let seed = 5;
  for (let i = 0; i < n; i++) {
    seed = next(seed);
    const r = Math.trunc(seed / 65536);
    const flag = ["true", "false", "null"][r % 3];
    parts.push("{\"id\": " + i + ", \"v\":" + (seed % 100000) + ",\"s\": \"w" + (r % 97)
      + "\", \"ok\":" + flag + ", \"t\": [" + (r % 10) + "," + (r % 1000) + "]}");
  }
  return "[" + parts.join(", ") + "]";
}

function main() {
  const text = generate(15000);
  const n = text.length;
  let tokens = 0, strings = 0, strLen = 0, numbers = 0, numSum = 0, words = 0;
  let i = 0;
  while (i < n) {
    const c = text.charCodeAt(i);
    if (c === 32) {
      i += 1;
    } else if (c === 34) {
      i += 1;
      const start = i;
      while (text.charCodeAt(i) !== 34) i += 1;
      strLen += i - start;
      i += 1;
      strings += 1;
      tokens += 1;
    } else if (c >= 48 && c <= 57) {
      let v = 0;
      while (i < n && text.charCodeAt(i) >= 48 && text.charCodeAt(i) <= 57) {
        v = v * 10 + (text.charCodeAt(i) - 48);
        i += 1;
      }
      numbers += 1;
      numSum = (numSum + v) % 1000000007;
      tokens += 1;
    } else if (c >= 97 && c <= 122) {
      while (i < n && text.charCodeAt(i) >= 97 && text.charCodeAt(i) <= 122) i += 1;
      words += 1;
      tokens += 1;
    } else {
      tokens += 1;
      i += 1;
    }
  }
  console.log(`${n} ${tokens} ${strings} ${strLen} ${numbers} ${numSum} ${words}`);
}
main();
