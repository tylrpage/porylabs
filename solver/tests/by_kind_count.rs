//! The by-kind count (ADR 0009, "How a session checks itself"): every place the solver's rules
//! ask what kind a card is, against the list in `by_kind_reads.md` beside this file.
//!
//! A place is a file under `src/solver/`, the function the read sits in, and the read; the list
//! holds how many reads of it the function makes. More reads than listed fails (a new by-kind
//! read: justify it in the list, or judge the card by what its effect does), and so do fewer
//! (the list only shrinks: take the entry out or lower its count). Tests and card files are not
//! counted, nor the engine and the card DSL: a card's kind is theirs to read.
//!
//! `BY_KIND=print` prints every place found: its file and function, then the list's read line.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The reads that ask what kind a card is: the card data's kind and Trainer subtype, and the
/// card file's effect variants that carry nothing but the kind (or whose script is ignored).
const READS: [&str; 15] = [
    "Kind::Pokemon",
    "Kind::Energy",
    "Kind::Trainer",
    "Kind::Blank",
    "is_tool",
    "is_stadium",
    "is_supporter",
    "is_basic_pokemon",
    ".trainer",
    "CardEffect::Tool",
    "CardEffect::Stadium",
    "CardEffect::Item(_)",
    "CardEffect::Supporter(_)",
    "CardEffect::Energy(_)",
    "CardEffect::Pokemon(_)",
];

/// (file, function, read) → how many times.
type Places = BTreeMap<(String, String, String), u32>;

