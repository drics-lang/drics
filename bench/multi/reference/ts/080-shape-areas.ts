export type Shape =
  | { kind: "Square"; side: number }
  | { kind: "Rect"; width: number; height: number }
  | { kind: "Tri"; base: number; height: number };

function area(s: Shape): number {
  switch (s.kind) {
    case "Square": return s.side * s.side;
    case "Rect": return s.width * s.height;
    case "Tri": return Math.floor((s.base * s.height) / 2);
  }
}

export function largest_index(shapes: Shape[]): number | null {
  let best: number | null = null;
  let bestArea = -1;
  shapes.forEach((s, i) => {
    const a = area(s);
    if (best === null || a > bestArea) {
      best = i;
      bestArea = a;
    }
  });
  return best;
}
