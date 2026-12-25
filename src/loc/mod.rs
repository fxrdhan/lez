// SPDX-FileCopyrightText: 2024 Christina Sørensen
// SPDX-License-Identifier: EUPL-1.2
//
// SPDX-FileCopyrightText: 2023-2024 Christina Sørensen, eza contributors
// SPDX-License-Identifier: MIT
//! Lines-of-code counting.
//!
//! This is lez’s own, dependency-free source-code counter. Given a file’s
//! name we work out which programming language it’s written in (from its
//! extension, or its whole name for files like `Makefile`), and then we walk
//! its contents a line at a time, classifying each physical line as one of:
//!
//! - **code** — a line that contains at least one character of actual source,
//! - **comment** — a line that is entirely comment (line- or block-style),
//! - **blank** — a line that is empty or only whitespace.
//!
//! The counter is deliberately *comment-aware* rather than a naïve line
//! count: it understands each language’s line- and block-comment syntax and
//! skips over string literals so that a `//` inside `"https://…"` is not
//! mistaken for a comment. Its known limitations are that block comments are
//! treated as non-nesting and that only single-line string literals are
//! tracked; both are rare enough in practice not to skew a project’s totals.

use std::collections::BTreeMap;
use std::io;
use std::ops::AddAssign;
use std::path::{Path, PathBuf};

use phf::{Map, phf_map};
use rayon::prelude::*;

/// Predicate hook passed by callers to filter files and directories while
/// walking roots for line counting, keeping `loc` independent of `fs`.
pub trait PathFilter {
    fn is_ignored_path(&self, path: &Path, name: &str) -> bool;
    fn is_ignored_dir(&self, _path: &Path) -> bool {
        false
    }
    /// Whether a file that is not a directory is one the caller lists, as
    /// under `--include-glob`. Directories are not asked: they are walked
    /// for what they hold.
    fn is_included_file(&self, _path: &Path, _name: &str) -> bool {
        true
    }
    fn only_dirs(&self) -> bool;
    fn no_symlinks(&self) -> bool;
    fn has_since_filter(&self) -> bool;
    fn matches_since_metadata(&self, metadata: &std::fs::Metadata) -> bool;
}

/// What the `--loc` columns and `--code` summary should display: raw line
/// counts, each language’s share as a percentage, or both side by side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CodeContent {
    Lines,
    Percent,
    #[default]
    Both,
}

/// A programming language lez knows how to count, along with the comment
/// syntax needed to tell code from commentary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language {
    /// The human-readable name shown in the summary and language column.
    pub name: &'static str,

    /// Representative file name and optional extension for icon rendering.
    pub rep_file: (&'static str, Option<&'static str>),

    /// Tokens that begin a comment lasting to the end of the line.
    pub line_comments: &'static [&'static str],

    /// `(open, close)` delimiter pairs for block comments.
    pub block_comments: &'static [(&'static str, &'static str)],
}

/// The tally of lines within a single file, or an aggregate across many.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct LocCounts {
    /// Total physical lines. Always equals `code + comments + blanks`.
    pub lines: usize,

    /// Lines containing at least one character of source code.
    pub code: usize,

    /// Lines that are entirely comment.
    pub comments: usize,

    /// Empty or whitespace-only lines.
    pub blanks: usize,
}

impl AddAssign for LocCounts {
    fn add_assign(&mut self, rhs: Self) {
        self.lines += rhs.lines;
        self.code += rhs.code;
        self.comments += rhs.comments;
        self.blanks += rhs.blanks;
    }
}

impl LocCounts {
    /// Count the lines of the given `source`, using `lang`’s comment rules.
    ///
    /// # Examples
    ///
    /// ```
    /// use lez::loc::{language_for, LocCounts};
    ///
    /// let rust = language_for("main.rs", Some("rs")).unwrap();
    /// let code = "fn main() {\n    // comment\n    println!(\"hi\");\n}\n";
    /// let counts = LocCounts::from_source(code, rust);
    /// assert_eq!(counts.lines, 4);
    /// assert_eq!(counts.code, 3);
    /// assert_eq!(counts.comments, 1);
    /// ```
    #[must_use]
    pub fn from_source(source: &str, lang: &Language) -> Self {
        if std::ptr::eq(lang, &MARKDOWN) {
            let breakdown = count_markdown_source(source);
            let mut total = Self::default();
            for (_, counts) in breakdown {
                total += counts;
            }
            return total;
        }

        let mut counts = Self::default();
        // The block comment a line ends inside, threaded across lines so
        // multi-line block comments work.
        let mut block = BlockComment::default();
        let mut quote: Option<char> = None;
        let mut heredocs = Heredocs::default();

        for line in source.lines() {
            counts.lines += 1;
            if heredocs.take_line(line, lang) {
                counts.code += 1;
                continue;
            }
            let (has_code, has_comment) =
                classify_line(line, lang, &mut block, &mut quote, &mut heredocs);
            if has_code {
                counts.code += 1;
            } else if has_comment {
                counts.comments += 1;
            } else {
                counts.blanks += 1;
            }
        }

        counts
    }

    /// Read `path` and count its lines. Returns `Ok(None)` for files that
    /// aren’t valid UTF-8 (i.e. binaries), which we simply don’t count.
    pub fn from_path(path: &Path, lang: &Language) -> io::Result<Option<Self>> {
        match std::fs::read_to_string(path) {
            Ok(source) => Ok(Some(Self::from_source(&source, lang))),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => Ok(None),
            Err(e) => Err(e),
        }
    }
}

/// The block comment a line ended inside, if any, carried to the next.
#[derive(Debug, Default, Clone, Copy)]
struct BlockComment {
    /// The opening and closing delimiters, while inside a comment.
    delimiters: Option<(&'static str, &'static str)>,

    /// How many comments opened inside this one are still open, in a
    /// language whose block comments nest.
    depth: usize,
}

/// Languages whose block comments nest, so that `/* a /* b */ c */` is one
/// comment. In the others the first closing delimiter ends it.
fn block_comments_nest(lang: &Language) -> bool {
    [
        &RUST, &SWIFT, &KOTLIN, &SCALA, &DART, &ODIN, &HASKELL, &ELM, &OCAML, &FSHARP, &JULIA,
        &LISP, &SCHEME,
    ]
    .iter()
    .any(|nesting| std::ptr::eq(*nesting, lang))
}

#[inline(always)]
fn is_candidate_comment_or_quote(b: u8) -> bool {
    matches!(
        b,
        b'/' | b'#' | b'-' | b'%' | b';' | b'"' | b'\'' | b'`' | b'=' | b'<' | b'{' | b'(' | b'!'
    )
}

/// Classify a single physical line, updating `block` with any block-comment
/// state and `quote` with any multiline template-literal state that carries over
/// to the next line. Returns `(has_code, has_comment)`.
fn classify_line(
    line: &str,
    lang: &Language,
    block: &mut BlockComment,
    quote: &mut Option<char>,
    heredocs: &mut Heredocs,
) -> (bool, bool) {
    let mut has_code = false;
    let mut has_comment = false;
    let mut rest = line;

    'scan: loop {
        // Inside a block comment: everything up to the closing delimiter is
        // comment. If it never closes on this line, the block continues.
        // Where comments nest, an opening delimiter on the way needs a
        // closing one of its own first.
        if let Some((open, close)) = block.delimiters {
            has_comment = true;
            let next_close = rest.find(close);
            let next_open = if block_comments_nest(lang) {
                rest.find(open)
                    .filter(|&pos| next_close.is_none_or(|end| pos < end))
            } else {
                None
            };
            match (next_open, next_close) {
                (Some(pos), _) => {
                    block.depth += 1;
                    rest = &rest[pos + open.len()..];
                    continue;
                }
                (None, Some(pos)) => {
                    rest = &rest[pos + close.len()..];
                    if block.depth == 0 {
                        block.delimiters = None;
                    } else {
                        block.depth -= 1;
                    }
                    continue;
                }
                (None, None) => break,
            }
        }

        // Inside a multiline template literal / string: everything up to
        // the closing quote is code.
        if let Some(q) = *quote {
            has_code = true;
            let mut chars = rest.char_indices();
            let mut found = None;
            while let Some((i, c)) = chars.next() {
                if c == '\\' {
                    chars.next();
                } else if c == q {
                    found = Some(i + c.len_utf8());
                    break;
                }
            }
            if let Some(end) = found {
                *quote = None;
                rest = &rest[end..];
                continue 'scan;
            } else {
                break 'scan;
            }
        }

        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }

        let first_byte = rest.as_bytes()[0];
        if !is_candidate_comment_or_quote(first_byte) {
            has_code = true;
            let advance = rest
                .bytes()
                .take_while(|&b| !is_candidate_comment_or_quote(b) && !b.is_ascii_whitespace())
                .count()
                .max(1);
            rest = &rest[advance..];
            continue 'scan;
        }

        // A block comment opener starts a (possibly multi-line) comment.
        // Evaluated before line comments so longer openers that share a prefix
        // with line comments (e.g. Lua `--[[` vs `--`) match correctly.
        if let Some(&(open, close)) = lang
            .block_comments
            .iter()
            .find(|(open, _)| rest.starts_with(open))
        {
            has_comment = true;
            *block = BlockComment {
                delimiters: Some((open, close)),
                depth: 0,
            };
            rest = &rest[open.len()..];
            continue 'scan;
        }

        // A line comment swallows the remainder of the line.
        if lang.line_comments.iter().any(|lc| rest.starts_with(lc)) {
            has_comment = true;
            break;
        }

        // Anything else is code. Consume one unit, skipping over string
        // literals so their contents can’t be mistaken for comments.
        has_code = true;
        let Some(c) = rest.chars().next() else {
            break;
        };
        if std::ptr::eq(lang, &RUST) && c == '\'' {
            let rem = &rest[c.len_utf8()..];
            if let Some(after_slash) = rem.strip_prefix('\\') {
                if let Some(pos) = after_slash.find('\'') {
                    rest = &after_slash[pos + 1..];
                } else {
                    rest = rem;
                }
            } else if rem.as_bytes().get(1) == Some(&b'\'') {
                rest = &rem[2..];
            } else if let Some(first) = rem.chars().next()
                && (first.is_alphabetic() || first == '_')
            {
                let advance = rem
                    .chars()
                    .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
                    .map(char::len_utf8)
                    .sum::<usize>();
                rest = &rem[advance..];
            } else {
                rest = rem;
            }
        } else if c == '<'
            && let Some(style) = heredoc_style(lang)
        {
            if let Some((doc, len)) = heredoc_opener(rest, style) {
                // The document's lines start on the next one; the rest of
                // this line is read as usual.
                heredocs.pending.push_back(doc);
                rest = &rest[len..];
            } else {
                // A run of `<` that opens nothing goes whole: the `<<` at
                // the end of a `<<<` here-string is not an opener.
                let run = rest.bytes().take_while(|&b| b == b'<').count();
                rest = &rest[run..];
            }
        } else if c == '"' || c == '\'' || c == '`' {
            let (after, closed) = consume_string(&rest[c.len_utf8()..], c);
            if !closed && (c == '`' || c == '"') {
                *quote = Some(c);
            }
            rest = after;
        } else {
            rest = &rest[c.len_utf8()..];
        }
    }

    (has_code, has_comment)
}

