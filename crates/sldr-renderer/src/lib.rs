//! sldr-renderer - Compile markdown slides into self-contained HTML
//!
//! This crate takes parsed slides, layouts, and flavors from sldr-core
//! and compiles them into a single HTML file with all CSS and JS inlined.
//!
//! # Flavor embedding
//!
//! - Single flavor (default): one `<style data-flavor>` block, no selector UI
//! - Multi-flavor: multiple `<style data-flavor>` blocks, presenter shows dropdown
//!
//! # Architecture
//!
//! ```text
//! Slide .md -> parse_frontmatter -> pulldown-cmark -> syntect -> HTML fragment
//!                                                                     |
//! Flavor .toml -> to_css_variables() -> <style data-flavor>           |
//!                                                       \            |
//!                                                        +-> HtmlRenderer::render()
//!                                                       /            |
//! base.css + presenter.js (include_str!)  -------------+             |
//!                                                                     v
//!                                                          Single .html file
//! ```

pub mod media;
pub mod markdown;
pub mod pptx;
mod render;
pub mod fonts;
pub mod sample;
pub mod layout;
pub mod zones;
pub mod candidates;
pub mod edit;

pub use layout::{
    builtin_layout_names, builtin_layout_source, emit_zone, parse_zones, replace_zone_block,
    LayoutDef, LayoutRegistry, Zone, ZoneRep,
};
pub use markdown::{split_blocks, split_segments, strip_stray_markers, Block, MarkdownSegments};
pub use candidates::{layout_candidates, Candidate};
pub use zones::{zone_document, Binding, Geometry, Unbound, Writes, ZoneDocument, ZoneEntry, ZoneOpts};
pub use media::ImageMode;
pub use render::{mermaid_js, HtmlRenderer, RenderConfig};
pub use sample::{render_sample, SampleSlide, SAMPLE_SLIDES};
