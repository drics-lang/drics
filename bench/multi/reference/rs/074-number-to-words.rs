const ONES: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
    "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

fn below_thousand(n: usize) -> String {
    if n < 20 {
        ONES[n].to_string()
    } else if n < 100 {
        if n % 10 == 0 {
            TENS[n / 10].to_string()
        } else {
            format!("{}-{}", TENS[n / 10], ONES[n % 10])
        }
    } else if n % 100 == 0 {
        format!("{} hundred", ONES[n / 100])
    } else {
        format!("{} hundred {}", ONES[n / 100], below_thousand(n % 100))
    }
}

fn number_to_words(n: i64) -> String {
    assert!((0..=999_999).contains(&n));
    let n = n as usize;
    if n < 1000 {
        return below_thousand(n);
    }
    let head = format!("{} thousand", below_thousand(n / 1000));
    if n % 1000 == 0 {
        head
    } else {
        format!("{} {}", head, below_thousand(n % 1000))
    }
}
