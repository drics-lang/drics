export interface Line {
  sku: string;
  qty: number;
  unit_cents: number;
}

export function invoice_total(lines: Line[], coupon: string): number {
  let subtotal = 0;
  lines.forEach((l, i) => {
    if (l.qty < 1) throw new Error(`line ${i + 1}: bad quantity`);
    if (l.unit_cents < 0) throw new Error(`line ${i + 1}: bad price`);
    let t = l.qty * l.unit_cents;
    if (l.qty >= 10) t = Math.floor((t * 9) / 10);
    subtotal += t;
  });
  if (coupon === "") return subtotal;
  if (coupon === "SAVE5") return subtotal >= 5000 ? subtotal - 500 : subtotal;
  if (coupon === "HALF") return Math.floor(subtotal / 2);
  throw new Error(`unknown coupon ${coupon}`);
}
