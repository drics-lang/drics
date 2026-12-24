#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LockState {
    Locked,
    Unlocked,
    Alarm,
}

fn lock_trace(code: &[i64], keys: &[i64]) -> Result<Vec<LockState>, String> {
    if let Some(i) = keys.iter().position(|&k| !(-1..=9).contains(&k)) {
        return Err(format!("bad key at {}", i));
    }
    let mut state = LockState::Locked;
    let mut buffer: Vec<i64> = Vec::new();
    let mut failures = 0;
    let mut out = Vec::new();
    for &k in keys {
        match state {
            LockState::Locked => {
                if k == -1 {
                    buffer.clear();
                } else {
                    buffer.push(k);
                    if buffer.len() == code.len() {
                        if buffer == code {
                            state = LockState::Unlocked;
                            failures = 0;
                        } else {
                            failures += 1;
                            if failures == 3 {
                                state = LockState::Alarm;
                            }
                        }
                        buffer.clear();
                    }
                }
            }
            LockState::Unlocked => {
                if k == -1 {
                    state = LockState::Locked;
                    buffer.clear();
                }
            }
            LockState::Alarm => {}
        }
        out.push(state);
    }
    Ok(out)
}
