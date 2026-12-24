"""DricsBench 200 specs, batch A: parsing and text processing (060-075, tier 1)."""
from lib200 import task, ex, Err

SPECS = [
task("060-parse-csv-line", "Parse one CSV line", "medium",
     "fn parse_csv_line(line: Str) -> Result<List<Str>, Str>",
     """Split one line of CSV text into its fields. Fields are separated by commas. A field is either
unquoted (any characters other than `,` and `"`, possibly none) or quoted: it starts with `"` as its
very first character and ends at the next `"` that is not part of a doubled `""`; inside a quoted
field, `""` stands for one `"` and commas are ordinary characters. The quotes themselves are not part
of the field. Nothing is trimmed: spaces belong to the field. The line contains no newline. The empty
line is one empty field, and "a," is two fields, "a" and "".
Errors, for the first problem found reading left to right (N is a 0-based character index in line):
a `"` inside an unquoted field gives <<errv:quote in unquoted field at N>> with N the index of that
quote; a closing quote followed by a character other than a comma gives <<errv:expected comma at N>>
with N the index of that character; a quoted field with no closing quote gives
<<errv:unterminated quote>>.""",
     [ex('a,"b,c",d', expected=["a", "b,c", "d"]),
      ex('"say ""hi""",,x', expected=['say "hi"', "", "x"]),
      ex('ab"c,d', expected=Err("quote in unquoted field at 2")),
      ex(""), ex("a,"), ex('"abc'), ex('"ab"c,d'), ex('" x ", y '), ex('""'), ex('"""",""""""'),
      ex('a,"b""'), ex(",,")],
     tags=["parsing", "result", "strings"]),

task("061-word-wrap", "Greedy word wrap", "medium",
     "fn word_wrap(text: Str, width: Int) -> List<Str>",
     """Wrap text into lines of at most width characters. Words are the maximal runs of non-space
characters (the text holds only spaces and printable ASCII). A word longer than width is first cut
into pieces of exactly width characters, the last piece holding the rest; each piece then counts as a
word. Fill lines greedily: put the next word on the current line, separated by one space, if the line
stays at most width characters long, otherwise start a new line with it. Return the lines in order;
text with no words gives the empty list. <<requires:width >= 1>>""",
     [ex("the quick brown fox", 10, expected=["the quick", "brown fox"]),
      ex("abcdefghij xy", 4, expected=["abcd", "efgh", "ij", "xy"]),
      ex("   ", 5, expected=[]),
      ex("a b c d e f", 3), ex("hello", 5), ex("hello world", 1), ex("  spaced   out  words ", 7),
      ex("aa bbbbbbb c", 3), ex("one", 0, fails=True), ex("x " * 40, 9)],
     contracts=["requires"], tags=["strings", "contracts"]),

task("062-title-case", "Title case with small words", "easy",
     "fn title_case(text: Str) -> Str",
     """Convert the text (printable ASCII) to title case. Words are the maximal runs of non-space
characters, and every space is kept exactly where it is. Each word is first made lowercase. Then its
first character, if it is a letter, is made uppercase, except for the small words a, an, and, as, at,
but, by, for, in, nor, of, on, or, the, to: they stay lowercase unless they are the first or the last
word of the text. Only the first character of a word can change case this way, so "o'neil" becomes
"O'neil" and "3rd" stays "3rd".""",
     [ex("the lord of the rings", expected="The Lord of the Rings"),
      ex("A TALE OF TWO CITIES", expected="A Tale of Two Cities"),
      ex("what are you looking at", expected="What Are You Looking At"),
      ex(""), ex("  of  "), ex("of mice and men"), ex("o'neil and 3rd-place"), ex("tHe"),
      ex("war   and   peace "), ex("x-ray in the OR")],
     tags=["strings"]),

task("063-parse-ipv4", "Parse an IPv4 address", "easy",
     "fn parse_ipv4(text: Str) -> Result<Int, Str>",
     """Parse a dotted IPv4 address such as "192.168.0.1" and return it as one number:
a * 16777216 + b * 65536 + c * 256 + d for the parts a.b.c.d. Errors: if the text does not split on
"." into exactly 4 parts, <<errv:expected 4 parts>>. Otherwise check the parts from first to last,
numbered 1 to 4, and report the first bad one; for a part, check in this order: an empty part gives
<<errv:empty part N>>; a character other than an ASCII digit gives <<errv:bad character in part N>>;
more than one digit with a leading 0 gives <<errv:leading zero in part N>>; more than 3 digits or a
value above 255 gives <<errv:part N out of range>>.""",
     [ex("192.168.0.1", expected=3232235521), ex("10.0.0", expected=Err("expected 4 parts")),
      ex("1.2.03.4", expected=Err("leading zero in part 3")),
      ex("255.255.255.255"), ex("256.1.1.1"), ex("1..2.3"), ex("1.2.3.x"), ex(""),
      ex("1.2.3.4.5"), ex("1.2.3.99999999999999999999"), ex(" 1.2.3.4"), ex("1.0300.-1.4")],
     tags=["parsing", "result"]),

task("064-align-columns", "Align a table", "medium",
     "fn align_columns(rows: List<List<Str>>, aligns: Str) -> Result<List<Str>, Str>",
     """Lay out a table of text cells as aligned lines. The table has as many columns as its longest
row; a shorter row is treated as having empty cells at its end. A column's width is the length of its
longest cell. aligns gives one letter per column, from the first: `l` pads a cell on the right to
the column's width, `r` pads it on the left, `c` centres it (when the padding is odd, the extra space
goes on the right). Columns beyond the end of aligns are `l`. Each line is the padded cells joined by
two spaces, with trailing spaces then removed. Return one line per row; no rows give the empty list.
Cells are ASCII and contain no newlines. If aligns contains a character other than l, r or c, return
<<errv:bad alignment X>> where X is the first such character (even if aligns is longer than the
number of columns).""",
     [ex([["name", "qty"], ["apple", "3"], ["kiwi", "12"]], "lr", expected=["name   qty", "apple    3", "kiwi    12"]),
      ex([["a", "bbb", "c"], ["dddd"]], "rc", expected=["   a  bbb  c", "dddd"]),
      ex([["x"]], "lx", expected=Err("bad alignment x")),
      ex([], "l"), ex([[]], ""), ex([["ab", "c"], ["", "defg"]], "cc"), ex([["a", "b"], ["ccc", "dd"]], ""),
      ex([["1", "22", "333"], ["4444", "5", ""]], "rrr"), ex([["ok"]], "lrlq"), ex([["", ""], ["", ""]], "rl")],
     tags=["strings", "lists", "result"]),

task("065-parse-query-string", "Parse a URL query string", "medium",
     "fn parse_query(text: Str) -> Result<Map<Str, Str>, Str>",
     """Parse a URL query string such as "a=1&b=hello+world" into a map from key to value. Split the
text on "&" and skip empty pieces. In each piece, the key is the text before the first "=" and the
value the text after it; a piece with no "=" has the empty value. Then decode the key and the value:
"+" becomes a space, and "%" followed by two hex digits (0-9, a-f, A-F) becomes the character with
that code. A later piece with the same decoded key replaces the earlier value. The text is ASCII.
Errors: the pieces are handled from left to right and the first bad piece is reported. In a piece,
the leftmost "%" (in its key or value) that is not followed by two hex digits, or whose code is below
32 or above 126, gives <<errv:bad escape at N>>, where N is the 0-based index of that "%" in text;
otherwise, a decoded key that is empty gives <<errv:empty key>>. The empty text gives the empty map.""",
     [ex("a=1&b=hello+world", expected={"a": "1", "b": "hello world"}),
      ex("q=%41%62c&flag&q=2", expected={"q": "2", "flag": ""}),
      ex("x=%4G", expected=Err("bad escape at 2")),
      ex(""), ex("&&a=&&"), ex("=5"), ex("%20key%2b=%7e"), ex("a=%7F"),
      ex("a=%"), ex("=x&b=%zz"), ex("b=%zz&=x"), ex("100%25=sure")],
     tags=["parsing", "maps", "result"]),

task("066-sort-versions", "Parse and sort semantic versions", "hard",
     "fn sort_versions(texts: List<Str>) -> Result<List<Version>, Str>",
     """<<types>>Parse every text of the list as a version and return the versions sorted from lowest
to highest precedence.

A version is "MAJOR.MINOR.PATCH" with an optional pre-release "-PRE", such as "1.4.2" or
"2.0.0-rc.1". Split the text at its first "-": the part before is the core, the part after (if there
is a "-") is the pre-release, stored in the pre field ("" when there is no "-"). Errors, checked in
this order: the core does not split on "." into exactly 3 parts gives
<<errv:expected major.minor.patch in TEXT>>; a core part that is empty or has a character other than
an ASCII digit gives <<errv:bad number in TEXT>>; a core part of more than one digit starting with 0
gives <<errv:leading zero in TEXT>>; a "-" followed by a pre-release that is empty, or that has an
empty dot-separated identifier, or a character other than ASCII letters, digits, "." and "-", gives
<<errv:bad pre-release in TEXT>>. TEXT is the text as given. The texts are parsed from first to last
and the first error is returned. Core numbers have at most 9 digits.

Precedence: compare major, then minor, then patch numerically. If those are equal, a version with no
pre-release comes after one with a pre-release; two pre-releases are compared by their dot-separated
identifiers from the left: an identifier of only digits is compared numerically with another such
identifier and comes before any other identifier; other identifiers are compared by character code;
when all identifiers of the shorter list equal the start of the longer one, the shorter comes first.
Numeric identifiers have at most 9 digits and may have leading zeros, so "1.0.0-01" and "1.0.0-1"
have equal precedence. Versions of equal precedence keep their order from the input. The empty list
gives the empty list.""",
     [ex(["1.10.0", "1.2.3", "1.2.3-beta.1"],
         expected=[{"major": 1, "minor": 2, "patch": 3, "pre": "beta.1"},
                   {"major": 1, "minor": 2, "patch": 3, "pre": ""},
                   {"major": 1, "minor": 10, "patch": 0, "pre": ""}]),
      ex(["1.0.0-alpha.10", "1.0.0-alpha.2", "1.0.0-alpha"],
         expected=[{"major": 1, "minor": 0, "patch": 0, "pre": "alpha"},
                   {"major": 1, "minor": 0, "patch": 0, "pre": "alpha.2"},
                   {"major": 1, "minor": 0, "patch": 0, "pre": "alpha.10"}]),
      ex(["1.0.0", "1.2", "x"], expected=Err("expected major.minor.patch in 1.2")),
      ex([]), ex(["1.02.3"]), ex(["1.2.3-"]), ex(["1.2.3-a..b"]), ex(["1.2.3-a_b"]),
      ex(["1..3", "1.2"]), ex(["1.0.0-01", "1.0.0-1", "1.0.0-001"]),
      ex(["1.0.0-beta", "1.0.0-alpha.beta", "1.0.0-1", "1.0.0-a", "1.0.0-B", "1.0.0-a-b.c", "1.0.0-rc.1",
          "1.0.0-beta.11", "1.0.0-beta.2", "1.0.0"]),
      ex(["10.0.0", "9.99.99", "9.100.0", "0.0.1", "3.4.5", "3.4.5"])],
     types=["type Version {\n    major: Int,\n    minor: Int,\n    patch: Int,\n    pre: Str,\n}"],
     tags=["parsing", "record", "result", "sorting"]),

task("067-char-histogram", "Character histogram", "easy",
     "fn char_histogram(text: Str) -> Map<Str, Int>",
     """Count the characters of text and return a map from each character (a one-character text) to
how many times it occurs. A character is a Unicode code point. Spaces and newlines ("\\n") are not
counted, and ASCII letters A-Z are counted as their lowercase letter; every other character is
counted as it is. The empty text gives the empty map.""",
     [ex("Hello World", expected={"h": 1, "e": 1, "l": 3, "o": 2, "w": 1, "r": 1, "d": 1}),
      ex("aA a\n", expected={"a": 3}), ex("", expected={}),
      ex("1+1=2!"), ex("Ünïcödé É é"), ex("   \n\n"), ex("ZzZz\tz"), ex("ab" * 200 + "C" * 7)],
     tags=["strings", "maps", "unicode"]),

task("068-longest-common-prefix", "Longest common prefix", "easy",
     "fn common_prefix(words: List<Str>) -> Option<Str>",
     """Return <<some:P>>, where P is the longest text that every word in the list starts with; P may
be the empty text. An empty list has no prefix: return <<none>>. Characters are Unicode code points
and are compared exactly (case matters).""",
     [ex(["flower", "flow", "flight"], expected="fl"), ex(["dog", "car"], expected=""), ex([], expected=None),
      ex(["alone"]), ex(["", "abc"]), ex(["same", "same", "same"]), ex(["Abc", "abc"]), ex(["héllo", "hélium", "hé"]),
      ex(["prefix", "pre", "prefixes"]), ex(["ab" * 100 + "x", "ab" * 100 + "y"])],
     tags=["strings", "option", "unicode"]),

task("069-group-anagrams", "Group anagrams", "medium",
     "fn group_anagrams(words: List<Str>) -> List<List<Str>>",
     """Group the words that are anagrams of each other: two words belong to the same group when one is
a rearrangement of the other's characters (compared exactly, so case matters; the words are ASCII).
Within a group, the words keep their order in the input, and repeated words are all kept. Order the
groups by size, largest first; groups of the same size are ordered by where their first word appears
in the input. An empty list gives the empty list.""",
     [ex(["eat", "tea", "tan", "ate", "nat", "bat"], expected=[["eat", "tea", "ate"], ["tan", "nat"], ["bat"]]),
      ex(["b", "a", "b"], expected=[["b", "b"], ["a"]]),
      ex([], expected=[]),
      ex(["", ""]), ex(["Tea", "eat", "tea"]), ex(["abc", "cab", "x", "y", "bca", "yy", "yy"]),
      ex(["listen", "silent", "enlist", "google", "gogole", "cat", "act", "tac", "dog"]),
      ex(["aab", "aba", "abb", "bab"])],
     tags=["strings", "maps", "sorting"]),

task("070-parse-12h-time", "Parse a 12-hour clock time", "medium",
     "fn parse_time12(text: Str) -> Option<Int>",
     """Parse a 12-hour clock time such as "2:05 PM" and return <<some:M>>, where M is the number of
minutes since midnight. The exact format is: the hour as 1 or 2 ASCII digits with a value from 1 to 12
(so "09" is allowed and "0" is not), then ":", then exactly 2 digits of minutes from 00 to 59, then
exactly one space, then AM or PM in any mix of upper and lower case ("am", "Pm"). 12 AM is midnight
(0 minutes) and 12 PM is noon (720). Anything else, including extra spaces, gives <<none>>.""",
     [ex("2:05 PM", expected=845), ex("12:00 am", expected=0), ex("13:00 PM", expected=None),
      ex("12:30 PM"), ex("09:15 aM"), ex("1:5 PM"), ex("0:30 AM"), ex(" 1:00 AM"),
      ex("1:00  AM"), ex("1:60 PM"), ex("1:00"), ex("")],
     tags=["parsing", "option"]),

task("071-slugify", "Make a URL slug", "easy",
     "fn slugify(text: Str) -> Str",
     """Turn the text into a URL slug: ASCII letters become lowercase, ASCII digits stay, and every
maximal run of other characters (anything else, including spaces, punctuation and non-ASCII
characters) becomes a single "-". Finally remove any "-" at the start or end. A text with no ASCII
letters or digits gives the empty text.""",
     [ex("Hello, World!", expected="hello-world"), ex("  --Rust & Go 2026--  ", expected="rust-go-2026"),
      ex("!!!", expected=""), ex(""), ex("Crème Brûlée"), ex("a_b-c.d"), ex("ALLCAPS"), ex("x"), ex("9 to 5")],
     tags=["strings"]),

task("072-shell-words", "Split a command line into words", "hard",
     "fn shell_words(line: Str) -> Result<List<Str>, Str>",
     """Split a command line into words the way a POSIX shell does, without any expansion. The line is
ASCII with no newlines. Outside quotes, spaces and tabs separate words (several in a row count as
one, and leading or trailing ones make no word). A backslash outside quotes makes the next character
part of the word, whatever it is. Single quotes: every character up to the next single quote is part
of the word, literally (a backslash is an ordinary character there). Double quotes: every character up
to the next unescaped double quote is part of the word, except that a backslash followed by `"` or
`\\` stands for that character alone; a backslash followed by anything else is kept together with
that character. Quoted and unquoted pieces next to each other form one word, so a'b c'"d" is the
single word "ab cd", and an empty pair of quotes still makes a word (possibly the empty word).
Errors: a backslash at the very end of the line outside quotes gives <<errv:trailing backslash>>;
a single quote that is never closed gives <<errv:unterminated single quote>>; a double quote that is
never closed gives <<errv:unterminated double quote>>.""",
     [ex("ls -la  'my file'", expected=["ls", "-la", "my file"]),
      ex('echo "a \\"b\\" \\c" \'\'', expected=["echo", 'a "b" \\c', ""]),
      ex("say 'hi", expected=Err("unterminated single quote")),
      ex(""), ex("a\\ b c\\\\"), ex("x\\"), ex("a'b c'\"d\""), ex('"open'), ex("'\\'"),
      ex('"\\\\\\""'), ex("\t one\ttwo three\t"), ex("'a\"b' \"c'd\"")],
     tags=["parsing", "result", "strings"]),

task("073-parse-ini", "Parse an INI file", "hard",
     "fn parse_ini(text: Str) -> Result<Map<Str, Map<Str, Str>>, Str>",
     """Parse INI text into a map from section name to that section's map of keys to values. The text
is ASCII without tabs or carriage returns; lines are separated by "\\n" and numbered from 1. Each line
is first trimmed of leading and trailing spaces. Empty lines and lines starting with ";" or "#" are
skipped. A line starting with "[" is a section header: it must end with "]", and the name is the text
between the brackets, trimmed of spaces. A header names the section that the following keys belong
to; a section that appears again continues the same section, and a section with no keys still
appears with an empty map. Any other line must contain "=": the key is the text before the first "=",
the value the text after it, both trimmed of spaces.
Errors, reported for the first bad line (L is its line number): a header not ending with "]" gives
<<errv:line L: bad section header>>; an empty section name gives <<errv:line L: empty section name>>;
a line with no "=" gives <<errv:line L: expected key = value>>; an empty key gives
<<errv:line L: empty key>>; a key line before any header gives <<errv:line L: key outside section>>;
a key already set in the same section gives <<errv:line L: duplicate key KEY>>. When several apply
to one key line, report the first in the order listed here.""",
     [ex("[server]\nhost = example.com\nport=8080\n\n[empty]\n",
         expected={"server": {"host": "example.com", "port": "8080"}, "empty": {}}),
      ex("; comment\n[a]\nx = 1\n[b]\n# note\ny =\n[a]\nz = a=b",
         expected={"a": {"x": "1", "z": "a=b"}, "b": {"y": ""}}),
      ex("[a]\nkey value", expected=Err("line 2: expected key = value")),
      ex(""), ex("x = 1"), ex("[a\nx=1"), ex("[  ]"), ex("[a]\n = 3"), ex("[a]\nk=1\n[b]\nk=2\n[a]\nk=3"),
      ex("   [ sp ace ]   \n  k  =  v v  "), ex("[a]\nx=1\nbad\n[c"), ex("[a]b]\nq=[x]")],
     tags=["parsing", "maps", "result"]),

task("074-number-to-words", "Spell a number in English", "medium",
     "fn number_to_words(n: Int) -> Str",
     """Spell n in English words, lowercase. 0 is "zero". 1 to 19 are one, two, three, four, five, six,
seven, eight, nine, ten, eleven, twelve, thirteen, fourteen, fifteen, sixteen, seventeen, eighteen,
nineteen. The tens are twenty, thirty, forty, fifty, sixty, seventy, eighty, ninety; a tens word and a
units word are joined by a hyphen ("forty-two"). A number from 100 to 999 is the hundreds digit's word
followed by " hundred", then, if the rest is not zero, a space and the rest spelled out ("one
hundred five", no "and"). A number from 1000 up is the thousands (n divided by 1000, spelled the same
way) followed by " thousand", then, if the rest is not zero, a space and the rest spelled out.
<<requires:0 <= n <= 999999>>""",
     [ex(42, expected="forty-two"), ex(105, expected="one hundred five"),
      ex(999999, expected="nine hundred ninety-nine thousand nine hundred ninety-nine"),
      ex(0), ex(1000), ex(100000), ex(1001), ex(20019), ex(310250), ex(-1, fails=True),
      ex(1000000, fails=True)],
     contracts=["requires"], tags=["strings", "contracts"]),

task("075-strip-comments", "Strip comments from source code", "hard",
     "fn strip_comments(src: Str) -> Result<Str, Str>",
     """Remove the comments from C-like source text (ASCII). Read the text from the start. Outside
comments and literals: "//" starts a line comment, which is removed up to but not including the next
"\\n" (or to the end of the text); "/*" starts a block comment, which ends at the first "*/" starting
after the "/*" (so "/*/" does not end it), and the whole comment is replaced by one space. A `"` or
`'` starts a literal, copied unchanged up to the next unescaped quote of the same kind; inside a
literal a backslash escapes the next character (so `\\"` does not end it), and comment markers are
ordinary text. Everything else, including a "*/" outside a comment, is copied unchanged. Lines are
numbered from 1. Errors, for the first problem found reading from the start: a block comment with no
end gives <<errv:unterminated comment>>; a literal that reaches a "\\n" or the end of the text before
its closing quote gives <<errv:unterminated string on line L>>, where L is the line of its opening
quote.""",
     [ex("int x = 1; // set x\nint y; /* two\nlines */ z", expected="int x = 1; \nint y;   z"),
      ex('s = "a // not /* a */ comment"; // c', expected='s = "a // not /* a */ comment"; '),
      ex("a /* open", expected=Err("unterminated comment")),
      ex(""), ex("/*/ x */y"), ex("a */ b"), ex("x = 'a' + '\\''; //q"), ex('ok\n"bad\n"'), ex('"esc \\" // in"'),
      ex("a/**/b"), ex('p("x\\\\") // c'), ex("'unclosed // x")],
     tags=["parsing", "result", "strings"]),
]
