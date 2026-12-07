//! `sldr import deck.pptx --apply` — bring edits made in PowerPoint back into
//! the ORIGINAL slides (ADR-0010/0011).
//!
//! Only zones the package reports as edited since export are written, and
//! each goes where the zone document says it belongs: headline/subtitle/
//! source into frontmatter (the `translations.<lang>` block when the slide
//! has one for the exported language), body segments into the matching
//! `::lang::` block and `::left::`/`::content::`/… segment, a replaced
//! picture into the slide's `media/` with its alt text kept. Flavor-owned
//! zones (a flavor footer) are never written into a slide — changing shared
//! style is a deliberate act elsewhere (ADR-0002). Untouched zones, other
//! languages and everything PowerPoint cannot express stay exactly as they
//! were.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use colored::Colorize;
use sldr_core::config::Config;
use sldr_core::fuzzy::SldrMatcher;
use sldr_core::slide::{Slide, SlideCollection};
use sldr_core::usage::UsageIndex;
use sldr_pptx::{ImportedSlide, ImportedZone};
use sldr_renderer::edit::{join_raw, lang_block, replace_block, replace_segment, set_nested, set_top, split_raw};

#[derive(Debug, Default)]
struct Plan {
    path: String,
    raw_before: String,
    raw_after: String,
    applied: Vec<String>,
    skipped: Vec<(String, String)>,
    new_media: Vec<(String, Vec<u8>)>,
}

pub fn run(file: &str, dry_run: bool, options: &super::interchange::Options) -> Result<()> {
    let config = Config::load()?;
    let bytes = std::fs::read(file).with_context(|| format!("Failed to read {file}"))?;
    let slide_dir = config.slide_dir();
    let imported = options.resolve(sldr_pptx::import_with_report(&bytes), &slide_dir.join(".sldr-apply"))?;
    let library = SlideCollection::load_from_dir(&slide_dir)?;
    let usage = UsageIndex::build(&config.playlist_dir(), &library, &SldrMatcher::new(config.matching.clone()));

    println!("{} edits from {} into the library{}", "Applying".green().bold(), file.cyan(), if dry_run { " (dry run)".yellow().to_string() } else { String::new() });

    let mut plans: BTreeMap<String, Plan> = BTreeMap::new();
    for s in &imported {
        if s.layout == super::export::RASTER_LAYOUT {
            continue; // exported as a picture: nothing editable came back
        }
        let Some(source) = s.source_id.as_deref() else {
            println!("  {} a slide without sldr identity — use plain `sldr import -o <dir>` for it", "skip".yellow());
            continue;
        };
        let Some(original) = library.find(source) else {
            println!("  {} '{source}' is no longer in the library — not applied", "skip".yellow());
            continue;
        };
        let plan = plans.entry(original.relative_path.clone()).or_insert_with(|| {
            let raw = std::fs::read_to_string(&original.path).unwrap_or_default();
            Plan { path: original.relative_path.clone(), raw_before: raw.clone(), raw_after: raw, ..Default::default() }
        });
        plan_slide(original, s, plan);
    }

    let mut changed = 0;
    for plan in plans.values() {
        if plan.applied.is_empty() && plan.skipped.is_empty() {
            continue;
        }
        let decks = usage.of(&plan.path).len();
        let shared = if decks > 1 { format!(" · in {decks} decks").yellow().to_string() } else { String::new() };
        println!("  {}{shared}", plan.path.cyan());
        for a in &plan.applied {
            println!("    {} {a}", "✓".green());
        }
        for (what, why) in &plan.skipped {
            println!("    {} {what} — {why}", "·".dimmed());
        }
        if plan.raw_after != plan.raw_before {
            changed += 1;
            if !dry_run {
                let path = slide_dir.join(&plan.path);
                let media = path.parent().context("slide has no folder")?.join("media");
                for (name, bytes) in &plan.new_media {
                    std::fs::create_dir_all(&media)?;
                    std::fs::write(media.join(name), bytes)?;
                }
                std::fs::write(&path, &plan.raw_after).with_context(|| format!("Failed to write {}", path.display()))?;
            }
        }
    }
    if changed == 0 {
        println!("  {}", "no edits to apply — every zone matches what was exported".dimmed());
    } else if dry_run {
        println!("\n{} {changed} slide(s) would change; run without --dry-run to write", "Dry run:".yellow().bold());
    } else {
        println!("\n{} {changed} slide(s) updated · review with `git diff`", "Success!".green().bold());
    }
    Ok(())
}