/// How a language writes here-documents: text that runs from the line after
/// `<<WORD` to a line holding WORD, however much of it looks like a comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeredocStyle {
    /// `<<WORD`, `<< WORD`, `<<'WORD'`, `<<"WORD"`, `<<\WORD`; `<<-` lets the
    /// closing line start with tabs. `<<<` is a here-string.
    Shell,
    /// `<<WORD`, `<<~WORD`, `<<-WORD`, quoted or not, with nothing between
    /// `<<` and the word; `~` and `-` let the closing line be indented.
    Ruby,
    /// `<<WORD`, `<<"WORD"`, `<<'WORD'`, `<< "WORD"`; `<<~` lets the closing
    /// line be indented.
    Perl,
    /// `<<<WORD`, `<<<"WORD"`, `<<<'WORD'`; the closing line may be indented
    /// and go on after the word, as in `WORD;`.
    Php,
}

fn heredoc_style(lang: &Language) -> Option<HeredocStyle> {
    [
        (&SHELL, HeredocStyle::Shell),
        (&RUBY, HeredocStyle::Ruby),
        (&PERL, HeredocStyle::Perl),
        (&PHP, HeredocStyle::Php),
    ]
    .into_iter()
    .find(|(language, _)| std::ptr::eq(*language, lang))
    .map(|(_, style)| style)
}

/// A here-document whose closing line has not come yet.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Heredoc {
    terminator: String,
    /// The closing line may be indented.
    indented: bool,
}

/// The here-documents opened and not yet closed, in the order their bodies
/// come: a line may open several, one after another.
#[derive(Debug, Default, Clone)]
struct Heredocs {
    pending: std::collections::VecDeque<Heredoc>,
}

impl Heredocs {
    /// Counts `line` as a line of the open here-document, if there is one,
    /// closing it on its terminator. A document's lines are text, so they
    /// are code, the closing one included.
    fn take_line(&mut self, line: &str, lang: &Language) -> bool {
        let Some(doc) = self.pending.front() else {
            return false;
        };
        let Some(style) = heredoc_style(lang) else {
            return false;
        };
        let line = line.strip_suffix('\r').unwrap_or(line);
        let closes = match style {
            HeredocStyle::Shell if doc.indented => line.trim_start_matches('\t') == doc.terminator,
            HeredocStyle::Php => line
                .trim_start()
                .strip_prefix(&*doc.terminator)
                .is_some_and(|after| !after.starts_with(|c: char| c.is_alphanumeric() || c == '_')),
            _ if doc.indented => line.trim_start() == doc.terminator,
            _ => line == doc.terminator,
        };
        if closes {
            self.pending.pop_front();
        }
        true
    }
}

/// The here-document `s` opens, if it starts with an opener in `style`, and
/// how many bytes the opener takes.
fn heredoc_opener(s: &str, style: HeredocStyle) -> Option<(Heredoc, usize)> {
    let is_word_start = |c: char| c.is_ascii_alphabetic() || c == '_';
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    // A word, quoted by one of `quotes` or bare, at the start of `s`, and the
    // bytes it takes.
    let word = |s: &str, quotes: &[char]| -> Option<(String, usize)> {
        let first = s.chars().next()?;
        if quotes.contains(&first) {
            let end = s[1..].find(first)?;
            let word = &s[1..=end];
            (!word.is_empty()).then(|| (word.to_owned(), end + 2))
        } else if is_word_start(first) {
            let len = s.find(|c: char| !is_word(c)).unwrap_or(s.len());
            Some((s[..len].to_owned(), len))
        } else {
            None
        }
    };

    let (body, indented, spaced, quotes): (&str, bool, bool, &[char]) = match style {
        HeredocStyle::Php => (s.strip_prefix("<<<")?, true, true, &['"', '\'']),
        HeredocStyle::Shell => {
            let rest = s.strip_prefix("<<").filter(|rest| !rest.starts_with('<'))?;
            match rest.strip_prefix('-') {
                Some(rest) => (rest, true, true, &['"', '\'']),
                None => (rest, false, true, &['"', '\'']),
            }
        }
        HeredocStyle::Ruby => {
            let rest = s.strip_prefix("<<")?;
            match rest.strip_prefix(['~', '-']) {
                Some(rest) => (rest, true, false, &['"', '\'', '`']),
                None => (rest, false, false, &['"', '\'', '`']),
            }
        }
        HeredocStyle::Perl => {
            let rest = s.strip_prefix("<<").filter(|rest| !rest.starts_with('<'))?;
            match rest.strip_prefix('~') {
                Some(rest) => (rest, true, false, &['"', '\'']),
                None => (rest, false, false, &['"', '\'']),
            }
        }
    };
    let opener_len = s.len() - body.len();
    // Shell and PHP allow blanks before the word; Perl allows them before a
    // quoted one only.
    let trimmed = body.trim_start_matches([' ', '\t']);
    let gap = body.len() - trimmed.len();
    let quoted_only = gap > 0 && style == HeredocStyle::Perl;
    if gap > 0 && !spaced && !quoted_only {
        return None;
    }
    let (terminator, len) = match trimmed.strip_prefix('\\') {
        Some(rest) if style == HeredocStyle::Shell => word(rest, &[]).map(|(w, l)| (w, l + 1))?,
        _ => word(trimmed, quotes)?,
    };
    if quoted_only && !trimmed.starts_with(quotes) {
        return None;
    }
    Some((
        Heredoc {
            terminator,
            indented,
        },
        opener_len + gap + len,
    ))
}

/// Consume a string literal body, returning the slice after the closing
/// `quote` and whether the quote was closed on this line. Backslash escapes
/// are honoured; an unterminated string consumes the rest of the line.
fn consume_string(s: &str, quote: char) -> (&str, bool) {
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        if c == '\\' {
            chars.next();
        } else if c == quote {
            return (&s[i + c.len_utf8()..], true);
        }
    }
    ("", false)
}

/// Work out the language of a file from its whole name (for files like
/// `Makefile`) or, failing that, its already-lowercased extension.
///
/// # Examples
///
/// ```
/// use lez::loc::language_for;
///
/// let rust = language_for("main.rs", Some("rs")).unwrap();
/// assert_eq!(rust.name, "Rust");
///
/// let makefile = language_for("Makefile", None).unwrap();
/// assert_eq!(makefile.name, "Makefile");
///
/// assert!(language_for("unknown.xyz", Some("xyz")).is_none());
/// ```
#[must_use]
pub fn language_for(name: &str, ext: Option<&str>) -> Option<&'static Language> {
    if let Some(lang) = BY_FILENAME.get(name) {
        return Some(lang);
    }
    let lower = name.to_ascii_lowercase();
    if let Some(lang) = BY_FILENAME.get(lower.as_str()) {
        return Some(lang);
    }
    if lower.starts_with("dockerfile.") || lower.starts_with("containerfile.") {
        return Some(&DOCKER);
    }
    ext.and_then(|e| BY_EXTENSION.get(e)).copied()
}

/// The aggregate line counts for a single language across many files.
#[derive(Debug, Clone)]
pub struct LangStat {
    pub language: &'static Language,
    pub files: usize,
    pub counts: LocCounts,

    /// The name and lowercase extension of one counted file, giving the
    /// summary view a representative file to pick the language’s icon from.
    pub rep_file: (String, Option<String>),

    /// Sub-language breakdown for documents containing embedded code blocks.
    pub embedded: BTreeMap<&'static str, LangStat>,
}

