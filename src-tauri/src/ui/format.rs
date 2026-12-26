use super::*;

pub fn bytes(n: i128) -> String {
    let units = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
    let a = n.unsigned_abs();
    let mut d = 1;
    let mut i = 0;
    while a >= d * 1024 && i + 1 < units.len() {
        d *= 1024;
        i += 1
    }
    if i == 0 {
        return format!("{n} B");
    }
    format!(
        "{}{}.{:02} {}",
        if n < 0 { "−" } else { "" },
        a / d,
        a % d * 100 / d,
        units[i]
    )
}
pub fn signed(n: i128) -> String {
    format!("{}{}", if n > 0 { "+" } else { "" }, bytes(n))
}
pub fn value(n: &str) -> i128 {
    n.parse().expect("validated byte value")
}
pub fn amount(n: &str) -> String {
    bytes(value(n))
}
pub fn count(n: u64) -> String {
    let s = n.to_string();
    let mut r = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            r.push(',')
        }
        r.push(c)
    }
    r
}
pub fn color(n: i128) -> u32 {
    match n.cmp(&0) {
        std::cmp::Ordering::Greater => GAIN,
        std::cmp::Ordering::Less => LOSS,
        _ => SUB,
    }
}
pub fn metric_value<'a>(m: Metric, size: &'a str, allocated: &'a str) -> &'a str {
    match m {
        Metric::Size => size,
        Metric::Allocated => allocated,
    }
}
pub fn total(m: Metric, s: &SourceSummary) -> i128 {
    value(metric_value(m, &s.size, &s.allocated))
}
pub fn message(e: ApiError) -> String {
    let mut parts = vec![format!("[{}] {}", e.code, e.message)];
    if let Some(s) = e.source {
        parts.push(s)
    }
    if let Some(n) = e.record {
        parts.push(format!("CSV 记录 {n}"))
    }
    if let Some(c) = e.column {
        parts.push(format!("字段 {c}"))
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::{bytes, count, signed};
    #[test]
    fn precise() {
        assert_eq!(bytes(i128::from(u64::MAX)), "15.99 EiB");
        assert_eq!(bytes(1023), "1023 B");
        assert_eq!(signed(1024), "+1.00 KiB");
        assert_eq!(signed(-1), "-1 B");
        assert_eq!(count(1000000), "1,000,000");
    }
}
