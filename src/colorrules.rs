//! Colour rules: a file-name colour chosen by the first rule whose query matches, using the same
//! query language as the search box (`ext:log`, `size:>1gb`, `date:<7d`, `kind:image`...).
//! Rules that would have to open files (`content:`, `inside:`) are ignored here for speed.
use crate::fsx::Entry;
use crate::query::Query;
use eframe::egui::Color32;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;

pub const MAX_RULES: usize = 30;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Rule {
    pub query: String,
    /// colour index 1..=7 (the same palette as colour tags)
    pub color: u8,
}

struct Active {
    sig: Vec<Rule>,
    now: i64,
    last_refresh: i64,
    rules: Vec<(Query, [u8; 3])>,
}

thread_local! {
    static ACTIVE: RefCell<Active> = const { RefCell::new(Active { sig: Vec::new(), now: 0, last_refresh: 0, rules: Vec::new() }) };
}

/// Cheap enough to call every frame: re-parses only when the rules changed and refreshes the
/// reference time once a minute (so "modified in the last 7 days" stays right while the app runs).
pub fn sync(rules: &[Rule]) {
    ACTIVE.with(|a| {
        let mut a = a.borrow_mut();
        let now = crate::query::now_secs();
        if a.sig != rules {
            a.sig = rules.to_vec();
            a.rules = rules
                .iter()
                .take(MAX_RULES)
                .filter(|r| (1..=7).contains(&r.color) && !r.query.trim().is_empty() && r.query.len() <= 200)
                .map(|r| (Query::parse(&r.query), crate::tags::rgb(r.color)))
                .filter(|(q, _)| q.has_filters() && q.content.is_none() && q.inside.is_none() && q.meta.is_empty())
                .collect();
            a.last_refresh = now;
            a.now = now;
        } else if now - a.last_refresh >= 60 {
            a.last_refresh = now;
            a.now = now;
        }
    });
}

/// Colour for this entry, if a rule matches.
pub fn pick(e: &Entry) -> Option<Color32> {
    ACTIVE.with(|a| {
        let a = a.borrow();
        a.rules.iter().find(|(q, _)| q.matches(e, a.now)).map(|(_, c)| Color32::from_rgb(c[0], c[1], c[2]))
    })
}

/// Starting points the user can add with one click.
pub fn examples() -> Vec<Rule> {
    vec![
        Rule { query: "date:7d kind:file".into(), color: 4 },
        Rule { query: "size:>1gb".into(), color: 1 },
        Rule { query: "ext:log ext:tmp ext:bak".into(), color: 2 },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, size: u64, age_days: i64, is_dir: bool) -> Entry {
        let mut e = crate::fsx::make_entry(std::path::PathBuf::from(name), name.to_string(), None, is_dir);
        e.size = size;
        e.modified = Some(crate::query::now_secs() - age_days * 86400);
        e
    }

    #[test]
    fn first_matching_rule_wins() {
        sync(&[
            Rule { query: "size:>1gb".into(), color: 1 },
            Rule { query: "ext:log".into(), color: 2 },
            Rule { query: "bogus-without-filter".into(), color: 3 },
            Rule { query: "content:secret".into(), color: 4 },
            Rule { query: "ext:txt".into(), color: 9 },
            Rule { query: "kind:image".into(), color: 5 },
        ]);
        let red = Color32::from_rgb(255, 69, 58);
        assert_eq!(pick(&entry("big.log", 2 << 30, 1, false)), Some(red));
        assert_eq!(pick(&entry("a.log", 10, 1, false)), Some(Color32::from_rgb(255, 159, 10)));
        assert!(pick(&entry("notes.txt", 10, 1, false)).is_none(), "invalid colour index, unfiltered text and content rules are ignored");
        assert!(pick(&entry("plain.dat", 10, 1, false)).is_none());
        sync(&[]);
        assert!(pick(&entry("a.log", 10, 1, false)).is_none());
    }

    #[test]
    fn age_rule() {
        sync(&[Rule { query: "date:7d".into(), color: 4 }]);
        assert!(pick(&entry("new.bin", 1, 2, false)).is_some());
        assert!(pick(&entry("old.bin", 1, 30, false)).is_none());
        sync(&[]);
    }
}
