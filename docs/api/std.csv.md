[Index](index.md)

# Module `std.csv`

std.csv: comma-separated values (RFC 4180), and records of them (RFC 0011, 9.4). Pure, and
written in Drics, so it behaves the same on every engine.

```drics
type Sale { item: Str, qty: Int, price: Option<Float> }

test "csv" {
    expect csv.parse("a,\"b,c\"\n1,2\n") == Ok([["a", "b,c"], ["1", "2"]])
    let sales: List<Sale> = csv.decode("item,qty,price\npen,2,1.5\ncap,1,\n")?
    expect sales[1].price == None
    expect csv.encode(sales) == "item,qty,price\npen,2,1.5\ncap,1,\n"
}
```

A field may be quoted, and then hold commas, quotes (doubled: `""`) and line ends. Records
end with LF or CRLF, and the last line end may be left out. `format` and `encode` end each
record with LF, and quote a field only when it must be. Errors say where they are:
"line 2, column 5: this quote is never closed".

Source: `src/std/csv.drc`

## Contents

- [fn `parse`](#fn-parse): Every record of `text`, each a list of its fields. A blank line is a record of one empty field, so `format(parse(t)?)` gives `t` back for any `t` that `format` writes.
- [fn `decode`](#fn-decode): The records of `text` as values of a record type: the first record names the columns, and each field of `T` reads the column of its name (`type_` reads `type`). A cell becomes an Int, Float, Bool (`true` or `false`), Str or BigInt; an `Option` field is `None` for an empty cell or a missing column. Columns that no field names are ignored, and so are blank lines. An error names the line and the column: "line 4, column price: expected Int, found \"abc\"".
- [fn `format`](#fn-format): CSV text of the records: fields joined by `,`, each record ended by LF.
- [fn `encode`](#fn-encode): CSV text of values of a record type: a header of the field names, then one record each.

<a id="fn-parse"></a>

## fn `parse`

```drics
pub fn parse(text: Str) -> Result<List<List<Str>>, Str>
```

Effects: pure. Line 22.

Every record of `text`, each a list of its fields. A blank line is a record of one empty
field, so `format(parse(t)?)` gives `t` back for any `t` that `format` writes.

<a id="fn-decode"></a>

## fn `decode`

```drics
pub fn decode<T: Data>(text: Str) -> Result<List<T>, Str>
```

Effects: pure. Line 33.

The records of `text` as values of a record type: the first record names the columns, and
each field of `T` reads the column of its name (`type_` reads `type`). A cell becomes an
Int, Float, Bool (`true` or `false`), Str or BigInt; an `Option` field is `None` for an
empty cell or a missing column. Columns that no field names are ignored, and so are blank
lines. An error names the line and the column: "line 4, column price: expected Int, found
\"abc\"".

<a id="fn-format"></a>

## fn `format`

```drics
pub fn format(rows: List<List<Str>>) -> Str
```

Effects: pure. Line 74.

CSV text of the records: fields joined by `,`, each record ended by LF.

```drics
expect csv.format([["a", "b,c"]]) == "a,\"b,c\"\n"
```

<a id="fn-encode"></a>

## fn `encode`

```drics
pub fn encode<T: Data>(rows: List<T>) -> Str
```

Effects: pure. Line 83.

CSV text of values of a record type: a header of the field names, then one record each.
