[Index](index.md)

# Module `std.time`

std.time: instants, durations, dates and time zones (RFC 0011, 6; release 0.9.14).
Only reading the clock is an effect (`Clock`: `now`, `monotonic`, `sleep`), and learning the
machine's zone (`Env`: `local_zone`). Everything else is pure, zone conversion included: the
IANA tz database is embedded in the toolchain (version 2026f, through the vendored `jiff`
crate), so a conversion gives the same answer on every machine, engine and replay.

```drics
let d = time.date(2026, 12, 23)?
expect time.weekday(d) == 3                            // Wednesday; 1 is Monday
let t = time.parse_rfc3339("2026-12-23T09:30:00Z")?
expect time.format_rfc3339(time.add(t, time.hours(2))) == "2026-12-23T11:30:00Z"
let berlin = time.in_zone(t, "Europe/Berlin")?         // a DateTime, the wall time there
expect berlin.hour == 10
expect time.format(time.utc(t), "%a %d %b %Y, %H:%M") == Ok("Wed 23 Dec 2026, 09:30")
expect time.now() > t                                  // uses Clock
```

Zones are always named: there is no implicit local time. `local_zone()` is the one way to
learn the machine's zone. An `Instant` is nanoseconds since 1970-01-01T00:00:00Z in an Int,
which covers 1677 to 2262; there are no leap seconds. Dates have years -9999 to 9999, in the
proleptic Gregorian calendar. The records are public, so `Date { year: 2026, month: 13, day:
1 }` can be written: the functions that return a `Result` give an `Err` for it, and the others
(`add_days`, `weekday`, `days_between`) stop the run with R006. `drics build` does not compile
this module yet (E651).

Source: `src/std/time.drc`

## Contents

