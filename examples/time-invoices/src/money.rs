//! Amounts, rates, percentages and durations: how they're kept (whole minor units,
//! minutes, hundredths of a percent) and how they're written and read.

/// A currency the app knows: its code, symbol (before the amount) and decimals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Currency {
    pub code: &'static str,
    pub symbol: &'static str,
    pub decimals: u32,
}

pub const CURRENCIES: &[Currency] = &[
    Currency {
        code: "USD",
        symbol: "$",
        decimals: 2,
    },
    Currency {
        code: "EUR",
        symbol: "€",
        decimals: 2,
    },
    Currency {
        code: "GBP",
        symbol: "£",
        decimals: 2,
    },
    Currency {
        code: "INR",
        symbol: "₹",
        decimals: 2,
    },
    Currency {
        code: "CAD",
        symbol: "CA$",
        decimals: 2,
    },
    Currency {
        code: "AUD",
        symbol: "A$",
        decimals: 2,
    },
    Currency {
        code: "JPY",
        symbol: "¥",
        decimals: 0,
    },
    Currency {
        code: "CHF",
        symbol: "CHF ",
        decimals: 2,
    },
];

pub fn currency(code: &str) -> Currency {
    CURRENCIES
        .iter()
        .copied()
        .find(|c| c.code.eq_ignore_ascii_case(code))
        .unwrap_or(CURRENCIES[0])
}

pub fn currency_index(code: &str) -> i32 {
    CURRENCIES
        .iter()
        .position(|c| c.code.eq_ignore_ascii_case(code))
        .unwrap_or(0) as i32
}

pub fn currency_code(index: i32) -> &'static str {
    CURRENCIES
        .get(usize::try_from(index).unwrap_or(0))
        .unwrap_or(&CURRENCIES[0])
        .code
}

