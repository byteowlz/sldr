//! What a deck is for, and what the library can tell about it.
//!
//! Two kinds of information, kept apart:
//!
//! - [`DeckAbout`]: facts only a person knows (when and where the deck is
//!   presented, by and for whom, its status and category). Stored in the
//!   playlist's optional `[about]` table and written by [`set_about`], which
//!   changes only that table and keeps the rest of the file as authored.
//!   A model may *suggest* values, but only an explicit write stores them
//!   (ADR-0004: sldr never calls a model itself).
//! - [`DeckOverview`]: everything derived from files and git history, never
//!   stored: slide count, missing entries, which languages the deck exists
//!   in and how completely, topics rolled up from its slides, slides shared
//!   with other decks, and when the deck was created and last changed.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::config::Config;
use crate::fuzzy::SldrMatcher;
use crate::presentation::Playlist;
use crate::slide::{Slide, SlideCollection};
use crate::usage::{resolve_entry, UsageIndex};

/// The `[about]` fields, in the order they are shown and written.
pub const ABOUT_FIELDS: [&str; 7] = ["date", "occasion", "owner", "audience", "status", "category", "client"];

/// Status values a deck may carry.
pub const STATUSES: [&str; 3] = ["draft", "presented", "archived"];

/// Facts about a deck that only its author knows (`[about]` in the playlist).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DeckAbout {
    /// When it is (or was) presented, `YYYY-MM-DD`. A TOML date is accepted too.
    #[serde(default, deserialize_with = "date_text", skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// The event or reason: a conference, a workshop, a customer meeting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occasion: Option<String>,
    /// Who presents it or is responsible for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Who it is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience: Option<String>,
    /// `draft`, `presented` or `archived`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// A free category used to group decks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// The client or project it was made for. Private library data: keep it
    /// out of anything published.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
}

/// Accept `date = "2026-11-20"` and the TOML date literal `date = 2026-11-20`.
fn date_text<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Text(String),
        Date(toml::value::Datetime),
    }
    Ok(Option::<Raw>::deserialize(d)?.map(|raw| match raw {
        Raw::Text(s) => s,
        Raw::Date(dt) => dt.to_string(),
    }))
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        && (1..=12).contains(&s[5..7].parse::<u8>().unwrap_or(0))
        && (1..=31).contains(&s[8..10].parse::<u8>().unwrap_or(0))
}

impl DeckAbout {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        ABOUT_FIELDS.iter().all(|f| self.get(f).is_none())
    }

    /// The value of one `[about]` field, if set and not blank.
    #[must_use]
    pub fn get(&self, field: &str) -> Option<&str> {
        let v = match field {
            "date" => &self.date,
            "occasion" => &self.occasion,
            "owner" => &self.owner,
            "audience" => &self.audience,
            "status" => &self.status,
            "category" => &self.category,
            "client" => &self.client,
            _ => return None,
        };
        v.as_deref().filter(|s| !s.trim().is_empty())
    }

    /// Values a person should fix: a date that is not `YYYY-MM-DD`, an
    /// unknown status. Reading never fails on them; writing refuses them.
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(d) = self.get("date") {
            if !is_iso_date(d) {
                out.push(format!("about.date {d:?} is not YYYY-MM-DD"));
            }
        }
        if let Some(s) = self.get("status") {
            if !STATUSES.contains(&s) {
                out.push(format!("about.status {s:?} is not one of {}", STATUSES.join(", ")));
            }
        }
        out
    }
}

/// Check one value before it is written.
///
/// # Errors
/// An unknown field, a date that is not `YYYY-MM-DD`, an unknown status.
pub fn validate_about(field: &str, value: &str) -> Result<()> {
    if !ABOUT_FIELDS.contains(&field) {
        bail!("unknown field {field:?}; use one of {}", ABOUT_FIELDS.join(", "));
    }
    if field == "date" && !is_iso_date(value) {
        bail!("date must be YYYY-MM-DD, not {value:?}");
    }
    if field == "status" && !STATUSES.contains(&value) {
        bail!("status must be one of {}, not {value:?}", STATUSES.join(", "));
    }
    Ok(())
}

