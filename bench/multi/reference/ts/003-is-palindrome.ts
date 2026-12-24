export function is_palindrome(text: string): boolean {
  const s = [...text.toLowerCase().replaceAll(" ", "")];
  return s.join("") === s.reverse().join("");
}
