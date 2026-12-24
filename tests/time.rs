//! `std.time` (RFC 0011, 6; release 0.9.14): every function on both engines, zone conversions
//! against the tz test data (gaps, folds, historical changes, far-future dates), the laws under
//! `--props`, the fake clock of `--clock`, the clock and the zone through the journal and the
//! sandbox, and native code refusing the module (E651).

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("time-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn drics_env(engine: &str, args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_drics"));
    c.current_dir(repo())
        .args(args)
        .env("DRICS_ENGINE", engine)
        .env_remove("DRICS_VM_REPORT");
    for (k, v) in env {
        c.env(k, v);
    }
    let out = c.output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn drics(engine: &str, args: &[&str]) -> (i32, String, String) {
    drics_env(engine, args, &[])
}

fn same(args: &[&str]) -> (i32, String, String) {
    let tree = drics("tree", args);
    let vm = drics("vm", args);
    assert_eq!(
        tree,
        vm,
        "`drics {}` differs between the engines",
        args.join(" ")
    );
    vm
}

fn program(name: &str, src: &str) -> String {
    let dir = workdir(name);
    let path = dir.join("main.drc");
    std::fs::write(&path, src).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn the_time_suite_passes_on_both_engines() {
    let f = "tests/std/time_suite.drc";
    let (code, out, err) = same(&["test", f]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("12 passed, 0 failed"), "{out}{err}");
    let (code, out, err) = same(&["run", f]);
    assert_eq!(code, 0, "{err}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines,
        [
            "2026-03-29 01:30:00",
            "2026-03-29T00:30:00Z",
            "2026-10-25T00:30:00Z",
            "1800-01-01 07:03:58",
            "2200-07-01 14:00:00",
            "Ok(\"Wed 23 Dec 2026, 09:30 (day 357) 100%\")",
            "Err(\"`2026-12-23T09:30:00` is not an RFC 3339 timestamp: expected YYYY-MM-DDTHH:MM:SS, an optional fraction, then `Z` or an offset such as `+01:00`\")",
            "Err(\"the time zone `Europe/Berln` is not in the tz database (2026f); did you mean `Europe/Berlin`?\")",
            "Err(\"2025-02-29 is not a date: February 2025 has 28 days\")",
            "1677-09-21T00:12:43.145224192Z",
            "2026-12-23T09:30:00.25Z",
        ]
    );
}

#[test]
fn zone_conversions_agree_with_the_tz_test_data() {
    // 2,700 conversions each way, for 20 zones from 1900 to 2049, against Python's `zoneinfo`
    // on the tz database 2026f (tests/std/tz_cross.txt).
    let want = std::fs::read_to_string(repo().join("tests/std/tz_cross.txt")).unwrap();
    let (code, out, err) = same(&["run", "tests/std/tz_cross.drc"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out.lines().count(), 2700);
    for (got, want) in out.lines().zip(want.lines()) {
        assert_eq!(got, want);
    }
    assert_eq!(out, want);
}

#[test]
fn the_embedded_tz_database_is_the_vendored_one() {
    let tzname = std::fs::read_to_string(repo().join("vendor/jiff-tzdb/tzname.rs")).unwrap();
    let want = format!("Some(r\"{}\")", drics::stdtime::TZDB_VERSION);
    assert!(
        tzname.lines().next().unwrap_or("").contains(&want),
        "the tz version of jiff-tzdb is not {}",
        drics::stdtime::TZDB_VERSION
    );
    // Conversions never read the machine's zone files: with no zoneinfo at all, they work.
    let (code, out, err) = drics_env(
        "vm",
        &["run", "tests/std/time_suite.drc"],
        &[("TZ", "Asia/Tokyo"), ("TZDIR", "/nonexistent")],
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.starts_with("2026-03-29 01:30:00\n"), "{out}");
}

#[test]
fn the_laws_hold_under_props_on_both_engines() {
    for flag in ["--props", "--props=extreme"] {
        let (code, out, err) = same(&["test", flag, "tests/std/time_props.drc"]);
        assert_eq!(code, 0, "{out}{err}");
        assert!(
            out.contains("props (seed 1): 6 passed, 0 failed, 0 skipped"),
            "{out}{err}"
        );
    }
    let (code, out, _) = same(&[
        "test",
        "--props",
        "--seed",
        "77",
        "--cases",
        "400",
        "tests/std/time_props.drc",
    ]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("6 passed, 0 failed"), "{out}");
}

const CLOCK: &str = "import std.time\n\nfn main() uses Io, Clock {\n    let a = time.now()\n    let m = time.monotonic()\n    print(time.format_rfc3339(a))\n    time.sleep(time.hours(2))\n    time.sleep(time.ms(-5))\n    print(time.format_rfc3339(time.now()))\n    print(time.monotonic().ns - m.ns)\n    print(now_ms() == time.now().ns / 1000000)\n}\n";

#[test]
fn the_fake_clock_starts_where_told_and_only_sleep_moves_it() {
    let path = program("clock", CLOCK);
    let (code, out, err) = same(&["run", &path, "--clock", "2026-12-23T09:30:00Z"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        "2026-12-23T09:30:00Z\n2026-12-23T11:30:00Z\n7200000000000\ntrue\n"
    );
    // Without it, the real clock: now is after the release, and sleep(2h) is not waited for
    // here, so only the clock-free parts are checked.
    let test = program(
        "clock-test",
        "import std.time\n\ntest \"a fake clock in tests\" uses Clock {\n    expect time.format_rfc3339(time.now()) == \"2000-01-01T00:00:00Z\"\n    time.sleep(time.days(400))\n    expect time.utc(time.now()).date == time.Date { year: 2001, month: 2, day: 4 }\n}\n",
    );
    let (code, out, err) = same(&["test", &test, "--clock", "2000-01-01T00:00:00Z"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("1 passed, 0 failed"), "{out}");
    let (code, _, err) = drics("vm", &["run", &path, "--clock", "yesterday"]);
    assert_eq!(code, 2);
    assert!(
        err.contains(
            "error: --clock needs an RFC 3339 instant: `yesterday` is not an RFC 3339 timestamp"
        ),
        "{err}"
    );
    let (code, _, err) = drics(
        "vm",
        &["replay", &path, "t.json", "--clock", "2000-01-01T00:00:00Z"],
    );
    assert_eq!(code, 2);
    assert!(
        err.contains("`drics replay` does not take --clock"),
        "{err}"
    );
}

#[test]
fn the_clock_and_the_zone_go_through_the_journal() {
    let dir = workdir("journal");
    let path = dir.join("main.drc");
    std::fs::write(
        &path,
        "import std.time\n\nfn main() uses Io, Clock, Env {\n    let t = time.now()\n    time.sleep(time.ms(1))\n    print(time.since(t, time.now()).ns >= 1000000)\n    print(time.monotonic().ns >= 0)\n    print(time.local_zone())\n}\n",
    )
    .unwrap();
    let p = path.to_str().unwrap();
    let trace = dir.join("t.json");
    let t = trace.to_str().unwrap();
    let (code, out, err) = drics_env("vm", &["run", p, "--record", t], &[("TZ", "Europe/Berlin")]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "true\ntrue\nEurope/Berlin\n");
    let text = std::fs::read_to_string(&trace).unwrap();
    assert!(text.contains("\"seed\":null,\"tzdb\":\"2026f\""), "{text}");
    for call in ["time.now", "time.sleep", "time.monotonic"] {
        assert!(
            text.contains(&format!("{{\"call\":\"{call}\",\"effect\":\"Clock\"")),
            "{call}: {text}"
        );
    }
    assert!(text.contains(
        "{\"call\":\"time.sleep\",\"effect\":\"Clock\",\"args\":[1000000],\"result\":null,\"module\":\"main\"}"
    ));
    assert!(text.contains(
        "{\"call\":\"time.local_zone\",\"effect\":\"Env\",\"args\":[],\"result\":\"Europe/Berlin\",\"module\":\"main\"}"
    ));
    // The replay answers every call from the trace, on both engines, and waits for nothing.
    for engine in ["tree", "vm"] {
        let (code, out, err) = drics_env(engine, &["replay", p, t], &[("TZ", "America/New_York")]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(out, "true\ntrue\nEurope/Berlin\n");
        let (code, _, err) = drics(engine, &["replay", p, t, "--check"]);
        assert_eq!(code, 0, "{err}");
        assert!(
            err.contains("replay: matches the trace (8 of 8 effect call(s))"),
            "{err}"
        );
    }
    // `--fakes` answers a test's clock and zone from the trace.
    std::fs::write(
        dir.join("t.drc"),
        "import std.time\n\ntest \"faked\" uses Clock, Env {\n    expect time.local_zone() == \"Europe/Berlin\"\n    expect time.now().ns > 0\n}\n",
    )
    .unwrap();
    let td = dir.join("t.drc");
    let (code, out, err) = same(&["test", td.to_str().unwrap(), "--fakes", t]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn the_zone_needs_env_and_the_tz_key() {
    let path = program(
        "zone",
        "import std.time\n\nfn main() uses Io, Env {\n    print(time.local_zone())\n}\n",
    );
    let tz = [("TZ", ":Asia/Tokyo")];
    let (code, out, err) = drics_env("vm", &["run", &path, "--allow", "Io,Env:TZ"], &tz);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "Asia/Tokyo\n");
    let (code, out, _) = drics_env(
        "vm",
        &["run", &path],
        &[("TZ", "/usr/share/zoneinfo/America/Lima")],
    );
    assert_eq!(code, 0);
    assert_eq!(out, "America/Lima\n");
    for engine in ["tree", "vm"] {
        let (code, _, err) = drics_env(engine, &["run", &path, "--allow", "Io,Env:HOME"], &tz);
        assert_eq!(code, 1);
        assert!(
            err.contains("error[R015]: `time.local_zone` was denied: this run grants only the keys `HOME` of `Env`, and the zone is read from `TZ`"),
            "{err}"
        );
        assert!(err.contains("grant it with `--allow Env:TZ`"), "{err}");
    }
    let (code, _, err) = drics("vm", &["run", &path, "--allow", "Io"]);
    assert_eq!(code, 1);
    assert!(err.contains("error[E440]"), "{err}");
    assert!(err.contains("time.local_zone"), "{err}");
    let (code, out, _) = drics("vm", &["capabilities", &path]);
    assert_eq!(code, 0);
    assert!(
        out.contains("Env    main → time.local_zone (line 4)"),
        "{out}"
    );
}

#[test]
fn an_invalid_date_stops_the_run_where_the_program_called() {
    let path = program(
        "r006",
        "import std.time\n\nfn main() uses Io {\n    let d = time.Date { year: 2026, month: 2, day: 30 }\n    print(time.weekday(d))\n}\n",
    );
    for engine in ["tree", "vm"] {
        let (code, _, err) = drics(engine, &["run", &path]);
        assert_eq!(code, 1);
        assert!(
            err.contains("error[R006]: time: 2026-02-30 is not a date: February 2026 has 28 days"),
            "{err}"
        );
        assert!(err.contains("main.drc:5:11"), "{err}");
    }
    let path = program(
        "range",
        "import std.time\n\nfn main() uses Io {\n    print(time.add_days(time.Date { year: 9999, month: 12, day: 31 }, 1))\n}\n",
    );
    let (code, _, err) = same(&["run", &path]);
    assert_eq!(code, 1);
    assert!(
        err.contains(
            "error[R006]: time: the day 2932897 after 1970-01-01 is outside the years -9999 to 9999"
        ),
        "{err}"
    );
}

#[test]
fn clock_functions_need_clock() {
    let path = program(
        "pure",
        "import std.time\n\nfn stamp() -> Str {\n    time.format_rfc3339(time.now())\n}\n\nfn main() uses Io {\n    print(stamp())\n}\n",
    );
    let (code, _, err) = drics("vm", &["check", &path]);
    assert_eq!(code, 1);
    assert!(err.contains("error[E003]"), "{err}");
    assert!(err.contains("`Clock`"), "{err}");
}

#[test]
fn native_code_refuses_std_time_with_e651() {
    let dir = workdir("native");
    let path = dir.join("main.drc");
    std::fs::write(
        &path,
        "import std.time\n\nfn main() uses Io, Clock {\n    print(time.format_rfc3339(time.now()))\n    print(time.days(1).ns)\n}\n",
    )
    .unwrap();
    let out = dir.join("main");
    let (code, _, err) = drics(
        "vm",
        &["build", path.to_str().unwrap(), "-o", out.to_str().unwrap()],
    );
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("error[E651]: `drics build` does not support `time.format_rfc3339` (std.time needs the `jiff` crate and the clock's journal, which native code does not have) yet"),
        "{err}"
    );
    assert!(err.contains("`time.now` (std.time"), "{err}");
    assert!(err.contains("`time.days` (std.time"), "{err}");
    assert!(!out.exists());
}

/// proofs/FINDINGS.md, F-16, M2: under `--allow Io,Env:TZ` with `TZ` unset,
/// `time.local_zone()` read `/etc/localtime` and `/etc/timezone`, past the grant. Now a
/// narrow grant lets it read only `TZ`, and the system's zone files need all of `Env`.
#[test]
fn under_a_narrow_env_grant_the_zone_comes_only_from_tz() {
    let path = program(
        "zone-narrow",
        "import std.time\n\nfn main() uses Io, Env {\n    print(time.local_zone())\n}\n",
    );
    let run = |engine: &str, allow: Option<&str>| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_drics"));
        c.current_dir(repo())
            .args(["run", &path])
            .env("DRICS_ENGINE", engine)
            .env_remove("TZ");
        if let Some(a) = allow {
            c.args(["--allow", a]);
        }
        let out = c.output().unwrap();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    for engine in ["tree", "vm"] {
        let (code, out, err) = run(engine, Some("Io,Env:TZ"));
        assert_eq!((code, out.as_str()), (1, ""), "{engine}: {err}");
        assert!(
            err.contains("error[R015]: `time.local_zone` was denied: `TZ` is not set, and this run grants only the keys `TZ` of `Env`; the system's zone files need all of `Env`"),
            "{err}"
        );
        assert!(
            err.contains("fix: set `TZ`, or grant all of `Env` with `--allow Env`"),
            "{err}"
        );
        // The whole of `Env`, or no `--allow`, still reads the system's zone.
        for allow in [Some("Io,Env"), None] {
            let (code, out, err) = run(engine, allow);
            assert_eq!(code, 0, "{engine} {allow:?}: {err}");
            assert!(!out.trim().is_empty());
        }
    }
    // With `TZ` set, the narrow grant is enough, as before.
    let (code, out, err) = drics_env(
        "vm",
        &["run", &path, "--allow", "Io,Env:TZ"],
        &[("TZ", "Asia/Tokyo")],
    );
    assert_eq!((code, out.as_str()), (0, "Asia/Tokyo\n"), "{err}");
}
