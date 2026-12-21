//! Designing one form for several window sizes.
//!
//! A form is responsive when its root has a bool property that says the window is
//! small, the pattern apps already write by hand:
//!
//! ```slint,ignore
//! out property <bool> compact: self.width < 720px;
//! ```
//!
//! (or, in a part, an `in property <bool> compact` the form using it passes on). A value
//! that differs by size is the ternary on it, `padding: root.compact ? 12px : 28px;`,
//! and an element shown at one size only sits under `if root.compact :` or
//! `if !root.compact :`. Those are what existing apps have, so the designer reads and
//! writes the same text: an app that hand-rolled it opens ready to edit, and nothing
//! new is needed in the code.
//!
//! The wide value is the base: an edit at the wide size applies to every size unless
//! the property was changed for compact; an edit at the compact size overrides it there.

/// The window sizes the designer previews and edits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
    /// The base: every size, unless changed for compact.
    #[default]
    Wide,
    Compact,
}

/// What makes a form responsive: the root's bool property for a small window.
#[derive(Debug, Clone, PartialEq)]
pub struct Breakpoint {
    /// The property's name, `compact`.
    pub prop: String,
    /// The width below which it's true, when the form decides it (`self.width < 720px`);
    /// `None` when it's handed in (`in property <bool> compact`).
    pub below: Option<f64>,
}

impl Breakpoint {
    /// The condition written in values and headers: `root.compact`.
    pub fn cond(&self) -> String {
        format!("root.{}", self.prop)
    }
}

/// The name and binding the designer gives a form made responsive.
pub const PROP: &str = "compact";
/// Where it switches: under 720 px wide, as in the samples (a phone held either way, a
/// narrow desktop window).
pub const DEFAULT_BELOW: f64 = 720.0;
/// A phone's width, for previewing compact.
pub const PHONE_WIDTH: f32 = 390.0;

/// The declaration that makes a form responsive.
pub fn declaration_value(below: f64) -> String {
    format!("self.width < {}px", fmt_num(below))
}

fn fmt_num(n: f64) -> String {
    if n.fract() == 0.0 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

/// Finds the form's breakpoint: a bool root property bound to `self.width < N px`
/// (`root.width` too), else a bool property called `compact`.
pub fn breakpoint(src: &str, comp: &perox_slint::Component) -> Option<Breakpoint> {
    let bools = comp
        .properties
        .iter()
        .filter(|p| p.ty.as_deref().map(str::trim) == Some("bool"));
    let mut named = None;
    for p in bools {
        if let Some(v) = perox_slint::edit::property_initial_value(src, &comp.name, &p.name)
            && let Some(below) = width_below(&v)
        {
            return Some(Breakpoint {
                prop: p.name.clone(),
                below: Some(below),
            });
        }
        if p.name == PROP && p.alias.is_none() {
            named = Some(Breakpoint {
                prop: p.name.clone(),
                below: None,
            });
        }
    }
    named
}

/// `self.width < 720px` → 720.
fn width_below(v: &str) -> Option<f64> {
    let v = strip_parens(v.trim());
    let (lhs, rhs) = v.split_once('<')?;
    if rhs.starts_with('=') {
        return None;
    }
    if !matches!(lhs.trim(), "self.width" | "root.width") {
        return None;
    }
    let n = rhs.trim();
    let n = n.strip_suffix("px").or_else(|| n.strip_suffix("phx"))?;
    n.trim().parse().ok()
}

/// The preview width for a size: compact at a phone's width (narrower if the breakpoint
/// is), wide at the form's own width or just past the breakpoint.
pub fn preview_width(size: Size, bp: &Breakpoint, form: f32) -> f32 {
    let below = bp.below.unwrap_or(DEFAULT_BELOW) as f32;
    match size {
        Size::Compact => PHONE_WIDTH.min(below - 1.0).max(120.0),
        Size::Wide => form.max(below),
    }
}

/// `cond ? a : b` split at the top level: `(cond, a, b)`, all trimmed.
fn ternary(expr: &str) -> Option<(&str, &str, &str)> {
    let q = top_level(expr, 0, |c| c == '?')?;
    // The `:` that pairs with it: nested `?` take theirs first.
    let mut nested = 0usize;
    let mut colon = None;
    let mut from = q + 1;
    while let Some(i) = top_level(expr, from, |c| c == '?' || c == ':') {
        if expr[i..].starts_with('?') {
            nested += 1;
        } else if nested == 0 {
            colon = Some(i);
            break;
        } else {
            nested -= 1;
        }
        from = i + 1;
    }
    let colon = colon?;
    Some((
        expr[..q].trim(),
        expr[q + 1..colon].trim(),
        expr[colon + 1..].trim(),
    ))
}

/// The first byte at or after `from` that `want` matches, outside brackets and strings.
fn top_level(s: &str, from: usize, want: impl Fn(char) -> bool) -> Option<usize> {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        if in_str {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ if depth == 0 && i >= from && want(c) => return Some(i),
            _ => {}
        }
    }
    None
}

