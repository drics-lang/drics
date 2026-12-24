fn shell_words(line: &str) -> Result<Vec<String>, String> {
    let cs: Vec<char> = line.chars().collect();
    let n = cs.len();
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut i = 0;
    while i < n {
        match cs[i] {
            ' ' | '\t' => {
                if in_word {
                    words.push(std::mem::take(&mut cur));
                    in_word = false;
                }
                i += 1;
            }
            '\\' => {
                if i + 1 >= n {
                    return Err("trailing backslash".to_string());
                }
                cur.push(cs[i + 1]);
                in_word = true;
                i += 2;
            }
            '\'' => {
                let close = cs[i + 1..].iter().position(|&c| c == '\'');
                let Some(off) = close else {
                    return Err("unterminated single quote".to_string());
                };
                cur.extend(&cs[i + 1..i + 1 + off]);
                in_word = true;
                i += off + 2;
            }
            '"' => {
                i += 1;
                loop {
                    if i >= n {
                        return Err("unterminated double quote".to_string());
                    }
                    let d = cs[i];
                    if d == '"' {
                        i += 1;
                        break;
                    }
                    if d == '\\' && i + 1 < n {
                        let e = cs[i + 1];
                        if e != '"' && e != '\\' {
                            cur.push('\\');
                        }
                        cur.push(e);
                        i += 2;
                    } else {
                        cur.push(d);
                        i += 1;
                    }
                }
                in_word = true;
            }
            c => {
                cur.push(c);
                in_word = true;
                i += 1;
            }
        }
    }
    if in_word {
        words.push(cur);
    }
    Ok(words)
}
