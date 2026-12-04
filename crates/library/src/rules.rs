//! A smart list's search as rules, the way the filter bar shows them: one
//! rule per field with an operator and its values, all of them or any of
//! them needed. [`Rules::parse`] reads search text back into rules and
//! [`Rules::text`] writes them out again, so the search stays the one
//! thing a smart list keeps (see [`crate::query`]). What the rules can't
//! show stays as search text.

use crate::query::split;

/// What a rule asks of its field.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// Any of the terms (a genre, a tag, a crate...).
    AnyOf,
    /// None of the terms.
    NoneOf,
    /// All of the terms (tags).
    AllOf,
    /// A number compared: `cmp` is `>`, `>=`, `<`, `<=` or `=`, or `-` for
    /// a range from `a` to `b`.
    Number { cmp: String, a: String, b: String },
    /// Within the last so many days (`added:<30d`).
    InLast(u32),
    /// Longer ago than so many days.
    NotInLast(u32),
    /// Tracks that mix with the one playing (`~deck`).
    FollowDeck,
}

/// One rule: the field it is about (the name before the colon, "genre",
/// "tag1", "bpm"...), what it asks, and for picks the terms picked, each
/// a whole search term (`genre:="Deep House"`).
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub field: String,
    pub op: Op,
    pub terms: Vec<String>,
}

/// A search as rules.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rules {
    /// Any rule is enough, rather than all of them.
    pub any: bool,
    pub rules: Vec<Rule>,
    /// What the rules couldn't show, as search text, all of it needed.
    pub rest: String,
}

/// A piece of a search at its top level: a word, or a group in brackets
/// (its words inside, without the brackets).
#[derive(Clone, Debug, PartialEq)]
enum Unit {
    Word(String),
    Group { negated: bool, words: Vec<String> },
}

impl Unit {
    fn text(&self) -> String {
        match self {
            Unit::Word(w) => w.clone(),
            Unit::Group { negated, words } => {
                format!("{}({})", if *negated { "-" } else { "" }, words.join(" "))
            }
        }
    }
}

