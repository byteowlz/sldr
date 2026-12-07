//! `sldr playlist overview` and `sldr playlist about`: what the library knows
//! about each deck, and the deck's own facts (`[about]` in its playlist).

use anyhow::{bail, Context, Result};
use colored::Colorize;
use sldr_core::config::Config;
use sldr_core::deck::{DeckAbout, DeckOverview, ABOUT_FIELDS};

/// Print every deck's overview, or one deck's.
pub fn overview(playlist: Option<&str>, json: bool) -> Result<()> {
    let config = Config::load()?;
    let mut decks = sldr_core::deck::library_overview(&config)?;
    if let Some(name) = playlist {
        decks.retain(|d| d.file == name || d.name == name);
        if decks.is_empty() {
            bail!("no deck named {name:?}");
        }
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&decks)?);
        return Ok(());
    }
    for d in &decks {
        print_deck(d);
    }
    Ok(())
}

fn print_deck(d: &DeckOverview) {
    let title = d.title.as_deref().unwrap_or(&d.name);
    println!("{}  {}", d.file.bold(), title);
    let facts: Vec<String> = ABOUT_FIELDS
        .iter()
        .filter_map(|f| d.about.get(f).map(|v| format!("{f}: {v}")))
        .collect();
    if !facts.is_empty() {
        println!("    {}", facts.join(" · "));
    }
    let languages: Vec<String> = d
        .languages
        .iter()
        .map(|l| if l.complete { l.language.clone() } else { format!("{} {}/{}", l.language, l.slides, d.slides) })
        .collect();
    let changed = d.changed.as_deref().map(|c| &c[..c.len().min(10)]).unwrap_or("not in git");
    println!(
        "    {} slides · {} shared · languages {} · changed {}",
        d.slides,
        d.shared_slides,
        if languages.is_empty() { "-".to_string() } else { languages.join(", ") },
        changed
    );
    if !d.topics.is_empty() {
        let topics: Vec<&str> = d.topics.iter().map(|t| t.name.as_str()).collect();
        println!("    {}", topics.join(", ").dimmed());
    }
    for m in &d.missing {
        println!("    {} {} ({})", "missing".yellow(), m.entry, m.reason);
    }
    for p in &d.problems {
        println!("    {} {p}", "fix".yellow());
    }
}

/// Show, set or clear a deck's `[about]` fields.
pub fn about(playlist: &str, set: &[(&str, Option<String>)], clear: &[String], json: bool) -> Result<()> {
    let config = Config::load()?;
    let path = sldr_core::deck::playlist_path(&config.playlist_dir(), playlist)
        .with_context(|| format!("no playlist file named {playlist:?} (exact name; see `sldr ls playlists`)"))?;
    let mut changes: Vec<(&str, Option<&str>)> =
        set.iter().filter_map(|(f, v)| v.as_deref().map(|v| (*f, Some(v)))).collect();
    changes.extend(clear.iter().map(|f| (f.as_str(), None)));
    let about = if changes.is_empty() {
        sldr_core::presentation::Playlist::load(&path)?.about
    } else {
        sldr_core::deck::update_about(&path, &changes)?
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({ "about": about, "problems": about.problems() }))?);
    } else {
        print_about(&about);
    }
    Ok(())
}

fn print_about(about: &DeckAbout) {
    for f in ABOUT_FIELDS {
        println!("{f:>9}  {}", about.get(f).unwrap_or("-"));
    }
    for p in about.problems() {
        println!("{} {p}", "fix".yellow());
    }
}
