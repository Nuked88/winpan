//! Translations. English is the source language: every user-visible string is written
//! in English in the code and wrapped in `tr!`, which looks it up in the catalog of the
//! current language. To add a language: add a file like `it.rs` and a `Lang` variant.

mod it;

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    It,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::It];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::It => "it",
        }
    }

    /// The language's own name, as shown in the language menu.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::It => "Italiano",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        let c = code.trim().to_lowercase();
        Lang::ALL.into_iter().find(|l| c.starts_with(l.code()))
    }

    fn catalog(self) -> Option<&'static HashMap<&'static str, &'static str>> {
        static IT: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
        match self {
            Lang::En => None,
            Lang::It => Some(IT.get_or_init(|| it::CATALOG.iter().copied().collect())),
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

pub fn current() -> Lang {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Lang::It,
        _ => Lang::En,
    }
}

/// `t` in a given language instead of the current one.
pub fn t_in(lang: Lang, key: &'static str) -> &'static str {
    match lang.catalog().and_then(|c| c.get(key)) {
        Some(v) => v,
        None => key.split('|').next().unwrap_or(key),
    }
}

/// Uses the decimal separator of the current language ("1.5" stays "1.5" in English,
/// becomes "1,5" in Italian).
pub fn decimals(s: String) -> String {
    match current() {
        Lang::En => s,
        Lang::It => s.replace('.', ","),
    }
}

/// Language of the desktop session (`WINPAN_LANG`, then the usual locale variables).
/// Anything without a translation falls back to English.
pub fn detect() -> Lang {
    for var in ["WINPAN_LANG", "LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
        if let Ok(v) = std::env::var(var)
            && !v.is_empty()
        {
            // LANGUAGE may hold a list ("it:en"); C/POSIX mean "no preference".
            let first = v.split(':').next().unwrap_or("");
            if first == "C" || first.starts_with("C.") || first == "POSIX" {
                continue;
            }
            return Lang::from_code(first).unwrap_or(Lang::En);
        }
    }
    Lang::En
}

/// Translates an English string. A `|context` suffix tells apart identical English
/// strings that translate differently; it is never shown.
pub fn t(s: &str) -> &str {
    if let Some(cat) = current().catalog()
        && let Some(tr) = cat.get(s)
    {
        return tr;
    }
    s.split('|').next().unwrap_or(s)
}

/// Translates a template and fills its `{}` placeholders in order.
pub fn tf(template: &str, args: &[&dyn Display]) -> String {
    let tpl = t(template);
    let mut out = String::with_capacity(tpl.len() + 16);
    let mut args = args.iter();
    let mut rest = tpl;
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        if let Some(a) = args.next() {
            out.push_str(&a.to_string());
        }
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

/// `tr!("Text")` translates; `tr!("{} devices", n)` also fills the placeholders.
#[macro_export]
macro_rules! tr {
    ($s:literal) => {
        $crate::i18n::t($s)
    };
    ($s:literal, $($arg:expr),+ $(,)?) => {
        $crate::i18n::tf($s, &[$(&$arg as &dyn std::fmt::Display),+])
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_italian_entry_keeps_its_placeholders() {
        for (en, it) in it::CATALOG {
            assert_eq!(en.matches("{}").count(), it.matches("{}").count(), "{en}");
        }
    }

    /// The English text of every `tr!("…")` in the sources.
    fn source_keys() -> Vec<String> {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let mut files = vec![];
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );
        let mut keys = vec![];
        for f in files
            .iter()
            .filter(|f| !f.to_string_lossy().contains("i18n"))
        {
            let src = std::fs::read_to_string(f).unwrap();
            for (i, _) in src.match_indices("tr!(") {
                // Not the end of another macro name, like include_str!(.
                if src[..i]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
                {
                    continue;
                }
                let rest = src[i + 4..].trim_start();
                let Some(body) = rest.strip_prefix('"') else {
                    continue;
                };
                let mut key = String::new();
                let mut chars = body.chars();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('n') => key.push('\n'),
                            Some('t') => key.push('\t'),
                            Some('\n') => {
                                // Line continuation: skip the next line's indentation.
                                let r = chars.as_str().trim_start();
                                chars = r.chars();
                            }
                            Some(o) => key.push(o),
                            None => {}
                        },
                        c => key.push(c),
                    }
                }
                keys.push(key);
            }
        }
        keys
    }

    #[test]
    fn every_text_has_an_italian_translation() {
        let it = Lang::It.catalog().unwrap();
        let keys = source_keys();
        assert!(keys.len() > 300, "the scan found too few texts");
        let missing: Vec<&String> = keys
            .iter()
            .filter(|k| !it.contains_key(k.as_str()))
            .collect();
        assert!(
            missing.is_empty(),
            "missing Italian translations: {missing:#?}"
        );
    }

    #[test]
    fn context_suffix_is_hidden_in_english() {
        assert_eq!(t("failed|plural"), "failed");
        assert_eq!(tf("{} of {}", &[&1, &2]), "1 of 2");
    }
}
