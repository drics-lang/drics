export interface Point {
  x: number;
  y: number;
}

export interface PolyInfo {
  area: number;
  orientation: Orientation;
}

export type Orientation = "Clockwise" | "CounterClockwise" | "Degenerate";

export function polygon_info(points: Point[]): PolyInfo {
  const n = points.length;
  if (n < 3) return { area: 0, orientation: "Degenerate" };
  let s = 0;
  for (let i = 0; i < n; i++) {
    const p = points[i], q = points[(i + 1) % n];
    s += p.x * q.y - q.x * p.y;
  }
  return { area: Math.abs(s) / 2, orientation: s > 0 ? "CounterClockwise" : s < 0 ? "Clockwise" : "Degenerate" };
}
