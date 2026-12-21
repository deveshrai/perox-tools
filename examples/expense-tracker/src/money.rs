//! Amounts as people read and type them.

use crate::store::CURRENCIES;

pub fn symbol(code: &str) -> &'static str {
    CURRENCIES
        .iter()
        .find(|(c, _)| *c == code)
        .map_or("", |(_, s)| s)
}

/// `1234567` cents → `"12,345.67"`.
fn digits(cents: i64) -> String {
    let c = cents.unsigned_abs();
    let whole = (c / 100).to_string();
    let mut grouped = String::new();
    for (i, ch) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!("{grouped}.{:02}", c % 100)
}

/// `-$1,234.56`.
pub fn money(cents: i64, code: &str) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    format!("{sign}{}{}", symbol(code), digits(cents))
}

/// With a sign either way: `+$5,200.00`, `-$6.50`.
pub fn signed(cents: i64, code: &str) -> String {
    if cents > 0 {
        format!("+{}", money(cents, code))
    } else {
        money(cents, code)
    }
}

/// Whole units, for chart labels and short totals: `$3,020`, `$6k`.
pub fn short(cents: i64, code: &str) -> String {
    let units = cents.abs() / 100;
    let sign = if cents < 0 { "-" } else { "" };
    if units >= 10_000 {
        format!("{sign}{}{}k", symbol(code), (units + 500) / 1000)
    } else {
        let d = digits(units * 100);
        format!("{sign}{}{}", symbol(code), d.trim_end_matches(".00"))
    }
}

/// What someone typed (`12.5`, `1,200`, `$8.99`, `-3`) as positive cents, or why not.
pub fn parse(text: &str) -> Result<i64, String> {
    let t: String = text
        .trim()
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    let t = t.trim_start_matches('-');
    if t.is_empty() {
        return Err("Type an amount, like 12.50.".into());
    }
    let (whole, frac) = t.split_once('.').unwrap_or((t, ""));
    if frac.len() > 2 || frac.contains('.') {
        return Err(format!("{text:?} isn't an amount: at most two decimals."));
    }
    let w: i64 = if whole.is_empty() {
        0
    } else {
        whole
            .parse()
            .map_err(|_| format!("{text:?} isn't an amount."))?
    };
    let f: i64 = format!("{frac:0<2}").parse().unwrap_or(0);
    let cents = w
        .checked_mul(100)
        .and_then(|c| c.checked_add(f))
        .filter(|c| *c < 1_000_000_000_000)
        .ok_or("That amount is too large.")?;
    if cents == 0 {
        return Err("The amount can't be zero.".into());
    }
    Ok(cents)
}

/// Cents as a plain number for fields and files: `1234.5` → `"1234.50"`.
pub fn plain(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, (cents % 100).abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_and_parses() {
        assert_eq!(money(123_456_789, "USD"), "$1,234,567.89");
        assert_eq!(money(-650, "EUR"), "-€6.50");
        assert_eq!(signed(520_000, "USD"), "+$5,200.00");
        assert_eq!(short(302_040, "USD"), "$3,020");
        assert_eq!(short(1_250_000, "GBP"), "£13k");
        assert_eq!(parse("12.5"), Ok(1250));
        assert_eq!(parse("$1,200"), Ok(120_000));
        assert_eq!(parse("-3"), Ok(300));
        assert!(parse("1.234").is_err());
        assert!(parse("").is_err());
        assert!(parse("0").is_err());
        assert!(parse("99999999999999").is_err());
        assert_eq!(plain(123_450), "1234.50");
    }
}
