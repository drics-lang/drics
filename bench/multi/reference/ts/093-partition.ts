export function partition_by(xs: number[], pred: (a: number) => boolean): number[][] {
  const yes: number[] = [];
  const no: number[] = [];
  for (const x of xs) (pred(x) ? yes : no).push(x);
  return [yes, no];
}