/// Set (`Some`) or remove (`None`) `[about]` fields in a playlist's TOML
/// source and return the new source. Everything outside `[about]` — other
/// keys, comments, ordering, the `$schema` line — stays exactly as it was.
///
/// # Errors
/// Invalid TOML, an invalid field or value (see [`validate_about`]).
pub fn set_about(source: &str, changes: &[(&str, Option<&str>)]) -> Result<String> {
    let mut doc: toml_edit::DocumentMut = source.parse().context("the playlist is not valid TOML")?;
    for (field, value) in changes {
        if let Some(v) = value {
            validate_about(field, v)?;
        } else if !ABOUT_FIELDS.contains(field) {
            bail!("unknown field {field:?}; use one of {}", ABOUT_FIELDS.join(", "));
        }
    }
    if doc.get("about").is_some_and(|i| !i.is_table()) {
        bail!("`about` in this playlist is not a table");
    }
    if !doc.contains_key("about") {
        doc.insert("about", toml_edit::Item::Table(toml_edit::Table::new()));
    }
    let table = doc["about"].as_table_mut().context("`about` is not a table")?;
    for (field, value) in changes {
        match value {
            Some(v) => {
                table.insert(field, toml_edit::value(v.trim()));
            }
            None => {
                table.remove(field);
            }
        }
    }
    if table.is_empty() {
        doc.remove("about");
    }
    Ok(doc.to_string())
}

/// A playlist's file in `dir`: `<name>.toml`, else the file whose `name`
/// field is `name`. Exact only: writes never fuzzy-match.
#[must_use]
pub fn playlist_path(dir: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return None;
    }
    let direct = dir.join(format!("{name}.toml"));
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.extension().is_some_and(|e| e == "toml") && Playlist::load(p).is_ok_and(|pl| pl.name == name)
    })
}

/// Apply `[about]` changes to the playlist file at `path` (see [`set_about`])
/// and return what the file now says. The file is replaced atomically.
///
/// # Errors
/// Unreadable or invalid playlist, invalid values, a failed write.
pub fn update_about(path: &Path, changes: &[(&str, Option<&str>)]) -> Result<DeckAbout> {
    let source = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let updated = set_about(&source, changes)?;
    let parsed: Playlist = toml::from_str(&updated).context("the updated playlist does not parse")?;
    let tmp = path.with_extension("toml.sldr-edit");
    std::fs::write(&tmp, &updated).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("replacing {}", path.display()))?;
    Ok(parsed.about)
}

/// How completely a deck exists in one language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LanguageCoverage {
    pub language: String,
    /// Slides that have a version in this language.
    pub slides: usize,
    /// Every slide of the deck has one.
    pub complete: bool,
}

/// A name and how often it occurs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Count {
    pub name: String,
    pub count: usize,
}

/// A playlist entry that does not resolve to one slide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Missing {
    pub entry: String,
    pub reason: String,
}

/// Everything the library can tell about one deck. Derived, never stored.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DeckOverview {
    /// The playlist's file stem (what `sldr build <file>` takes).
    pub file: String,
    /// The `name` inside the file.
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flavor: Option<String>,
    pub about: DeckAbout,
    /// Entries in the playlist.
    pub entries: usize,
    /// Entries that resolve to a slide.
    pub slides: usize,
    pub missing: Vec<Missing>,
    /// The language slides without their own `lang:` are written in.
    pub default_language: String,
    /// Default language first, then by how many slides have each.
    pub languages: Vec<LanguageCoverage>,
    /// Slide `topic` and `tags`, most frequent first (at most eight).
    pub topics: Vec<Count>,
    /// Slides that other decks use too.
    pub shared_slides: usize,
    /// First commit of the playlist file (ISO-8601), when in git.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<String>,
    /// Latest commit touching the playlist or any of its slides.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed: Option<String>,
    /// `[about]` values a person should fix.
    pub problems: Vec<String>,
}

