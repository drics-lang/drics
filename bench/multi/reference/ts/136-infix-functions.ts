const BOUND = 1_000_000_000_000_000;

const isDigit = (c: string): boolean => c >= "0" && c <= "9";
const isLower = (c: string): boolean => c >= "a" && c <= "z";

function lex(src: string): string[] {
  const cs = Array.from(src);
  cs.forEach((c, k) => {
    if (!(c === " " || isDigit(c) || isLower(c) || "+-*/^(),".includes(c))) {
      throw new Error(`bad character at ${k}`);
    }
  });
  const toks: string[] = [];
  let i = 0;
  while (i < cs.length) {
    const c = cs[i];
    if (c === " ") i++;
    else if (isDigit(c) || isLower(c)) {
      const test = isDigit(c) ? isDigit : isLower;
      let j = i;
      while (j < cs.length && test(cs[j])) j++;
      toks.push(cs.slice(i, j).join(""));
      i = j;
    } else {
      toks.push(c);
      i++;
    }
  }
  return toks;
}

const KNOWN = new Set(["abs", "max", "min", "gcd", "clamp"]);

function arityOk(name: string, k: number): boolean {
  if (name === "abs") return k === 1;
  if (name === "gcd") return k === 2;
  if (name === "clamp") return k === 3;
  return k >= 1;
}

function stripZeros(t: string): string {
  const s = t.replace(/^0+/, "");
  return s === "" ? "0" : s;
}

export function to_rpn(src: string): string[] {
  const t = lex(src);
  let pos = 0;
  const out: string[] = [];
  const peek = (): string => (pos < t.length ? t[pos] : "");
  const syntax = () => new Error("syntax error");
  const expr = (): void => {
    term();
    while (peek() === "+" || peek() === "-") {
      const op = t[pos++];
      term();
      out.push(op);
    }
  };
  const term = (): void => {
    unary();
    while (peek() === "*" || peek() === "/") {
      const op = t[pos++];
      unary();
      out.push(op);
    }
  };
  const unary = (): void => {
    if (peek() === "-") {
      pos++;
      unary();
      out.push("neg");
    } else power();
  };
  const power = (): void => {
    atom();
    if (peek() === "^") {
      pos++;
      unary();
      out.push("^");
    }
  };
  const atom = (): void => {
    const tok = peek();
    if (tok === "") throw syntax();
    if (isDigit(tok[0])) {
      pos++;
      out.push(stripZeros(tok));
    } else if (isLower(tok[0])) {
      if (!KNOWN.has(tok)) throw new Error(`unknown function ${tok}`);
      pos++;
      if (peek() !== "(") throw syntax();
      pos++;
      let k = 0;
      if (peek() === ")") pos++;
      else {
        for (;;) {
          expr();
          k++;
          if (peek() === ",") pos++;
          else if (peek() === ")") { pos++; break; }
          else throw syntax();
        }
      }
      if (!arityOk(tok, k)) throw new Error(`wrong arity for ${tok}`);
      out.push(`${tok}/${k}`);
    } else if (tok === "(") {
      pos++;
      expr();
      if (peek() !== ")") throw syntax();
      pos++;
    } else throw syntax();
  };
  expr();
  if (pos !== t.length) throw syntax();
  return out;
}

const allDigits = (s: string): boolean => s !== "" && Array.from(s).every(isDigit);

function check(v: number): number {
  if (Math.abs(v) > BOUND) throw new Error("overflow");
  return v;
}

function mul(a: number, b: number): number {
  if (a !== 0 && Math.abs(b) > Math.floor(BOUND / Math.abs(a))) throw new Error("overflow");
  return a * b;
}

function power(a: number, b: number): number {
  if (b < 0) throw new Error("negative exponent");
  if (b === 0) return 1;
  if (a === 0 || a === 1) return a;
  if (a === -1) return b % 2 === 0 ? 1 : -1;
  let r = 1;
  for (let i = 0; i < b; i++) r = mul(r, a);
  return r;
}

function gcd(x: number, y: number): number {
  let a = Math.abs(x), b = Math.abs(y);
  while (b !== 0) [a, b] = [b, a % b];
  return a;
}

function intToken(t: string): number | null {
  const neg = t.startsWith("-");
  const body = neg ? t.slice(1) : t;
  if (!allDigits(body)) return null;
  const d = stripZeros(body);
  const v = d.length > 16 ? BOUND + 1 : Number(d);
  return neg ? -v : v;
}

export function eval_rpn(tokens: string[]): number {
  let st: number[] = [];
  const under = () => new Error("stack underflow");
  for (const t of tokens) {
    const iv = intToken(t);
    if (iv !== null) st.push(check(iv) + 0);
    else if (["+", "-", "*", "/", "^"].includes(t)) {
      if (st.length < 2) throw under();
      const b = st.pop() as number;
      const a = st.pop() as number;
      let r: number;
      if (t === "+") r = a + b;
      else if (t === "-") r = a - b;
      else if (t === "*") r = mul(a, b);
      else if (t === "/") {
        if (b === 0) throw new Error("division by zero");
        r = (a - (a % b)) / b;
      } else r = power(a, b);
      st.push(check(r) + 0);
    } else if (t === "neg") {
      if (st.length < 1) throw under();
      st.push(-(st.pop() as number) + 0);
    } else {
      const slash = t.indexOf("/");
      const name = slash < 0 ? "" : t.slice(0, slash);
      const ks = slash < 0 ? "" : t.slice(slash + 1);
      if (slash < 0 || !KNOWN.has(name) || !allDigits(ks)) throw new Error(`bad token ${t}`);
      const kd = stripZeros(ks);
      const k = kd.length > 9 ? 1_000_000_000 : Number(kd);
      if (!arityOk(name, k)) throw new Error(`wrong arity for ${name}`);
      if (st.length < k) throw under();
      const vals = st.slice(st.length - k);
      st = st.slice(0, st.length - k);
      let r: number;
      if (name === "abs") r = Math.abs(vals[0]);
      else if (name === "max") r = vals.reduce((x, y) => (y > x ? y : x));
      else if (name === "min") r = vals.reduce((x, y) => (y < x ? y : x));
      else if (name === "gcd") r = gcd(vals[0], vals[1]);
      else r = Math.min(Math.max(vals[0], vals[1]), vals[2]);
      st.push(r + 0);
    }
  }
  if (st.length !== 1) throw new Error(`stack has ${st.length} values`);
  return st[0];
}

export function calc(src: string): number {
  return eval_rpn(to_rpn(src));
}
