//! Proposals: changes an assistant suggests and a person keeps or reverts.
//!
//! An agent (a model-backed suggester, a coding agent, a colleague's script)
//! never writes library files itself. It files a proposal here; the Studio's
//! Review panel or `sldr proposal keep|revert` decides. Keeping applies the
//! change through the same writer a person would use; reverting discards it.
//! sldr calls no model (ADR-0004): this module only stores, lists, applies
//! and discards.
//!
//! Proposals live as one JSON file each under `<data_dir>/proposals/`, per
//! machine and outside the library, so pending suggestions never end up in
//! the library's git history.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::deck::{self, DeckAbout};

/// What a proposal would change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    /// Set `[about]` fields of one deck (playlist file stem).
    DeckAbout { deck: String, set: BTreeMap<String, String> },
}

/// One pending suggestion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Proposal {
    /// Assigned when filed.
    #[serde(default)]
    pub id: String,
    /// Seconds since the Unix epoch, assigned when filed.
    #[serde(default)]
    pub created: u64,
    /// Who suggests it ("deck facts · vllm-sr/d3-lite").
    pub actor: String,
    /// Why, in a sentence the reviewer can check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The suggester's own confidence (0..1), when it has one. Not a guarantee.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    #[serde(flatten)]
    pub change: Change,
}

/// The default store: `<data_dir>/proposals`.
#[must_use]
pub fn default_dir() -> PathBuf {
    crate::config::Config::data_dir().join("proposals")
}

fn file(dir: &Path, id: &str) -> Result<PathBuf> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        bail!("invalid proposal id {id:?}");
    }
    Ok(dir.join(format!("{id}.json")))
}

/// Every pending proposal, oldest first.
///
/// # Errors
/// When the store exists but cannot be read.
pub fn list(dir: &Path) -> Result<Vec<Proposal>> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(out);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let text = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        match serde_json::from_str::<Proposal>(&text) {
            Ok(p) => out.push(p),
            Err(e) => tracing::warn!("skipping unreadable proposal {}: {e}", path.display()),
        }
    }
    out.sort_by(|a, b| a.created.cmp(&b.created).then(a.id.cmp(&b.id)));
    Ok(out)
}

fn check(change: &Change) -> Result<()> {
    match change {
        Change::DeckAbout { deck, set } => {
            if deck.is_empty() || set.is_empty() {
                bail!("a deck_about proposal needs a deck and at least one field");
            }
            for (field, value) in set {
                deck::validate_about(field, value)?;
            }
        }
    }
    Ok(())
}

/// File a proposal and return it with its id. An identical pending change
/// (same change, regardless of actor or reason) is returned instead of
/// filed twice, so a suggester can run repeatedly.
///
/// # Errors
/// An invalid change or a failed write.
pub fn add(dir: &Path, mut proposal: Proposal) -> Result<Proposal> {
    check(&proposal.change)?;
    if let Some(same) = list(dir)?.into_iter().find(|p| p.change == proposal.change) {
        return Ok(same);
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    proposal.created = now.as_secs();
    proposal.id = format!("{:x}-{:x}", now.as_nanos(), std::process::id());
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let path = file(dir, &proposal.id)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(&proposal)?)?;
    std::fs::rename(&tmp, &path)?;
    Ok(proposal)
}

fn take(dir: &Path, id: &str) -> Result<(PathBuf, Proposal)> {
    let path = file(dir, id)?;
    let text = std::fs::read_to_string(&path).with_context(|| format!("no pending proposal {id}"))?;
    Ok((path, serde_json::from_str(&text)?))
}

/// What keeping a proposal changed.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Kept {
    DeckAbout { deck: String, about: DeckAbout },
}

/// Apply a proposal and remove it. Nothing is removed when applying fails.
///
/// # Errors
/// Unknown id, a deck that no longer exists, invalid values, a failed write.
pub fn keep(dir: &Path, id: &str, playlist_dir: &Path) -> Result<Kept> {
    let (path, proposal) = take(dir, id)?;
    let kept = match &proposal.change {
        Change::DeckAbout { deck, set } => {
            let playlist = deck::playlist_path(playlist_dir, deck).with_context(|| format!("deck {deck:?} is not in the library"))?;
            let changes: Vec<(&str, Option<&str>)> = set.iter().map(|(k, v)| (k.as_str(), Some(v.as_str()))).collect();
            Kept::DeckAbout { deck: deck.clone(), about: deck::update_about(&playlist, &changes)? }
        }
    };
    std::fs::remove_file(&path)?;
    Ok(kept)
}

/// Discard a proposal without applying it.
///
/// # Errors
/// Unknown id or a failed delete.
pub fn revert(dir: &Path, id: &str) -> Result<()> {
    let (path, _) = take(dir, id)?;
    std::fs::remove_file(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::ensure;

    fn about(deck: &str, field: &str, value: &str) -> Proposal {
        Proposal {
            id: String::new(),
            created: 0,
            actor: "test".into(),
            reason: Some("because".into()),
            confidence: Some(0.9),
            change: Change::DeckAbout { deck: deck.into(), set: BTreeMap::from([(field.into(), value.into())]) },
        }
    }

    #[test]
    fn file_list_keep_and_revert() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let (store, playlists) = (tmp.path().join("proposals"), tmp.path().join("playlists"));
        std::fs::create_dir_all(&playlists)?;
        std::fs::write(playlists.join("q3.toml"), "# notes\nname = \"q3\"\nslides = []\n")?;
        ensure!(list(&store)?.is_empty(), "a missing store is empty");

        let a = add(&store, about("q3", "category", "Research"))?;
        let again = add(&store, Proposal { actor: "other".into(), ..about("q3", "category", "Research") })?;
        ensure!(a.id == again.id && list(&store)?.len() == 1, "identical changes are filed once");
        let b = add(&store, about("q3", "audience", "Customers"))?;
        ensure!(add(&store, about("q3", "status", "final")).is_err(), "invalid values are refused");
        ensure!(add(&store, about("q3", "colour", "red")).is_err(), "unknown fields are refused");

        match keep(&store, &a.id, &playlists)? {
            Kept::DeckAbout { deck, about } => ensure!(deck == "q3" && about.category.as_deref() == Some("Research")),
        }
        let file = std::fs::read_to_string(playlists.join("q3.toml"))?;
        ensure!(file.starts_with("# notes\nname = \"q3\"") && file.contains("[about]\ncategory = \"Research\""), "{file}");
        revert(&store, &b.id)?;
        ensure!(list(&store)?.is_empty());
        ensure!(keep(&store, &b.id, &playlists).is_err() && revert(&store, "../x").is_err());

        let orphan = add(&store, about("gone", "category", "X"))?;
        ensure!(keep(&store, &orphan.id, &playlists).is_err() && list(&store)?.len() == 1, "a failed keep keeps the proposal");
        Ok(())
    }
}