/// First and last commit date per file, from one `git log` over a repository.
#[derive(Debug, Default)]
pub struct GitHistory {
    dates: HashMap<PathBuf, (String, String)>,
}

impl GitHistory {
    /// Read the history of the repository containing `dir`. Empty (not an
    /// error) when git is missing or `dir` is not in a repository.
    #[must_use]
    pub fn read(dir: &Path) -> Self {
        let git = |args: &[&str]| {
            Command::new("git")
                .arg("-C")
                .arg(dir)
                .args(args)
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        };
        let Some(root) = git(&["rev-parse", "--show-toplevel"]) else {
            return Self::default();
        };
        let root = PathBuf::from(root.trim());
        let Some(log) = git(&["log", "--format=%x01%cI", "--name-only"]) else {
            return Self::default();
        };
        let mut dates: HashMap<PathBuf, (String, String)> = HashMap::new();
        let mut date = String::new();
        // Newest commit first: the first date seen is the last change,
        // the last one seen is the first.
        for line in log.lines() {
            if let Some(d) = line.strip_prefix('\u{1}') {
                date = d.trim().to_string();
            } else if !line.trim().is_empty() && !date.is_empty() {
                let path = root.join(line.trim());
                dates
                    .entry(path)
                    .and_modify(|(first, _)| first.clone_from(&date))
                    .or_insert_with(|| (date.clone(), date.clone()));
            }
        }
        Self { dates }
    }

    fn lookup(&self, path: &Path) -> Option<&(String, String)> {
        self.dates.get(path).or_else(|| self.dates.get(&path.canonicalize().ok()?))
    }

    /// Date of the first commit that touched `path`.
    #[must_use]
    pub fn first(&self, path: &Path) -> Option<&str> {
        self.lookup(path).map(|(first, _)| first.as_str())
    }

    /// Date of the latest commit that touched `path`.
    #[must_use]
    pub fn last(&self, path: &Path) -> Option<&str> {
        self.lookup(path).map(|(_, last)| last.as_str())
    }
}

/// The overview of one playlist.
#[must_use]
pub fn overview(
    file: &str,
    path: &Path,
    playlist: &Playlist,
    slides: &SlideCollection,
    matcher: &SldrMatcher,
    usage: &UsageIndex,
    history: &GitHistory,
) -> DeckOverview {
    let names = slides.names();
    let default_language = playlist.default_lang.as_deref().unwrap_or("en").to_lowercase();
    let mut resolved: Vec<&Slide> = Vec::new();
    let mut missing = Vec::new();
    for entry in &playlist.slides {
        match resolve_entry(entry, slides, &names, matcher) {
            Ok(rel) => {
                if let Some(s) = slides.slides.iter().find(|s| s.relative_path == rel) {
                    resolved.push(s);
                }
            }
            Err(reason) => missing.push(Missing { entry: entry.clone(), reason }),
        }
    }

    let mut per_language: BTreeMap<String, usize> = BTreeMap::new();
    let mut topics: BTreeMap<String, usize> = BTreeMap::new();
    let mut shared_slides = 0;
    let mut changed = history.last(path).map(str::to_string);
    for slide in &resolved {
        for l in slide.languages(&default_language) {
            *per_language.entry(l).or_default() += 1;
        }
        let topic = slide.metadata.topic.iter().chain(slide.metadata.tags.iter());
        for t in topic.map(|t| t.trim()).filter(|t| !t.is_empty()) {
            *topics.entry(t.to_string()).or_default() += 1;
        }
        if usage.of(&slide.relative_path).iter().any(|r| r.name != file) {
            shared_slides += 1;
        }
        if let Some(d) = history.last(&slide.path) {
            if changed.as_deref().is_none_or(|c| d > c) {
                changed = Some(d.to_string());
            }
        }
    }
    let total = resolved.len();
    let mut languages: Vec<LanguageCoverage> = per_language
        .into_iter()
        .map(|(language, n)| LanguageCoverage { complete: total > 0 && n == total, slides: n, language })
        .collect();
    languages.sort_by(|a, b| {
        (b.language == default_language)
            .cmp(&(a.language == default_language))
            .then(b.slides.cmp(&a.slides))
            .then(a.language.cmp(&b.language))
    });
    let mut topics: Vec<Count> = topics.into_iter().map(|(name, count)| Count { name, count }).collect();
    topics.sort_by(|a, b| b.count.cmp(&a.count).then(a.name.cmp(&b.name)));
    topics.truncate(8);

    DeckOverview {
        file: file.to_string(),
        name: playlist.name.clone(),
        title: playlist.title.clone(),
        description: playlist.description.clone(),
        flavor: playlist.flavor.clone(),
        problems: playlist.about.problems(),
        about: playlist.about.clone(),
        entries: playlist.slides.len(),
        slides: total,
        missing,
        default_language,
        languages,
        topics,
        shared_slides,
        created: history.first(path).map(str::to_string),
        changed,
    }
}

