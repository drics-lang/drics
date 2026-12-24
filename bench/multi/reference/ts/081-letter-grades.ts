export interface Student {
  name: string;
  score: number;
}

export type Grade = "A" | "B" | "C" | "D" | "F";

export function letter_grades(students: Student[]): Map<string, Grade> {
  const out = new Map<string, Grade>();
  for (const s of students) {
    if (s.score < 0 || s.score > 100) throw new Error(`bad score for ${s.name}`);
    if (out.has(s.name)) throw new Error(`duplicate ${s.name}`);
    const g: Grade = s.score >= 90 ? "A" : s.score >= 80 ? "B" : s.score >= 70 ? "C" : s.score >= 60 ? "D" : "F";
    out.set(s.name, g);
  }
  return out;
}