fn group(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `$1,234.50`, `-€12.00`, `¥1,235`.
pub fn money(minor: i64, code: &str) -> String {
    let c = currency(code);
    let unit = 10u64.pow(c.decimals);
    let a = minor.unsigned_abs();
    let sign = if minor < 0 { "-" } else { "" };
    if c.decimals == 0 {
        format!("{sign}{}{}", c.symbol, group(a))
    } else {
        format!(
            "{sign}{}{}.{:0w$}",
            c.symbol,
            group(a / unit),
            a % unit,
            w = c.decimals as usize
        )
    }
}

/// `$3.1k`, `$12k`, `$840`: for charts.
pub fn short(minor: i64, code: &str) -> String {
    let c = currency(code);
    let whole = minor as f64 / 10f64.powi(c.decimals as i32);
    let a = whole.abs();
    let sign = if whole < 0.0 { "-" } else { "" };
    if a >= 1_000_000.0 {
        format!("{sign}{}{:.1}m", c.symbol, a / 1_000_000.0)
    } else if a >= 10_000.0 {
        format!("{sign}{}{:.0}k", c.symbol, a / 1000.0)
    } else if a >= 1000.0 {
        format!("{sign}{}{:.1}k", c.symbol, a / 1000.0)
    } else {
        format!("{sign}{}{:.0}", c.symbol, a)
    }
}

/// What someone typed as an amount, in minor units: `1,234.5`, `$95`, `95.00`, `-3`.
/// `None` when it isn't one.
pub fn parse_amount(text: &str, code: &str) -> Option<i64> {
    let c = currency(code);
    let t: String = text
        .trim()
        .chars()
        .filter(|ch| ch.is_ascii_digit() || *ch == '.' || *ch == '-')
        .collect();
    if t.is_empty() || t == "-" || t == "." {
        return None;
    }
    let v: f64 = t.parse().ok()?;
    if !v.is_finite() || v.abs() > 1e13 {
        return None;
    }
    Some((v * 10f64.powi(c.decimals as i32)).round() as i64)
}

/// An amount as it's edited: `95`, `95.5`, `1234.56` (no symbol or separators).
pub fn plain(minor: i64, code: &str) -> String {
    let c = currency(code);
    if c.decimals == 0 {
        return minor.to_string();
    }
    let unit = 10i64.pow(c.decimals);
    if minor % unit == 0 {
        (minor / unit).to_string()
    } else {
        let s = format!("{:.2}", minor as f64 / unit as f64);
        s.trim_end_matches('0').to_owned()
    }
}

/// A percentage typed (`8`, `8.25`, `8%`) in hundredths of a percent.
pub fn parse_percent(text: &str) -> Option<i64> {
    let t = text.trim().trim_end_matches('%').trim();
    if t.is_empty() {
        return Some(0);
    }
    let v: f64 = t.parse().ok()?;
    (0.0..=100.0)
        .contains(&v)
        .then(|| (v * 100.0).round() as i64)
}

/// Hundredths of a percent as written: `8`, `8.25`.
pub fn percent(bp: i64) -> String {
    if bp % 100 == 0 {
        (bp / 100).to_string()
    } else {
        format!("{:.2}", bp as f64 / 100.0)
            .trim_end_matches('0')
            .to_owned()
    }
}

/// A duration typed: `1:30`, `1.5`, `1,5`, `90m`, `2h`, `1h 30m`. In minutes.
pub fn parse_minutes(text: &str) -> Option<i64> {
    let t = text.trim().to_lowercase().replace(',', ".");
    if t.is_empty() {
        return None;
    }
    let m = if let Some((h, m)) = t.split_once(':') {
        let h: i64 = if h.trim().is_empty() {
            0
        } else {
            h.trim().parse().ok()?
        };
        let m: i64 = m.trim().parse().ok()?;
        (0..60).contains(&m).then_some(h * 60 + m)?
    } else if t.contains('h') || t.ends_with('m') {
        let mut total = 0.0;
        let mut num = String::new();
        for ch in t.chars() {
            match ch {
                '0'..='9' | '.' => num.push(ch),
                'h' => {
                    total += num.parse::<f64>().ok()? * 60.0;
                    num.clear();
                }
                'm' => {
                    total += num.parse::<f64>().ok()?;
                    num.clear();
                }
                ' ' | 'i' | 'n' | 'r' | 's' => {}
                _ => return None,
            }
        }
        if !num.is_empty() {
            total += num.parse::<f64>().ok()?;
        }
        total.round() as i64
    } else {
        (t.parse::<f64>().ok()? * 60.0).round() as i64
    };
    (1..=24 * 60).contains(&m).then_some(m)
}

/// `2:05`.
pub fn clock(minutes: i64) -> String {
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

/// `18.5 h`, `40 h`.
pub fn hours(minutes: i64) -> String {
    let h = minutes as f64 / 60.0;
    if minutes % 60 == 0 {
        format!("{} h", minutes / 60)
    } else {
        format!("{h:.1} h")
    }
}

/// Hours as an invoice quantity: `24.5`, `1.25`.
pub fn qty(minutes: i64) -> f64 {
    (minutes as f64 / 60.0 * 100.0).round() / 100.0
}

/// A quantity as written: `24.5`, `1`.
pub fn qty_text(q: f64) -> String {
    if q.fract() == 0.0 {
        format!("{q:.0}")
    } else {
        format!("{q:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

/// What `minutes` at `rate` (per hour, minor units) comes to.
pub fn amount(minutes: i64, rate: i64) -> i64 {
    (minutes as f64 * rate as f64 / 60.0).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_are_written_with_their_currency() {
        assert_eq!(money(123450, "USD"), "$1,234.50");
        assert_eq!(money(-1200, "EUR"), "-€12.00");
        assert_eq!(money(1235, "JPY"), "¥1,235");
        assert_eq!(money(5, "GBP"), "£0.05");
        assert_eq!(money(100_000_000, "INR"), "₹1,000,000.00");
        assert_eq!(short(310_000, "USD"), "$3.1k");
        assert_eq!(short(1_200_000, "USD"), "$12k");
        assert_eq!(short(84_000, "USD"), "$840");
    }

    #[test]
    fn typed_amounts_are_read() {
        assert_eq!(parse_amount("1,234.5", "USD"), Some(123450));
        assert_eq!(parse_amount("$95", "USD"), Some(9500));
        assert_eq!(parse_amount("1200", "JPY"), Some(1200));
        assert_eq!(parse_amount("abc", "USD"), None);
        assert_eq!(parse_amount("", "USD"), None);
        assert_eq!(plain(9550, "USD"), "95.5");
        assert_eq!(plain(9500, "USD"), "95");
    }

    #[test]
    fn durations_are_read_every_way_people_write_them() {
        assert_eq!(parse_minutes("1:30"), Some(90));
        assert_eq!(parse_minutes("1.5"), Some(90));
        assert_eq!(parse_minutes("1,25"), Some(75));
        assert_eq!(parse_minutes("90m"), Some(90));
        assert_eq!(parse_minutes("2h"), Some(120));
        assert_eq!(parse_minutes("1h 15m"), Some(75));
        assert_eq!(parse_minutes(":45"), Some(45));
        assert_eq!(parse_minutes("1:75"), None);
        assert_eq!(parse_minutes("0"), None);
        assert_eq!(parse_minutes("25h"), None);
        assert_eq!(parse_minutes("soon"), None);
        assert_eq!(clock(135), "2:15");
        assert_eq!(hours(1110), "18.5 h");
        assert_eq!(hours(2400), "40 h");
    }

    #[test]
    fn rates_and_percentages() {
        assert_eq!(amount(90, 9500), 14250);
        assert_eq!(qty(1470), 24.5);
        assert_eq!(qty_text(24.5), "24.5");
        assert_eq!(qty_text(1.0), "1");
        assert_eq!(parse_percent("8.25%"), Some(825));
        assert_eq!(parse_percent(""), Some(0));
        assert_eq!(parse_percent("120"), None);
        assert_eq!(percent(825), "8.25");
        assert_eq!(percent(800), "8");
    }
}