fn rules_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("solver")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            // The solver's own unit tests.
            if path.file_name().is_some_and(|n| n == "tests") {
                continue;
            }
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs")
            && path.file_name().is_some_and(|n| n != "tests.rs")
        {
            out.push(path);
        }
    }
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// A `fn` item's name, when the line starts one.
fn fn_name(code: &str) -> Option<&str> {
    let at = code.find("fn ")?;
    let before = &code[..at];
    let item = before
        .split_whitespace()
        .all(|w| matches!(w, "pub" | "const" | "async" | "unsafe" | "extern") || w.starts_with("pub("));
    if !item {
        return None;
    }
    let rest = &code[at + 3..];
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

fn ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether the pattern at `at` is the read itself, not part of a longer name (`ChoiceKind::`,
/// `trainers`).
fn read_at(code: &str, pattern: &str, at: usize) -> bool {
    let before = code[..at].chars().next_back();
    let after = code[at + pattern.len()..].chars().next();
    (pattern.starts_with('.') || before.is_none_or(|c| !ident(c))) && after.is_none_or(|c| !ident(c))
}

fn scan() -> Places {
    let root = rules_dir();
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    let mut places = Places::new();
    for path in files {
        let rel = path
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let text = std::fs::read_to_string(&path).unwrap();
        let mut fns: Vec<(usize, String)> = Vec::new();
        let mut test_mod: Option<usize> = None;
        for line in text.lines() {
            let code = line.split("//").next().unwrap();
            let trimmed = code.trim();
            if trimmed.is_empty() {
                continue;
            }
            let at = indent(line);
            if let Some(start) = test_mod {
                if trimmed == "}" && at == start {
                    test_mod = None;
                }
                continue;
            }
            if trimmed.starts_with("mod tests") && trimmed.ends_with('{') {
                test_mod = Some(at);
                continue;
            }
            if trimmed == "}" {
                fns.retain(|(i, _)| *i < at);
                continue;
            }
            if let Some(name) = fn_name(trimmed) {
                fns.retain(|(i, _)| *i < at);
                fns.push((at, name.to_string()));
            }
            let function = fns.last().map_or("(top level)".to_string(), |(_, n)| n.clone());
            for pattern in READS {
                let count = code
                    .match_indices(pattern)
                    .filter(|(i, _)| read_at(code, pattern, *i))
                    .count();
                if count > 0 {
                    *places
                        .entry((rel.clone(), function.clone(), pattern.to_string()))
                        .or_default() += count as u32;
                }
            }
        }
    }
    places
}

const GROUPS: [&str; 2] = ["A limit of the game", "Needs the owner's judgment"];

/// A `<summary>` line's label and counts: `<summary><b>group</b> (P places, R reads)</summary>`,
/// `<summary><code>file.rs</code> (P places, R reads)</summary>`, or
/// `<summary><code>function</code> (R reads)</summary>`. The label loses its tags; the counts
/// are (places, reads), places `None` when the line gives none.
fn summary(line: &str, n: usize) -> (String, Option<u32>, u32) {
    let inner = line
        .strip_prefix("<summary>")
        .and_then(|l| l.strip_suffix("</summary>"))
        .unwrap();
    fn malformed<T>(n: usize) -> T {
        panic!("by_kind_reads.md:{n}: a summary is `label (P places, R reads)` or `label (R reads)`")
    }
    let open = inner.rfind(" (").unwrap_or_else(|| malformed(n));
    let label = inner[..open]
        .replace("<b>", "")
        .replace("</b>", "")
        .replace("<code>", "")
        .replace("</code>", "");
    let counts = inner[open + 2..]
        .strip_suffix(')')
        .unwrap_or_else(|| malformed(n));
    let number = |part: &str, word: &str| -> u32 {
        let (count, unit) = part.trim().split_once(' ').unwrap_or_else(|| malformed(n));
        if unit != word && unit != format!("{word}s") {
            return malformed(n);
        }
        count.parse().unwrap_or_else(|_| malformed(n))
    };
    match counts.split_once(',') {
        Some((places, reads)) => (label, Some(number(places, "place")), number(reads, "read")),
        None => (label, None, number(counts, "read")),
    }
}

/// An open `<details>` section: its line, label, and the counts its summary gives and its reads
/// add to.
struct Section {
    line: usize,
    label: String,
    said: Option<(Option<u32>, u32)>,
    places: u32,
    reads: u32,
}

/// The list: a tree of `<details>` sections, group → file → function, each folded, with a
/// `<summary>` giving its label and counts. A function's reads are its list items,
/// `` - `read` (count): reason ``. Each summary's counts must be what its reads add to.
fn listed() -> Places {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("by_kind_reads.md");
    let text = std::fs::read_to_string(&path).unwrap();
    let mut open: Vec<Section> = Vec::new();
    let mut places = Places::new();
    for (i, line) in text.lines().enumerate() {
        let n = i + 1;
        let line = line.trim_end();
        if line == "<details>" {
            assert!(
                open.len() < 3,
                "by_kind_reads.md:{n}: the tree is group → file → function, no deeper"
            );
            open.push(Section {
                line: n,
                label: String::new(),
                said: None,
                places: 0,
                reads: 0,
            });
            continue;
        }
        if line.starts_with("<summary>") {
            let depth = open.len();
            let section = open
                .last_mut()
                .unwrap_or_else(|| panic!("by_kind_reads.md:{n}: a summary outside a section"));
            assert!(section.said.is_none(), "by_kind_reads.md:{n}: a second summary");
            let (label, p, r) = summary(line, n);
            match depth {
                1 => assert!(
                    GROUPS.contains(&label.as_str()),
                    "by_kind_reads.md:{n}: unknown group {label:?}"
                ),
                3 => assert!(
                    p.is_none(),
                    "by_kind_reads.md:{n}: a function's summary gives its reads only"
                ),
                _ => assert!(
                    p.is_some(),
                    "by_kind_reads.md:{n}: a group's or file's summary gives places and reads"
                ),
            }
            section.label = label;
            section.said = Some((p, r));
            continue;
        }
        if line == "</details>" {
            let section = open
                .pop()
                .unwrap_or_else(|| panic!("by_kind_reads.md:{n}: a `</details>` with none open"));
            let (p, r) = section
                .said
                .unwrap_or_else(|| panic!("by_kind_reads.md:{}: a section with no summary", section.line));
            assert!(
                r == section.reads && p.is_none_or(|p| p == section.places),
                "by_kind_reads.md:{}: {}'s summary says {}{r} read(s); its reads add to {} place(s), {} read(s)",
                section.line,
                section.label,
                p.map_or(String::new(), |p| format!("{p} place(s), ")),
                section.places,
                section.reads
            );
            if let Some(parent) = open.last_mut() {
                parent.places += section.places;
                parent.reads += section.reads;
            }
            continue;
        }
        let Some(item) = line.strip_prefix("- `") else {
            continue;
        };
        assert!(
            open.len() == 3 && open.iter().all(|s| s.said.is_some()),
            "by_kind_reads.md:{n}: a read outside a function's section"
        );
        let bad = || panic!("by_kind_reads.md:{n}: a read is `` - `read` (count): reason ``");
        let (read, rest) = item.split_once("` (").unwrap_or_else(bad);
        let (count, reason) = rest.split_once("): ").unwrap_or_else(bad);
        assert!(!reason.trim().is_empty(), "by_kind_reads.md:{n}: no reason");
        let count: u32 = count
            .parse()
            .unwrap_or_else(|_| panic!("by_kind_reads.md:{n}: count {count:?}"));
        let key = (open[1].label.clone(), open[2].label.clone(), read.to_string());
        assert!(
            places.insert(key, count).is_none(),
            "by_kind_reads.md:{n}: listed twice"
        );
        let function = open.last_mut().unwrap();
        function.places += 1;
        function.reads += count;
    }
    assert!(open.is_empty(), "by_kind_reads.md: a `<details>` left open");
    places
}

#[test]
fn every_by_kind_read_is_listed() {
    let found = scan();
    if std::env::var("BY_KIND").as_deref() == Ok("print") {
        for ((file, function, read), n) in &found {
            println!("{file}, fn {function}: - `{read}` ({n}): ");
        }
    }
    let listed = listed();
    let mut wrong = Vec::new();
    for (key, &n) in &found {
        let (file, function, read) = key;
        let want = listed.get(key).copied().unwrap_or(0);
        if n > want {
            wrong.push(format!(
                "{file}, fn {function}: {n} `{read}` read(s), the list holds {want}. Judge the card by what \
                 its effect does on this board, or justify the read in tests/by_kind_reads.md."
            ));
        }
    }
    for (key, &want) in &listed {
        let (file, function, read) = key;
        let n = found.get(key).copied().unwrap_or(0);
        if n < want {
            wrong.push(format!(
                "{file}, fn {function}: the list holds {want} `{read}` read(s), the code makes {n}. The list only \
                 shrinks: lower the count or take the entry out of tests/by_kind_reads.md."
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "the by-kind count (ADR 0009):\n{}",
        wrong.join("\n")
    );
}
