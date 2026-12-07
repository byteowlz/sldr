use cssparser::{Delimiter, Parser, ParserInput, Token};

fn paint(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "fill" | "stroke" | "stop-color" | "flood-color" | "color"
    )
}
fn themed(value: &str) -> bool {
    let mut input = ParserInput::new(value);
    let mut p = Parser::new(&mut input);
    let state = p.state();
    let ok = if let Ok(url) = p.try_parse(|p| p.expect_url()) {
        url.starts_with('#') && url.len() > 1
    } else if let Ok(id) = p.try_parse(|p| p.expect_ident_cloned()) {
        matches!(
            id.to_ascii_lowercase().as_str(),
            "currentcolor" | "none" | "transparent" | "inherit"
        )
    } else {
        p.reset(&state);
        p.try_parse(|p| p.expect_function_matching("var")).is_ok()
            && p.parse_nested_block::<_, _, ()>(|p| {
                let id = p.expect_ident()?;
                if !id.starts_with("--sldr-") || id.len() == 7 {
                    return Err(p.new_custom_error(()));
                }
                if !p.is_exhausted() {
                    p.expect_comma()?;
                    while p.next().is_ok() {}
                }
                Ok(())
            })
            .is_ok()
    };
    if p.try_parse(|p| p.expect_delim('!')).is_ok() && p.expect_ident_matching("important").is_err()
    {
        return false;
    }
    ok && p.is_exhausted()
}

fn declarations(p: &mut Parser<'_, '_>, inside_rule: bool, report: &mut impl FnMut(usize, String)) {
    while let Ok(token) = p.next().cloned() {
        let row = p.current_source_location().line as usize;
        match token {
            Token::CurlyBracketBlock => {
                let _ = p.parse_nested_block::<_, _, ()>(|p| {
                    declarations(p, true, report);
                    Ok(())
                });
            }
            Token::Ident(name)
                if inside_rule && paint(&name) && p.try_parse(|p| p.expect_colon()).is_ok() =>
            {
                let start = p.position();
                let _ = p.parse_until_before::<_, _, ()>(Delimiter::Semicolon, |p| {
                    while p.next().is_ok() {}
                    let value = p.slice_from(start).trim();
                    if !themed(value) {
                        report(row, format!("{name}: {value} is not a flavor token"));
                    }
                    Ok(())
                });
            }
            _ => {}
        }
    }
}

pub(super) fn check(xml: &str, mut report: impl FnMut(usize, String)) {
    let doc = match roxmltree::Document::parse(xml) {
        Ok(doc) => doc,
        Err(e) => {
            report(e.pos().row as usize, format!("invalid SVG XML: {e}"));
            return;
        }
    };
    for node in doc.descendants().filter(|n| n.is_element()) {
        if node.ancestors().any(|a| {
            a.attribute("data-fixed-colors")
                .is_some_and(|s| !s.trim().is_empty())
        }) {
            continue;
        }
        let mut css = |text: &str, pos: usize, inline: bool| {
            let row = doc.text_pos_at(pos).row as usize;
            declarations(
                &mut Parser::new(&mut ParserInput::new(text)),
                inline,
                &mut |line, msg| report(row + line, msg),
            );
        };
        if node.tag_name().name() == "style" {
            for n in node.children().filter(|n| n.is_text()) {
                css(n.text().unwrap_or(""), n.range().start, false);
            }
        }
        if let Some(a) = node.attribute_node("style") {
            css(a.value(), a.range_value().start, true);
        }
        for a in node.attributes().filter(|a| paint(a.name())) {
            if !themed(a.value()) {
                report(
                    doc.text_pos_at(a.range().start).row as usize,
                    format!("{}: {} is not a flavor token", a.name(), a.value()),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn svg_colors_and_source_rows() -> anyhow::Result<()> {
        let mut issues = Vec::new();
        check(
            r##"<svg>
<g fill="var(--sldr-text,#111)" stroke="url(#paint)"/>
<g data-fixed-colors="brand"><text fill="blue"/></g>
<text fill="#def"/>
<style>.fill:hover { stroke: red; fill: currentColor }</style>
<path style="color: navy !important"/>
</svg>"##,
            |row, msg| issues.push((row, msg)),
        );
        anyhow::ensure!(issues.iter().map(|(r, _)| *r).eq([4, 5, 6]), "{issues:?}");
        issues.clear();
        check("<svg>", |r, m| issues.push((r, m)));
        anyhow::ensure!(issues.len() == 1 && issues[0].1.contains("invalid SVG"));
        Ok(())
    }
}
