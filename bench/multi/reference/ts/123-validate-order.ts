export interface OrderLine {
  sku: string;
  qty: number;
  price: number;
}

export interface Order {
  id: string;
  customer: string;
  lines: OrderLine[];
  coupon: string;
}

export function validate_order(order: Order, stock: Map<string, number>): number {
  if (!/^ORD-[0-9]+$/.test(order.id)) throw new Error("bad id");
  if (order.customer.replace(/^[ \t]+|[ \t]+$/g, "") === "") throw new Error("missing customer");
  if (order.lines.length === 0) throw new Error("no lines");
  const wanted = new Map<string, number>();
  order.lines.forEach((line, i) => {
    const n = i + 1;
    if (line.qty < 1) throw new Error(`line ${n}: bad quantity`);
    if (line.price < 0) throw new Error(`line ${n}: bad price`);
    if (!stock.has(line.sku)) throw new Error(`line ${n}: unknown sku ${line.sku}`);
    wanted.set(line.sku, (wanted.get(line.sku) ?? 0) + line.qty);
  });
  for (const [sku, q] of wanted) {
    if (q > (stock.get(sku) ?? 0)) throw new Error("not enough " + sku);
  }
  const subtotal = order.lines.reduce((s, l) => s + l.qty * l.price, 0);
  switch (order.coupon) {
    case "":
      return subtotal;
    case "SAVE10":
      return Math.floor((subtotal * 90) / 100);
    case "FLAT500":
      if (subtotal < 2000) throw new Error("coupon not applicable");
      return subtotal - 500;
    default:
      throw new Error("bad coupon");
  }
}