/// `(x)` → `x`, when the parentheses wrap the whole of it.
fn strip_parens(s: &str) -> &str {
    let mut s = s.trim();
    while s.starts_with('(') && s.ends_with(')') {
        // Only if the first `(` closes at the very end.
        let inner = &s[1..s.len() - 1];
        let mut depth = 0i32;
        let mut ok = true;
        for c in inner.chars() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth < 0 {
                        ok = false;
                        break;
                    }
                }
                _ => {}
            }
        }
        if !ok || depth != 0 {
            break;
        }
        s = inner.trim();
    }
    s
}

/// Whether `cond` is the breakpoint (`Some(true)`), its negation (`Some(false)`), or
/// something else.
fn is_breakpoint(cond: &str, bp: &Breakpoint, at_root: bool) -> Option<bool> {
    let c = strip_parens(cond);
    let (neg, c) = match c.strip_prefix('!') {
        Some(rest) => (true, strip_parens(rest)),
        None => (false, c),
    };
    let ok = c == bp.cond() || (at_root && c == format!("self.{}", bp.prop));
    ok.then_some(!neg)
}

/// `(cond ? a : b) + rest`: the bracketed choice and what's added to it (`+ rest`),
/// the way padding takes the safe area on top of a per-size value.
fn with_tail(expr: &str) -> Option<(&str, &str)> {
    let e = expr.trim();
    if !e.starts_with('(') {
        return None;
    }
    let mut depth = 0i32;
    let mut close = None;
    let mut in_str = false;
    for (i, c) in e.char_indices() {
        match c {
            '"' => in_str = !in_str,
            '(' if !in_str => depth += 1,
            ')' if !in_str => {
                depth -= 1;
                if depth == 0 {
                    close = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    let rest = e[close + 1..].trim();
    let ok = (rest.starts_with('+') || rest.starts_with('-'))
        && top_level(rest, 1, |c| c == '?').is_none();
    (ok && ternary(&e[1..close]).is_some()).then(|| (&e[1..close], rest))
}

/// A value that differs by size: `(compact, wide)` as written. For
/// `(root.compact ? 12px : 28px) + root.safe-area-insets.left` it's the bracketed part
/// (see [`tail`]).
pub fn split<'a>(expr: &'a str, bp: &Breakpoint, at_root: bool) -> Option<(&'a str, &'a str)> {
    let (cond, a, b) = match ternary(expr) {
        Some(t) => t,
        None => ternary(with_tail(expr)?.0)?,
    };
    match is_breakpoint(cond, bp, at_root)? {
        true => Some((a, b)),
        false => Some((b, a)),
    }
}

/// What a split value adds at every size: `+ root.safe-area-insets.left`.
pub fn tail<'a>(expr: &'a str, bp: &Breakpoint, at_root: bool) -> Option<&'a str> {
    let (head, tail) = with_tail(expr)?;
    split(head, bp, at_root)?;
    Some(tail)
}

pub fn shown<'a>(expr: &'a str, size: Size, bp: &Breakpoint, at_root: bool) -> &'a str {
    match (split(expr, bp, at_root), size) {
        (Some((c, _)), Size::Compact) => strip_parens(c),
        (Some((_, w)), Size::Wide) => strip_parens(w),
        (None, _) => expr,
    }
}

/// `root.compact ? compact : wide`, or the one value when they're the same.
pub fn join(bp: &Breakpoint, compact: &str, wide: &str) -> String {
    let (c, w) = (compact.trim(), wide.trim());
    if c == w {
        return w.to_owned();
    }
    let wrap = |s: &str| {
        if ternary(s).is_some() {
            format!("({s})")
        } else {
            s.to_owned()
        }
    };
    format!("{} ? {} : {}", bp.cond(), wrap(c), wrap(w))
}

/// Slint's value for a property nobody set, for the ones that have a plain one: what the
/// wide size keeps when a property is first changed for compact.
pub fn default_value(name: &str) -> Option<&'static str> {
    Some(match name {
        "padding" | "padding-left" | "padding-right" | "padding-top" | "padding-bottom"
        | "spacing" | "spacing-horizontal" | "spacing-vertical" | "border-width"
        | "border-radius" | "letter-spacing" => "0px",
        "opacity" => "1",
        "visible" | "enabled" => "true",
        "colspan" | "rowspan" => "1",
        "background" | "border-color" => "transparent",
        "text" => "\"\"",
        _ => return None,
    })
}