fn plan_slide(original: &Slide, s: &ImportedSlide, plan: &mut Plan) {
    let lang = s.language.as_deref().unwrap_or("en").to_lowercase();
    let translated = original.metadata.translations.contains_key(&lang);
    let (mut fm, mut body) = split_raw(&plan.raw_after);

    for z in &s.zones {
        let edited = match (&z.image, z.changed) {
            (Some(_), _) => true, // compared below against the source file
            (None, Some(c)) => c,
            (None, None) => false,
        };
        if !edited {
            continue;
        }
        // A master's slide number is regenerated on every export.
        if z.zone == sldr_pptx::SLIDE_NUMBER_ZONE {
            continue;
        }
        if z.owner == "flavor" {
            plan.skipped.push((z.zone.clone(), "comes from the flavor (shared); edit the flavor to change it".into()));
            continue;
        }
        if z.owner == "render" {
            plan.skipped.push((z.zone.clone(), "is a picture of the rendered layout; edit the slide's markdown to change it".into()));
            continue;
        }
        match z.zone.as_str() {
            "headline" | "subheadline" | "footer" | "source" => {
                let key = match z.zone.as_str() { "headline" => "title", "subheadline" => "subtitle", k => k };
                let value = if key == "source" { strip_source_label(&z.value) } else { z.value.clone() };
                fm = if translated {
                    set_nested(&fm, &["translations", &lang, key], &value)
                } else {
                    set_top(&fm, key, &value)
                };
                plan.applied.push(format!("{key}{}", if translated { format!(" ({lang})") } else { String::new() }));
            }
            // A freeform block: a picture block compares its bytes like `image`,
            // a text block is replaced by its byte range.
            slot if slot.starts_with("block") && z.image.is_some() => {
                let n = slot.trim_start_matches("block").parse::<usize>().ok();
                match replace_image(original, &body, &lang, z, n) {
                    Ok(Some((b, name, bytes))) => {
                        body = b;
                        plan.new_media.push((name.clone(), bytes));
                        plan.applied.push(format!("{slot} image → media/{name}"));
                    }
                    Ok(None) => {}
                    Err(why) => plan.skipped.push((slot.to_string(), why)),
                }
            }
            slot if slot.starts_with("block") => match replace_block(&body, &lang, slot, &z.value) {
                Ok(b) => {
                    body = b;
                    plan.applied.push(format!("{slot} text"));
                }
                Err(e) => plan.skipped.push((z.zone.clone(), e)),
            },
            slot @ ("heading" | "content" | "left" | "right") => match replace_segment(&body, &lang, slot, &z.value) {
                Ok(b) => {
                    body = b;
                    plan.applied.push(format!("{slot} text"));
                }
                Err(why) => plan.skipped.push((slot.to_string(), why)),
            },
            "image" => match replace_image(original, &body, &lang, z, None) {
                Ok(Some((b, name, bytes))) => {
                    body = b;
                    plan.new_media.push((name.clone(), bytes));
                    plan.applied.push(format!("image → media/{name}"));
                }
                Ok(None) => {}
                Err(why) => plan.skipped.push(("image".into(), why)),
            },
            other => plan.skipped.push((other.to_string(), "no mapping back to the slide".into())),
        }
    }
    plan.raw_after = join_raw(&fm, &body);
}

fn strip_source_label(v: &str) -> String {
    // `[Source: label](url)` — the current export form.
    let v = match v.strip_prefix('[').and_then(|i| i.strip_suffix(')')).and_then(|b| b.rsplit_once("](")) {
        Some((text, _url)) => text,
        None => v,
    };
    let body = v.strip_prefix("Source: ").or_else(|| v.strip_prefix("Quelle: ")).unwrap_or(v);
    match body.strip_suffix(')').and_then(|b| b.rsplit_once(" (")) {
        Some((text, url)) if url.starts_with("http") => text.to_string(),
        _ => body.to_string(),
    }
}

/// Replace the image reference in the image segment (or in freeform block
/// `block`, 1-based) when PowerPoint carries different bytes than the file it
/// points at. Alt text is kept.
fn replace_image(
    original: &Slide,
    body: &str,
    lang: &str,
    z: &ImportedZone,
    block: Option<usize>,
) -> std::result::Result<Option<(String, String, Vec<u8>)>, String> {
    let img = z.image.as_ref().ok_or("no image bytes")?;
    let range = lang_block(body, lang);
    let block_txt = &body[range.clone()];
    // The segment holding the reference, and where it starts in `body`.
    let (seg, seg_start) = match block {
        Some(n) => {
            let blocks = sldr_renderer::split_blocks(block_txt).ok_or("the slide has no ::block:: markers")?;
            let b = blocks.get(n.wrapping_sub(1)).ok_or_else(|| format!("the slide has no block{n}"))?;
            (b.markdown.clone(), range.start + b.range.start)
        }
        None => (
            sldr_renderer::split_segments(block_txt).image.or_else(|| sldr_renderer::split_segments(block_txt).content).unwrap_or_default(),
            range.start,
        ),
    };
    let src = sldr_core::media::references(&seg).into_iter().next().ok_or("the slide has no image reference to replace")?;
    let dir = original.path.parent().ok_or("slide has no folder")?;
    if std::fs::read(dir.join(&src)).is_ok_and(|old| old == img.bytes) {
        return Ok(None); // same picture
    }
    let stem = original.name.as_str();
    let ext = Path::new(&img.file_name).extension().and_then(|e| e.to_str()).unwrap_or("png");
    let name = (1..)
        .map(|n| format!("{stem}-pptx-{n}.{ext}"))
        .find(|n| !dir.join("media").join(n).exists())
        .unwrap_or_else(|| format!("{stem}-pptx.{ext}"));
    let at = seg_start + body[seg_start..].find(src.as_str()).ok_or("image reference not found")?;
    let new_body = format!("{}media/{name}{}", &body[..at], &body[at + src.len()..]);
    Ok(Some((new_body, name, img.bytes.clone())))
}
