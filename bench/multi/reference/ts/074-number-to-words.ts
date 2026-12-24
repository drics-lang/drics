import assert from "node:assert";

const ONES = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
  "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
const TENS = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

function belowThousand(n: number): string {
  if (n < 20) return ONES[n];
  if (n < 100) return TENS[Math.floor(n / 10)] + (n % 10 ? "-" + ONES[n % 10] : "");
  const rest = n % 100;
  return ONES[Math.floor(n / 100)] + " hundred" + (rest ? " " + belowThousand(rest) : "");
}

export function number_to_words(n: number): string {
  assert(n >= 0 && n <= 999999);
  if (n < 1000) return belowThousand(n);
  const rest = n % 1000;
  return belowThousand(Math.floor(n / 1000)) + " thousand" + (rest ? " " + belowThousand(rest) : "");
}