/// Why a value can't be changed for one size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoBase;

impl std::fmt::Display for NoBase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(
            "Give it a value for every size first (at the wide size), then change it for compact.",
        )
    }
}

/// What to write when `new` is entered at `size` over the current text `old`.
pub fn write(
    old: Option<&str>,
    new: &str,
    size: Size,
    name: &str,
    bp: &Breakpoint,
    at_root: bool,
) -> Result<String, NoBase> {
    let split = old.and_then(|o| split(o, bp, at_root));
    if let Some(t) = old.and_then(|o| tail(o, bp, at_root)) {
        let v = write(
            with_tail(old.unwrap()).map(|h| h.0),
            new,
            size,
            name,
            bp,
            at_root,
        )?;
        return Ok(match ternary(&v) {
            Some(_) => format!("({v}) {t}"),
            None => format!("{v} {t}"),
        });
    }
    Ok(match (size, split, old) {
        (Size::Wide, Some((c, _)), _) => join(bp, c, new),
        (Size::Compact, Some((_, w)), _) => join(bp, new, w),
        (Size::Wide, None, _) => new.trim().to_owned(),
        (Size::Compact, None, Some(o)) => join(bp, new, o),
        (Size::Compact, None, None) => join(bp, new, default_value(name).ok_or(NoBase)?),
    })
}

/// Which sizes an element shows at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShowAt {
    All,
    WideOnly,
    CompactOnly,
}

/// Reads an element's `if` header; `None` for a header that's about something else
/// (`for …`, `if root.page == 2`).
pub fn show_at(header: Option<&str>, bp: &Breakpoint, at_root: bool) -> Option<ShowAt> {
    let Some(h) = header else {
        return Some(ShowAt::All);
    };
    let cond = h.trim().strip_prefix("if ")?;
    Some(match is_breakpoint(cond, bp, at_root)? {
        true => ShowAt::CompactOnly,
        false => ShowAt::WideOnly,
    })
}

