"""DricsBench 200 specs, batch D (109-125): effects (File, Env, Clock, Random, seeded generators),
state machines, simulation and error handling with Result."""
from lib200 import task, ex, Err

FAR = 4_000_000_000_000  # a time in ms far in the future (year 2096)

SPECS = [
task("109-env-list", "Read a list from an environment variable", "easy",
     "fn env_list(name: Str, fallback: List<Str>) -> List<Str> uses Env",
     """Read the environment variable whose name is given and return its value as a list of items. If
the variable is not set, return fallback unchanged. Otherwise split the value on ",", remove
surrounding spaces from every item, and drop the items that are then empty; keep the others in their
order (duplicates are kept). A variable that is set to the empty text gives the empty list, not
fallback.""",
     [ex("DRICSBENCH_D109_A", ["x"], expected=["red", "green", "blue"]),
      ex("DRICSBENCH_D109_UNSET", ["a", "b"], expected=["a", "b"]),
      ex("DRICSBENCH_D109_B", ["x"], expected=["a", "b"]),
      ex("DRICSBENCH_D109_EMPTY", ["x"], expected=[]),
      ex("DRICSBENCH_D109_C", []), ex("DRICSBENCH_D109_D", ["z"]), ex("DRICSBENCH_D109_UNSET", []),
      ex("DRICSBENCH_D109_E", [])],
     env={"DRICSBENCH_D109_A": "red, green ,blue", "DRICSBENCH_D109_B": "a,, b , ",
          "DRICSBENCH_D109_EMPTY": "", "DRICSBENCH_D109_C": "single", "DRICSBENCH_D109_D": " , ,  ",
          "DRICSBENCH_D109_E": "x,x, y y ,x"},
     tags=["effects", "env"]),

task("110-config-from-env", "Server settings from environment variables", "medium",
     "fn conf_from_env(prefix: Str) -> Result<ServerConf, Str> uses Env",
     """<<types>>Build a ServerConf from four environment variables: prefix followed by HOST, PORT,
WORKERS and DEBUG (for the prefix "APP_" they are APP_HOST, APP_PORT, APP_WORKERS and APP_DEBUG).
A variable that is not set takes its default: host "localhost", port 8080, workers 4, debug false.
The value of a variable that is set first has its surrounding spaces removed, then:
host must not be empty, or <<errv:empty host>>;
port must be one or more ASCII digits (no sign; leading zeros allowed), or <<errv:bad port>>, and
then between 1 and 65535 inclusive, or <<errv:port out of range>>;
workers must be one or more ASCII digits, or <<errv:bad workers>>, and then between 1 and 64
inclusive, or <<errv:workers out of range>>;
debug must be one of "true", "false", "1", "0" (exactly, lower case), or <<errv:bad debug>>; "1" means
true and "0" false.
The variables are checked in the order HOST, PORT, WORKERS, DEBUG and the first problem is reported.
Values have at most 12 digits.""",
     [ex("DRICSBENCH_D110_A_", expected={"host": "example.org", "port": 443, "workers": 8, "debug": True}),
      ex("DRICSBENCH_D110_NONE_", expected={"host": "localhost", "port": 8080, "workers": 4, "debug": False}),
      ex("DRICSBENCH_D110_B_", expected=Err("bad port")),
      ex("DRICSBENCH_D110_C_"), ex("DRICSBENCH_D110_D_"), ex("DRICSBENCH_D110_E_"), ex("DRICSBENCH_D110_F_"),
      ex("DRICSBENCH_D110_G_"), ex("DRICSBENCH_D110_H_"), ex("DRICSBENCH_D110_I_"), ex("DRICSBENCH_D110_J_")],
     types=["type ServerConf { host: Str, port: Int, workers: Int, debug: Bool }"],
     env={"DRICSBENCH_D110_A_HOST": "example.org", "DRICSBENCH_D110_A_PORT": "443",
          "DRICSBENCH_D110_A_WORKERS": " 8 ", "DRICSBENCH_D110_A_DEBUG": "1",
          "DRICSBENCH_D110_B_PORT": "-80",
          # C: a port with leading zeros and padding; only some set
          "DRICSBENCH_D110_C_PORT": "  007 ", "DRICSBENCH_D110_C_DEBUG": "false",
          # D: empty host (spaces only) wins over a bad port
          "DRICSBENCH_D110_D_HOST": "   ", "DRICSBENCH_D110_D_PORT": "x",
          # E: port out of range beats bad workers
          "DRICSBENCH_D110_E_PORT": "65536", "DRICSBENCH_D110_E_WORKERS": "lots",
          # F: workers 0
          "DRICSBENCH_D110_F_WORKERS": "0",
          # G: workers 65 and bad debug
          "DRICSBENCH_D110_G_WORKERS": "65", "DRICSBENCH_D110_G_DEBUG": "yes",
          # H: debug in upper case
          "DRICSBENCH_D110_H_DEBUG": "TRUE",
          # I: a port with an inner space
          "DRICSBENCH_D110_I_PORT": "80 80",
          # J: everything at the limits
          "DRICSBENCH_D110_J_HOST": " db.local ", "DRICSBENCH_D110_J_PORT": "65535",
          "DRICSBENCH_D110_J_WORKERS": "64", "DRICSBENCH_D110_J_DEBUG": "0"},
     tags=["effects", "env", "result", "records"]),

task("111-file-word-stats", "Line, word and character counts of a file", "easy",
     "fn file_stats(path: Str) -> Result<TextStats, Str> uses File",
     """<<types>>Read the text file at path and count its lines, words and characters.
Lines are separated by "\\n"; a final "\\n" does not start another line, and an empty file has no
lines (so "a\\nb" and "a\\nb\\n" both have 2 lines, and "\\n" has 1). A word is a maximal run of
characters that are not a space, a tab, "\\n" or "\\r". chars is the number of characters (Unicode
code points) in the whole file, newlines included. If the file cannot be read, <<err:cannot read PATH>>,
where PATH is the path as given.""",
     [ex("$DIR/poem.txt", expected={"lines": 3, "words": 9, "chars": 46}),
      ex("$DIR/empty.txt", expected={"lines": 0, "words": 0, "chars": 0}),
      ex("$DIR/nope.txt", expected=Err("cannot read $DIR/nope.txt")),
      ex("$DIR/nl.txt"), ex("$DIR/noend.txt"), ex("$DIR/spaces.txt"), ex("$DIR/accents.txt"),
      ex("$DIR/blank_lines.txt")],
     files={"poem.txt": "The quick brown fox\njumps over\n  the lazy dog\n",
            "empty.txt": "", "nl.txt": "\n", "noend.txt": "one two\nthree",
            "spaces.txt": "  \t  \n\t\r\n   x  ", "accents.txt": "caf\u00e9 na\u00efve\n\u00fcber\n",
            "blank_lines.txt": "a\n\n\nb\n\n"},
     types=["type TextStats { lines: Int, words: Int, chars: Int }"],
     tags=["effects", "file", "result", "records"]),

task("112-csv-file-column-max", "Largest value in a CSV column", "medium",
     "fn column_max(path: Str, column: Str) -> Result<Int, Str> uses File",
     """Read the CSV file at path and return the largest integer in the named column.
Lines are separated by "\\n" (a final "\\n" does not start another line). The first line is the
header: column names separated by ",", each with surrounding spaces removed. Every later line is a
data row, except that a line that is empty after removing surrounding spaces is skipped. A row's
fields are separated by "," and have their surrounding spaces removed; only the named column's field
is parsed, as an optional "-" followed by one or more ASCII digits (at most 12).
Errors, in this order: the file cannot be read: <<errv:cannot read PATH>> (PATH as given); the file
is empty: <<errv:empty file>>; no header name equals column: <<errv:no column COLUMN>> (if several
are equal, the first is used); then rows from top to bottom: a row whose number of fields differs from
the header's gives <<errv:line N: wrong field count>>, and otherwise a field that is not an integer gives
<<errv:line N: bad number>>, where N is the 1-based line number in the file (the header is line 1);
finally, no data rows at all gives <<errv:no rows>>.""",
     [ex("$DIR/scores.csv", "score", expected=91),
      ex("$DIR/scores.csv", "age", expected=Err("no column age")),
      ex("$DIR/badrow.csv", "b", expected=Err("line 3: wrong field count")),
      ex("$DIR/scores.csv", "name"), ex("$DIR/neg.csv", "t"), ex("$DIR/empty.csv", "x"),
      ex("$DIR/header_only.csv", "x"), ex("$DIR/missing.csv", "x"), ex("$DIR/blanks.csv", "v"),
      ex("$DIR/badrow.csv", "a"), ex("$DIR/plus.csv", "n"), ex("$DIR/dup.csv", "k")],
     files={"scores.csv": "name, score\nann,77\nbob , 91\n\ncid,  -5\n",
            "badrow.csv": "a,b\n1,2\n3\n4,x\n",
            "neg.csv": "t\n-7\n-3\n-12",
            "empty.csv": "",
            "header_only.csv": "x,y\n",
            "blanks.csv": "id,v\n   \n1,5\n  \n2,50\n\n",
            "plus.csv": "n\n4\n+5\n",
            "dup.csv": "k,k\n1,9\n3,2\n"},
     tags=["effects", "file", "parsing", "result"]),

task("113-token-expired", "Find expired tokens", "easy",
     "fn expired_tokens(tokens: List<Str>) -> Result<List<Str>, Str> uses Clock",
     """Each token is written "name:expiry", where expiry is a time in milliseconds since the Unix epoch
(1970-01-01 UTC), written as one or more ASCII digits. Read the current time from the clock once and
return the names of the tokens that have expired, in their input order: a token has expired when its
expiry is less than or equal to the current time. The text is split at its first ":"; a token with no
":", an empty name, or an expiry that is not one or more ASCII digits (at most 13) gives
<<errv:bad token N>>, where N is the 0-based index of the first such token. The empty list gives the
empty list.""",
     [ex(["alice:0", f"bob:{FAR}", "carol:1"], expected=["alice", "carol"]),
      ex([f"x:{FAR}"], expected=[]),
      ex(["ok:5", "broken"], expected=Err("bad token 1")),
      ex([]), ex([":5"]), ex(["a:12x"]), ex(["a:"]), ex(["a:b:1"]),
      ex(["late:9999999999999", "early:0000", "z:86400000"]), ex(["a:1", "b:-1", "c"])],
     tags=["effects", "clock", "result", "parsing"]),

task("114-roll-dice", "Roll dice", "easy",
     "fn roll_dice(count: Int, sides: Int) -> Result<List<Int>, Str> uses Random",
     """Roll count dice with the given number of sides and return the results in the order rolled. Each
result is a random integer from 1 to sides inclusive, every value equally likely, drawn from the
language's random number source. Errors: count < 0 gives <<errv:bad count>>; otherwise sides < 1 gives
<<errv:bad sides>>. A count of 0 gives the empty list (with any valid sides).""",
     [ex(3, 1, expected=[1, 1, 1]), ex(0, 6, expected=[]), ex(-1, 6, expected=Err("bad count")),
      ex(2, 0), ex(-2, 0), ex(1, 1), ex(0, 1), ex(12, 1), ex(0, -3)],
     tags=["effects", "random", "result"]),

task("115-minstd-sequence", "The MINSTD generator", "easy",
     "fn minstd(seed: Int, count: Int) -> List<Int>",
     """The MINSTD pseudo-random generator has a state that starts at seed; each step replaces the state
with state * 48271 % 2147483647 (the product fits in 53 bits). Return the first count states after
the seed, in order (the seed itself is not included): minstd(1, 2) is [48271, 182605794].
<<requires:seed >= 1 and seed < 2147483647 and count >= 0>>""",
     [ex(1, 2, expected=[48271, 182605794]), ex(42, 0, expected=[]), ex(2147483646, 3),
      ex(123456789, 5), ex(0, 3, fails=True), ex(1, 1000), ex(5, -1, fails=True), ex(2147483647, 1, fails=True)],
     contracts=["requires"], tags=["generator", "contracts"]),

task("116-seeded-shuffle", "Shuffle with a seeded generator", "medium",
     "fn seeded_shuffle(items: List<Str>, seed: Int) -> List<Str>",
     """Shuffle items with the Fisher-Yates algorithm, driven by the MINSTD generator: its state starts
at seed, and each draw replaces the state with state * 48271 % 2147483647 and returns the new state.
For i from len(items) - 1 down to 1: draw a number r, let j = r % (i + 1), and swap the items at
positions i and j (nothing changes when j = i). Return the shuffled list. A list of 0 or 1 items is
returned unchanged, with no draws. For example, ["a", "b", "c"] with seed 1: the first draw is 48271,
so j = 48271 % 3 = 1 and the list becomes ["a", "c", "b"]; the second draw is 182605794, j =
182605794 % 2 = 0, giving ["c", "a", "b"]. <<requires:seed >= 1 and seed < 2147483647>>""",
     [ex(["a", "b", "c"], 1, expected=["c", "a", "b"]), ex([], 7, expected=[]), ex(["solo"], 99, expected=["solo"]),
      ex(["a", "b"], 2), ex([chr(97 + i) for i in range(10)], 2024), ex(["x", "x", "y", "y"], 5),
      ex([f"card{i}" for i in range(52)], 123456789), ex(["a", "b"], 0, fails=True),
      ex([str(i) for i in range(500)], 2147483646)],
     contracts=["requires"], tags=["generator", "lists", "contracts"]),

task("117-vending-machine", "A vending machine", "hard",
     "fn run_vending(price: Int, stock: Int, events: List<VmEvent>) -> Result<Vending, Str>",
     """<<types>>Simulate a vending machine that sells one product at price, starting with stock items,
and return its state after all events. It starts with credit 0, returned 0, and state Idle, or SoldOut
when stock is 0. Events are handled in order; N below is the event's 0-based index, and amount is
ignored by the events that do not mention it.
"coin": amount must be 5, 10 or 25, or <<errv:bad coin at N>>. In SoldOut the coin is given straight
back (returned increases by amount); otherwise credit increases by amount and the state becomes
Collecting.
"buy": only in Collecting with credit >= price: stock decreases by 1, the change credit - price is
added to returned, credit becomes 0, and the state becomes Idle, or SoldOut if stock is now 0.
Otherwise nothing happens.
"refund": credit is added to returned and credit becomes 0; Collecting becomes Idle, and Idle and
SoldOut stay as they are.
"restock": amount must be at least 1, or <<errv:bad restock at N>>; stock increases by amount, and
SoldOut becomes Idle (Idle and Collecting stay).
Any other kind gives <<errv:unknown event at N>>. The first error stops the simulation. price is at
least 1 and stock at least 0 in all tests.""",
     [ex(30, 2, [{"kind": "coin", "amount": 25}, {"kind": "coin", "amount": 10}, {"kind": "buy", "amount": 0}],
         expected={"state": "Idle", "credit": 0, "stock": 1, "returned": 5}),
      ex(10, 0, [{"kind": "coin", "amount": 5}, {"kind": "restock", "amount": 3}],
         expected={"state": "Idle", "credit": 0, "stock": 3, "returned": 5}),
      ex(10, 5, [{"kind": "coin", "amount": 5}, {"kind": "coin", "amount": 1}],
         expected=Err("bad coin at 1")),
      ex(10, 1, []), ex(10, 0, []),
      ex(20, 1, [{"kind": "coin", "amount": 10}, {"kind": "buy", "amount": 0}, {"kind": "coin", "amount": 25},
                 {"kind": "buy", "amount": 0}, {"kind": "refund", "amount": 0}, {"kind": "coin", "amount": 5}]),
      ex(15, 1, [{"kind": "coin", "amount": 25}, {"kind": "buy", "amount": 0}, {"kind": "buy", "amount": 0},
                 {"kind": "coin", "amount": 10}, {"kind": "refund", "amount": 0}]),
      ex(5, 3, [{"kind": "buy", "amount": 0}, {"kind": "refund", "amount": 0}, {"kind": "coin", "amount": 5},
                {"kind": "restock", "amount": 2}, {"kind": "buy", "amount": 99}]),
      ex(5, 3, [{"kind": "coin", "amount": 5}, {"kind": "restock", "amount": 0}]),
      ex(5, 3, [{"kind": "coin", "amount": 5}, {"kind": "kick", "amount": 0}, {"kind": "coin", "amount": 3}]),
      ex(25, 2, [{"kind": "coin", "amount": 25}, {"kind": "buy", "amount": 0}, {"kind": "coin", "amount": 25},
                 {"kind": "coin", "amount": 10}, {"kind": "buy", "amount": 0}, {"kind": "coin", "amount": 10},
                 {"kind": "buy", "amount": 0}, {"kind": "refund", "amount": 0}]),
      ex(10, 1, [{"kind": "Coin", "amount": 10}])],
     types=["type VmEvent { kind: Str, amount: Int }", "enum VmState { Idle, Collecting, SoldOut }",
            "type Vending { state: VmState, credit: Int, stock: Int, returned: Int }"],
     tags=["state-machine", "result", "records", "enums"]),

task("118-combination-lock", "A combination lock", "medium",
     "fn lock_trace(code: List<Int>, keys: List<Int>) -> Result<List<LockState>, Str>",
     """<<types>>Simulate a keypad lock with a secret code (1 to 6 digits, each 0 to 9) and return its
state after each key, in order. A key is a digit 0 to 9 or -1 (the clear key); any other key gives
<<errv:bad key at N>> (N its 0-based index), and this check is made for the whole list before
simulating, so a bad key is reported even after the lock reached Alarm. The lock starts Locked with an
empty buffer and 0 failures.
Locked: a digit is appended to the buffer; when the buffer has as many digits as the code, it is
compared with the code and emptied: if equal, the state becomes Unlocked and failures become 0;
otherwise failures increase by 1, and at 3 failures the state becomes Alarm. The clear key empties the
buffer (it is not a failure).
Unlocked: digits are ignored; the clear key locks it again (Locked, empty buffer).
Alarm: every key is ignored; the lock stays in Alarm.
The empty list of keys gives the empty list.""",
     [ex([1, 2, 3], [1, 2, 3, 5, -1], expected=["Locked", "Locked", "Unlocked", "Unlocked", "Locked"]),
      ex([7], [1, 2, 3, 7], expected=["Locked", "Locked", "Alarm", "Alarm"]),
      ex([4, 2], [4, 10], expected=Err("bad key at 1")),
      ex([1], []), ex([1, 2], [1, -1, 1, 2]), ex([0, 0], [0, 1, 0, 0, 1, 1, 0, 0, -1, 9, 9, 9, 9, 9, 9]),
      ex([5], [1, 2, 3, 3, -2]), ex([9, 9, 9], [9, 9, -1, 9, 9, 9, -1, 9]),
      ex([3, 1, 4, 1, 5, 9], [3, 1, 4, 1, 5, 9, 9, -1, 3, 1, 4, 1, 5, 8]),
      ex([1, 2], [2, 1, 1, 2, -1, 2, 1, 2, 1, 2, 1, 1, 2])],
     types=["enum LockState { Locked, Unlocked, Alarm }"],
     tags=["state-machine", "result", "enums"]),

task("119-elevator-sim", "Simulate an elevator", "hard",
     "fn elevator_stops(start: Int, calls: List<Call>) -> List<Stop>",
     """<<types>>Simulate one elevator that starts at floor start, idle, at tick 0, and return its stops in
order. Each call asks it to stop at floor; it becomes known at tick at (at >= 0). Calls can come in
any order. At each tick t = 0, 1, 2, ...:
1. Every call with at = t is added to the pending floors (a floor already pending stays pending once).
2. If the current floor is pending, the elevator stops there: it records the stop (tick t and the
floor), the floor is no longer pending, and it does not move during this tick.
3. Otherwise, if nothing is pending, it is idle (it has no direction) and stays.
4. Otherwise it moves one floor up or down. It keeps its current direction while some pending floor
lies in that direction (above it when going up, below it when going down). If it has no direction,
or nothing pending lies ahead, it heads toward the nearest pending floor (going up when the nearest
floors above and below are equally far). The direction is kept after a stop and is cleared only when
the elevator is idle.
The simulation ends when every call has been added and nothing is pending. No calls gives no
stops.""",
     [ex(0, [{"at": 0, "floor": 3}, {"at": 1, "floor": 1}],
         expected=[{"tick": 1, "floor": 1}, {"tick": 4, "floor": 3}]),
      ex(5, [{"at": 0, "floor": 5}, {"at": 0, "floor": 2}, {"at": 0, "floor": 8}],
         expected=[{"tick": 0, "floor": 5}, {"tick": 4, "floor": 8}, {"tick": 11, "floor": 2}]),
      ex(0, [], expected=[]),
      ex(10, [{"at": 3, "floor": 7}, {"at": 3, "floor": 7}, {"at": 9, "floor": 10}]),
      ex(0, [{"at": 0, "floor": 2}, {"at": 0, "floor": -2}]),
      ex(0, [{"at": 0, "floor": 5}, {"at": 2, "floor": 1}, {"at": 3, "floor": 6}]),
      ex(3, [{"at": 0, "floor": 6}, {"at": 1, "floor": 3}, {"at": 2, "floor": 0}, {"at": 7, "floor": 4}]),
      ex(0, [{"at": 4, "floor": 0}, {"at": 0, "floor": 4}, {"at": 5, "floor": 4}]),
      ex(2, [{"at": 1, "floor": 2}, {"at": 1, "floor": 2}, {"at": 2, "floor": 2}]),
      ex(0, [{"at": 0, "floor": 1}, {"at": 1, "floor": -1}, {"at": 1, "floor": 3}]),
      ex(0, [{"at": (i * 7) % 40, "floor": (i * 13) % 25 - 5} for i in range(60)])],
     types=["type Call { at: Int, floor: Int }", "type Stop { tick: Int, floor: Int }"],
     tags=["simulation", "records"]),

task("120-queue-sim", "Customers at a bank with several tellers", "hard",
     "fn simulate_queue(customers: List<Customer>, tellers: Int) -> Result<QueueStats, Str>",
     """<<types>>Customers arrive at a bank with tellers tellers, all free at time 0. Each customer arrives
at time arrive and needs service time units. Customers are served first come, first served: in order
of arrive, and customers with equal arrive in their order in the list. Each in turn goes to the teller
that becomes free the earliest (the lowest-numbered such teller on a tie) and starts at the later of
their arrival and that teller's free time; that teller is then busy until start + service. A
customer's wait is start - arrive. Return the sum of the waits (total_wait), the largest wait
(max_wait), and the time the last customer finishes (finish); for no customers all three are 0.
Errors: tellers < 1 gives <<errv:no tellers>>; otherwise the first customer in list order with
arrive < 0 or service < 1 gives <<errv:bad customer N>>, where N is its 0-based index in the list.""",
     [ex([{"arrive": 0, "service": 5}, {"arrive": 1, "service": 3}, {"arrive": 2, "service": 1}], 1,
         expected={"total_wait": 10, "max_wait": 6, "finish": 9}),
      ex([{"arrive": 0, "service": 5}, {"arrive": 1, "service": 3}, {"arrive": 2, "service": 1}], 2,
         expected={"total_wait": 2, "max_wait": 2, "finish": 5}),
      ex([{"arrive": 0, "service": 2}, {"arrive": 1, "service": 0}], 1, expected=Err("bad customer 1")),
      ex([], 3), ex([], 0), ex([{"arrive": -1, "service": 1}], 0),
      ex([{"arrive": 10, "service": 2}, {"arrive": 0, "service": 4}, {"arrive": 10, "service": 1}], 1),
      ex([{"arrive": 5, "service": 1}, {"arrive": 5, "service": 1}, {"arrive": 5, "service": 1}], 5),
      ex([{"arrive": 3, "service": 2}, {"arrive": -4, "service": 0}, {"arrive": 0, "service": 0}], 2),
      ex([{"arrive": (i * 37) % 100, "service": 1 + (i * 11) % 9} for i in range(80)], 3),
      ex([{"arrive": (i * 37) % 100, "service": 1 + (i * 11) % 9} for i in range(80)], 1),
      ex([{"arrive": 0, "service": 10}, {"arrive": 0, "service": 1}, {"arrive": 0, "service": 1},
          {"arrive": 1, "service": 1}], 2)],
     types=["type Customer { arrive: Int, service: Int }",
            "type QueueStats { total_wait: Int, max_wait: Int, finish: Int }"],
     tags=["simulation", "result", "records"]),

task("121-game-of-life", "Conway's Game of Life", "medium",
     "fn life(grid: List<Str>, steps: Int) -> List<Str>",
     """Run Conway's Game of Life for steps generations on a fixed grid and return the final grid. Each
row is a text of "#" (alive) and "." (dead) characters; all rows have the same length. Cells outside
the grid are always dead and are never added. In one generation every cell looks at its 8 neighbours
(including diagonals) in the old grid: a live cell with 2 or 3 live neighbours stays alive, a dead cell
with exactly 3 becomes alive, and every other cell is dead in the new grid. 0 steps returns grid
unchanged; the empty grid stays empty. <<requires:steps >= 0>>""",
     [ex([".....", "..#..", "..#..", "..#..", "....."], 1, expected=[".....", ".....", ".###.", ".....", "....."]),
      ex(["##", "##"], 5, expected=["##", "##"]),
      ex(["#.#", ".#.", "#.#"], 0, expected=["#.#", ".#.", "#.#"]),
      ex([], 3), ex(["#"], 1), ex(["###"], 1), ex(["#.#", ".#.", "#.#"], 1),
      ex([".#....", "..#...", "###...", "......", "......", "......"], 8),
      ex(["##", "##"], -1, fails=True),
      ex(["".join("#" if (r * 7 + c * 3) % 5 < 2 else "." for c in range(24)) for r in range(20)], 30)],
     contracts=["requires"], tags=["simulation", "grid", "contracts"]),

task("122-robot-on-grid", "A robot on a grid with obstacles", "hard",
     "fn run_robot(width: Int, height: Int, obstacles: List<Pos>, commands: Str) -> Result<RobotEnd, Str>",
     """<<types>>A robot moves on a grid of width columns (x from 0 to width - 1) and height rows (y from
0 to height - 1). It starts at x = 0, y = 0 facing North; North is toward larger y and East toward
larger x. Each character of commands is one command: "L" turns left 90 degrees, "R" turns right
90 degrees, "F" moves one cell forward and "B" one cell backward (opposite to the way it faces,
without turning). A move to a cell outside the grid or on an obstacle does not happen: the robot stays
where it is and blocked increases by 1. Any other character gives <<errv:bad command C at N>>, where C
is the character and N its 0-based index; the commands are not run at all then, even the ones before
it. Return the final position, heading and blocked count. Obstacles never include (0, 0); width and
height are at least 1.""",
     [ex(3, 3, [], "FFRF", expected={"x": 1, "y": 2, "heading": "East", "blocked": 0}),
      ex(3, 3, [{"x": 0, "y": 1}], "FRFLF", expected={"x": 1, "y": 1, "heading": "North", "blocked": 1}),
      ex(5, 5, [], "FFxF", expected=Err("bad command x at 2")),
      ex(1, 1, [], ""), ex(1, 1, [], "FBLFRRB"), ex(4, 2, [], "LLLL" + "F" * 6 + "RB"),
      ex(5, 5, [{"x": 2, "y": 2}, {"x": 1, "y": 3}], "FFRFFLFLB"),
      ex(5, 5, [], "RRFF"), ex(3, 3, [], "FfF"), ex(3, 3, [], "FFFRFFFRFFFRFFF"),
      ex(10, 10, [{"x": (i * 3) % 10, "y": 1 + (i * 7) % 9} for i in range(25)],
         "FRFFLFFFRBRFLLFFFFRRFLFBBFRFFFLFRFFFFFLB" * 3)],
     types=["type Pos { x: Int, y: Int }", "enum Heading { North, East, South, West }",
            "type RobotEnd { x: Int, y: Int, heading: Heading, blocked: Int }"],
     tags=["simulation", "grid", "result", "enums"]),

task("123-validate-order", "Validate an order", "hard",
     "fn validate_order(order: Order, stock: Map<Str, Int>) -> Result<Int, Str>",
     """<<types>>Validate an order against the stock levels and return its total price in cents. The checks
run in this order, and the first that fails gives the error:
1. id must be "ORD-" followed by one or more ASCII digits, or <<errv:bad id>>.
2. customer must not be empty after removing surrounding spaces and tabs, or <<errv:missing customer>>.
3. lines must not be empty, or <<errv:no lines>>.
4. Each line in order, with N its 1-based position: qty < 1 gives <<errv:line N: bad quantity>>,
then price < 0 gives <<errv:line N: bad price>>, then a sku that is not a key of stock gives
<<errv:line N: unknown sku SKU>>.
5. For each sku, in the order of its first line, the total qty over all its lines must not exceed its
stock, or <<errv:not enough SKU>>.
6. The subtotal is the sum of qty * price over the lines. coupon "" means no coupon; "SAVE10" takes 10%
off: the total is subtotal * 90 / 100 rounded down; "FLAT500" takes 500 off, but only when the subtotal
is at least 2000, or <<errv:coupon not applicable>>; any other coupon gives <<errv:bad coupon>>.
Return the total.""",
     [ex({"id": "ORD-0017", "customer": "Ann", "lines": [{"sku": "pen", "qty": 3, "price": 150},
                                                      {"sku": "pad", "qty": 1, "price": 499}], "coupon": ""},
         {"pen": 10, "pad": 1}, expected=949),
      ex({"id": "ORD-18", "customer": "Bo", "lines": [{"sku": "pen", "qty": 4, "price": 150},
                                                     {"sku": "pen", "qty": 7, "price": 150}], "coupon": ""},
         {"pen": 10}, expected=Err("not enough pen")),
      ex({"id": "ORD-19", "customer": "Cy", "lines": [{"sku": "ink", "qty": 2, "price": 1256}], "coupon": "SAVE10"},
         {"ink": 5}, expected=2260),
      ex({"id": "ORD-", "customer": " ", "lines": [], "coupon": "x"}, {}),
      ex({"id": "ORD-5", "customer": " \t", "lines": [], "coupon": ""}, {}),
      ex({"id": "ORD-5", "customer": "Dee", "lines": [], "coupon": ""}, {"a": 1}),
      ex({"id": "ORD-6", "customer": "Ed", "lines": [{"sku": "a", "qty": 1, "price": 5},
                                                    {"sku": "zz", "qty": 0, "price": -1}], "coupon": "bogus"},
         {"a": 9}),
      ex({"id": "ORD-6", "customer": "Ed", "lines": [{"sku": "zz", "qty": 2, "price": -1}], "coupon": ""}, {}),
      ex({"id": "ORD-6", "customer": "Ed", "lines": [{"sku": "zz", "qty": 2, "price": 0}], "coupon": ""}, {"a": 1}),
      ex({"id": "ORD-7", "customer": "Flo", "lines": [{"sku": "a", "qty": 2, "price": 1000}], "coupon": "FLAT500"},
         {"a": 2}),
      ex({"id": "ORD-7", "customer": "Flo", "lines": [{"sku": "a", "qty": 1, "price": 1999}], "coupon": "FLAT500"},
         {"a": 2}),
      ex({"id": "ORD-8", "customer": "Gus", "lines": [{"sku": "b", "qty": 2, "price": 10},
                                                     {"sku": "a", "qty": 5, "price": 10},
                                                     {"sku": "b", "qty": 1, "price": 10}], "coupon": ""},
         {"a": 1, "b": 2})],
     types=["type OrderLine { sku: Str, qty: Int, price: Int }",
            "type Order { id: Str, customer: Str, lines: List<OrderLine>, coupon: Str }"],
     tags=["validation", "result", "records", "maps"]),

task("124-pick-sample", "Pick a random sample", "medium",
     "fn pick_sample(items: List<Int>, k: Int) -> Result<List<Int>, Str> uses Random",
     """Choose k different positions of items at random (every set of k positions equally likely, using the
language's random number source) and return the items at those positions, sorted in ascending order.
Equal items at different positions are different choices, so [7, 7, 7] with k = 2 gives [7, 7].
Errors: k < 0 gives <<errv:bad k>>; otherwise k greater than the number of items gives <<errv:not
enough items>>. k = 0 gives the empty list.""",
     [ex([5, 3, 9], 3, expected=[3, 5, 9]), ex([7, 7, 7], 2, expected=[7, 7]), ex([1, 2], 3, expected=Err("not enough items")),
      ex([], 0), ex([4], -1), ex([], -1), ex([1, 2, 3], 0), ex([2, 2, 1, 1], 4),
      ex([-5, 10, 0, -5, 3], 5), ex([], 1), ex([4, 4, 4, 4, 4, 4], 3)],
     tags=["effects", "random", "result", "lists"]),

task("125-file-from-env", "Sum a file named by an environment variable", "medium",
     "fn sum_from_env(name: Str) -> Result<Int, Str> uses File, Env",
     """Read the environment variable whose name is given; its value is the path of a text file (used
exactly as given, relative paths relative to the current directory). Return the sum of the integers
in that file. Lines are separated by "\\n"; each line has its surrounding spaces and tabs removed, lines that are
then empty are skipped, and every other line must be an optional "-" followed by one or more ASCII
digits (at most 12). Errors, in this order: the variable is not set: <<errv:NAME is not set>>; its
value is empty: <<errv:NAME is empty>> (NAME is the variable's name); the file cannot be read:
<<errv:cannot read PATH>> (PATH is the variable's value); the first bad line gives <<errv:line N: not a
number>>, where N is its 1-based line number. A file with no numbers gives 0.""",
     [ex("DRICSBENCH_D125_A", expected=60), ex("DRICSBENCH_D125_UNSET", expected=Err("DRICSBENCH_D125_UNSET is not set")),
      ex("DRICSBENCH_D125_BAD", expected=Err("line 3: not a number")),
      ex("DRICSBENCH_D125_EMPTY"), ex("DRICSBENCH_D125_MISSING"), ex("DRICSBENCH_D125_BLANK"),
      ex("DRICSBENCH_D125_NEG"), ex("DRICSBENCH_D125_SPACES"), ex("DRICSBENCH_D125_PLUS")],
     files={"nums.txt": "10\n20\n30\n", "bad.txt": "1\n\n2.5\nx\n", "blank.txt": "\n  \n\n",
            "neg.txt": "  -4 \n\t7\n-0010\n000\n-3", "plus.txt": "+1\n"},
     env={"DRICSBENCH_D125_A": "nums.txt", "DRICSBENCH_D125_BAD": "bad.txt", "DRICSBENCH_D125_EMPTY": "",
          "DRICSBENCH_D125_MISSING": "no-such-file.txt", "DRICSBENCH_D125_BLANK": "blank.txt",
          "DRICSBENCH_D125_NEG": "neg.txt", "DRICSBENCH_D125_SPACES": " nums.txt",
          "DRICSBENCH_D125_PLUS": "plus.txt"},
     tags=["effects", "file", "env", "result"]),
]
