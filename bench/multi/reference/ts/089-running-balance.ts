export type Txn =
  | { kind: "Deposit"; amount: number }
  | { kind: "Withdraw"; amount: number }
  | { kind: "Fee" };

export function running_balance(start: number, txns: Txn[]): number[] {
  let bal = start;
  const out: number[] = [];
  txns.forEach((t, i) => {
    const n = i + 1;
    let next: number;
    if (t.kind === "Fee") {
      next = bal - 25;
    } else {
      if (t.amount <= 0) throw new Error(`bad amount at txn ${n}`);
      next = t.kind === "Deposit" ? bal + t.amount : bal - t.amount - (t.amount > 1000 ? 25 : 0);
    }
    if (next < 0) throw new Error(`overdraft at txn ${n}`);
    bal = next;
    out.push(bal);
  });
  return out;
}
