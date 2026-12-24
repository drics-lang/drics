//! The agent skill, `docs/skill/drics/` (G3 row 12k; PRODUCTION §8, "for AI models"): it is
//! in the Agent Skills format, it stays short, its links lead somewhere, and every Drics
//! example in it checks as its markers say. `docs/reference/check_reference.py
//! docs/skill/drics/*.md` also runs its console transcripts against the binary.

use std::path::{Path, PathBuf};

fn skill_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/skill/drics")
}

fn read(name: &str) -> String {
    std::fs::read_to_string(skill_dir().join(name)).unwrap()
}

/// The YAML frontmatter's `key: value` lines, and the body after it.
fn frontmatter(text: &str) -> (Vec<(String, String)>, String) {
    let rest = text
        .strip_prefix("---\n")
        .expect("SKILL.md starts with `---`");
    let end = rest
        .find("\n---\n")
        .expect("the frontmatter ends with `---`");
    let keys = rest[..end]
        .lines()
        .filter_map(|l| l.split_once(": "))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect();
    (keys, rest[end + 5..].to_string())
}

#[test]
fn skill_md_has_the_agent_skills_frontmatter_and_stays_short() {
    let text = read("SKILL.md");
    let (keys, body) = frontmatter(&text);
    let get = |k: &str| {
        keys.iter()
            .find(|(x, _)| x == k)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| panic!("no `{k}` in the frontmatter"))
    };
    // The name: lowercase letters, digits and hyphens, at most 64, the folder's name.
    let name = get("name");
    assert_eq!(name, "drics");
    assert!(
        name.len() <= 64
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    );
    let description = get("description");
    assert!(
        !description.is_empty() && description.len() <= 1024,
        "{description}"
    );
    assert!(description.contains(".drc") && description.contains("Use when"));
    // Under about 2,000 tokens: at most 1,300 words (about 1.5 tokens a word).
    let words = text.split_whitespace().count();
    assert!(words <= 1300, "SKILL.md has {words} words");
    for step in [
        "drics check",
        "drics fix",
        "drics test",
        "--allow",
        "drics-for-models.md",
        "drics context",
    ] {
        assert!(body.contains(step), "SKILL.md does not mention {step}");
    }
}

#[test]
fn skill_links_lead_to_files_that_exist() {
    let link = |s: &str| -> Vec<String> {
        let mut out = vec![];
        let mut rest = s;
        while let Some(i) = rest.find("](") {
            rest = &rest[i + 2..];
            if let Some(j) = rest.find(')') {
                out.push(rest[..j].to_string());
            }
        }
        out
    };
    for file in ["SKILL.md", "workflow.md", "traps.md"] {
        for target in link(&read(file)) {
            if target.starts_with("http") {
                continue;
            }
            let path = target.split('#').next().unwrap();
            assert!(
                skill_dir().join(path).exists(),
                "{file}: the link {target} leads nowhere"
            );
        }
    }
}

/// Every ```drics block of a file, with the codes its `// error:` and `// warning:` markers
/// name (a code once per line, as `check_book.py` counts them).
fn blocks(text: &str) -> Vec<(String, Vec<String>)> {
    let mut out = vec![];
    let mut cur: Option<String> = None;
    for line in text.lines() {
        match &mut cur {
            None if line == "```drics" => cur = Some(String::new()),
            Some(b) if line == "```" => {
                let codes = b
                    .lines()
                    .filter_map(|l| {
                        let (_, m) = l
                            .split_once("// error: ")
                            .or(l.split_once("// warning: "))?;
                        Some(m.trim().to_string())
                    })
                    .collect();
                out.push((std::mem::take(b), codes));
                cur = None;
            }
            Some(b) => {
                b.push_str(line);
                b.push('\n');
            }
            None => {}
        }
    }
    out
}

#[test]
fn skill_examples_check_as_their_markers_say() {
    let mut n = 0;
    for file in ["SKILL.md", "workflow.md", "traps.md"] {
        for (src, want) in blocks(&read(file)) {
            n += 1;
            let (_, diags) = drics::frontend(&src);
            let mut got: Vec<String> = diags.iter().map(|d| d.code.to_string()).collect();
            got.sort();
            got.dedup();
            let mut want = want;
            want.sort();
            want.dedup();
            assert_eq!(got, want, "{file}:\n{src}");
        }
    }
    assert!(n >= 15, "only {n} examples");
}
