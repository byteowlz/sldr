//! Opt-in authoring diagnostics. Never invoked by build/export.
mod contrast;
mod svg;
use super::build::{load_flavor, load_playlist, resolve_with_interactive};
use anyhow::{ensure, Result};
use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};
use sldr_core::{
    config::Config,
    flavor::FlavorCollection,
    fuzzy::SldrMatcher,
    slide::{Slide, SlideCollection},
};

pub fn run(playlist: Option<&str>, flavor: Option<&str>, strict: bool) -> Result<()> {
    let config = Config::load()?;
    let library = SlideCollection::load_from_dir(&config.slide_dir())?;
    let mut diagnostics = Vec::new();
    let playlist = playlist
        .map(|name| load_playlist(&config, name))
        .transpose()?;
    if let Some(deck) = &playlist {
        let matcher = SldrMatcher::new(config.matching.clone());
        for name in &deck.slides {
            if let Some(slide) = resolve_with_interactive(&matcher, name, &library)? {
                check_slide(&slide, &mut diagnostics)?;
            }
        }
    } else {
        for slide in &library.slides {
            check_slide(slide, &mut diagnostics)?;
        }
    }
    if let Some(name) = flavor.or_else(|| {
        playlist
            .as_ref()
            .map(|p| p.flavor.as_deref().unwrap_or(&config.config.default_flavor))
    }) {
        contrast::check(&load_flavor(&config, name)?, &mut diagnostics);
    } else {
        for f in FlavorCollection::load_from_dirs(&config.flavor_dirs())?.flavors {
            contrast::check(&f, &mut diagnostics);
        }
    }
    diagnostics.sort();
    diagnostics.dedup();
    for diagnostic in &diagnostics {
        println!("{diagnostic}");
    }
    println!("{} diagnostic(s)", diagnostics.len());
    ensure!(!strict || diagnostics.is_empty(), "theme check failed");
    Ok(())
}

fn check_slide(slide: &Slide, out: &mut Vec<String>) -> Result<()> {
    let source = std::fs::read_to_string(&slide.path)?;
    let prefix = source.trim_end().strip_suffix(&slide.content).unwrap_or("");
    let offset = prefix.bytes().filter(|b| *b == b'\n').count();
    let mut fence = None;
    let mut xml = String::new();
    for (event, span) in Parser::new(&slide.content).into_offset_iter() {
        let line = || {
            1 + offset
                + slide.content[..span.start]
                    .bytes()
                    .filter(|b| *b == b'\n')
                    .count()
        };
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))
                if info.split([' ', '{']).next() == Some("svg") =>
            {
                fence = Some(line() + 1);
                xml.clear();
            }
            Event::Text(s) if fence.is_some() => xml.push_str(&s),
            Event::End(TagEnd::CodeBlock) => {
                if let Some(start) = fence.take() {
                    svg::check(&xml, |row, msg| {
                        out.push(format!(
                            "{}:{}: {msg}",
                            slide.relative_path,
                            start + row - 1
                        ))
                    });
                }
            }
            Event::Start(Tag::Image { dest_url, .. })
                if dest_url
                    .split(['?', '#'])
                    .next()
                    .is_some_and(|p| p.to_ascii_lowercase().ends_with(".svg")) =>
            {
                out.push(format!(
                    "{}:{}: external SVG cannot inherit flavor tokens: {dest_url}",
                    slide.relative_path,
                    line()
                ))
            }
            _ => {}
        }
    }
    Ok(())
}
