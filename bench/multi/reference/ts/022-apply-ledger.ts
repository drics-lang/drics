export interface Txn {
  kind: string;
  amount: number;
}

export function apply_ledger(balance: number, txns: Txn[]): number {
  txns.forEach((t, i) => {
    const n = i + 1;
    if (t.kind !== "deposit" && t.kind !== "withdraw") throw new Error(`txn ${n}: unknown kind ${t.kind}`);
    if (t.amount <= 0) throw new Error(`txn ${n}: bad amount`);
    if (t.kind === "withdraw") {
      if (t.amount > balance) throw new Error(`txn ${n}: insufficient funds`);
      balance -= t.amount;
    } else {
      balance += t.amount;
    }
  });
  return balance;
}