/// The result of counting a whole tree: a per-language breakdown, ordered by
/// language name for stable output.
#[derive(Debug, Default, Clone)]
pub struct Report {
    languages: BTreeMap<&'static str, LangStat>,
    total_physical_files: usize,
}

impl Report {
    fn add_native(&mut self, language: &'static Language, counts: LocCounts, path: &Path) {
        let stat = self.languages.entry(language.name).or_insert_with(|| {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .map(str::to_ascii_lowercase);
            LangStat {
                language,
                files: 0,
                counts: LocCounts::default(),
                rep_file: (name, ext),
                embedded: BTreeMap::new(),
            }
        });
        stat.files += 1;
        stat.counts += counts;
    }

    fn add_markdown(&mut self, breakdown: &[(&'static Language, LocCounts)], path: &Path) {
        let mut total_counts = LocCounts::default();
        for (_, c) in breakdown {
            total_counts += *c;
        }

        let md_stat = self.languages.entry(MARKDOWN.name).or_insert_with(|| {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .map(str::to_ascii_lowercase);
            LangStat {
                language: &MARKDOWN,
                files: 0,
                counts: LocCounts::default(),
                rep_file: (name, ext),
                embedded: BTreeMap::new(),
            }
        });
        md_stat.files += 1;
        md_stat.counts += total_counts;

        for (lang, counts) in breakdown {
            if counts.lines == 0 {
                continue;
            }
            if std::ptr::eq(*lang, &MARKDOWN) {
                let prose = md_stat
                    .embedded
                    .entry("Text / Markup")
                    .or_insert_with(|| LangStat {
                        language: &MARKDOWN,
                        files: 0,
                        counts: LocCounts::default(),
                        rep_file: ("README.md".to_string(), Some("md".to_string())),
                        embedded: BTreeMap::new(),
                    });
                prose.files += 1;
                prose.counts += *counts;
            } else {
                let sub = md_stat
                    .embedded
                    .entry(lang.name)
                    .or_insert_with(|| LangStat {
                        language: lang,
                        files: 0,
                        counts: LocCounts::default(),
                        rep_file: (
                            lang.rep_file.0.to_string(),
                            lang.rep_file.1.map(String::from),
                        ),
                        embedded: BTreeMap::new(),
                    });
                sub.files += 1;
                sub.counts += *counts;
            }
        }
    }

    /// The per-language rows, ordered by language name.
    pub fn languages(&self) -> impl Iterator<Item = &LangStat> {
        self.languages.values()
    }

    /// The grand total across every language.
    #[must_use]
    pub fn total(&self) -> LocCounts {
        let mut total = LocCounts::default();
        for stat in self.languages.values() {
            total += stat.counts;
        }
        total
    }

    /// The total number of counted physical files.
    #[must_use]
    pub fn total_files(&self) -> usize {
        if self.total_physical_files > 0 {
            self.total_physical_files
        } else {
            self.languages.values().map(|s| s.files).sum()
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.languages.is_empty()
    }
}

fn language_for_path(path: &Path) -> Option<&'static Language> {
    let name = path.file_name().and_then(|s| s.to_str())?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase);
    language_for(name, ext.as_deref())
}

fn count_jobs(jobs: Vec<(PathBuf, &'static Language)>) -> Report {
    enum CountResult<'a> {
        Native(&'static Language, LocCounts, &'a PathBuf),
        Markdown(Vec<(&'static Language, LocCounts)>, &'a PathBuf),
    }

    let counted: Vec<CountResult> = jobs
        .par_iter()
        .filter_map(|(path, lang)| {
            if std::ptr::eq(*lang, &MARKDOWN) {
                match std::fs::read_to_string(path) {
                    Ok(source) => {
                        let breakdown = count_markdown_source(&source);
                        Some(CountResult::Markdown(breakdown, path))
                    }
                    Err(_) => None,
                }
            } else {
                LocCounts::from_path(path, lang)
                    .ok()
                    .flatten()
                    .map(|counts| CountResult::Native(lang, counts, path))
            }
        })
        .collect();

    let mut report = Report {
        languages: BTreeMap::new(),
        total_physical_files: counted.len(),
    };
    for res in counted {
        match res {
            CountResult::Native(lang, counts, path) => {
                report.add_native(lang, counts, path);
            }
            CountResult::Markdown(breakdown, path) => {
                report.add_markdown(&breakdown, path);
            }
        }
    }
    report
}

/// Recursively count every recognised source file under `roots`, using
/// `is_ignored` to skip files (e.g. those matched by `.gitignore`). Hidden
/// entries and symbolic links are always skipped, so `.git` and friends never
/// get walked. Counting itself is parallelised across a thread pool.
pub fn count_tree<F>(roots: &[PathBuf], is_ignored: &F, show_hidden: bool) -> Report
where
    F: Fn(&Path) -> bool,
{
    let mut jobs: Vec<(PathBuf, &'static Language)> = Vec::new();
    for root in roots {
        collect_jobs(root, is_ignored, show_hidden, None, false, &mut jobs);
    }
    count_jobs(jobs)
}

/// Returns whether `meta` carries macOS `SF_DATALESS` (kept local to `loc`
/// so `loc` and `fs` stay independent per ADR-0001).
#[cfg(target_os = "macos")]
fn is_dataless_meta(meta: &std::fs::Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;
    const SF_DATALESS: u32 = 0x4000_0000;
    meta.st_flags() & SF_DATALESS != 0
}

#[cfg(not(target_os = "macos"))]
fn is_dataless_meta(_meta: &std::fs::Metadata) -> bool {
    false
}

/// Immutable policy for one recursive LOC collection pass.
struct CollectCtx<'a, F> {
    is_ignored: &'a F,
    show_hidden: bool,
    filter: Option<&'a dyn PathFilter>,
    deref_links: bool,
}

impl<F: Fn(&Path) -> bool> CollectCtx<'_, F> {
    fn collect_entry(
        &self,
        path: &Path,
        canon_dir: Option<&Path>,
        file_type: std::fs::FileType,
        is_root: bool,
        jobs: &mut Vec<(PathBuf, &'static Language)>,
    ) {
        if let Some(f) = self.filter {
            let name_str = path
                .file_name()
                .map(|n| n.to_string_lossy())
                .unwrap_or_default();
            if f.is_ignored_path(path, &name_str) {
                return;
            }
            if f.only_dirs() && !file_type.is_dir() {
                return;
            }
            if !file_type.is_dir() && !f.is_included_file(path, &name_str) {
                return;
            }
        }

        if file_type.is_symlink() {
            if self.deref_links
                && self.filter.is_none_or(|f| !f.no_symlinks())
                && let Ok(meta) = std::fs::metadata(path)
                && meta.is_file()
                && !is_dataless_meta(&meta)
            {
                if let Some(f) = self.filter
                    && f.has_since_filter()
                    && !f.matches_since_metadata(&meta)
                {
                    return;
                }
                // A followed link is in the language of what it leads to, as in
                // the long view; its own name counts only when the target's
                // says nothing.
                if let Some(lang) = std::fs::canonicalize(path)
                    .ok()
                    .as_deref()
                    .and_then(language_for_path)
                    .or_else(|| language_for_path(path))
                {
                    jobs.push((path.to_path_buf(), lang));
                }
            }
            return;
        }

        if file_type.is_file() {
            let needs_since = self.filter.is_some_and(PathFilter::has_since_filter);
            #[cfg(target_os = "macos")]
            let needs_meta = true;
            #[cfg(not(target_os = "macos"))]
            let needs_meta = needs_since;
            if needs_meta {
                let Ok(meta) = std::fs::metadata(path) else {
                    return;
                };
                if is_dataless_meta(&meta) {
                    return;
                }
                if needs_since
                    && let Some(f) = self.filter
                    && !f.matches_since_metadata(&meta)
                {
                    return;
                }
            }
            if let Some(lang) = language_for_path(path) {
                jobs.push((path.to_path_buf(), lang));
            }
            return;
        }

        if file_type.is_dir() {
            #[cfg(target_os = "macos")]
            if !is_root && std::fs::symlink_metadata(path).is_ok_and(|m| is_dataless_meta(&m)) {
                return;
            }
            #[cfg(not(target_os = "macos"))]
            let _ = is_root;
            let Ok(entries) = std::fs::read_dir(path) else {
                return;
            };
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_bytes = name.as_encoded_bytes();

                // A repository's own directory is never source, and it holds
                // thousands of files, so it stays out even when hidden entries
                // are wanted.
                if name_bytes == b".git" {
                    continue;
                }

                // Hidden entries are skipped unless the listing asked for them.
                // Whoever passed `--all` wants the dot-prefixed source counted
                // too — and for `--loc` percentages it is not optional: the
                // denominator has to cover the same files as the numerator, or a
                // hidden file reports more than 100% of the tree.
                if !self.show_hidden && name_bytes.first() == Some(&b'.') {
                    continue;
                }

                let child = entry.path();
                // Resolve symlinks in parent directories once at directory
                // entry while keeping the leaf entry's own name (matching
                // `git::reorient`), without extra per-entry `canonicalize`
                // syscalls.
                let child_canon = canon_dir.map(|dir| dir.join(&name));
                if (self.is_ignored)(child_canon.as_deref().unwrap_or(&child)) {
                    continue;
                }

                let name_str = name.to_string_lossy();
                if let Some(f) = self.filter
                    && f.is_ignored_path(&child, &name_str)
                {
                    continue;
                }

                let Ok(child_ft) = entry.file_type() else {
                    continue;
                };

                if child_ft.is_dir() && self.filter.is_some_and(|f| f.is_ignored_dir(&child)) {
                    continue;
                }

                // `DirEntry::file_type` does not follow symlinks, so when
                // `child_ft.is_dir()` is true, `child_canon` is already the
                // subdirectory's canonical path.
                self.collect_entry(&child, child_canon.as_deref(), child_ft, false, jobs);
            }
        }
    }
}

/// Walk one path, gathering `(file, language)` jobs for every recognised
/// source file beneath it.
fn collect_jobs<F>(
    path: &Path,
    is_ignored: &F,
    show_hidden: bool,
    filter: Option<&dyn PathFilter>,
    deref_links: bool,
    jobs: &mut Vec<(PathBuf, &'static Language)>,
) where
    F: Fn(&Path) -> bool,
{
    let Ok(meta) = std::fs::metadata(path) else {
        return;
    };
    if meta.is_file() && is_dataless_meta(&meta) {
        return;
    }
    if is_ignored(path) {
        return;
    }
    let ctx = CollectCtx {
        is_ignored,
        show_hidden,
        filter,
        deref_links,
    };
    ctx.collect_entry(path, None, meta.file_type(), true, jobs);
}

/// Count the given `roots`, respecting a repository’s `.gitignore` if the
/// `git` feature is enabled and the roots live inside one. This is the entry
/// point used by both the `--loc` percentage columns and the `--code` summary.
#[must_use]
pub fn count_roots(roots: &[PathBuf], show_hidden: bool) -> Report {
    count_roots_filtered(roots, show_hidden, None, false, false)
}

/// Count the given `roots`, respecting filter options (`--ignore-glob`, `--since`)
/// and repository `.gitignore` (unless `no_git` is specified).
#[must_use]
pub fn count_roots_filtered(
    roots: &[PathBuf],
    show_hidden: bool,
    filter: Option<&dyn PathFilter>,
    no_git: bool,
    deref_links: bool,
) -> Report {
    #[cfg(not(feature = "git"))]
    let _ = no_git;
    let mut jobs: Vec<(PathBuf, &'static Language)> = Vec::new();
    let never_ignored = |_: &Path| false;

    for root in roots {
        let Ok(sym_meta) = std::fs::symlink_metadata(root) else {
            continue;
        };
        let sym_ft = sym_meta.file_type();
        let is_link = sym_ft.is_symlink();
        let Ok(meta) = (if is_link {
            std::fs::metadata(root)
        } else {
            Ok(sym_meta)
        }) else {
            continue;
        };
        // Explicit non-directory arguments are always listed even under
        // `--git-ignore`, so count them directly without discovering a Git
        // repository or opening its index for each argument.
        if !meta.is_dir() {
            if meta.is_file() && is_dataless_meta(&meta) {
                continue;
            }
            if is_link {
                // Respect `--no-symlinks` on explicit file symlinks too, and
                // classify them via `collect_entry`'s symlink branch so target
                // language lookup matches `file_loc`.
                if filter.is_some_and(|f| f.no_symlinks()) {
                    continue;
                }
                let ctx = CollectCtx {
                    is_ignored: &never_ignored,
                    show_hidden,
                    filter,
                    deref_links: true,
                };
                ctx.collect_entry(root, None, sym_ft, true, &mut jobs);
            } else {
                let ctx = CollectCtx {
                    is_ignored: &never_ignored,
                    show_hidden,
                    filter,
                    deref_links,
                };
                ctx.collect_entry(root, None, meta.file_type(), true, &mut jobs);
            }
            continue;
        }
        #[cfg(feature = "git")]
        if !no_git
            && let Ok(dir_canon) = std::fs::canonicalize(root)
            && let Ok(repo) = git2::Repository::discover(&dir_canon)
            && let Some(canon_wd) = repo.workdir().and_then(|w| std::fs::canonicalize(w).ok())
        {
            let index_cell: std::cell::OnceCell<Option<git2::Index>> = std::cell::OnceCell::new();
            let is_ignored = |p: &Path| {
                let Ok(rel) = p.strip_prefix(&canon_wd) else {
                    return false;
                };
                let Some((clean, mut dir_prefix)) = normalize_repo_rel(rel) else {
                    return false;
                };
                if !repo.is_path_ignored(&clean).unwrap_or(false) {
                    return false;
                }
                let index = index_cell.get_or_init(|| repo.index().ok());
                if let Some(index) = index.as_ref()
                    && is_tracked_in_index(index, &clean, &mut dir_prefix)
                {
                    return false;
                }
                true
            };
            // An explicitly listed gitignored directory (or `.` when invoked
            // from inside one) has its contents listed by `--git-ignore`, so
            // walk it without re-applying `.gitignore` rules.
            if is_ignored(&dir_canon) {
                let ctx = CollectCtx {
                    is_ignored: &never_ignored,
                    show_hidden,
                    filter,
                    deref_links,
                };
                ctx.collect_entry(root, Some(&dir_canon), meta.file_type(), true, &mut jobs);
            } else {
                let ctx = CollectCtx {
                    is_ignored: &is_ignored,
                    show_hidden,
                    filter,
                    deref_links,
                };
                ctx.collect_entry(root, Some(&dir_canon), meta.file_type(), true, &mut jobs);
            }
            continue;
        }
        let ctx = CollectCtx {
            is_ignored: &never_ignored,
            show_hidden,
            filter,
            deref_links,
        };
        ctx.collect_entry(root, None, meta.file_type(), true, &mut jobs);
    }
    let mut seen = std::collections::HashSet::new();
    jobs.retain(|(path, _)| {
        let is_symlink = path
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_symlink());
        let key = if deref_links && is_symlink {
            let parent_canon = path
                .parent()
                .and_then(|p| std::fs::canonicalize(p).ok())
                .unwrap_or_else(|| PathBuf::from("."));
            let file_name = path.file_name().unwrap_or_default();
            (true, parent_canon.join(file_name))
        } else {
            let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
            (false, canon)
        };
        seen.insert(key)
    });
    count_jobs(jobs)
}

#[cfg(feature = "git")]
fn normalize_repo_rel(rel: &Path) -> Option<(PathBuf, Vec<u8>)> {
    let mut clean = PathBuf::new();
    let mut prefix = Vec::new();
    for component in rel.components() {
        match component {
            std::path::Component::Normal(part) => {
                let bytes = part.as_encoded_bytes();
                if bytes.contains(&0) {
                    return None;
                }
                #[cfg(windows)]
                part.to_str()?;
                clean.push(part);
                if !prefix.is_empty() {
                    prefix.push(b'/');
                }
                prefix.extend_from_slice(bytes);
            }
            std::path::Component::CurDir => {}
            _ => return None,
        }
    }
    (!prefix.is_empty()).then_some((clean, prefix))
}

#[cfg(feature = "git")]
fn is_tracked_in_index(index: &git2::Index, clean: &Path, dir_prefix: &mut Vec<u8>) -> bool {
    if index.get_path(clean, 0).is_some() || index.conflict_get(clean).is_ok() {
        return true;
    }
    dir_prefix.push(b'/');
    index.find_prefix(&*dir_prefix).is_ok()
}

// Comment-syntax building blocks, shared between the many languages that use
// the same conventions.
const C_LINE: &[&str] = &["//"];
const C_BLOCK: &[(&str, &str)] = &[("/*", "*/")];
const HASH_LINE: &[&str] = &["#"];
/// Perl's documentation: any command paragraph opens a block of it, which
/// runs to `=cut`.
const POD: &[(&str, &str)] = &[
    ("=pod", "=cut"),
    ("=head1", "=cut"),
    ("=head2", "=cut"),
    ("=head3", "=cut"),
    ("=head4", "=cut"),
    ("=head5", "=cut"),
    ("=head6", "=cut"),
    ("=over", "=cut"),
    ("=item", "=cut"),
    ("=back", "=cut"),
    ("=begin", "=cut"),
    ("=end", "=cut"),
    ("=for", "=cut"),
    ("=encoding", "=cut"),
];
const NO_BLOCK: &[(&str, &str)] = &[];

macro_rules! languages {
    ($( $konst:ident = ($name:literal, $rep_name:literal, $rep_ext:expr, $line:expr, $block:expr); )*) => {
        $(
            static $konst: Language = Language {
                name: $name,
                rep_file: ($rep_name, $rep_ext),
                line_comments: $line,
                block_comments: $block,
            };
        )*
    };
}

languages! {
    RUST       = ("Rust",             "main.rs",      Some("rs"),      C_LINE,               &[("/*", "*/")]);
    C          = ("C",                "main.c",       Some("c"),       C_LINE,               C_BLOCK);
    CPP        = ("C++",              "main.cpp",     Some("cpp"),     C_LINE,               C_BLOCK);
    CSHARP     = ("C#",               "main.cs",      Some("cs"),      C_LINE,               C_BLOCK);
    JAVA       = ("Java",             "Main.java",    Some("java"),    C_LINE,               C_BLOCK);
    KOTLIN     = ("Kotlin",           "Main.kt",      Some("kt"),      C_LINE,               C_BLOCK);
    SCALA      = ("Scala",            "Main.scala",   Some("scala"),   C_LINE,               C_BLOCK);
    SWIFT      = ("Swift",            "Main.swift",   Some("swift"),   C_LINE,               C_BLOCK);
    GO         = ("Go",               "main.go",      Some("go"),      C_LINE,               C_BLOCK);
    JAVASCRIPT = ("JavaScript",       "main.js",      Some("js"),      C_LINE,               C_BLOCK);
    TYPESCRIPT = ("TypeScript",       "main.ts",      Some("ts"),      C_LINE,               C_BLOCK);
    JSX        = ("JSX",              "main.jsx",     Some("jsx"),     C_LINE,               C_BLOCK);
    TSX        = ("TSX",              "main.tsx",     Some("tsx"),     C_LINE,               C_BLOCK);
    DART       = ("Dart",             "main.dart",    Some("dart"),    C_LINE,               C_BLOCK);
    ZIG        = ("Zig",              "main.zig",     Some("zig"),     C_LINE,               NO_BLOCK);
    OBJC       = ("Objective-C",      "main.m",       Some("m"),       C_LINE,               C_BLOCK);
    PHP        = ("PHP",              "main.php",     Some("php"),     &["//", "#"],         C_BLOCK);
    CSS        = ("CSS",              "main.css",     Some("css"),     NO_LINE,              C_BLOCK);
    SCSS       = ("SCSS",             "main.scss",    Some("scss"),    C_LINE,               C_BLOCK);
    GLSL       = ("GLSL",             "main.glsl",    Some("glsl"),    C_LINE,               C_BLOCK);
    PYTHON     = ("Python",           "main.py",      Some("py"),      HASH_LINE,            &[("\"\"\"", "\"\"\""), ("'''", "'''")]);
    RUBY       = ("Ruby",             "main.rb",      Some("rb"),      HASH_LINE,            &[("=begin", "=end")]);
    PERL       = ("Perl",             "main.pl",      Some("pl"),      HASH_LINE,            POD);
    SHELL      = ("Shell",            "main.sh",      Some("sh"),      HASH_LINE,            NO_BLOCK);
    FISH       = ("Fish",             "main.fish",    Some("fish"),    HASH_LINE,            NO_BLOCK);
    POWERSHELL = ("PowerShell",       "main.ps1",     Some("ps1"),     HASH_LINE,            &[("<#", "#>")]);
    LUA        = ("Lua",              "main.lua",     Some("lua"),     &["--"],              &[("--[[", "]]")]);
    HASKELL    = ("Haskell",          "main.hs",      Some("hs"),      &["--"],              &[("{-", "-}")]);
    ELM        = ("Elm",              "main.elm",     Some("elm"),     &["--"],              &[("{-", "-}")]);
    SQL        = ("SQL",              "main.sql",     Some("sql"),     &["--"],              C_BLOCK);
    NIX        = ("Nix",              "default.nix",  Some("nix"),     HASH_LINE,            C_BLOCK);
    TOML       = ("TOML",             "main.toml",    Some("toml"),    HASH_LINE,            NO_BLOCK);
    YAML       = ("YAML",             "main.yaml",    Some("yaml"),    HASH_LINE,            NO_BLOCK);
    JSON       = ("JSON",             "main.json",    Some("json"),    NO_LINE,              NO_BLOCK);
    MARKDOWN   = ("Markdown",         "README.md",    Some("md"),      NO_LINE,              &[("<!--", "-->")]);
    HTML       = ("HTML",             "index.html",   Some("html"),    NO_LINE,              &[("<!--", "-->")]);
    XML        = ("XML",              "main.xml",     Some("xml"),     NO_LINE,              &[("<!--", "-->")]);
    ELIXIR     = ("Elixir",           "main.ex",      Some("ex"),      HASH_LINE,            NO_BLOCK);
    ERLANG     = ("Erlang",           "main.erl",     Some("erl"),     &["%"],               NO_BLOCK);
    CLOJURE    = ("Clojure",          "main.clj",     Some("clj"),     &[";"],               NO_BLOCK);
    LISP       = ("Lisp",             "main.lisp",    Some("lisp"),    &[";"],               &[("#|", "|#")]);
    SCHEME     = ("Scheme",           "main.scm",     Some("scm"),     &[";"],               &[("#|", "|#")]);
    OCAML      = ("OCaml",            "main.ml",      Some("ml"),      NO_LINE,              &[("(*", "*)")]);
    FSHARP     = ("F#",               "main.fs",      Some("fs"),      C_LINE,               &[("(*", "*)")]);
    VIM        = ("Vim script",       "main.vim",     Some("vim"),     &["\""],              NO_BLOCK);
    MAKE       = ("Makefile",         "Makefile",     None,            HASH_LINE,            NO_BLOCK);
    DOCKER     = ("Dockerfile",       "Dockerfile",   None,            HASH_LINE,            NO_BLOCK);
    TEX        = ("TeX",              "main.tex",     Some("tex"),     &["%"],               NO_BLOCK);
    R          = ("R",                "main.r",       Some("r"),       HASH_LINE,            NO_BLOCK);
    JULIA      = ("Julia",            "main.jl",      Some("jl"),      HASH_LINE,            &[("#=", "=#")]);
    ASSEMBLY   = ("Assembly",         "main.s",       Some("s"),       &[";"],               NO_BLOCK);
    PROTOBUF   = ("Protocol Buffers", "main.proto",   Some("proto"),   C_LINE,               C_BLOCK);
    ODIN       = ("Odin",             "main.odin",    Some("odin"),    C_LINE,               C_BLOCK);
    JANET      = ("Janet",            "main.janet",   Some("janet"),   HASH_LINE,            NO_BLOCK);
    ADA        = ("Ada",              "main.adb",     Some("adb"),     &["--"],              NO_BLOCK);
}

const NO_LINE: &[&str] = &[];

/// Look-up from an exact file name to its language.
static BY_FILENAME: Map<&'static str, &'static Language> = phf_map! {
    "Makefile"       => &MAKE,
    "makefile"       => &MAKE,
    "GNUmakefile"    => &MAKE,
    "gnumakefile"    => &MAKE,
    "Dockerfile"     => &DOCKER,
    "dockerfile"     => &DOCKER,
    "Containerfile"  => &DOCKER,
    "containerfile"  => &DOCKER,
    "Rakefile"       => &RUBY,
    "rakefile"       => &RUBY,
    "Gemfile"        => &RUBY,
    "gemfile"        => &RUBY,
    "CMakeLists.txt" => &MAKE,
    "cmakelists.txt" => &MAKE,
};

/// Look-up from a (lowercase) extension to its language.
static BY_EXTENSION: Map<&'static str, &'static Language> = phf_map! {
    "rs"    => &RUST,
    "c"     => &C,
    "h"     => &C,
    "cc"    => &CPP,
    "cpp"   => &CPP,
    "cxx"   => &CPP,
    "hpp"   => &CPP,
    "hh"    => &CPP,
    "cs"    => &CSHARP,
    "java"  => &JAVA,
    "kt"    => &KOTLIN,
    "kts"   => &KOTLIN,
    "scala" => &SCALA,
    "sc"    => &SCALA,
    "swift" => &SWIFT,
    "go"    => &GO,
    "js"    => &JAVASCRIPT,
    "mjs"   => &JAVASCRIPT,
    "cjs"   => &JAVASCRIPT,
    "ts"    => &TYPESCRIPT,
    "jsx"   => &JSX,
    "tsx"   => &TSX,
    "dart"  => &DART,
    "zig"   => &ZIG,
    "m"     => &OBJC,
    "mm"    => &OBJC,
    "php"   => &PHP,
    "css"   => &CSS,
    "scss"  => &SCSS,
    "sass"  => &SCSS,
    "glsl"  => &GLSL,
    "vert"  => &GLSL,
    "frag"  => &GLSL,
    "py"    => &PYTHON,
    "pyw"   => &PYTHON,
    "rb"    => &RUBY,
    "pl"    => &PERL,
    "pm"    => &PERL,
    "sh"    => &SHELL,
    "bash"  => &SHELL,
    "zsh"   => &SHELL,
    "ksh"   => &SHELL,
    "fish"  => &FISH,
    "ps1"   => &POWERSHELL,
    "psm1"  => &POWERSHELL,
    "lua"   => &LUA,
    "hs"    => &HASKELL,
    "elm"   => &ELM,
    "sql"   => &SQL,
    "nix"   => &NIX,
    "toml"  => &TOML,
    "yaml"  => &YAML,
    "yml"   => &YAML,
    "json"  => &JSON,
    "md"    => &MARKDOWN,
    "markdown" => &MARKDOWN,
    "html"  => &HTML,
    "htm"   => &HTML,
    "xml"   => &XML,
    "ex"    => &ELIXIR,
    "exs"   => &ELIXIR,
    "erl"   => &ERLANG,
    "hrl"   => &ERLANG,
    "clj"   => &CLOJURE,
    "cljs"  => &CLOJURE,
    "lisp"  => &LISP,
    "el"    => &LISP,
    "scm"   => &SCHEME,
    "ml"    => &OCAML,
    "mli"   => &OCAML,
    "fs"    => &FSHARP,
    "fsx"   => &FSHARP,
    "vim"   => &VIM,
    "tex"   => &TEX,
    "r"     => &R,
    "jl"    => &JULIA,
    "s"     => &ASSEMBLY,
    "asm"   => &ASSEMBLY,
    "proto" => &PROTOBUF,
    "odin"  => &ODIN,
    "janet" => &JANET,
    "jdn"   => &JANET,
    "adb"   => &ADA,
    "ads"   => &ADA,
    "ada"   => &ADA,
    "gpr"   => &ADA,
};

/// Aliases and full language identifiers commonly used in Markdown fenced code blocks.
static FENCE_ALIASES: Map<&'static str, &'static Language> = phf_map! {
    "rust"        => &RUST,
    "python"      => &PYTHON,
    "python3"     => &PYTHON,
    "py3"         => &PYTHON,
    "javascript"  => &JAVASCRIPT,
    "node"        => &JAVASCRIPT,
    "typescript"  => &TYPESCRIPT,
    "golang"      => &GO,
    "c++"         => &CPP,
    "cplusplus"   => &CPP,
    "c#"          => &CSHARP,
    "csharp"      => &CSHARP,
    "shell"       => &SHELL,
    "bash"        => &SHELL,
    "zsh"         => &SHELL,
    "powershell"  => &POWERSHELL,
    "pwsh"        => &POWERSHELL,
    "ruby"        => &RUBY,
    "perl"        => &PERL,
    "jsonc"       => &JSON,
    "svg"         => &XML,
    "markdown"    => &MARKDOWN,
    "mdx"         => &MARKDOWN,
    "mkd"         => &MARKDOWN,
    "make"        => &MAKE,
    "dockerfile"  => &DOCKER,
    "docker"      => &DOCKER,
    "containerfile" => &DOCKER,
    "haskell"     => &HASKELL,
    "elixir"      => &ELIXIR,
    "erlang"      => &ERLANG,
    "clojure"     => &CLOJURE,
    "emacs-lisp"  => &LISP,
    "scheme"      => &SCHEME,
    "ocaml"       => &OCAML,
    "fsharp"      => &FSHARP,
    "f#"          => &FSHARP,
    "vimscript"   => &VIM,
    "latex"       => &TEX,
    "julia"       => &JULIA,
    "assembly"    => &ASSEMBLY,
    "protobuf"    => &PROTOBUF,
    "swift"       => &SWIFT,
    "kotlin"      => &KOTLIN,
    "objective-c" => &OBJC,
};

/// Work out the language of a Markdown fenced code block from its tag.
#[must_use]
pub fn language_for_code_fence(tag: &str) -> Option<&'static Language> {
    let tag = tag.trim().to_ascii_lowercase();
    if tag.is_empty() {
        return None;
    }
    if let Some(lang) = FENCE_ALIASES.get(tag.as_str()) {
        return Some(lang);
    }
    if let Some(lang) = BY_EXTENSION.get(tag.as_str()) {
        return Some(lang);
    }
    BY_FILENAME.get(tag.as_str()).copied()
}

/// Extract the primary language identifier from a Markdown fence's info string.
fn extract_fence_tag(info: &str) -> &str {
    let s = info.trim();
    if let Some(inside) = s.strip_prefix('{') {
        let inside = inside.trim_end_matches('}').trim();
        let first = inside
            .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
            .next()
            .unwrap_or("")
            .trim();
        return first.strip_prefix('.').unwrap_or(first);
    }
    let first = s
        .split(|c: char| c.is_whitespace() || c == ',' || c == '{' || c == ':' || c == ';')
        .next()
        .unwrap_or("");
    let tag = first.trim();
    tag.strip_prefix('.').unwrap_or(tag)
}

struct CodeFenceState {
    fence_char: u8,
    fence_len: usize,
    lang: &'static Language,
    block_comment: BlockComment,
    quote: Option<char>,
    heredocs: Heredocs,
}

/// Count lines across Markdown prose and embedded fenced code blocks.
/// Returns a per-language breakdown.
#[must_use]
pub fn count_markdown_source(source: &str) -> Vec<(&'static Language, LocCounts)> {
    let mut counts_by_lang: Vec<(&'static Language, LocCounts)> = Vec::with_capacity(4);

    let mut active_fence: Option<CodeFenceState> = None;
    let mut md_html_block = BlockComment::default();

    let add_line = |counts: &mut Vec<(&'static Language, LocCounts)>,
                    lang: &'static Language,
                    is_code: bool,
                    is_comment: bool,
                    is_blank: bool| {
        if let Some((_, c)) = counts.iter_mut().find(|(l, _)| std::ptr::eq(*l, lang)) {
            c.lines += 1;
            if is_code {
                c.code += 1;
            } else if is_comment {
                c.comments += 1;
            } else if is_blank {
                c.blanks += 1;
            }
        } else {
            counts.push((
                lang,
                LocCounts {
                    lines: 1,
                    code: usize::from(is_code),
                    comments: usize::from(is_comment),
                    blanks: usize::from(is_blank),
                },
            ));
        }
    };

    for line in source.lines() {
        let trimmed = line.trim_start();

        if let Some(fence) = &mut active_fence {
            let bytes = trimmed.as_bytes();
            let count = bytes.iter().take_while(|&&b| b == fence.fence_char).count();
            if count >= fence.fence_len && trimmed[count..].trim().is_empty() {
                // Closing fence is Markdown syntax line
                add_line(&mut counts_by_lang, &MARKDOWN, true, false, false);
                active_fence = None;
                continue;
            }

            if fence.heredocs.take_line(line, fence.lang) {
                add_line(&mut counts_by_lang, fence.lang, true, false, false);
            } else if line.trim().is_empty() {
                add_line(&mut counts_by_lang, fence.lang, false, false, true);
            } else {
                let (has_code, has_comment) = classify_line(
                    line,
                    fence.lang,
                    &mut fence.block_comment,
                    &mut fence.quote,
                    &mut fence.heredocs,
                );
                if has_code {
                    add_line(&mut counts_by_lang, fence.lang, true, false, false);
                } else if has_comment {
                    add_line(&mut counts_by_lang, fence.lang, false, true, false);
                } else {
                    add_line(&mut counts_by_lang, fence.lang, false, false, true);
                }
            }
        } else {
            let bytes = trimmed.as_bytes();
            let backticks = bytes.iter().take_while(|&&b| b == b'`').count();
            let tildes = bytes.iter().take_while(|&&b| b == b'~').count();

            if backticks >= 3 || tildes >= 3 {
                let (fence_char, fence_len) = if backticks >= 3 {
                    (b'`', backticks)
                } else {
                    (b'~', tildes)
                };
                let info_str = &trimmed[fence_len..];
                let tag = extract_fence_tag(info_str);
                let lang = language_for_code_fence(tag).unwrap_or(&MARKDOWN);

                // Opening fence is Markdown syntax line
                add_line(&mut counts_by_lang, &MARKDOWN, true, false, false);
                active_fence = Some(CodeFenceState {
                    fence_char,
                    fence_len,
                    lang,
                    block_comment: BlockComment::default(),
                    quote: None,
                    heredocs: Heredocs::default(),
                });
            } else if line.trim().is_empty() {
                add_line(&mut counts_by_lang, &MARKDOWN, false, false, true);
            } else {
                let (has_code, has_comment) = classify_line(
                    line,
                    &MARKDOWN,
                    &mut md_html_block,
                    &mut None,
                    &mut Heredocs::default(),
                );
                if has_code {
                    add_line(&mut counts_by_lang, &MARKDOWN, true, false, false);
                } else if has_comment {
                    add_line(&mut counts_by_lang, &MARKDOWN, false, true, false);
                } else {
                    add_line(&mut counts_by_lang, &MARKDOWN, false, false, true);
                }
            }
        }
    }

    if counts_by_lang.is_empty() {
        counts_by_lang.push((&MARKDOWN, LocCounts::default()));
    }

    counts_by_lang
}

#[cfg(test)]
mod test {
    use super::*;

    fn count(source: &str, lang: &Language) -> LocCounts {
        LocCounts::from_source(source, lang)
    }

    /// `(lines, code, comments, blanks)` of `source` in `lang`.
    fn tally(source: &str, lang: &Language) -> (usize, usize, usize, usize) {
        let c = count(source, lang);
        (c.lines, c.code, c.comments, c.blanks)
    }

    /// A here-document's lines are text, a `#` at their start included, up
    /// to and including the line that closes it.
    #[test]
    fn shell_heredocs_are_text() {
        let doc = "cat <<EOF\n# text\n\nEOF\n# comment\n";
        assert_eq!(tally(doc, &SHELL), (5, 4, 1, 0));
        for opener in ["<< EOF", "<<'EOF'", "<<\"EOF\"", "<<\\EOF", "<< 'EOF'"] {
            let doc = format!("cat {opener}\n# text\nEOF\n# comment\n");
            assert_eq!(tally(&doc, &SHELL), (4, 3, 1, 0), "{opener}");
        }
        // `<<-` lets the closing line start with tabs, and only `<<-` does.
        assert_eq!(
            tally("\tcat <<-END\n\t# text\n\tEND\n# comment\n", &SHELL),
            (4, 3, 1, 0)
        );
        assert_eq!(
            tally("cat <<END\n# text\n\tEND\n# text\n", &SHELL),
            (4, 4, 0, 0)
        );
        // Two documents on one line come one after the other.
        assert_eq!(
            tally("paste <<A <<B\n# a\nA\n# b\nB\n# comment\n", &SHELL),
            (6, 5, 1, 0)
        );
        // `<<<` is a here-string, and a number after `<<` a shift.
        assert_eq!(tally("cat <<<\"x\"\n# comment\n", &SHELL), (2, 1, 1, 0));
        assert_eq!(tally("echo $((1 << 2))\n# comment\n", &SHELL), (2, 1, 1, 0));
        // An opener inside a comment or a string opens nothing.
        assert_eq!(
            tally("# cat <<EOF\necho '<<EOF'\n# comment\n", &SHELL),
            (3, 1, 2, 0)
        );
    }

    #[test]
    fn ruby_heredocs_are_text() {
        assert_eq!(
            tally("x = <<~EOS\n  # text\n  EOS\n# comment\n", &RUBY),
            (4, 3, 1, 0)
        );
        assert_eq!(
            tally("x = <<-'EOS'\n# text\n  EOS\n# comment\n", &RUBY),
            (4, 3, 1, 0)
        );
        // Without `~` or `-` the closing line is the word alone.
        assert_eq!(
            tally("x = <<EOS\n# text\n  EOS\nEOS\n# comment\n", &RUBY),
            (5, 4, 1, 0)
        );
        // `<<` with a space after it appends.
        assert_eq!(
            tally("class << self\n# comment\nend\n", &RUBY),
            (3, 2, 1, 0)
        );
    }

    #[test]
    fn perl_heredocs_are_text() {
        for opener in ["<<EOF", "<<\"EOF\"", "<<'EOF'", "<< \"EOF\""] {
            let doc = format!("print {opener};\n# text\nEOF\n# comment\n");
            assert_eq!(tally(&doc, &PERL), (4, 3, 1, 0), "{opener}");
        }
        assert_eq!(
            tally("print <<~EOT;\n  # text\n  EOT\n# comment\n", &PERL),
            (4, 3, 1, 0)
        );
        // A shift, a bare word after a space, and `<<>>` open nothing.
        for code in ["$x << 2;", "$x << EOF;", "while (<<>>) {}"] {
            let doc = format!("{code}\n# comment\n");
            assert_eq!(tally(&doc, &PERL), (2, 1, 1, 0), "{code}");
        }
    }

    #[test]
    fn php_heredocs_and_nowdocs_are_text() {
        for opener in ["<<<EOT", "<<<\"EOT\"", "<<<'EOT'"] {
            let doc = format!("<?php\n$s = {opener}\n# text\n    EOT;\n# comment\n");
            assert_eq!(tally(&doc, &PHP), (5, 4, 1, 0), "{opener}");
        }
        // The word must end where the closing line's word does.
        assert_eq!(
            tally("<?php\n$s = <<<EOT\nEOTX\n# text\nEOT\n", &PHP),
            (5, 5, 0, 0)
        );
    }

    /// A language without here-documents reads `<<` as code.
    #[test]
    fn other_languages_have_no_heredocs() {
        assert_eq!(
            tally("x = 1 <<EOF;\n// comment\nEOF\n", &RUST),
            (3, 2, 1, 0)
        );
    }

    /// Any POD command paragraph opens documentation, which runs to `=cut`;
    /// only `=pod` used to, so a module documented with `=head1` counted
    /// its documentation as code.
    #[test]
    fn perl_pod_opens_with_any_command() {
        for command in [
            "=pod",
            "=head1 NAME",
            "=head2 Usage",
            "=over 4",
            "=item foo",
            "=begin html",
            "=for comment",
            "=encoding utf8",
        ] {
            let source =
                format!("my $x = 1;\n{command}\n\nSome C<< text >> here\n=cut\nprint $x;\n");
            let c = count(&source, &PERL);
            assert_eq!(
                (c.lines, c.code, c.comments, c.blanks),
                (6, 2, 4, 0),
                "{command}"
            );
        }
    }

    #[test]
    fn empty_file_is_all_zero() {
        assert_eq!(count("", &RUST), LocCounts::default());
    }

    #[test]
    fn totals_always_add_up() {
        let c = count("fn main() {}\n\n// hi\n", &RUST);
        assert_eq!(c.lines, c.code + c.comments + c.blanks);
    }

    #[test]
    fn counts_code_comments_and_blanks() {
        let source = "fn main() {\n    // a comment\n\n    println!(\"hi\");\n}\n";
        let c = count(source, &RUST);
        assert_eq!(
            c,
            LocCounts {
                lines: 5,
                code: 3,
                comments: 1,
                blanks: 1,
            }
        );
    }

    #[test]
    fn block_comments_span_lines() {
        let source = "code();\n/* start\nstill comment\nend */\nmore();\n";
        let c = count(source, &C);
        assert_eq!(
            c,
            LocCounts {
                lines: 5,
                code: 2,
                comments: 3,
                blanks: 0,
            }
        );
    }

    /// Where block comments nest, a comment opened inside one needs its
    /// own close before the outer one can end; the line after the inner
    /// close is still comment.
    #[test]
    fn nested_block_comments_stay_comments_where_they_nest() {
        let lines = |code, comments| LocCounts {
            lines: code + comments,
            code,
            comments,
            blanks: 0,
        };
        for (lang, source, expected) in [
            (&RUST, "/* a\n/* b */\nc */\nlet x = 1;\n", lines(1, 3)),
            (&RUST, "/* a /* b */ c */\nlet x = 1;\n", lines(1, 1)),
            (&RUST, "/* a /* b */ c */ let x = 1;\n", lines(1, 0)),
            (
                &RUST,
                "/* /* /*\n*/ */\nstill */\nlet x = 1;\n",
                lines(1, 3),
            ),
            // Never closed: the rest of the file is comment.
            (&RUST, "/* a /* b */\nlet x = 1;\n", lines(0, 2)),
            (&ODIN, "/* a /* b */\nc */\nx := 1\n", lines(1, 2)),
            (
                &HASKELL,
                "{- a {- b -}\nc -}\nmain = pure ()\n",
                lines(1, 2),
            ),
            (&OCAML, "(* a (* b *)\nc *)\nlet x = 1\n", lines(1, 2)),
            (&JULIA, "#= a #= b =#\nc =#\nx = 1\n", lines(1, 2)),
            (&SCHEME, "#| a #| b |#\nc |#\n(define x 1)\n", lines(1, 2)),
        ] {
            assert_eq!(count(source, lang), expected, "{}: {source:?}", lang.name);
        }
    }

    /// In C, and the other languages whose block comments do not nest, the
    /// first close ends the comment, and what follows it is code.
    #[test]
    fn the_first_close_ends_a_block_comment_where_they_do_not_nest() {
        for lang in [&C, &JAVA, &JAVASCRIPT, &GO, &CSS] {
            assert_eq!(
                count("/* a\n/* b */\nc */\n", lang),
                LocCounts {
                    lines: 3,
                    code: 1,
                    comments: 2,
                    blanks: 0,
                },
                "{}",
                lang.name
            );
        }
    }

    #[test]
    fn code_then_trailing_comment_is_code() {
        let c = count("let x = 1; // set x\n", &RUST);
        assert_eq!(c.code, 1);
        assert_eq!(c.comments, 0);
    }

    #[test]
    fn comment_token_inside_string_is_code() {
        let c = count("let url = \"https://example.com\";\n", &RUST);
        assert_eq!(c.code, 1);
        assert_eq!(c.comments, 0);
    }

    #[test]
    fn block_open_and_close_on_same_line_after_code() {
        let c = count("do_thing(); /* inline */ do_more();\n", &C);
        assert_eq!(c.code, 1);
        assert_eq!(c.comments, 0);
    }

    #[test]
    fn hash_languages() {
        let c = count("# comment\nname = 1\n", &TOML);
        assert_eq!(c.code, 1);
        assert_eq!(c.comments, 1);
    }

    #[test]
    fn detects_language_by_extension() {
        assert_eq!(language_for("main.rs", Some("rs")), Some(&RUST));
        assert_eq!(language_for("app.py", Some("py")), Some(&PYTHON));
        assert_eq!(language_for("main.odin", Some("odin")), Some(&ODIN));
        assert_eq!(language_for("mystery.xyz", Some("xyz")), None);
    }

    #[test]
    fn detects_language_by_filename() {
        assert_eq!(language_for("Makefile", None), Some(&MAKE));
        assert_eq!(language_for("Dockerfile", Some("")), Some(&DOCKER));
    }

    #[test]
    fn counts_odin_code_and_comments() {
        let source = "package main\n\nimport \"core:fmt\"\n\n// line comment\n/* block comment */\nmain :: proc() {\n    fmt.println(\"Hello, Odin!\");\n}\n";
        let c = count(source, &ODIN);
        assert_eq!(
            c,
            LocCounts {
                lines: 9,
                code: 5,
                comments: 2,
                blanks: 2,
            }
        );
    }

    #[test]
    fn odin_block_comment_spanning_lines() {
        let source = "package main\n/* multi-line\n   block comment\n   in odin */\nx := 42;\n";
        let c = count(source, &ODIN);
        assert_eq!(
            c,
            LocCounts {
                lines: 5,
                code: 2,
                comments: 3,
                blanks: 0,
            }
        );
    }

    #[test]
    fn odin_comment_token_inside_string_is_code() {
        let source = "package main\nmsg := \"// not a comment /* also not */\";\n";
        let c = count(source, &ODIN);
        assert_eq!(
            c,
            LocCounts {
                lines: 2,
                code: 2,
                comments: 0,
                blanks: 0,
            }
        );
    }

    #[test]
    fn odin_empty_file() {
        assert_eq!(count("", &ODIN), LocCounts::default());
    }

    #[test]
    fn counts_janet_code_and_comments() {
        let source = "# Janet script\n(defn hello [name]\n  # print greeting\n  (print (string/format \"Hello, %s!\" name)))\n\n(hello \"world\")\n";
        let c = count(source, &JANET);
        assert_eq!(
            c,
            LocCounts {
                lines: 6,
                code: 3,
                comments: 2,
                blanks: 1,
            }
        );
    }

    #[test]
    fn janet_comment_token_inside_string_is_code() {
        let source = "(def msg \"# not a comment\")\n";
        let c = count(source, &JANET);
        assert_eq!(
            c,
            LocCounts {
                lines: 1,
                code: 1,
                comments: 0,
                blanks: 0,
            }
        );
    }

    #[test]
    fn janet_empty_file() {
        assert_eq!(count("", &JANET), LocCounts::default());
    }

    #[test]
    fn janet_blank_lines() {
        let source = "\n\n   \n\t\n";
        let c = count(source, &JANET);
        assert_eq!(
            c,
            LocCounts {
                lines: 4,
                code: 0,
                comments: 0,
                blanks: 4,
            }
        );
    }

    #[test]
    fn detects_janet_by_extension() {
        assert_eq!(language_for("main.janet", Some("janet")), Some(&JANET));
        assert_eq!(language_for("project.jdn", Some("jdn")), Some(&JANET));
    }

    #[test]
    fn counts_ada_code_and_comments() {
        let source = "-- Ada package\nwith Ada.Text_IO; use Ada.Text_IO;\n\nprocedure Hello is\nbegin\n    Put_Line (\"Hello, Ada!\"); -- trailing comment\nend Hello;\n";
        let c = count(source, &ADA);
        assert_eq!(
            c,
            LocCounts {
                lines: 7,
                code: 5,
                comments: 1,
                blanks: 1,
            }
        );
    }

    #[test]
    fn ada_comment_token_inside_string_is_code() {
        let source = "Msg : constant String := \"-- this is not a comment\";\n";
        let c = count(source, &ADA);
        assert_eq!(
            c,
            LocCounts {
                lines: 1,
                code: 1,
                comments: 0,
                blanks: 0,
            }
        );
    }

    #[test]
    fn ada_empty_file() {
        assert_eq!(count("", &ADA), LocCounts::default());
    }

    #[test]
    fn detects_ada_by_extension() {
        assert_eq!(language_for("main.adb", Some("adb")), Some(&ADA));
        assert_eq!(language_for("pkg.ads", Some("ads")), Some(&ADA));
        assert_eq!(language_for("main.ada", Some("ada")), Some(&ADA));
        assert_eq!(language_for("build.gpr", Some("gpr")), Some(&ADA));
    }

    #[test]
    fn counts_lua_block_comments() {
        let source =
            "--[[\nline 2 of comment\nline 3 of comment\n]]\nlocal x = 1 -- trailing comment\n";
        let c = count(source, &LUA);
        assert_eq!(
            c,
            LocCounts {
                lines: 5,
                code: 1,
                comments: 4,
                blanks: 0,
            }
        );
    }

    #[test]
    fn counts_lua_inline_block_comment_with_code() {
        let source = "local x = 1 --[[ inline block comment ]] local y = 2\n";
        let c = count(source, &LUA);
        assert_eq!(
            c,
            LocCounts {
                lines: 1,
                code: 1,
                comments: 0,
                blanks: 0,
            }
        );
    }

    #[test]
    fn detects_language_for_code_fence() {
        assert_eq!(language_for_code_fence("rust"), Some(&RUST));
        assert_eq!(language_for_code_fence("rs"), Some(&RUST));
        assert_eq!(language_for_code_fence("python"), Some(&PYTHON));
        assert_eq!(language_for_code_fence("py"), Some(&PYTHON));
        assert_eq!(language_for_code_fence("golang"), Some(&GO));
        assert_eq!(language_for_code_fence("c++"), Some(&CPP));
        assert_eq!(language_for_code_fence("shell"), Some(&SHELL));
        assert_eq!(language_for_code_fence("bash"), Some(&SHELL));
        assert_eq!(language_for_code_fence("sh"), Some(&SHELL));
        assert_eq!(language_for_code_fence("typescript"), Some(&TYPESCRIPT));
        assert_eq!(language_for_code_fence("ts"), Some(&TYPESCRIPT));
        assert_eq!(language_for_code_fence("unknown_lang_123"), None);
    }

    #[test]
    fn extracts_fence_tag_with_attributes() {
        assert_eq!(extract_fence_tag("rust,no_run"), "rust");
        assert_eq!(extract_fence_tag("python title=\"main.py\""), "python");
        assert_eq!(extract_fence_tag("sh {1-3}"), "sh");
        assert_eq!(extract_fence_tag("json:output"), "json");
        assert_eq!(extract_fence_tag(""), "");
    }

    #[test]
    fn counts_markdown_polyglot_embedded_blocks() {
        let md = "# Title\n\nSome introductory prose.\n\n```rust\n// Rust comment\nfn main() {\n    println!(\"Hello!\");\n}\n```\n\nMore prose here.\n\n~~~python\n# Python comment\ndef greet():\n    pass\n~~~\n\n<!-- HTML comment in markdown -->\nFinal paragraph.\n";
        let breakdown = count_markdown_source(md);
        let find_counts = |l: &Language| {
            breakdown
                .iter()
                .find(|(lang, _)| std::ptr::eq(*lang, l))
                .map(|(_, c)| *c)
                .unwrap_or_default()
        };

        let rust_counts = find_counts(&RUST);
        assert_eq!(rust_counts.lines, 4);
        assert_eq!(rust_counts.code, 3);
        assert_eq!(rust_counts.comments, 1);
        assert_eq!(rust_counts.blanks, 0);

        let py_counts = find_counts(&PYTHON);
        assert_eq!(py_counts.lines, 3);
        assert_eq!(py_counts.code, 2);
        assert_eq!(py_counts.comments, 1);
        assert_eq!(py_counts.blanks, 0);

        let md_counts = find_counts(&MARKDOWN);
        assert_eq!(md_counts.comments, 1); // HTML comment
        assert!(md_counts.code >= 5); // title + prose + fences
        assert!(md_counts.blanks >= 4);

        // Overall LocCounts from_source
        let unified = LocCounts::from_source(md, &MARKDOWN);
        let sum_lines = rust_counts.lines + py_counts.lines + md_counts.lines;
        let sum_code = rust_counts.code + py_counts.code + md_counts.code;
        let sum_comments = rust_counts.comments + py_counts.comments + md_counts.comments;
        let sum_blanks = rust_counts.blanks + py_counts.blanks + md_counts.blanks;

        assert_eq!(unified.lines, sum_lines);
        assert_eq!(unified.code, sum_code);
        assert_eq!(unified.comments, sum_comments);
        assert_eq!(unified.blanks, sum_blanks);
        assert_eq!(
            unified.lines,
            unified.code + unified.comments + unified.blanks
        );
    }

    #[cfg(unix)]
    #[test]
    fn since_filter_follows_explicit_cli_symlink_targets() {
        use std::time::{Duration, SystemTime};

        struct SinceOnly(SystemTime);
        impl PathFilter for SinceOnly {
            fn is_ignored_path(&self, _path: &Path, _name: &str) -> bool {
                false
            }
            fn only_dirs(&self) -> bool {
                false
            }
            fn no_symlinks(&self) -> bool {
                false
            }
            fn has_since_filter(&self) -> bool {
                true
            }
            fn matches_since_metadata(&self, metadata: &std::fs::Metadata) -> bool {
                metadata.modified().is_ok_and(|m| m >= self.0)
            }
        }

        let dir = tempfile::Builder::new()
            .prefix("lez_loc_since_symlink_")
            .tempdir()
            .unwrap();
        let fresh = dir.path().join("fresh.rs");
        let old = dir.path().join("old.rs");
        std::fs::write(&fresh, "fn fresh() {}\n").unwrap();
        std::fs::write(&old, "fn old() {}\n").unwrap();

        let ten_days_ago = SystemTime::now() - Duration::from_secs(10 * 24 * 60 * 60);
        std::fs::File::open(&old)
            .unwrap()
            .set_modified(ten_days_ago)
            .unwrap();

        let old_link = dir.path().join("old_link.rs");
        let fresh_link = dir.path().join("fresh_link.rs");
        std::os::unix::fs::symlink(&fresh, &old_link).unwrap();
        std::os::unix::fs::symlink(&old, &fresh_link).unwrap();

        // Give `old_link.rs` an old symlink mtime so reading symlink_metadata would reject it.
        let status = std::process::Command::new("touch")
            .args(["-h", "-t", "202001010000"])
            .arg(&old_link)
            .status()
            .expect("touch symlink");
        assert!(status.success());

        let cutoff = SystemTime::now() - Duration::from_secs(24 * 60 * 60);
        let filter = SinceOnly(cutoff);

        let report_fresh = count_roots_filtered(
            std::slice::from_ref(&old_link),
            false,
            Some(&filter),
            false,
            false,
        );
        assert_eq!(report_fresh.total_physical_files, 1);

        let report_old = count_roots_filtered(
            std::slice::from_ref(&fresh_link),
            false,
            Some(&filter),
            false,
            false,
        );
        assert_eq!(report_old.total_physical_files, 0);
    }
}
