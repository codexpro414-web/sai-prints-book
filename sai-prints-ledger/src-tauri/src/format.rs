// Small formatting helpers mirroring the JS functions inr(), sgn(), fd(), ft().

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn group_indian(digits: &str) -> String {
    let n = digits.len();
    if n <= 3 {
        return digits.to_string();
    }
    let last3 = &digits[n - 3..];
    let mut rest = &digits[..n - 3];
    let mut groups: Vec<&str> = Vec::new();
    while rest.len() > 2 {
        groups.push(&rest[rest.len() - 2..]);
        rest = &rest[..rest.len() - 2];
    }
    if !rest.is_empty() {
        groups.push(rest);
    }
    groups.reverse();
    format!("{},{}", groups.join(","), last3)
}

fn group_western(digits: &str) -> String {
    let n = digits.len();
    if n <= 3 {
        return digits.to_string();
    }
    let mut groups: Vec<&str> = Vec::new();
    let mut end = n;
    while end > 3 {
        groups.push(&digits[end - 3..end]);
        end -= 3;
    }
    groups.push(&digits[..end]);
    groups.reverse();
    groups.join(",")
}

/// Mirrors JS inr(n): currency prefix + absolute value, grouped, max 2 decimals.
pub fn inr(amount: f64, cur: &str) -> String {
    let (prefix, indian) = match cur {
        "USD" => ("$", false),
        "AED" => ("AED ", false),
        _ => ("\u{20B9}", true),
    };
    let abs = (amount.abs() * 100.0).round() / 100.0;
    let s = format!("{:.2}", abs);
    let (int_part, frac_part) = s.split_once('.').unwrap_or((s.as_str(), ""));
    let frac = frac_part.trim_end_matches('0');
    let grouped = if indian {
        group_indian(int_part)
    } else {
        group_western(int_part)
    };
    if frac.is_empty() {
        format!("{}{}", prefix, grouped)
    } else {
        format!("{}{}.{}", prefix, grouped, frac)
    }
}

/// Mirrors JS sgn(n) = (n < 0 ? '-' : '') + inr(n).
pub fn sgn(amount: f64, cur: &str) -> String {
    format!(
        "{}{}",
        if amount < 0.0 { "-" } else { "" },
        inr(amount, cur)
    )
}

/// Mirrors JS fd('YYYY-MM-DD') -> "02 Dec 2026".
pub fn fmt_date(iso: &str) -> String {
    let parts: Vec<&str> = iso.split('-').collect();
    if parts.len() != 3 {
        return iso.to_string();
    }
    let m: usize = parts[1].parse().unwrap_or(0);
    let month = if (1..=12).contains(&m) { MONTHS[m - 1] } else { "" };
    format!("{} {} {}", parts[2], month, parts[0])
}

/// Mirrors JS ft('HH:MM') -> "02:05 pm".
pub fn fmt_time(t: &str) -> String {
    let mut it = t.split(':');
    let h: u32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let m: u32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let (h12, suffix) = match h {
        0 => (12, "am"),
        1..=11 => (h, "am"),
        12 => (12, "pm"),
        _ => (h - 12, "pm"),
    };
    format!("{:02}:{:02} {}", h12, m, suffix)
}

/// Mirrors JS when(x) = fd(date) + (time ? ' · ' + ft(time) : '').
pub fn when_text(date: &str, time: &str) -> String {
    if time.is_empty() {
        fmt_date(date)
    } else {
        format!("{} · {}", fmt_date(date), fmt_time(time))
    }
}

/// JS-style number-to-string for whole/decimal quantities ("5", "2.5").
pub fn num(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        let s = format!("{:.4}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indian_grouping() {
        assert_eq!(inr(0.0, "INR"), "₹0");
        assert_eq!(inr(1234.5, "INR"), "₹1,234.5");
        assert_eq!(inr(123456.78, "INR"), "₹1,23,456.78");
        assert_eq!(inr(12345678.0, "INR"), "₹1,23,45,678");
        assert_eq!(inr(-2500.0, "INR"), "₹2,500");
        assert_eq!(sgn(-2500.0, "INR"), "-₹2,500");
        assert_eq!(inr(1234.5, "USD"), "$1,234.5");
        assert_eq!(inr(1234.5, "AED"), "AED 1,234.5");
    }

    #[test]
    fn date_and_time() {
        assert_eq!(fmt_date("2026-12-31"), "31 Dec 2026");
        assert_eq!(when_text("2026-12-31", "14:05"), "31 Dec 2026 · 02:05 pm");
        assert_eq!(when_text("2026-12-31", ""), "31 Dec 2026");
        assert_eq!(fmt_time("00:10"), "12:10 am");
        assert_eq!(num(5.0), "5");
        assert_eq!(num(2.5), "2.5");
    }
}