- [type `Instant`](#type-instant): A point in time: nanoseconds since 1970-01-01T00:00:00Z.
- [type `Duration`](#type-duration): A length of time in nanoseconds; negative when it goes back.
- [type `Date`](#type-date): A day in the proleptic Gregorian calendar.
- [type `DateTime`](#type-datetime): A wall time with no zone: what a clock on the wall shows somewhere.
- [fn `now`](#fn-now): Now, from the system clock (or the fake clock of `--clock`).
- [fn `monotonic`](#fn-monotonic): Time since an arbitrary start, which never goes back: for measuring how long something took.
- [fn `sleep`](#fn-sleep): Waits for `d` (not at all when it is negative). With `--clock` or in a replay, it does not wait: the fake clock moves on by `d`.
- [fn `local_zone`](#fn-local_zone): The machine's zone, as an IANA name: `TZ`, then the system setting, else "UTC".
- [fn `ms`](#fn-ms): `n` milliseconds.
- [fn `seconds`](#fn-seconds): `n` seconds.
- [fn `minutes`](#fn-minutes): `n` minutes.
- [fn `hours`](#fn-hours): `n` hours.
- [fn `days`](#fn-days): `n` days of 24 hours. For calendar days in a zone, use `add_days` on the date.
- [fn `add`](#fn-add): `t` moved by `d`.
- [fn `since`](#fn-since): The time from `earlier` to `later` (negative if `later` is before `earlier`).
- [fn `date`](#fn-date): The date, if it is one: `date(2026, 2, 30)` is an `Err`.
- [fn `add_days`](#fn-add_days): The date `n` days later (earlier for a negative `n`).
- [fn `weekday`](#fn-weekday): The day of the week, by ISO 8601: 1 is Monday, 7 is Sunday.
- [fn `days_between`](#fn-days_between): The days from `a` to `b` (negative if `b` is before `a`).
- [fn `utc`](#fn-utc): The wall time in UTC.
- [fn `in_zone`](#fn-in_zone): The wall time in `zone`, an IANA name such as "Europe/Berlin" or "UTC".
- [fn `from_zone`](#fn-from_zone): The instant when the wall clocks of `zone` show `dt`. A wall time that the zone skips (a gap, when clocks go forward) or shows twice (a fold, when they go back) gives the earlier of the two instants it could be, as jiff and Temporal do with `earlier`.
- [fn `format_rfc3339`](#fn-format_rfc3339): RFC 3339 in UTC: "2026-12-23T09:30:00Z", with a fraction of a second only when it is not zero, and only the digits it needs ("...T09:30:00.25Z").
- [fn `parse_rfc3339`](#fn-parse_rfc3339): Reads an RFC 3339 timestamp: "2026-12-23T09:30:00Z", "2026-12-23T10:30:00.5+01:00". The seconds are required, the fraction has at most 9 digits, and there are no leap seconds.
- [fn `format`](#fn-format): The wall time as text: %Y year (4 digits at least), %m month, %d day, %H hour, %M minute and %S second (2 digits each), %a weekday (Mon), %b month (Jan), %j day of the year (3 digits), %% a `%`. Anything else after a `%` is an `Err`, and so is a `dt` that is not a wall time.

<a id="type-instant"></a>

## type `Instant`

```drics
pub type Instant {
    ns: Int,
}
```

Line 49.

A point in time: nanoseconds since 1970-01-01T00:00:00Z.

<a id="type-duration"></a>

## type `Duration`

```drics
pub type Duration {
    ns: Int,
}
```

Line 54.

A length of time in nanoseconds; negative when it goes back.

<a id="type-date"></a>

## type `Date`

```drics
pub type Date {
    year: Int,
    month: Int,
    day: Int,
}
```

Line 59.

A day in the proleptic Gregorian calendar.

<a id="type-datetime"></a>

## type `DateTime`

```drics
pub type DateTime {
    date: Date,
    hour: Int,
    minute: Int,
    second: Int,
    ns: Int,
}
```

Line 66.

A wall time with no zone: what a clock on the wall shows somewhere.

<a id="fn-now"></a>

## fn `now`

```drics
pub fn now() -> Instant uses Clock
```

Effects: Clock. Line 75.

Now, from the system clock (or the fake clock of `--clock`).

<a id="fn-monotonic"></a>

## fn `monotonic`

```drics
pub fn monotonic() -> Duration uses Clock
```

Effects: Clock. Line 80.

Time since an arbitrary start, which never goes back: for measuring how long something took.

<a id="fn-sleep"></a>

## fn `sleep`

```drics
pub fn sleep(d: Duration) uses Clock
```

Effects: Clock. Line 86.

Waits for `d` (not at all when it is negative). With `--clock` or in a replay, it does not
wait: the fake clock moves on by `d`.

<a id="fn-local_zone"></a>

## fn `local_zone`

```drics
pub fn local_zone() -> Str uses Env
```

Effects: Env. Line 91.

The machine's zone, as an IANA name: `TZ`, then the system setting, else "UTC".

<a id="fn-ms"></a>

## fn `ms`

```drics
pub fn ms(n: Int) -> Duration
```

Effects: pure. Line 96.

`n` milliseconds.

<a id="fn-seconds"></a>

## fn `seconds`

```drics
pub fn seconds(n: Int) -> Duration
```

Effects: pure. Line 105.

`n` seconds.

```drics
expect time.seconds(2) == time.ms(2000)
```

<a id="fn-minutes"></a>

## fn `minutes`

```drics
pub fn minutes(n: Int) -> Duration
```

Effects: pure. Line 110.

`n` minutes.

<a id="fn-hours"></a>

## fn `hours`

```drics
pub fn hours(n: Int) -> Duration
```

Effects: pure. Line 115.

`n` hours.

<a id="fn-days"></a>

## fn `days`

```drics
pub fn days(n: Int) -> Duration
```

Effects: pure. Line 120.

`n` days of 24 hours. For calendar days in a zone, use `add_days` on the date.

<a id="fn-add"></a>

## fn `add`

```drics
pub fn add(t: Instant, d: Duration) -> Instant
```

Effects: pure. Line 125.

`t` moved by `d`.

<a id="fn-since"></a>

## fn `since`

```drics
pub fn since(earlier: Instant, later: Instant) -> Duration
```

Effects: pure. Line 130.

The time from `earlier` to `later` (negative if `later` is before `earlier`).

<a id="fn-date"></a>

## fn `date`

```drics
pub fn date(year: Int, month: Int, day: Int) -> Result<Date, Str>
```

Effects: pure. Line 135.

The date, if it is one: `date(2026, 2, 30)` is an `Err`.

<a id="fn-add_days"></a>

## fn `add_days`

```drics
pub fn add_days(d: Date, n: Int) -> Date
```

Effects: pure. Line 155.

The date `n` days later (earlier for a negative `n`).

```drics
let d = time.date(2026, 12, 31)?
expect time.add_days(d, 1) == time.date(2027, 1, 1)?
```

<a id="fn-weekday"></a>

## fn `weekday`

```drics
pub fn weekday(d: Date) -> Int
```

Effects: pure. Line 160.

The day of the week, by ISO 8601: 1 is Monday, 7 is Sunday.

<a id="fn-days_between"></a>

## fn `days_between`

```drics
pub fn days_between(a: Date, b: Date) -> Int
```

Effects: pure. Line 169.

The days from `a` to `b` (negative if `b` is before `a`).

```drics
expect time.days_between(time.date(2026, 1, 1)?, time.date(2026, 3, 1)?) == 59
```

<a id="fn-utc"></a>

## fn `utc`

```drics
pub fn utc(t: Instant) -> DateTime
```

Effects: pure. Line 179.

The wall time in UTC.

<a id="fn-in_zone"></a>

## fn `in_zone`

```drics
pub fn in_zone(t: Instant, zone: Str) -> Result<DateTime, Str>
```

Effects: pure. Line 193.

The wall time in `zone`, an IANA name such as "Europe/Berlin" or "UTC".

<a id="fn-from_zone"></a>

## fn `from_zone`

```drics
pub fn from_zone(dt: DateTime, zone: Str) -> Result<Instant, Str>
```

Effects: pure. Line 200.

The instant when the wall clocks of `zone` show `dt`. A wall time that the zone skips (a gap,
when clocks go forward) or shows twice (a fold, when they go back) gives the earlier of the
two instants it could be, as jiff and Temporal do with `earlier`.

<a id="fn-format_rfc3339"></a>

## fn `format_rfc3339`

```drics
pub fn format_rfc3339(t: Instant) -> Str
```

Effects: pure. Line 216.

RFC 3339 in UTC: "2026-12-23T09:30:00Z", with a fraction of a second only when it is not
zero, and only the digits it needs ("...T09:30:00.25Z").

<a id="fn-parse_rfc3339"></a>

## fn `parse_rfc3339`

```drics
pub fn parse_rfc3339(s: Str) -> Result<Instant, Str>
```

Effects: pure. Line 227.

Reads an RFC 3339 timestamp: "2026-12-23T09:30:00Z", "2026-12-23T10:30:00.5+01:00". The
seconds are required, the fraction has at most 9 digits, and there are no leap seconds.

```drics
expect time.parse_rfc3339("1970-01-01T00:00:01Z").is_ok()
expect time.parse_rfc3339("yesterday").is_err()
```

<a id="fn-format"></a>

## fn `format`

```drics
pub fn format(dt: DateTime, pattern: Str) -> Result<Str, Str>
```

Effects: pure. Line 238.

The wall time as text: %Y year (4 digits at least), %m month, %d day, %H hour, %M minute and
%S second (2 digits each), %a weekday (Mon), %b month (Jan), %j day of the year (3 digits),
%% a `%`. Anything else after a `%` is an `Err`, and so is a `dt` that is not a wall time.
