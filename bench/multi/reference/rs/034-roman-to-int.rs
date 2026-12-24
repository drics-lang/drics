fn roman_to_int(s: &str) -> Result<i64, String> {
    if s.is_empty() {
        return Err("empty numeral".to_string());
    }
    let values = s
        .chars()
        .map(|c| match c {
            'I' => Ok(1),
            'V' => Ok(5),
            'X' => Ok(10),
            'L' => Ok(50),
            'C' => Ok(100),
            'D' => Ok(500),
            'M' => Ok(1000),
            _ => Err(format!("invalid character: {c}")),
        })
        .collect::<Result<Vec<i64>, String>>()?;
    let mut total = 0;
    for (i, &v) in values.iter().enumerate() {
        if values.get(i + 1).is_some_and(|&next| v < next) {
            total -= v;
        } else {
            total += v;
        }
    }
    Ok(total)
}
