export function expired_tokens(tokens: string[]): string[] {
  const now = Date.now();
  const out: string[] = [];
  tokens.forEach((tok, i) => {
    const k = tok.indexOf(":");
    const name = k < 0 ? "" : tok.slice(0, k);
    const expiry = k < 0 ? "" : tok.slice(k + 1);
    if (k < 0 || name === "" || !/^[0-9]+$/.test(expiry)) throw new Error(`bad token ${i}`);
    if (Number(expiry) <= now) out.push(name);
  });
  return out;
}
