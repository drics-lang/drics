import { readFileSync } from "node:fs";

export interface Report {
  matched: number;
  mismatched: string[];
  only_in_bank: string[];
  only_in_ledger: string[];
  difference: number;
}

export function parse_amount(text: string): number {
  const m = /^(-?)([0-9]{1,10})\.([0-9]{2})$/.exec(text);
  if (!m) throw new Error("bad amount " + text);
  const v = Number(m[2]) * 100 + Number(m[3]);
  return m[1] === "-" && v !== 0 ? -v : v;
}

export function format_cents(cents: number): string {
  const a = Math.abs(cents);
  return `${cents < 0 ? "-" : ""}${Math.floor(a / 100)}.${String(a % 100).padStart(2, "0")}`;
}

type Rec = { date: string; cents: number };

function load(path: string): Map<string, Rec> {
  let text: string;
  try {
    text = readFileSync(path, "utf8");
  } catch {
    throw new Error("cannot read " + path);
  }
  const lines = text.split("\n");
  if (lines[0] !== "id,date,amount") throw new Error(`${path}:1: bad header`);
  const recs = new Map<string, Rec>();
  for (let i = 1; i < lines.length; i++) {
    const ln = lines[i], n = i + 1;
    if (ln === "") continue;
    const f = ln.split(",");
    if (f.length !== 3) throw new Error(`${path}:${n}: expected 3 fields`);
    const [id, date, amt] = f;
    if (id === "") throw new Error(`${path}:${n}: empty id`);
    if (!/^[0-9]{4}-[0-9]{2}-[0-9]{2}$/.test(date)) throw new Error(`${path}:${n}: bad date ${date}`);
    let cents: number;
    try {
      cents = parse_amount(amt);
    } catch {
      throw new Error(`${path}:${n}: bad amount ${amt}`);
    }
    if (recs.has(id)) throw new Error(`${path}:${n}: duplicate id ${id}`);
    recs.set(id, { date, cents });
  }
  return recs;
}

export function reconcile(bank_path: string, ledger_path: string): Report {
  const bank = load(bank_path);
  const ledger = load(ledger_path);
  const rep: Report = { matched: 0, mismatched: [], only_in_bank: [], only_in_ledger: [], difference: 0 };
  for (const r of bank.values()) rep.difference += r.cents;
  for (const r of ledger.values()) rep.difference -= r.cents;
  const ids = [...new Set([...bank.keys(), ...ledger.keys()])].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  const show = (r: Rec) => `${r.date} ${format_cents(r.cents)}`;
  for (const id of ids) {
    const b = bank.get(id), l = ledger.get(id);
    if (b && l) {
      if (b.date === l.date && b.cents === l.cents) rep.matched++;
      else rep.mismatched.push(`${id}: bank ${show(b)}, ledger ${show(l)}`);
    } else if (b) rep.only_in_bank.push(`${id} ${show(b)}`);
    else rep.only_in_ledger.push(`${id} ${show(l!)}`);
  }
  return rep;
}
