export interface VmEvent {
  kind: string;
  amount: number;
}

export interface Vending {
  state: VmState;
  credit: number;
  stock: number;
  returned: number;
}

export type VmState = "Idle" | "Collecting" | "SoldOut";

export function run_vending(price: number, stock: number, events: VmEvent[]): Vending {
  const m: Vending = { state: stock === 0 ? "SoldOut" : "Idle", credit: 0, stock, returned: 0 };
  events.forEach((e, n) => {
    switch (e.kind) {
      case "coin":
        if (![5, 10, 25].includes(e.amount)) throw new Error(`bad coin at ${n}`);
        if (m.state === "SoldOut") m.returned += e.amount;
        else {
          m.credit += e.amount;
          m.state = "Collecting";
        }
        break;
      case "buy":
        if (m.state === "Collecting" && m.credit >= price) {
          m.stock -= 1;
          m.returned += m.credit - price;
          m.credit = 0;
          m.state = m.stock === 0 ? "SoldOut" : "Idle";
        }
        break;
      case "refund":
        m.returned += m.credit;
        m.credit = 0;
        if (m.state === "Collecting") m.state = "Idle";
        break;
      case "restock":
        if (e.amount < 1) throw new Error(`bad restock at ${n}`);
        m.stock += e.amount;
        if (m.state === "SoldOut") m.state = "Idle";
        break;
      default:
        throw new Error(`unknown event at ${n}`);
    }
  });
  return m;
}
