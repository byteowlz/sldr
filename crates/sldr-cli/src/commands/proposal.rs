//! `sldr proposal`: list, file, keep or revert assistants' proposals
//! (sldr_core::proposal). The CLI side of the Studio's Review panel.

use std::io::Read;

use anyhow::{Context, Result};
use colored::Colorize;
use sldr_core::config::Config;
use sldr_core::proposal::{self, Change, Kept, Proposal};

pub fn ls(json: bool) -> Result<()> {
    let all = proposal::list(&proposal::default_dir())?;
    if json {
        println!("{}", serde_json::to_string_pretty(&all)?);
        return Ok(());
    }
    if all.is_empty() {
        println!("{}", "No proposals waiting".dimmed());
    }
    for p in &all {
        let Change::DeckAbout { deck, set } = &p.change;
        let fields: Vec<String> = set.iter().map(|(k, v)| format!("{k} = {v:?}")).collect();
        let conf = p.confidence.map(|c| format!(" · {:.0}%", c * 100.0)).unwrap_or_default();
        println!("{}  {} {}: {}", p.id.bold(), "deck".dimmed(), deck, fields.join(", "));
        println!("    {}{}{}", p.actor, conf, p.reason.as_deref().map(|r| format!(" · {r}")).unwrap_or_default());
    }
    Ok(())
}

/// File a proposal from JSON (a file, or stdin when `file` is `-` or absent).
pub fn add(file: Option<&str>, json: bool) -> Result<()> {
    let text = match file {
        Some(path) if path != "-" => std::fs::read_to_string(path).with_context(|| format!("reading {path}"))?,
        _ => {
            let mut s = String::new();
            std::io::stdin().read_to_string(&mut s)?;
            s
        }
    };
    let p: Proposal = serde_json::from_str(&text).context("not a proposal (see `sldr proposal ls --json`)")?;
    let filed = proposal::add(&proposal::default_dir(), p)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&filed)?);
    } else {
        println!("filed {}", filed.id);
    }
    Ok(())
}

pub fn keep(id: &str) -> Result<()> {
    let config = Config::load()?;
    match proposal::keep(&proposal::default_dir(), id, &config.playlist_dir())? {
        Kept::DeckAbout { deck, .. } => println!("kept {id}: updated [about] of {deck}"),
    }
    Ok(())
}

pub fn revert(id: &str) -> Result<()> {
    proposal::revert(&proposal::default_dir(), id)?;
    println!("reverted {id}");
    Ok(())
}
