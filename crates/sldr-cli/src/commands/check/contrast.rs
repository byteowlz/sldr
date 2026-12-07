use csscolorparser::Color;
use sldr_core::flavor::{ColorScheme, Flavor};

fn luminance(c: &Color) -> f64 {
    let (r, g, b, _) = c.to_linear_rgba();
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
fn ratio(fg: Color, bg: &Color) -> f64 {
    let mix = |x, y| x * fg.a + y * (1.0 - fg.a);
    let a = luminance(&Color::new(
        mix(fg.r, bg.r),
        mix(fg.g, bg.g),
        mix(fg.b, bg.b),
        1.0,
    ));
    let b = luminance(bg);
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
fn scheme(name: &str, c: &ColorScheme, base: &ColorScheme, out: &mut Vec<String>) {
    let background = c
        .background
        .as_ref()
        .or(base.background.as_ref())
        .map(String::as_str)
        .unwrap_or("#0f172a");
    let Ok(bg) = background.parse::<Color>() else {
        out.push(format!("{name}.background: unsupported color {background}"));
        return;
    };
    if bg.a < 1.0 {
        out.push(format!(
            "{name}.background: contrast requires an opaque background"
        ));
        return;
    }
    for (token, value, min) in [
        ("text", c.text.as_ref().or(base.text.as_ref()), 4.5),
        (
            "text_dim",
            c.text_dim.as_ref().or(base.text_dim.as_ref()),
            3.0,
        ),
        ("accent", c.accent.as_ref().or(base.accent.as_ref()), 3.0),
        (
            "secondary",
            c.secondary.as_ref().or(base.secondary.as_ref()),
            3.0,
        ),
        (
            "border_bright",
            c.border_bright.as_ref().or(base.border_bright.as_ref()),
            1.5,
        ),
    ] {
        let Some(value) = value else {
            continue;
        };
        match value.parse::<Color>().map(|fg| ratio(fg, &bg)) {
            Ok(r) if r < min => out.push(format!(
                "{name}.{token}: {r:.2}:1 contrast against {background}; requires {min}:1"
            )),
            Err(_) => out.push(format!("{name}.{token}: unsupported color {value}")),
            _ => {}
        }
    }
}
pub(super) fn check(f: &Flavor, out: &mut Vec<String>) {
    scheme(&format!("{} [colors]", f.name), &f.colors, &f.colors, out);
    if let Some(dark) = &f.dark_colors {
        scheme(&format!("{} [dark_colors]", f.name), dark, &f.colors, out);
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn bundled_contrast() -> anyhow::Result<()> {
        let mut issues = Vec::new();
        for f in crate::flavors::FLAVORS {
            for file in f.files.iter().filter(|file| file.name == "flavor.toml") {
                super::check(&toml::from_str(file.content)?, &mut issues);
            }
        }
        anyhow::ensure!(issues.is_empty(), "{}", issues.join("\n"));
        Ok(())
    }
}