/// Overviews of every playlist in the library, sorted by file name.
/// Unreadable playlists are skipped (they are reported by the usage index).
///
/// # Errors
/// When the slide library cannot be read.
pub fn library_overview(config: &Config) -> Result<Vec<DeckOverview>> {
    let slides = SlideCollection::load_from_dir(&config.slide_dir())?;
    let matcher = SldrMatcher::new(config.matching.clone());
    let dir = config.playlist_dir();
    let usage = UsageIndex::build(&dir, &slides, &matcher);
    let history = GitHistory::read(&dir);
    let mut decks = Vec::new();
    for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "toml") {
            continue;
        }
        let Some(file) = path.file_stem().and_then(|s| s.to_str()).map(str::to_string) else {
            continue;
        };
        if let Ok(playlist) = Playlist::load(&path) {
            decks.push(overview(&file, &path, &playlist, &slides, &matcher, &usage, &history));
        }
    }
    decks.sort_by(|a, b| a.file.cmp(&b.file));
    Ok(decks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::ensure;

    #[test]
    fn about_reads_strings_and_toml_dates_and_flags_bad_values() -> Result<()> {
        let p: Playlist = toml::from_str("name = \"q\"\nslides = []\n[about]\ndate = 2026-11-20\nstatus = \"done\"\nowner = \"Ada\"\n")?;
        ensure!(p.about.date.as_deref() == Some("2026-11-20"), "{:?}", p.about.date);
        ensure!(p.about.owner.as_deref() == Some("Ada"));
        ensure!(p.about.problems() == vec!["about.status \"done\" is not one of draft, presented, archived".to_string()]);
        let p: Playlist = toml::from_str("name = \"q\"\n[about]\ndate = \"20.11.2026\"\n")?;
        ensure!(p.about.problems().len() == 1, "{:?}", p.about.problems());
        let p: Playlist = toml::from_str("name = \"q\"\n")?;
        ensure!(p.about.is_empty());
        ensure!(!toml::to_string_pretty(&p)?.contains("[about]"), "an empty about is not written");
        Ok(())
    }

    #[test]
    fn set_about_touches_only_the_about_table() -> Result<()> {
        let src = "#:schema ./playlist.schema.json\n# my notes\nname = \"q\"   # inline\nslides = [\"a\", \"b\"]\n\n[render]\ntransition = \"fade\"\n";
        let out = set_about(src, &[("date", Some("2026-11-20")), ("occasion", Some("Kickoff: Q4")), ("status", Some("draft"))])?;
        ensure!(out.starts_with("#:schema ./playlist.schema.json\n# my notes\nname = \"q\"   # inline\n"), "{out}");
        ensure!(out.contains("[render]\ntransition = \"fade\""), "{out}");
        let p: Playlist = toml::from_str(&out)?;
        ensure!(p.about.occasion.as_deref() == Some("Kickoff: Q4") && p.about.date.as_deref() == Some("2026-11-20"));
        ensure!(p.slides == ["a", "b"] && p.render.transition.as_deref() == Some("fade"));
        let cleared = set_about(&out, &[("date", None), ("occasion", None), ("status", None)])?;
        ensure!(!cleared.contains("about"), "an emptied table is removed: {cleared}");
        ensure!(set_about(src, &[("date", Some("next week"))]).is_err());
        ensure!(set_about(src, &[("status", Some("final"))]).is_err());
        ensure!(set_about(src, &[("colour", Some("red"))]).is_err());
        ensure!(set_about("about = 3\nname = \"q\"\n", &[("owner", Some("x"))]).is_err());
        Ok(())
    }

    #[test]
    fn overview_reports_languages_topics_reuse_and_missing() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text);
        write("a.md", "---\ntitle: A\nlang: en\ntopic: Strategy\ntags: [ai]\ntranslations:\n  de:\n    title: A-de\n---\n::lang:en::\nx\n::lang:de::\ny\n")?;
        write("b.md", "---\ntitle: B\ntags: [ai, data]\n---\nonly english\n")?;
        let slides = SlideCollection::load_from_dir(dir.path())?;
        let matcher = SldrMatcher::new(crate::config::MatchingConfig::default());
        let deck: Playlist = toml::from_str("name = \"deck\"\nslides = [\"a\", \"b\", \"nope\"]\n[about]\nowner = \"Ada\"\n")?;
        let other: Playlist = toml::from_str("name = \"other\"\nslides = [\"a\"]\n")?;
        let usage = UsageIndex::from_playlists(
            &[("deck".to_string(), deck.clone()), ("other".to_string(), other)],
            &slides,
            &matcher,
            Vec::new(),
        );
        let o = overview("deck", &dir.path().join("deck.toml"), &deck, &slides, &matcher, &usage, &GitHistory::default());
        ensure!((o.entries, o.slides, o.shared_slides) == (3, 2, 1), "{:?}", (o.entries, o.slides, o.shared_slides));
        ensure!(o.missing.len() == 1 && o.missing[0].entry == "nope");
        let langs: Vec<(&str, usize, bool)> = o.languages.iter().map(|l| (l.language.as_str(), l.slides, l.complete)).collect();
        ensure!(langs == [("en", 2, true), ("de", 1, false)], "{langs:?}");
        ensure!(o.topics[0] == Count { name: "ai".into(), count: 2 }, "{:?}", o.topics);
        ensure!(o.about.owner.as_deref() == Some("Ada") && o.created.is_none());
        Ok(())
    }

    #[test]
    fn git_history_gives_first_and_last_dates() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let git = |args: &[&str], date: &str| -> Result<()> {
            let ok = Command::new("git")
                .arg("-C")
                .arg(dir.path())
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
                .args(args)
                .env("GIT_AUTHOR_DATE", date)
                .env("GIT_COMMITTER_DATE", date)
                .status()?
                .success();
            ensure!(ok, "git {args:?}");
            Ok(())
        };
        git(&["init", "-q"], "2026-01-01T10:00:00+00:00")?;
        std::fs::write(dir.path().join("deck.toml"), "name = \"d\"\n")?;
        git(&["add", "-A"], "2026-01-01T10:00:00+00:00")?;
        git(&["commit", "-qm", "one"], "2026-01-01T10:00:00+00:00")?;
        std::fs::write(dir.path().join("deck.toml"), "name = \"d\"\ntitle = \"T\"\n")?;
        git(&["commit", "-qam", "two"], "2026-03-05T10:00:00+00:00")?;
        let h = GitHistory::read(dir.path());
        let path = dir.path().join("deck.toml");
        ensure!(h.first(&path).is_some_and(|d| d.starts_with("2026-01-01")), "{:?}", h.first(&path));
        ensure!(h.last(&path).is_some_and(|d| d.starts_with("2026-03-05")), "{:?}", h.last(&path));
        ensure!(GitHistory::read(&std::env::temp_dir().join("no-such-dir-sldr")).first(&path).is_none());
        Ok(())
    }
}
