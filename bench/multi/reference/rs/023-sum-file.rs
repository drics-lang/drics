use std::fs;

fn sum_file(path: &str) -> Result<i64, String> {
    let text = fs::read_to_string(path).map_err(|_| "cannot read file".to_string())?;
    let mut sum = 0;
    for (i, line) in text.split('\n').enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        sum += line
            .parse::<i64>()
            .map_err(|_| format!("line {}: not a number", i + 1))?;
    }
    Ok(sum)
}
