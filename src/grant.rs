//! `drics grant FILE NAME EFFECT...` (RFC 0012, A.6, stage 0.9.(N+5)): the only command that
//! widens a grant, and it is for people. It shows what the dependency's code does with each
//! effect, then asks for the dependency's name to be typed at a terminal. With standard input
//! not a terminal (an agent, a script, CI) it refuses before reading anything, so no tool
//! widens a grant (RFC 0012, A.2 and A.8). There is no flag or variable that skips the
//! question.

use std::io::{BufRead, IsTerminal, Write};
use std::process::ExitCode;

use crate::manifest::Manifest;

/// The text of drics.toml with the grant of `key` set to `effects`: the grant's line is
/// replaced, or, if there is none, a line is added to `[grants]`.
pub fn widen(text: &str, man: &Manifest, key: &str, effects: &[String]) -> Result<String, String> {
    let list: Vec<String> = effects.iter().map(|e| format!("\"{e}\"")).collect();
    let line = format!("\"{key}\" = [{}]", list.join(", "));
    match man.grant(key) {
        Some(g) => {
            let mut lines: Vec<&str> = text.split_inclusive('\n').collect();
            let i = g.line - 1;
            let old = lines.get(i).copied().unwrap_or("");
            if !old.contains(']') {
                return Err(format!(
                    "the grant of `{key}` in drics.toml spans several lines: write it on one line, then run drics grant again"
                ));
            }
            let nl = if old.ends_with("\r\n") {
                "\r\n"
            } else if old.ends_with('\n') {
                "\n"
            } else {
                ""
            };
            let new = format!("{line}{nl}");
            lines[i] = &new;
            Ok(lines.concat())
        }
        None => Ok(crate::add::insert(text, "grants", &line)),
    }
}

fn what(effect: &str) -> &'static str {
    crate::builtins::EFFECTS
        .iter()
        .find(|(n, _)| *n == effect)
        .map(|(_, w)| *w)
        .unwrap_or("")
}

/// `drics grant FILE NAME EFFECT...`.
pub fn command(file: &str, key: &str, effects: &[&str]) -> ExitCode {
    // First of all: a person at a terminal, or nothing happens.
    if !std::io::stdin().is_terminal() {
        eprintln!(
            "error: drics grant is for people: it asks for the answer at a terminal, and standard input is not one, so drics.toml is unchanged"
        );
        eprintln!(
            "  an agent or a script never widens a grant: show the person `drics capabilities {file} --deps`, and they run `drics grant {file} {key} {}` themselves",
            effects.join(" ")
        );
        return ExitCode::from(2);
    }
    let fail = |e: String| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    };
    for e in effects {
        if what(e).is_empty() {
            return fail(format!(
                "`{e}` is not an effect; `drics effects` lists them"
            ));
        }
    }
    let (_, mp, text) = match crate::add::program_manifest(file) {
        Ok(x) => x,
        Err(e) => return fail(e),
    };
    let (man, _) = crate::manifest::parse(&text, 0);
    if !man.deps.iter().any(|d| d.key == key) {
        let mut msg = format!("`{key}` is not a dependency in drics.toml");
        if let Some(c) = crate::diag::closest(key, man.deps.iter().map(|d| d.key.as_str())) {
            msg.push_str(&format!("; did you mean `{c}`?"));
        }
        return fail(msg);
    }
    let now: Vec<String> = man
        .grant(key)
        .map(|g| g.effects.clone())
        .unwrap_or_default();
    let mut after = now.clone();
    for e in effects {
        if !after.iter().any(|x| x == e) {
            after.push(e.to_string());
        }
    }
    if after == now {
        eprintln!(
            "the grant of `{key}` already allows {}: drics.toml is unchanged",
            effects.join(", ")
        );
        return ExitCode::SUCCESS;
    }
    // What the dependency's code does with each new effect.
    let loaded = match crate::modules::load_sources(file) {
        Ok(l) => l,
        Err(e) => return fail(e),
    };
    let rows = crate::lock::deps_report(&loaded);
    let row = rows.iter().find(|r| r.name == key && r.via.is_none());
    let show = |v: &[String]| {
        let items: Vec<String> = v.iter().map(|e| format!("\"{e}\"")).collect();
        format!("[{}]", items.join(", "))
    };
    let mut err = std::io::stderr();
    let _ = writeln!(err, "drics grant: widen what `{key}` may do");
    let _ = writeln!(err, "  now:    \"{key}\" = {}", show(&now));
    let _ = writeln!(err, "  after:  \"{key}\" = {}", show(&after));
    for e in after.iter().filter(|e| !now.contains(e)) {
        let _ = writeln!(err, "  {e}: {}", what(e));
        let fns: Vec<String> = row
            .map(|r| {
                r.functions
                    .iter()
                    .filter(|f| f.effect == *e)
                    .map(|f| {
                        format!(
                            "{}fn {} ({}:{})",
                            if f.public { "pub " } else { "" },
                            f.function,
                            f.file,
                            f.line
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        if fns.is_empty() {
            let _ = writeln!(
                err,
                "    no function of `{key}` uses it now: the grant would only allow later code to"
            );
        } else {
            let _ = writeln!(err, "    used by {}", fns.join(", "));
        }
        if e == "Unsafe" {
            let _ = writeln!(
                err,
                "    `Unsafe` turns off what the checker guarantees for this package's code: grant it only after reading that code"
            );
        }
    }
    let _ = write!(
        err,
        "Type `{key}` to widen the grant, anything else to stop: "
    );
    let _ = err.flush();
    let mut answer = String::new();
    if std::io::stdin().lock().read_line(&mut answer).is_err() || answer.trim() != key {
        eprintln!("not confirmed: drics.toml is unchanged");
        return ExitCode::FAILURE;
    }
    let new = match widen(&text, &man, key, &after) {
        Ok(t) => t,
        Err(e) => return fail(e),
    };
    if let Err(e) = std::fs::write(&mp, &new) {
        return fail(format!("cannot write drics.toml: {e}"));
    }
    match crate::add::recheck(file, &mp, &text) {
        Ok(msg) => {
            eprintln!("drics.toml: the grant of `{key}` is now {}", show(&after));
            if let Some(m) = msg {
                eprintln!("{m}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}