/// The top-level pieces of a search, split where `|` stands between them.
fn alternatives(text: &str) -> Vec<Vec<Unit>> {
    let words = split(text);
    let mut out = vec![Vec::new()];
    let mut i = 0;
    while i < words.len() {
        let w = &words[i];
        i += 1;
        match w.as_str() {
            "|" | "OR" => out.push(Vec::new()),
            ")" => {}
            "(" | "-(" => {
                let mut depth = 1;
                let mut inner = Vec::new();
                while i < words.len() {
                    let x = &words[i];
                    i += 1;
                    match x.as_str() {
                        "(" | "-(" => depth += 1,
                        ")" => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    inner.push(x.clone());
                }
                out.last_mut().unwrap().push(Unit::Group {
                    negated: w == "-(",
                    words: inner,
                });
            }
            _ => out.last_mut().unwrap().push(Unit::Word(w.clone())),
        }
    }
    out.retain(|a| !a.is_empty());
    out
}

/// The field a term is about, lowercased: `genre` for `genre:="x"`, empty
/// for a plain word.
fn field_of(term: &str) -> String {
    match term.split_once(':') {
        Some((name, _)) if !name.contains('"') && !name.is_empty() => name.to_ascii_lowercase(),
        _ => String::new(),
    }
}

/// Fields compared as numbers.
const NUMBERS: [&str; 5] = ["bpm", "rating", "played", "year", "duration"];
/// Fields that take "in the last" days.
const DATES: [&str; 2] = ["added", "lastplayed"];

/// A word as a rule of its own, or None when it isn't one.
/// A word that says where a smart list looks: `in:parent`, `stage:x`.
fn is_scope(word: &str) -> bool {
    word.starts_with("in:") || word.starts_with("stage:")
}

fn word_rule(word: &str) -> Option<Rule> {
    if word.eq_ignore_ascii_case("~deck") {
        return Some(Rule {
            field: "deck".into(),
            op: Op::FollowDeck,
            terms: Vec::new(),
        });
    }
    let (negated, body) = match word.strip_prefix('-') {
        Some(rest) if !rest.is_empty() => (true, rest),
        _ => (false, word),
    };
    let field = field_of(body);
    if field.is_empty() || field.starts_with('~') {
        return None;
    }
    let value = &body[field.len() + 1..];
    if !negated && NUMBERS.contains(&field.as_str()) {
        if let Some(op) = number(value) {
            return Some(Rule {
                field,
                op,
                terms: Vec::new(),
            });
        }
    }
    if !negated && DATES.contains(&field.as_str()) {
        let days = |v: &str| -> Option<u32> {
            if let Some(d) = v.strip_suffix('d') {
                return d.parse().ok();
            }
            v.strip_suffix('w')?.parse::<u32>().ok().map(|w| w * 7)
        };
        if let Some(d) = value.strip_prefix('<').and_then(days) {
            return Some(Rule {
                field,
                op: Op::InLast(d),
                terms: Vec::new(),
            });
        }
        if let Some(d) = value.strip_prefix('>').and_then(days) {
            return Some(Rule {
                field,
                op: Op::NotInLast(d),
                terms: Vec::new(),
            });
        }
        return None;
    }
    Some(Rule {
        field,
        op: if negated { Op::NoneOf } else { Op::AnyOf },
        terms: vec![body.to_string()],
    })
}

/// A number comparison or range (`>=4`, `120-128`); None for a plain
/// value, which is a pick (`rating:4`, `year:1997`).
fn number(v: &str) -> Option<Op> {
    let ok = |s: &str| s.parse::<f64>().is_ok() || s.contains(':');
    for cmp in [">=", "<=", ">", "<"] {
        if let Some(a) = v.strip_prefix(cmp) {
            return ok(a).then(|| Op::Number {
                cmp: cmp.into(),
                a: a.into(),
                b: String::new(),
            });
        }
    }
    let (a, b) = v.split_once('-')?;
    (ok(a) && ok(b)).then(|| Op::Number {
        cmp: "-".into(),
        a: a.into(),
        b: b.into(),
    })
}

/// A group as one rule: `(genre:=a | genre:=b)` any of a field's terms,
/// `-( … )` none of them, `(tag1:=a tag1:=b)` all of them.
fn group_rule(negated: bool, words: &[String]) -> Option<Rule> {
    let ors = words.iter().filter(|w| *w == "|" || *w == "OR").count();
    let terms: Vec<&String> = words.iter().filter(|w| *w != "|" && *w != "OR").collect();
    let first = terms.first()?;
    let field = field_of(first);
    let plain = |t: &&String| {
        !t.starts_with('-')
            && !t.starts_with('(')
            && t.as_str() != ")"
            && field_of(t) == field
            && word_rule(t).is_some_and(|r| r.op == Op::AnyOf)
    };
    if field.is_empty() || !terms.iter().all(plain) {
        return None;
    }
    let op = match (ors, negated) {
        (n, false) if n + 1 == terms.len() => Op::AnyOf,
        (n, true) if n + 1 == terms.len() => Op::NoneOf,
        (0, false) => Op::AllOf,
        _ => return None,
    };
    Some(Rule {
        field,
        op,
        terms: terms.into_iter().cloned().collect(),
    })
}

impl Rules {
    /// Reads a search as rules; what they can't show goes in `rest`.
    pub fn parse(text: &str) -> Rules {
        let alts = alternatives(text);
        // `in:parent (a | b)`: the scope always holds, any of the rest.
        if let [units] = alts.as_slice() {
            let (scope, others): (Vec<&Unit>, Vec<&Unit>) = units
                .iter()
                .partition(|u| matches!(u, Unit::Word(w) if is_scope(w)));
            if let (
                [_, ..],
                [Unit::Group {
                    negated: false,
                    words,
                }],
            ) = (scope.as_slice(), others.as_slice())
            {
                let inner = Rules::parse(&words.join(" "));
                if inner.any {
                    let mut rules: Vec<Rule> =
                        scope.iter().filter_map(|u| word_rule(&u.text())).collect();
                    rules.extend(inner.rules);
                    return Rules {
                        any: true,
                        rules,
                        rest: inner.rest,
                    };
                }
            }
        }
        let any = alts.len() > 1;
        if any && alts.iter().any(|a| a.len() > 1) {
            // `a b | c`: rules can't say that; keep it as text.
            return Rules {
                any: false,
                rules: Vec::new(),
                rest: text.trim().to_string(),
            };
        }
        let mut rules: Vec<Rule> = Vec::new();
        let mut rest = Vec::new();
        for unit in alts.into_iter().flatten() {
            let rule = match &unit {
                Unit::Word(w) => word_rule(w),
                Unit::Group { negated, words } => group_rule(*negated, words),
            };
            let Some(rule) = rule else {
                rest.push(unit.text());
                continue;
            };
            // `tag1:=a tag1:=b` (all needed) is one rule of all of them;
            // another rule on a field already there stays as text.
            let single = rule.op == Op::AnyOf && rule.terms.len() == 1;
            match rules.iter_mut().find(|r| r.field == rule.field) {
                Some(r)
                    if !any
                        && single
                        && (r.op == Op::AllOf || r.op == Op::AnyOf && r.terms.len() == 1) =>
                {
                    r.op = Op::AllOf;
                    r.terms.extend(rule.terms);
                }
                Some(_) => rest.push(unit.text()),
                None => rules.push(rule),
            }
        }
        Rules {
            any: any && rest.is_empty(),
            rules,
            rest: rest.join(" "),
        }
    }

    /// The search the rules stand for. With any of them enough, the scope
    /// still always holds: `in:parent (a | b)`.
    pub fn text(&self) -> String {
        let scoped = |r: &&Rule| r.field == "in" || r.field == "stage";
        if self.any && self.rules.iter().any(|r| scoped(&r)) {
            let scope: Vec<String> = self
                .rules
                .iter()
                .filter(scoped)
                .filter_map(|r| r.text(false))
                .collect();
            let rest = Rules {
                any: true,
                rules: self.rules.iter().filter(|r| !scoped(r)).cloned().collect(),
                rest: self.rest.clone(),
            }
            .text();
            if rest.is_empty() {
                return scope.join(" ");
            }
            let rest = if rest.contains(" | ") && !rest.starts_with('(') {
                format!("({rest})")
            } else {
                rest
            };
            return format!("{} {rest}", scope.join(" "));
        }
        let mut parts: Vec<String> = self.rules.iter().filter_map(|r| r.text(self.any)).collect();
        let joiner = if self.any { " | " } else { " " };
        let rest = self.rest.trim();
        if !rest.is_empty() {
            if self.any && !parts.is_empty() {
                return format!("({}) {rest}", parts.join(joiner));
            }
            parts.push(rest.to_string());
        }
        parts.join(joiner)
    }
}

impl Rule {
    /// The rule as search text; None when it asks nothing.
    pub fn text(&self, among_any: bool) -> Option<String> {
        let t = &self.terms;
        Some(match &self.op {
            _ if t.is_empty() && matches!(self.op, Op::AnyOf | Op::NoneOf | Op::AllOf) => {
                return None
            }
            Op::AnyOf if t.len() == 1 => t[0].clone(),
            Op::AnyOf => format!("({})", t.join(" | ")),
            Op::NoneOf if t.len() == 1 => format!("-{}", t[0]),
            Op::NoneOf => format!("-({})", t.join(" | ")),
            Op::AllOf if t.len() == 1 => t[0].clone(),
            Op::AllOf if among_any => format!("({})", t.join(" ")),
            Op::AllOf => t.join(" "),
            Op::Number { cmp, a, b } => match (cmp.as_str(), a.trim(), b.trim()) {
                ("-", "", "") => return None,
                ("-", a, "") => format!("{}:>={a}", self.field),
                ("-", "", b) => format!("{}:<={b}", self.field),
                ("-", a, b) => format!("{}:{a}-{b}", self.field),
                (_, "", _) => return None,
                ("=", a, _) => format!("{}:{a}", self.field),
                (cmp, a, _) => format!("{}:{cmp}{a}", self.field),
            },
            Op::InLast(d) => format!("{}:<{d}d", self.field),
            Op::NotInLast(d) => format!("{}:>{d}d", self.field),
            Op::FollowDeck => "~deck".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scope_holds_with_any_rule() {
        let r = Rules::parse("in:parent (genre:house | bpm:120-124)");
        assert!(r.any);
        assert_eq!(r.rules.len(), 3);
        assert_eq!(r.rules[0].field, "in");
        assert!(r.rest.is_empty());
        assert_eq!(r.text(), "in:parent (genre:house | bpm:120-124)");
    }

    fn round(text: &str) -> Rules {
        let r = Rules::parse(text);
        assert_eq!(r.text(), text, "{text} comes back the same");
        r
    }

    #[test]
    fn picks_ranges_and_dates() {
        let r = round("(genre:=\"Deep House\" | genre:=Techno) bpm:124-128 rating:>=4 added:<30d");
        assert!(!r.any);
        assert_eq!(r.rest, "");
        assert_eq!(r.rules[0].field, "genre");
        assert_eq!(r.rules[0].op, Op::AnyOf);
        assert_eq!(r.rules[0].terms, ["genre:=\"Deep House\"", "genre:=Techno"]);
        assert_eq!(
            r.rules[1].op,
            Op::Number {
                cmp: "-".into(),
                a: "124".into(),
                b: "128".into()
            }
        );
        assert_eq!(r.rules[3].op, Op::InLast(30));
        round("-(crate:=Yoga | crate:=Warmup) lastplayed:>60d ~deck");
        let r = round("tag1:=dark tag1:=driving");
        assert_eq!(r.rules[0].op, Op::AllOf);
        assert_eq!(r.rules.len(), 1);
        let r = round("-genre:=Trance in:parent rating:4");
        assert_eq!(r.rules[0].op, Op::NoneOf);
        assert_eq!(r.rules[1].field, "in");
        assert_eq!(r.rules[2].op, Op::AnyOf, "a plain rating is a pick");
    }

    #[test]
    fn match_any_and_what_stays_text() {
        let r = round("genre:=House | bpm:>120 | (crate:=A | crate:=B)");
        assert!(r.any);
        assert_eq!(r.rules.len(), 3);
        // Words and mixed groups stay as text.
        let r = round("genre:=House daft punk");
        assert_eq!(r.rest, "daft punk");
        let r = Rules::parse("genre:=House bpm:>120 | artist:x");
        assert!(r.rules.is_empty());
        assert_eq!(r.text(), "genre:=House bpm:>120 | artist:x");
        let r = round("(genre:=House | artist:x)");
        assert_eq!(r.rest, "(genre:=House | artist:x)");
        // A second rule on the same field stays as text, not lost.
        let r = round("bpm:>100 bpm:<130");
        assert_eq!(r.rules.len(), 1);
        assert_eq!(r.rest, "bpm:<130");
        assert_eq!(Rules::parse("").text(), "");
    }

    #[test]
    fn rules_write_their_search() {
        let mut r = Rules::default();
        r.rules.push(Rule {
            field: "bpm".into(),
            op: Op::Number {
                cmp: "-".into(),
                a: "90".into(),
                b: String::new(),
            },
            terms: Vec::new(),
        });
        r.rules.push(Rule {
            field: "genre".into(),
            op: Op::AnyOf,
            terms: Vec::new(),
        });
        assert_eq!(r.text(), "bpm:>=90", "an empty pick asks nothing");
        r.any = true;
        r.rest = "x y".into();
        assert_eq!(r.text(), "(bpm:>=90) x y");
    }
}
