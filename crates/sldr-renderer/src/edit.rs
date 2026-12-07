//! Writing a zone's text back into a slide file (ADR-0011).
//!
//! The zone document says which file owns each region; these functions make
//! the actual edit, changing only the lines that hold the region's text.
//! Frontmatter keys are replaced in place (quoting and neighbouring keys
//! kept); body regions are replaced inside their `::lang:xx::` block and
//! `::left::`/`::content::`/... segment. Everything else in the file stays
//! byte-for-byte as it was.
//!
//! `sldr import --apply` (PowerPoint edits) and the Studio editor both call
//! these, so a region writes back the same way from either surface.

use sldr_core::slide::Slide;

use crate::markdown::{split_blocks, split_segments};

/// Quote a frontmatter scalar only when YAML needs it.
#[must_use]
pub fn yaml_value(s: &str) -> String {
    let needs_quote = s.contains([':', '#', '\n', '\r'])
        || s.starts_with(['-', '[', '{', '*', '&', '!', '|', '>', '\'', '"', '@', '`'])
        || s.trim() != s;
    if needs_quote {
        format!(
            "\"{}\"",
            s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r")
        )
    } else {
        s.to_string()
    }
}

/// Split a slide file into (frontmatter without fences, body).
#[must_use]
pub fn split_raw(raw: &str) -> (String, String) {
    if let Some(rest) = raw.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---\n") {
            return (rest[..=end].to_string(), rest[end + 5..].to_string());
        }
        if let Some(stripped) = rest.strip_suffix("\n---") {
            return (format!("{stripped}\n"), String::new());
        }
    }
    (String::new(), raw.to_string())
}

/// Inverse of [`split_raw`].
#[must_use]
pub fn join_raw(fm: &str, body: &str) -> String {
    if fm.is_empty() {
        body.to_string()
    } else {
        format!("---\n{fm}---\n{body}")
    }
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Replace `key: ...` at the given indent within `lines[start..end]`, or insert
/// it at `end`. A block scalar's continuation lines are replaced too.
fn set_in(lines: &mut Vec<String>, start: usize, end: usize, indent: usize, key: &str, value: &str) {
    let prefix = format!("{}{key}:", " ".repeat(indent));
    let existing = (start..end).find(|&i| lines[i].starts_with(&prefix) && indent_of(&lines[i]) == indent);
    // Keep the author's quoting: a value that was double-quoted stays so.
    let was_quoted = existing.is_some_and(|i| lines[i][prefix.len()..].trim_start().starts_with('"'));
    let rendered = yaml_value(value);
    let rendered = if was_quoted && !rendered.starts_with('"') {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        rendered
    };
    let line = format!("{}{key}: {rendered}", " ".repeat(indent));
    if let Some(i) = existing {
        let mut j = i + 1;
        while j < end && (lines[j].trim().is_empty() || indent_of(&lines[j]) > indent) {
            j += 1;
        }
        lines.splice(i..j, [line]);
    } else {
        lines.insert(end, line);
    }
}

/// Set a top-level frontmatter key, in place when it exists.
#[must_use]
pub fn set_top(fm: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = fm.lines().map(String::from).collect();
    let n = lines.len();
    set_in(&mut lines, 0, n, 0, key, value);
    lines.join("\n") + "\n"
}

/// `translations: / <lang>: / <key>: value`, creating missing levels.
#[must_use]
pub fn set_nested(fm: &str, path: &[&str], value: &str) -> String {
    let mut lines: Vec<String> = fm.lines().map(String::from).collect();
    let (mut start, mut end, mut indent) = (0usize, lines.len(), 0usize);
    for (depth, seg) in path.iter().enumerate() {
        if depth == path.len() - 1 {
            set_in(&mut lines, start, end, indent, seg, value);
            break;
        }
        let head = format!("{}{seg}:", " ".repeat(indent));
        let found = (start..end).find(|&i| lines[i].starts_with(&head) && indent_of(&lines[i]) == indent);
        let at = if let Some(i) = found {
            i
        } else {
            lines.insert(end, head.clone());
            end
        };
        let child = indent + 2;
        let mut stop = at + 1;
        while stop < lines.len() && (lines[stop].trim().is_empty() || indent_of(&lines[stop]) >= child) {
            stop += 1;
        }
        start = at + 1;
        end = stop;
        indent = child;
    }
    lines.join("\n") + "\n"
}

/// Byte range of the `::lang:<lang>::` block in `body`, or the whole body
/// when the slide has no language blocks.
#[must_use]
pub fn lang_block(body: &str, lang: &str) -> std::ops::Range<usize> {
    let marker = format!("::lang:{lang}::");
    match body.find(&marker) {
        Some(at) => {
            let start = at + marker.len();
            let end = body[start..].find("::lang:").map_or(body.len(), |e| start + e);
            start..end
        }
        None => 0..body.len(),
    }
}

/// Replace one body segment (`heading`, `content`, `left`, `right`) inside the
/// language block for `lang`.
///
/// # Errors
/// When the segment is missing or its text occurs more than once.
pub fn replace_segment(body: &str, lang: &str, slot: &str, value: &str) -> Result<String, String> {
    let range = lang_block(body, lang);
    let block = &body[range.clone()];
    let seg = split_segments(block);
    let old = match slot {
        "heading" => seg.heading,
        "content" => seg.content,
        "left" => seg.left,
        "right" => seg.right,
        _ => None,
    }
    .filter(|s| !s.is_empty())
    .ok_or_else(|| format!("the slide has no {slot} segment to replace"))?;
    let mut hits = block.match_indices(old.as_str());
    let at = match (hits.next(), hits.next()) {
        (Some((at, _)), None) => range.start + at,
        _ => return Err(format!("could not locate the {slot} segment unambiguously")),
    };
    Ok(format!("{}{}{}", &body[..at], value.trim(), &body[at + old.len()..]))
}

/// Replace one freeform block's markdown (`block3` is the third `::block ...::`),
/// found by its byte range, so identical blocks never collide.
///
/// # Errors
/// When the slot is not a block name or the slide has no such block.
pub fn replace_block(body: &str, lang: &str, slot: &str, value: &str) -> Result<String, String> {
    let n: usize = slot.trim_start_matches("block").parse().map_err(|_| format!("unknown zone {slot}"))?;
    let range = lang_block(body, lang);
    let blocks = split_blocks(&body[range.clone()]).ok_or("the slide has no ::block:: markers")?;
    let b = blocks
        .get(n.checked_sub(1).ok_or("block numbers start at 1")?)
        .ok_or_else(|| format!("the slide has no {slot}"))?;
    let (start, end) = (range.start + b.range.start, range.start + b.range.end);
    Ok(format!("{}{}{}", &body[..start], value.trim(), &body[end..]))
}

/// The frontmatter key a text zone is written to, if it is a chrome zone.
#[must_use]
pub fn chrome_key(zone: &str) -> Option<&'static str> {
    match zone {
        "headline" => Some("title"),
        "subheadline" => Some("subtitle"),
        "footer" => Some("footer"),
        "source" => Some("source"),
        _ => None,
    }
}

