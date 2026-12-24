export interface Account {
  owner: string;
  balance: number;
}

export function withdraw(account: Account, amount: number): Account {
  if (amount <= 0) throw new Error("amount must be positive");
  if (amount > account.balance) throw new Error("insufficient funds");
  return { owner: account.owner, balance: account.balance - amount };
}
