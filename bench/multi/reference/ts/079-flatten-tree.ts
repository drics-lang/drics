export type Tree =
  | { kind: "Leaf"; value: number }
  | { kind: "Node"; children: Tree[] };

export interface LeafAt {
  value: number;
  depth: number;
}

export function flatten(t: Tree): LeafAt[] {
  const out: LeafAt[] = [];
  const walk = (x: Tree, depth: number): void => {
    if (x.kind === "Leaf") out.push({ value: x.value, depth });
    else for (const c of x.children) walk(c, depth + 1);
  };
  walk(t, 0);
  return out;
}