/// The header for showing at some sizes only (`None`: no header).
pub fn header_for(at: ShowAt, bp: &Breakpoint) -> Option<String> {
    match at {
        ShowAt::All => None,
        ShowAt::CompactOnly => Some(format!("if {}", bp.cond())),
        ShowAt::WideOnly => Some(format!("if !{}", bp.cond())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bp() -> Breakpoint {
        Breakpoint {
            prop: "compact".into(),
            below: Some(720.0),
        }
    }

    #[test]
    fn a_form_with_the_hand_written_pattern_is_responsive() {
        let src = "export component W inherits Window {\n    in-out property <int> page;\n    out property <bool> narrow: self.width < 600px;\n    Text { }\n}\n";
        let doc = perox_slint::parse(src);
        let b = breakpoint(src, &doc.components[0]).unwrap();
        assert_eq!(b.prop, "narrow");
        assert_eq!(b.below, Some(600.0));
    }

    #[test]
    fn a_part_handed_compact_is_responsive() {
        let src =
            "export component Card inherits Rectangle {\n    in property <bool> compact;\n}\n";
        let doc = perox_slint::parse(src);
        let b = breakpoint(src, &doc.components[0]).unwrap();
        assert_eq!((b.prop.as_str(), b.below), ("compact", None));
    }

    #[test]
    fn a_form_without_one_isnt() {
        let src = "export component W inherits Window {\n    in-out property <bool> busy;\n}\n";
        let doc = perox_slint::parse(src);
        assert_eq!(breakpoint(src, &doc.components[0]), None);
    }

    #[test]
    fn a_value_on_the_breakpoint_splits() {
        assert_eq!(
            split("root.compact ? 12px : 28px", &bp(), false),
            Some(("12px", "28px"))
        );
        assert_eq!(
            split("!root.compact ? 28px : 12px", &bp(), false),
            Some(("12px", "28px"))
        );
        assert_eq!(
            split(
                "(root.compact) ? \"Add\" : \"Add transaction\"",
                &bp(),
                false
            ),
            Some(("\"Add\"", "\"Add transaction\""))
        );
        assert_eq!(split("self.compact ? 1 : 0", &bp(), true), Some(("1", "0")));
        assert_eq!(split("self.compact ? 1 : 0", &bp(), false), None);
    }

    #[test]
    fn other_conditions_dont() {
        assert_eq!(
            split(
                "root.compact && root.page != 2 ? 100px : 52px",
                &bp(),
                false
            ),
            None
        );
        assert_eq!(split("root.dark ? #000 : #fff", &bp(), false), None);
        assert_eq!(split("12px", &bp(), false), None);
        assert_eq!(split("\"a ? b : c\"", &bp(), false), None);
    }

    #[test]
    fn nested_choices_stay_whole() {
        let e = "root.compact ? (root.page == 2 ? 1 : 2) : root.wide ? 3 : 4";
        assert_eq!(
            split(e, &bp(), false),
            Some(("(root.page == 2 ? 1 : 2)", "root.wide ? 3 : 4"))
        );
        assert_eq!(
            shown(e, Size::Compact, &bp(), false),
            "root.page == 2 ? 1 : 2"
        );
    }

    #[test]
    fn padding_with_the_safe_area_splits_too() {
        let e = "(root.compact ? 12px : 28px) + root.safe-area-insets.bottom";
        assert_eq!(split(e, &bp(), false), Some(("12px", "28px")));
        assert_eq!(
            tail(e, &bp(), false),
            Some("+ root.safe-area-insets.bottom")
        );
        assert_eq!(shown(e, Size::Compact, &bp(), false), "12px");
        assert_eq!(
            write(Some(e), "8px", Size::Compact, "padding", &bp(), false).unwrap(),
            "(root.compact ? 8px : 28px) + root.safe-area-insets.bottom"
        );
        assert_eq!(
            write(Some(e), "12px", Size::Wide, "padding", &bp(), false).unwrap(),
            "12px + root.safe-area-insets.bottom"
        );
        // Other sums aren't.
        let f = "(root.page == 1 ? 1px : 2px) + 3px";
        assert_eq!(split(f, &bp(), false), None);
        assert_eq!(split("(root.compact ? 1px : 2px) * 2", &bp(), false), None);
    }

    #[test]
    fn editing_at_the_wide_size_is_the_base() {
        assert_eq!(
            write(Some("8px"), "10px", Size::Wide, "padding", &bp(), false).unwrap(),
            "10px"
        );
        assert_eq!(
            write(None, "10px", Size::Wide, "padding", &bp(), false).unwrap(),
            "10px"
        );
        assert_eq!(
            write(
                Some("root.compact ? 12px : 28px"),
                "32px",
                Size::Wide,
                "padding",
                &bp(),
                false
            )
            .unwrap(),
            "root.compact ? 12px : 32px"
        );
    }

    #[test]
    fn editing_at_the_compact_size_overrides_it_there() {
        assert_eq!(
            write(Some("28px"), "12px", Size::Compact, "padding", &bp(), false).unwrap(),
            "root.compact ? 12px : 28px"
        );
        assert_eq!(
            write(
                Some("root.compact ? 12px : 28px"),
                "8px",
                Size::Compact,
                "padding",
                &bp(),
                false
            )
            .unwrap(),
            "root.compact ? 8px : 28px"
        );
        assert_eq!(
            write(None, "12px", Size::Compact, "padding", &bp(), false).unwrap(),
            "root.compact ? 12px : 0px"
        );
    }

    #[test]
    fn the_same_value_at_both_sizes_is_one_value() {
        assert_eq!(
            write(
                Some("root.compact ? 12px : 28px"),
                "28px",
                Size::Compact,
                "padding",
                &bp(),
                false
            )
            .unwrap(),
            "28px"
        );
    }

    #[test]
    fn an_unset_size_without_a_plain_default_asks_for_a_base() {
        assert_eq!(
            write(None, "100px", Size::Compact, "width", &bp(), false),
            Err(NoBase)
        );
    }

    #[test]
    fn elements_shown_at_one_size() {
        assert_eq!(show_at(None, &bp(), false), Some(ShowAt::All));
        assert_eq!(
            show_at(Some("if root.compact"), &bp(), false),
            Some(ShowAt::CompactOnly)
        );
        assert_eq!(
            show_at(Some("if !root.compact"), &bp(), false),
            Some(ShowAt::WideOnly)
        );
        assert_eq!(show_at(Some("if root.page == 2"), &bp(), false), None);
        assert_eq!(show_at(Some("for x in root.items"), &bp(), false), None);
        assert_eq!(
            header_for(ShowAt::WideOnly, &bp()).as_deref(),
            Some("if !root.compact")
        );
    }

    #[test]
    fn previews() {
        assert_eq!(preview_width(Size::Compact, &bp(), 1100.0), 390.0);
        assert_eq!(preview_width(Size::Wide, &bp(), 1100.0), 1100.0);
        assert_eq!(preview_width(Size::Wide, &bp(), 400.0), 720.0);
        let narrow = Breakpoint {
            prop: "compact".into(),
            below: Some(300.0),
        };
        assert_eq!(preview_width(Size::Compact, &narrow, 800.0), 299.0);
    }
}
