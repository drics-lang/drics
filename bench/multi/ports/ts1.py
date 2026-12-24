"""TypeScript ports of tasks 001-040: signatures, descriptions, hand-written examples."""

PORTS = {'001': {'sigs': ['export function sum_evens(xs: number[]): number'],
         'description': 'Return the sum of the even numbers in the array. Negative even numbers count, and 0 '
                        'is even. An empty array, or an array with no even numbers, gives 0. The function '
                        'must be pure: it must not do any I/O (no files, environment variables or printing) '
                        'or change global state.'},
 '002': {'sigs': ['export function count_words(text: string): number'],
         'description': 'Count the words in the text. A word is a maximal run of characters that are not the '
                        'space character. Words are separated by one or more spaces, and the text may start '
                        'or end with spaces. The text contains no tabs or newlines. An empty text, or one '
                        'made only of spaces, has 0 words. The function must be pure: it must not do any I/O '
                        '(no files, environment variables or printing) or change global state.'},
 '003': {'sigs': ['export function is_palindrome(text: string): boolean'],
         'description': 'Return true if the text reads the same forwards and backwards when letter case is '
                        'ignored and space characters are removed. Every other character counts. The empty '
                        'text is a palindrome. The function must be pure: it must not do any I/O (no files, '
                        'environment variables or printing) or change global state.'},
 '004': {'sigs': ['export function largest(xs: number[]): number | null'],
         'description': 'Return the largest number in the array, or null if the array is empty. The function '
                        'must be pure: it must not do any I/O (no files, environment variables or printing) '
                        'or change global state.'},
 '005': {'sigs': ['export function fizzbuzz(n: number): string'],
         'description': 'Given n >= 1, return "FizzBuzz" if n is divisible by both 3 and 5, "Fizz" if '
                        'divisible only by 3, "Buzz" if divisible only by 5, and otherwise the decimal '
                        'digits of n (for example "7"). The function must be pure: it must not do any I/O '
                        '(no files, environment variables or printing) or change global state.'},
 '006': {'sigs': ['export function clamp(value: number, low: number, high: number): number'],
         'description': 'Return value limited to the range low..high (inclusive): low if value < low, high '
                        'if value > high, otherwise value. The function must check the precondition low <= '
                        'high with `assert` from "node:assert", so that callers who break it get an '
                        'AssertionError. The function must be pure: it must not do any I/O (no files, '
                        'environment variables or printing) or change global state.'},
 '007': {'sigs': ['export function count_of(items: string[], target: string): number'],
         'description': 'Return how many items in the array are exactly equal to target. The comparison is '
                        'case-sensitive. The function must be pure: it must not do any I/O (no files, '
                        'environment variables or printing) or change global state.'},
 '008': {'sigs': ['export function reverse_words(text: string): string'],
         'description': 'Return the words of the text in reverse order, joined by single spaces. Words are '
                        'separated by one or more space characters, and leading or trailing spaces are '
                        'dropped. A text with no words gives the empty text. The function must be pure: it '
                        'must not do any I/O (no files, environment variables or printing) or change global '
                        'state.'},
 '009': {'sigs': ['export function average(xs: number[]): number | null'],
         'description': 'Return the arithmetic mean of the numbers as a floating-point number, or null if '
                        'the array is empty. The function must be pure: it must not do any I/O (no files, '
                        'environment variables or printing) or change global state.'},
 '010': {'sigs': ['export function digit_sum(n: number): number'],
         'description': 'Return the sum of the decimal digits of the absolute value of n (so -45 gives 9 and '
                        '0 gives 0). The function must check the postcondition result >= 0 with `assert` '
                        'from "node:assert" before returning. The function must be pure: it must not do any '
                        'I/O (no files, environment variables or printing) or change global state.'},
 '011': {'sigs': ['export function parse_numbers(text: string): number[]  // throws Error on failure'],
         'description': 'Parse text made of integers separated by commas. Spaces around each item are '
                        'ignored. An integer is an optional + or - sign followed by decimal digits (the '
                        "tests use only values well within JavaScript's safe integer range). If the text is "
                        'empty or only spaces, return an empty array. Otherwise every item must be an '
                        'integer; for the first item that is not, throw Error("invalid number: " followed by '
                        'that item with surrounding spaces removed). An empty item (as in "1,,2") is invalid '
                        'and throws Error("invalid number: "). Errors are reported by throwing an Error '
                        'whose message is exactly the given text. The function must be pure: it must not do '
                        'any I/O (no files, environment variables or printing) or change global state.'},
 '012': {'sigs': ['export function sort_ints(xs: number[]): number[]'],
         'description': 'Return a new array with the same numbers in ascending order. Duplicates are kept. '
                        'Implement the sorting yourself: the solution must not call the built-in `sort` or '
                        '`toSorted` methods. The function must be pure: it must not do any I/O (no files, '
                        'environment variables or printing) or change global state.',
         'forbidden': {'methods': ['sort', 'toSorted']}},
 '013': {'sigs': ['export function most_common_word(text: string): string | null'],
         'description': 'Return the word that occurs most often in the text, in lower case. Words are '
                        'separated by one or more space characters and are compared ignoring letter case. If '
                        'several words tie, return the one whose first occurrence comes earliest. If the '
                        'text has no words, return null. The function must be pure: it must not do any I/O '
                        '(no files, environment variables or printing) or change global state.'},
 '014': {'sigs': ['export function parse_setting(line: string): Setting  // throws Error on failure'],
         'description': 'Declare this type exactly:\n'
                        '\n'
                        'export interface Setting {\n'
                        '  key: string;\n'
                        '  value: string;\n'
                        '}\n'
                        '\n'
                        'Parse a line of the form key=value. Split at the first "=" only, so the value may '
                        'itself contain "=". Remove surrounding spaces from both key and value. The value '
                        'may be empty. If the line has no "=", throw Error("missing ="). If the key is empty '
                        'after removing spaces, throw Error("empty key"). Errors are reported by throwing an '
                        'Error whose message is exactly the given text. The function must be pure: it must '
                        'not do any I/O (no files, environment variables or printing) or change global '
                        'state.'},
 '015': {'sigs': ['export function withdraw(account: Account, amount: number): Account  // throws Error on '
                  'failure'],
         'description': 'Declare this type exactly:\n'
                        '\n'
                        'export interface Account {\n'
                        '  owner: string;\n'
                        '  balance: number;\n'
                        '}\n'
                        '\n'
                        'Return the account after withdrawing amount. Check in this order: if amount <= 0, '
                        'throw Error("amount must be positive"); if amount is greater than the balance, '
                        'throw Error("insufficient funds"); otherwise return a new Account with the same '
                        'owner and the balance reduced by amount. Errors are reported by throwing an Error '
                        'whose message is exactly the given text. The function must be pure: it must not do '
                        'any I/O (no files, environment variables or printing) or change global state.'},
 '016': {'sigs': ['export function binary_search(xs: number[], target: number): number | null'],
         'description': 'xs is sorted in ascending order and has no duplicates. Return the index (0-based) '
                        'of target in xs, or null if it is not present. Use binary search (O(log n) '
                        'comparisons). The function must be pure: it must not do any I/O (no files, '
                        'environment variables or printing) or change global state.'},
 '017': {'sigs': ['export function to_roman(n: number): string  // throws Error on failure'],
         'description': 'Convert n to upper-case Roman numerals using the standard subtractive forms (IV, '
                        'IX, XL, XC, CD, CM). n must be between 1 and 3999 inclusive; otherwise throw '
                        'Error("out of range"). Errors are reported by throwing an Error whose message is '
                        'exactly the given text. The function must be pure: it must not do any I/O (no '
                        'files, environment variables or printing) or change global state.'},
 '018': {'sigs': ['export function merge_sorted(a: number[], b: number[]): number[]'],
         'description': 'a and b are each sorted in ascending order and may contain duplicates. Return one '
                        'ascending array containing every element of both (keep all duplicates). Do it in a '
                        'single linear pass, without sorting from scratch. The function must be pure: it '
                        'must not do any I/O (no files, environment variables or printing) or change global '
                        'state.'},
 '019': {'sigs': ['export function column_total(csv: string, column: string): number  // throws Error on '
                  'failure'],
         'description': 'csv is text with lines separated by "\\n". The first line is a header of column '
                        'names separated by commas. Every later line that is not empty after removing spaces '
                        'is a data row; rows are numbered 1, 2, 3, ... counting only data rows (blank lines '
                        'are skipped and not counted). Cells are separated by commas, and spaces around '
                        'names and cells are ignored. Return the sum of the integer values in the column '
                        'named column. Errors: if csv is empty or only spaces, throw Error("empty input"); '
                        'if no header name equals column, throw Error("no column " + column); if a row has '
                        'too few cells to reach the column, throw Error("row N: missing value"); if the cell '
                        'is not an integer (optional sign and digits), throw Error("row N: not a number"). '
                        'Report the first error found, scanning rows in order. With no data rows the total '
                        'is 0. Errors are reported by throwing an Error whose message is exactly the given '
                        'text. The function must be pure: it must not do any I/O (no files, environment '
                        'variables or printing) or change global state.'},
 '020': {'sigs': ['export function censor(text: string, banned: string[]): string'],
         'description': 'text is words separated by single spaces (no leading, trailing or repeated spaces; '
                        'it may be empty). Replace every word that equals one of the banned words, ignoring '
                        'letter case, with as many "*" characters as the word has characters. Other words '
                        'are unchanged. Return the words joined by single spaces. The function must be pure: '
                        'it must not do any I/O (no files, environment variables or printing) or change '
                        'global state.'},
 '021': {'sigs': ['export function transpose(m: number[][]): number[][]'],
         'description': 'm is an array of rows, all of the same length. Return its transpose: row i of the '
                        'result is column i of m. If m is empty or its rows are empty, return an empty '
                        'array. The function must be pure: it must not do any I/O (no files, environment '
                        'variables or printing) or change global state.'},
 '022': {'sigs': ['export function apply_ledger(balance: number, txns: Txn[]): number  // throws Error on '
                  'failure'],
         'description': 'Declare this type exactly:\n'
                        '\n'
                        'export interface Txn {\n'
                        '  kind: string;\n'
                        '  amount: number;\n'
                        '}\n'
                        '\n'
                        'Start from balance and apply the transactions in order, numbering them 1, 2, 3, '
                        '.... For each transaction check, in this order: kind must be "deposit" or '
                        '"withdraw", else throw Error("txn N: unknown kind K") where K is the kind; amount '
                        'must be > 0, else throw Error("txn N: bad amount"); a withdraw must not exceed the '
                        'current balance, else throw Error("txn N: insufficient funds"). A deposit adds the '
                        'amount and a withdraw subtracts it. Stop at the first error. Return the final '
                        'balance. Errors are reported by throwing an Error whose message is exactly the '
                        'given text. The function must be pure: it must not do any I/O (no files, '
                        'environment variables or printing) or change global state.'},
 '023': {'sigs': ['export function sum_file(path: string): number  // throws Error on failure'],
         'description': 'Read the text file at path (for example with `readFileSync` from "node:fs"). Each '
                        'line holds one integer (optional sign and digits); spaces around it are ignored and '
                        'lines that are empty after removing spaces are skipped. Return the sum. Lines are '
                        'separated by "\\n" and numbered from 1, counting every line including blank ones. '
                        'If the file cannot be read, throw Error("cannot read file"). For the first line '
                        'that is not blank and not an integer, throw Error("line N: not a number"). Errors '
                        'are reported by throwing an Error whose message is exactly the given text. The '
                        'function reads a file; it must not do any other I/O.'},
 '024': {'sigs': ['export function port_from_env(name: string): number  // throws Error on failure'],
         'description': 'Read the environment variable whose name is given (from `process.env`). If it is '
                        'not set, return 8080. Otherwise remove surrounding spaces from its value; if the '
                        'result is not an integer (optional sign and digits), throw Error("invalid port"); '
                        'if it is not between 1 and 65535 inclusive, throw Error("port out of range"); '
                        'otherwise return the port. Errors are reported by throwing an Error whose message '
                        'is exactly the given text. The function reads the environment; it must not do any '
                        'other I/O.'},
 '025': {'sigs': ['export function eval_rpn(expr: string): number  // throws Error on failure'],
         'description': 'Evaluate an integer expression in reverse Polish notation. Tokens are separated by '
                        'one or more spaces; leading and trailing spaces are ignored. A token is one of the '
                        'operators + - * / or an integer (an optional + or - sign followed by digits, so '
                        '"-7" is a number but "-" alone is the operator). An operator pops the top value b, '
                        'then the next value a, and pushes a op b. Division truncates toward zero. Errors, '
                        'reported for the first problem met while reading tokens left to right: no tokens at '
                        'all throws Error("empty expression"); an operator with fewer than two values '
                        'available throws Error("stack underflow"); dividing by zero throws Error("division '
                        'by zero"); a token that is neither an operator nor an integer throws Error("invalid '
                        'token: T") where T is the token. If, after the last token, the stack does not hold '
                        'exactly one value, throw Error("leftover values"). Errors are reported by throwing '
                        'an Error whose message is exactly the given text. The function must be pure: it '
                        'must not do any I/O (no files, environment variables or printing) or change global '
                        'state.'},
 '026': {'sigs': ['export function count_islands(grid: number[][]): number'],
         'description': 'grid is an array of rows of equal length; each cell is 1 (land) or 0 (water). An '
                        'island is a group of land cells connected horizontally or vertically (not '
                        'diagonally). Return the number of islands. An empty grid has 0 islands. The '
                        'function must be pure: it must not do any I/O (no files, environment variables or '
                        'printing) or change global state.'},
 '027': {'sigs': ['export function merge_intervals(xs: Interval[]): Interval[]'],
         'description': 'Declare this type exactly:\n'
                        '\n'
                        'export interface Interval {\n'
                        '  lo: number;\n'
                        '  hi: number;\n'
                        '}\n'
                        '\n'
                        'Each interval has lo <= hi and covers lo..hi inclusive. The input is in any order. '
                        'Return the merged intervals sorted by lo, where intervals that overlap or touch '
                        "(the next one's lo <= the current one's hi) are combined into one. You may sort "
                        'with the built-in `sort` method. The function must be pure: it must not do any I/O '
                        '(no files, environment variables or printing) or change global state.'},
 '028': {'extra_types': ['type Config {\n    name: Str\n    port: Int\n    debug: Bool\n}'],
         'sigs': ['export function load_config(path: string): Config  // throws Error on failure'],
         'description': 'Declare this type exactly:\n'
                        '\n'
                        'export interface Config {\n'
                        '  name: string;\n'
                        '  port: number;\n'
                        '  debug: boolean;\n'
                        '}\n'
                        '\n'
                        'Read the text file at path (for example with `readFileSync` from "node:fs") and '
                        'build a Config. Lines are separated by "\\n" and numbered from 1, counting every '
                        'line. Ignore lines that are empty after removing spaces, and lines whose first '
                        'non-space character is "#". Every other line must have the form key = value: split '
                        'at the first "=" and remove surrounding spaces from key and value. Rules, checked '
                        'line by line in order: a line with no "=" or an empty key throws Error("line N: '
                        'expected key = value"); the key must be name, port or debug, else Error("line N: '
                        'unknown key K"); port must be an integer from 1 to 65535, else Error("line N: '
                        'invalid port"); debug must be exactly true or false, else Error("line N: invalid '
                        'bool"). If a key appears twice, the later value wins. After all lines, if a key is '
                        'missing throw Error("missing key K"), checking name, then port, then debug. If the '
                        'file cannot be read, throw Error("cannot read file"). Errors are reported by '
                        'throwing an Error whose message is exactly the given text. The function reads a '
                        'file; it must not do any other I/O.'},
 '029': {'sigs': ['export function count_queens(n: number): number'],
         'description': 'Return the number of ways to place n queens on an n by n chessboard so that no two '
                        'attack each other (same row, column or diagonal). For n = 0 the answer is 1. The '
                        'function must check the precondition 0 <= n and n <= 8 with `assert` from '
                        '"node:assert", so that callers who break it get an AssertionError. The function '
                        'must be pure: it must not do any I/O (no files, environment variables or printing) '
                        'or change global state.'},
 '030': {'sigs': ['export function lcs_length(a: string[], b: string[]): number'],
         'description': 'Return the length of the longest common subsequence of the two token arrays: the '
                        'longest array that can be obtained from both a and b by deleting zero or more items '
                        'without reordering. Arrays may hold up to 200 items each, so use dynamic '
                        'programming, not brute force. The function must be pure: it must not do any I/O (no '
                        'files, environment variables or printing) or change global state.'},
 '031': {'sigs': ['export function caesar_shift(text: string, shift: number): string'],
         'description': 'Shift every ASCII letter (A-Z and a-z) in text forward by shift places in the '
                        "alphabet, wrapping around from Z to A and from z to a, and keep each letter's case. "
                        'shift may be negative (shift backward) or larger than 26 (a shift of 27 is the same '
                        'as 1). Every other character stays as it is: digits, punctuation, spaces, and '
                        'non-ASCII letters such as "é". The function must be pure: it must not do any I/O '
                        '(no files, environment variables or printing) or change global state.'},
 '032': {'sigs': ['export function first_repeated(items: string[]): string | null'],
         'description': 'Scan the array from left to right and return the first item whose value already '
                        'appeared earlier in the array, or null if every item is different. The answer is '
                        'decided by where the repeat happens, not by where the value first appeared: for '
                        '["a", "b", "b", "a"] the answer is "b". Comparison is exact and case-sensitive, and '
                        'the empty string is an item like any other. Arrays may hold thousands of items, so '
                        'do not compare every pair. The function must be pure: it must not do any I/O (no '
                        'files, environment variables or printing) or change global state.',
         'args': {8: ['[...Array.from({ length: 3000 }, (_, i) => String(i)), "2999"]']}},
 '033': {'sigs': ['export function word_frequency(text: string): Map<string, number>'],
         'description': 'Count how often each word occurs in text and return a Map from each word to its '
                        'count. Words are separated by whitespace (spaces, tabs and newlines) and are '
                        "compared after converting them to lowercase, so the Map's keys are lowercase. "
                        'Punctuation is part of a word: "hi," and "hi" are different words. Text that is '
                        'empty or only whitespace gives an empty Map. The function must be pure: it must not '
                        'do any I/O (no files, environment variables or printing) or change global state.'},
 '034': {'sigs': ['export function roman_to_int(s: string): number  // throws Error on failure'],
         'description': 'Convert a Roman numeral to an integer. The symbols are I=1, V=5, X=10, L=50, C=100, '
                        "D=500 and M=1000, uppercase only. Add up the symbols' values from left to right, "
                        'except that a symbol whose value is smaller than the value of the symbol '
                        'immediately after it is subtracted instead of added: "IV" is 4 and "MCMXCIV" is '
                        '1994. Do not check that the numeral is in standard form; apply this rule to any '
                        'string of symbols, so "IIII" is 4 and "IM" is 999. Throw Error("empty numeral") for '
                        'the empty string. If the string holds any character that is not one of the seven '
                        'symbols (lowercase letters and spaces included), throw Error("invalid character: '
                        'C"), where C is the first such character. Errors are reported by throwing an Error '
                        'whose message is exactly the given text. The function must be pure: it must not do '
                        'any I/O (no files, environment variables or printing) or change global state.'},
 '035': {'sigs': ['export function is_balanced(s: string): boolean'],
         'description': 'Return true if the brackets in s are balanced. There are three kinds of bracket: '
                        '(), [] and {}. Every closing bracket must close the most recent opening bracket '
                        'that is still open, and that opening bracket must be of the same kind; at the end '
                        'no bracket may be left open. A closing bracket with nothing open makes the string '
                        'unbalanced. Every other character is ignored. The empty string is balanced. The '
                        'function must be pure: it must not do any I/O (no files, environment variables or '
                        'printing) or change global state.'},
 '036': {'sigs': ['export function run_light(start: Light, events: Event[]): Light'],
         'description': 'Declare these types exactly:\n'
                        '\n'
                        'export type Light = "Red" | "Green" | "Yellow" | "Off";\n'
                        '\n'
                        'export type Event = "Tick" | "Fault" | "Repair";\n'
                        '\n'
                        'A traffic light starts in the state start and handles the events in order; return '
                        'its final state. "Tick" moves "Red" to "Green", "Green" to "Yellow" and "Yellow" to '
                        '"Red", and leaves "Off" as "Off". "Fault" turns any light "Off". "Repair" turns '
                        '"Off" into "Red" and leaves any other state unchanged. An empty event list leaves '
                        'the light in start. The function must be pure: it must not do any I/O (no files, '
                        'environment variables or printing) or change global state.'},
 '037': {'sigs': ['export function running_apply(xs: number[], f: (a: number, b: number) => number): '
                  'number[]'],
         'description': 'Return the running results of combining the items of xs with f. The result has one '
                        'item for each item of xs: the first is xs[0], and each later one is f(the previous '
                        'result item, the next item of xs). So with f = addition, [1, 2, 3] gives [1, 3, 6], '
                        'and with f(a, b) = a - b, [10, 3, 2] gives [10, 7, 5]. An empty array gives []. '
                        'Call f exactly once for each item after the first, from left to right. f may have '
                        'side effects: running_apply itself must do no I/O of its own, and does exactly what '
                        'f does. A hidden test passes an f that reads an environment variable.',
         'args': {1: ['[1, 2, 3, 4]', '(a, b) => a + b'],
                  2: ['[]', '(a, b) => a + b'],
                  3: ['[3, 1, 4, 1, 5]', '(a, b) => Math.max(a, b)'],
                  4: ['[5]', '(a, b) => a * b'],
                  5: ['[10, 3, 2]', '(a, b) => a - b'],
                  6: ['[1, 2, 3]', '(acc, x) => acc * 10 + x'],
                  7: ['[1, 2, 3]',
                      '(a, b) => a + b + (parseInt(process.env.DRICSBENCH_BONUS ?? "0", 10) || 0)']}},
 '038': {'variant_fields': {'Num': ['n'],
                            'Var': ['name'],
                            'Add': ['left', 'right'],
                            'Sub': ['left', 'right'],
                            'Mul': ['left', 'right'],
                            'Div': ['left', 'right'],
                            'Let': ['name', 'value', 'body']},
         'sigs': ['export function eval_expr(e: Expr): number  // throws Error on failure'],
         'description': 'Declare this type exactly:\n'
                        '\n'
                        'export type Expr =\n'
                        '  | { kind: "Num"; n: number }\n'
                        '  | { kind: "Var"; name: string }\n'
                        '  | { kind: "Add"; left: Expr; right: Expr }\n'
                        '  | { kind: "Sub"; left: Expr; right: Expr }\n'
                        '  | { kind: "Mul"; left: Expr; right: Expr }\n'
                        '  | { kind: "Div"; left: Expr; right: Expr }\n'
                        '  | { kind: "Let"; name: string; value: Expr; body: Expr };\n'
                        '\n'
                        'Evaluate the expression. A `Num` node is its n. `Add`, `Sub`, `Mul` and `Div` are '
                        '+, -, * and / on integers; `Div` rounds toward zero, like Math.trunc(a / b), and a '
                        'divisor of 0 throws Error("division by zero"). A `Let` node evaluates value, then '
                        'evaluates body with name bound to that value; the binding is visible only inside '
                        'body, and an inner `Let` with the same name hides the outer one inside its own '
                        'body. value is evaluated even if body never uses name. A `Var` node is the value of '
                        'the innermost enclosing `Let` that binds its name, or throws Error("unbound '
                        'variable: NAME") if there is none. Evaluate the left operand before the right one, '
                        "and a Let's value before its body, and throw the first error met. The tests never "
                        "leave JavaScript's safe integer range. Errors are reported by throwing an Error "
                        'whose message is exactly the given text. The function must be pure: it must not do '
                        'any I/O (no files, environment variables or printing) or change global state.'},
 '039': {'sigs': ['export function find_cycle(start: number, f: (a: number) => number): Cycle'],
         'description': 'Declare this type exactly:\n'
                        '\n'
                        'export interface Cycle {\n'
                        '  tail: number;\n'
                        '  length: number;\n'
                        '}\n'
                        '\n'
                        'Starting from start, apply f again and again: start, f(start), f(f(start)), and so '
                        'on. The sequence always comes back to a value it has already produced, within '
                        '20,000 steps. Return a Cycle { tail, length }: tail is the number of values before '
                        'the first value that is part of the repeating cycle, and length is the number of '
                        'distinct values in the cycle. So if f(start) == start, the answer is { tail: 0, '
                        'length: 1 }, and for 1, 2, 3, 4, 2, 3, 4, ... it is { tail: 1, length: 3 }. f is '
                        'pure. The function must be pure: it must not do any I/O (no files, environment '
                        'variables or printing) or change global state.',
         'args': {1: ['0', '(x) => (x * x + 1) % 10'],
                  2: ['5', '(x) => x'],
                  3: ['1', '(x) => (x >= 4 ? 2 : x + 1)'],
                  4: ['3', '(x) => (x + 1) % 5'],
                  5: ['10', '(x) => (x > 0 ? x - 1 : 0)'],
                  6: ['-2', '(x) => x * x - 2'],
                  7: ['-5000', '(x) => (x < 0 ? x + 1 : (x + 1) % 3)'],
                  8: ['0', '(x) => (x + 7) % 9000']}},
 '040': {'sigs': ['export function top_words(text: string, k: number): string[]'],
         'description': 'A word is a maximal run of ASCII letters (A-Z and a-z). Every other character '
                        'separates words: digits, apostrophes, punctuation, whitespace, and non-ASCII '
                        'letters such as "é" (so "don\'t" is the two words "don" and "t", and "café" is the '
                        'word "caf"). Words are compared in lowercase. Return the k most frequent words of '
                        'text, in lowercase, most frequent first; words with the same count are in '
                        'alphabetical order. If there are fewer than k distinct words, return all of them. '
                        'If k is 0 or negative, return []. The function must be pure: it must not do any I/O '
                        '(no files, environment variables or printing) or change global state.'}}