/// Write `value` into the text zone `zone` of `slide`, as seen in language
/// `lang` (`None` means the deck default), and return the new file.
///
/// The edit goes exactly where the renderer reads that language from:
///
/// - chrome zones (headline, subheadline, footer, source) into the top-level
///   frontmatter when `lang` is the slide's own language, else into
///   `translations.<lang>`;
/// - body zones into the `::lang:<lang>::` block when the body has language
///   blocks, else into the body when `lang` is the slide's own language.
///
/// A language the slide has no version of is refused rather than silently
/// overwriting the source language: creating a translation is an explicit
/// act, not a side effect of typing.
///
/// # Errors
/// A human-readable reason when the zone has no text to write to.
pub fn write_zone_text(
    slide: &Slide,
    raw: &str,
    lang: Option<&str>,
    deck_default: &str,
    zone: &str,
    value: &str,
) -> Result<String, String> {
    let own = slide.metadata.lang.as_deref().unwrap_or(deck_default).to_lowercase();
    let target = lang.unwrap_or(deck_default).to_lowercase();
    let (fm, body) = split_raw(raw);

    if let Some(key) = chrome_key(zone) {
        let fm = if target == own {
            set_top(&fm, key, value)
        } else if slide.metadata.translations.contains_key(&target) {
            set_nested(&fm, &["translations", &target, key], value)
        } else {
            return Err(format!("the slide has no {target} version; create the translation first"));
        };
        return Ok(join_raw(&fm, &body));
    }

    let languages = sldr_core::lang::available_languages(&body);
    if languages.is_empty() {
        if target != own {
            return Err(format!("the slide body has no {target} version; create the translation first"));
        }
    } else if !languages.iter().any(|l| l.eq_ignore_ascii_case(&target)) {
        return Err(format!("the slide body has no {target} version; create the translation first"));
    }
    let body = if zone.starts_with("block") {
        replace_block(&body, &target, zone, value)?
    } else if matches!(zone, "heading" | "content" | "left" | "right") {
        replace_segment(&body, &target, zone, value)?
    } else {
        return Err(format!("zone {zone} has no text in the slide"));
    };
    Ok(join_raw(&fm, &body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{ensure, Result};

    fn slide(raw: &str) -> Slide {
        Slide::from_str("s", "s.md", raw)
    }

    #[test]
    fn top_level_key_is_replaced_in_place() -> Result<()> {
        let fm = "title: Old\nlayout: framed\n";
        ensure!(set_top(fm, "title", "New: yes") == "title: \"New: yes\"\nlayout: framed\n");
        ensure!(set_top(fm, "subtitle", "S") == "title: Old\nlayout: framed\nsubtitle: S\n");
        Ok(())
    }

    #[test]
    fn nested_translation_is_replaced_or_created() -> Result<()> {
        let fm = "title: Hello\ntranslations:\n  de:\n    title: Hallo\n    source: Q\nlayout: framed\n";
        let out = set_nested(fm, &["translations", "de", "title"], "Servus");
        ensure!(out == "title: Hello\ntranslations:\n  de:\n    title: Servus\n    source: Q\nlayout: framed\n", "{out}");
        let quoted = set_nested("translations:\n  de:\n    title: \"Alt\"\n", &["translations", "de", "title"], "Neu");
        ensure!(quoted == "translations:\n  de:\n    title: \"Neu\"\n", "{quoted}");
        let out = set_nested("title: Hello\n", &["translations", "fr", "title"], "Bonjour");
        ensure!(out == "title: Hello\ntranslations:\n  fr:\n    title: Bonjour\n", "{out}");
        Ok(())
    }

    #[test]
    fn segment_replaced_only_in_its_language_block() -> Result<()> {
        let body = "::lang:en::\n::content::\nold text\n::image::\n![a](media/x.png)\n\n::lang:de::\n::content::\nalter Text\n::image::\n![b](media/x.png)\n";
        let out = replace_segment(body, "en", "content", "new text").map_err(anyhow::Error::msg)?;
        ensure!(out.contains("::content::\nnew text\n::image::") && out.contains("alter Text"), "{out}");
        let out = replace_segment(body, "de", "content", "neuer Text").map_err(anyhow::Error::msg)?;
        ensure!(out.contains("neuer Text") && out.contains("old text"), "{out}");
        Ok(())
    }

    #[test]
    fn plain_body_segment_replacement() -> Result<()> {
        let body = "\n- a\n- b\n";
        ensure!(replace_segment(body, "en", "content", "- c").map_err(anyhow::Error::msg)? == "\n- c\n");
        ensure!(replace_segment(body, "en", "left", "x").is_err());
        ensure!(replace_segment("- a\n- a\n", "en", "content", "x").is_ok(), "the whole segment is one match");
        Ok(())
    }

    #[test]
    fn raw_split_round_trips() -> Result<()> {
        let raw = "---\ntitle: T\n---\nbody\n";
        let (fm, body) = split_raw(raw);
        ensure!((fm.as_str(), body.as_str()) == ("title: T\n", "body\n"));
        ensure!(join_raw(&fm, &body) == raw);
        Ok(())
    }

    #[test]
    fn zone_edits_land_in_the_language_they_were_made_in() -> Result<()> {
        let raw = "---\ntitle: Hello\nlang: en\ntranslations:\n  de:\n    title: Hallo\n---\n::lang:en::\nEnglish body\n::lang:de::\nDeutscher Text\n";
        let s = slide(raw);
        let en = write_zone_text(&s, raw, Some("en"), "en", "headline", "Hi").map_err(anyhow::Error::msg)?;
        ensure!(en.contains("title: Hi\nlang: en") && en.contains("    title: Hallo"), "{en}");
        let de = write_zone_text(&s, raw, Some("de"), "en", "headline", "Servus").map_err(anyhow::Error::msg)?;
        ensure!(de.contains("title: Hello") && de.contains("    title: Servus"), "{de}");
        let body = write_zone_text(&s, raw, Some("de"), "en", "content", "Neu").map_err(anyhow::Error::msg)?;
        ensure!(body.contains("English body") && body.contains("::lang:de::\nNeu"), "{body}");
        ensure!(write_zone_text(&s, raw, Some("fr"), "en", "headline", "Salut").is_err(), "no fr version: refused");
        ensure!(write_zone_text(&s, raw, Some("fr"), "en", "content", "Salut").is_err(), "no fr body: refused");
        Ok(())
    }

    #[test]
    fn a_body_without_language_blocks_belongs_to_the_slide_language() -> Result<()> {
        let raw = "---\ntitle: T\n---\nOnly body\n";
        let s = slide(raw);
        let out = write_zone_text(&s, raw, None, "en", "content", "New body").map_err(anyhow::Error::msg)?;
        ensure!(out == "---\ntitle: T\n---\nNew body\n", "{out}");
        ensure!(write_zone_text(&s, raw, Some("de"), "en", "content", "Neu").is_err(), "would overwrite English");
        ensure!(write_zone_text(&s, raw, None, "en", "image", "x").is_err(), "not a text zone");
        Ok(())
    }
}
