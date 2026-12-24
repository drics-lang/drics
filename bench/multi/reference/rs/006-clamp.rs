fn clamp(value: i64, low: i64, high: i64) -> i64 {
    assert!(low <= high, "low must not exceed high");
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}
