//! sldr CLI - Markdown presentation manager
//!
//! This is a CLI application, so stdout/stderr output is expected and legitimate.
#![expect(
    clippy::print_stdout,
    reason = "CLI application uses stdout for user output"
)]

mod commands;
mod flavors;
mod reference;
mod scaffolds;

use clap::{Parser, Subcommand};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

/// `0.9.1 (879be1f2a 2026-10-01)`: version plus the commit it was built from,
/// so a stale install is visible at a glance.
const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (", env!("SLDR_GIT_HASH"), " ", env!("SLDR_GIT_DATE"), ")");

#[derive(Parser)]
#[command(name = "sldr")]
#[command(author, version = VERSION, about = "Markdown presentations - self-contained HTML output")]
#[command(propagate_version = true)]
struct Cli {
    /// Enable debug logging
    #[arg(long, global = true)]
    debug: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Review changes assistants propose: list, keep or revert them
    Proposal {
        #[command(subcommand)]
        command: ProposalCommands,
    },
    /// Check SVG theme compatibility and flavor contrast (no build or file changes).
    Check {
        /// Playlist to check; omit to check the library.
        playlist: Option<String>,
        #[arg(long)]
        flavor: Option<String>,
        /// Fail if any diagnostics are found.
        #[arg(long)]
        strict: bool,
    },
    /// Build a presentation from a playlist
    Build {
        /// Name of the playlist to build
        playlist: String,

        /// Flavor to apply (overrides playlist default)
        #[arg(short, long)]
        flavor: Option<String>,

        /// Language to build (slides with ::lang:xx:: blocks; overrides
        /// the playlist's default_lang)
        #[arg(short, long)]
        lang: Option<String>,

        /// Export to PDF after building
        #[arg(long)]
        pdf: bool,

        /// Export to PPTX after building
        #[arg(long)]
        pptx: bool,

        /// Output directory (overrides config)
        #[arg(short, long)]
        output: Option<String>,

        /// Inline all media as data URIs into one universal HTML file
        /// (default output is a presentation directory with media siblings
        /// in assets/ â the browser-native form)
        #[arg(long)]
        single_file: bool,
    },

    /// Add slides to a presentation playlist
    Add {
        /// Name of the presentation/playlist to modify
        presentation: String,

        /// Slides to add (comma-separated)
        slides: String,

        /// Insert at specific position (default: append)
        #[arg(short, long)]
        position: Option<usize>,
    },

    /// Remove slides from a presentation playlist
    #[command(name = "rm")]
    Remove {
        /// Name of the presentation/playlist to modify
        presentation: String,

        /// Slides to remove (comma-separated, or use --interactive)
        slides: Option<String>,

        /// Interactively select slides to remove
        #[arg(short, long)]
        interactive: bool,
    },

    /// Open a built presentation in the browser
    Open {
        /// Name of the presentation to open
        presentation: String,

        /// Port (unused, kept for backwards compat)
        #[arg(short, long, hide = true)]
        port: Option<String>,

        /// Rebuild presentation before opening
        #[arg(long)]
        rebuild: bool,
    },

    /// Export a presentation to PDF or PowerPoint
    Export {
        /// Playlist to export (omit only with --template, which is
        /// flavor-scoped)
        playlist: Option<String>,

        /// Flavor to apply
        #[arg(short, long)]
        flavor: Option<String>,

        /// Output file path (default: <output_dir>/<playlist>.<ext>)
        #[arg(short, long)]
        output: Option<String>,

        /// Language(s) to render (comma list). PDF/PPTX can't toggle language,
        /// so multiple languages export one file per language
        /// (deck.de.pdf, deck.en.pdf).
        #[arg(short, long)]
        lang: Option<String>,

        /// Export format: pdf, pptx or png (one image per slide, per language)
        #[arg(long, default_value = "pdf")]
        format: String,

        /// PNG only: pixel scale (1 = 1920Ã1080, 2 = 3840Ã2160)
        #[arg(long, default_value_t = 1.0)]
        scale: f64,

        /// PPTX only: emit an editable *template* (theme + masters + layouts,
        /// no slides) for the flavor, instead of the deck
        #[arg(long)]
        template: bool,

        /// PPTX only: use the lossy screenshot-per-slide path instead of the
        /// native editable export (fallback for un-annotated layouts)
        #[arg(long)]
        flatten: bool,

        /// PPTX only: place the slides on a real PowerPoint master's own layouts
        /// and placeholders, per this mapping file (see `sldr master <file.pptx>
        /// --skeleton`). Pasting them into decks on that master keeps their layout.
        #[arg(long, value_name = "MAP.toml")]
        master_map: Option<String>,

        #[command(flatten)]
        interchange: commands::interchange::Options,
    },

    /// Inventory a PowerPoint master (.pptx/.potx): slide masters, layouts and
    /// their placeholders — what a `--master-map` is written against
    Master {
        /// The master .pptx / .potx
        file: String,

        /// Print a mapping skeleton (TOML) to fill in instead of the inventory
        #[arg(long)]
        skeleton: bool,

        /// Print the inventory as JSON
        #[arg(long)]
        json: bool,
    },

    /// Import a sldr-generated .pptx back into slide markdown (round-trip)
    Import {
        /// Path to the .pptx file to import
        file: String,

        /// Output directory for slides (default: <slide_dir>/imported)
        #[arg(short, long, conflicts_with = "apply")]
        out: Option<String>,

        /// Write edits made in PowerPoint back into the ORIGINAL slides: only
        /// zones changed since export, into the right frontmatter field or
        /// language/segment block; flavor-owned zones are never written
        #[arg(long)]
        apply: bool,

        /// With --apply: show what would change without writing
        #[arg(long, requires = "apply")]
        dry_run: bool,

        #[command(flatten)]
        interchange: commands::interchange::Options,
    },

    /// Watch a presentation for changes and live-reload in browser
    Watch {
        /// Name of the playlist to watch
        playlist: String,

        /// Flavor to apply
        #[arg(short, long)]
        flavor: Option<String>,

        /// Port for the dev server (default: from config or 3030)
        #[arg(short, long)]
        port: Option<u16>,

        /// Address to bind (use 0.0.0.0 to expose on the network)
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
    },

    /// Preview a single slide quickly in the browser
    Preview {
        /// Slide to preview (name or path)
        slide: String,

        /// Port (unused, kept for backwards compat)
        #[arg(short, long, hide = true)]
        port: Option<String>,
    },

    /// Interactive visual flavor builder (opens in browser)
    #[command(name = "flavor", visible_aliases = ["flavor-build", "flavour"])]
    FlavorBuilder {
        /// Existing flavor to load as starting point
        #[arg(short, long)]
        name: Option<String>,

        /// Port for the builder server
        #[arg(short, long, default_value = "3031")]
        port: u16,

        /// Address to bind (use 0.0.0.0 to expose on the network)
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
    },

    /// Run a long-lived HTTP daemon that exposes sldr to external agents.
    ///
    /// External tools (web-to-slide pipelines, MCP servers, custom scripts)
    /// drive sldr over HTTP instead of forking the CLI per call. Boundary:
    /// sldr handles slide/playlist/asset CRUD + rendering. It does NOT fetch
    /// URLs, OCR, or summarize content â those are agent jobs.
    ///
    /// Endpoints are listed at GET / (the root URL).
    Serve {
        /// Port to listen on
        #[arg(short, long, default_value = "3032")]
        port: u16,

        /// Open the API landing page in the browser on start
        #[arg(long)]
        open: bool,

        /// Address to bind (use 0.0.0.0 to expose on the network)
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
    },

    /// Render the bundled sample deck against a flavor and open it.
    ///
    /// The sample deck is a canonical set of placeholder slides exercising
    /// every major layout â useful for evaluating a flavor visually without
    /// authoring real content. Same artifact also powers the flavor builder
    /// gallery and the agent slide catalog (GET /api/sample on `sldr serve`).
    Sample {
        /// Flavor to render the sample with
        #[arg(short, long, default_value = "default")]
        flavor: String,

        /// Write to a specific path instead of a temp file
        #[arg(short, long)]
        output: Option<std::path::PathBuf>,

        /// Don't open the browser, just print the output path
        #[arg(long)]
        no_open: bool,
    },

    /// List available slides, presentations, or flavors
    #[command(name = "ls")]
    List {
        /// What to list: slides, presentations, playlists, flavors, scaffolds, layouts
        #[arg(default_value = "slides")]
        what: String,

        /// Show detailed information
        #[arg(short, long)]
        long: bool,

        /// Output as JSON (for machine parsing)
        #[arg(long)]
        json: bool,
    },

    /// Print the raw source of a layout or flavor (what the name resolves to)
    ///
    /// `ls` lists names; `show` prints the actual source â the authored
    /// layout `.html` or flavor `.toml` â honoring the same resolution order
    /// as a build (user library/config dirs override built-ins). Source to
    /// stdout (pipeable), origin to stderr. For learning the format, copying
    /// a starting point, or seeing what a name really resolves to.
    Show {
        /// What to show: layout or flavor
        what: String,

        /// Name of the layout or flavor (fuzzy-matched)
        name: String,

        /// Output as JSON ({kind, name, origin, source})
        #[arg(long)]
        json: bool,
    },

    /// The agent skill for driving sldr, embedded in this binary so it always
    /// matches the CLI. `sldr skill` prints it; `sldr skill install` puts it
    /// where agents load skills (~/.agents/skills, ~/.claude/skills).
    Skill {
        #[command(subcommand)]
        command: Option<SkillCommands>,
    },

    /// Library media: list every image/video with the slides that use it,
    /// or store a file beside the slide that will reference it.
    Media {
        #[command(subcommand)]
        command: MediaCommands,
    },

    /// Rank every layout by fit for a slide: what each would hide, fold into
    /// the plain content slot, or leave empty. Arithmetic over slots, not a
    /// recommendation â the visual layout picker shows the same list.
    LayoutsFor {
        /// Slide (name, fuzzy name, or path)
        slide: String,

        /// Language to resolve the body for
        #[arg(long)]
        lang: Option<String>,

        /// Show only the best N
        #[arg(long)]
        limit: Option<usize>,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Where-used: which playlists reference a slide (and when it was last
    /// touched in git), or `--layout <name>` for which slides use a layout.
    /// The blast radius to look at before editing something shared.
    Where {
        /// Slide (name, fuzzy name, or path)
        slide: Option<String>,

        /// Ask about a layout instead of a slide
        #[arg(long, conflicts_with = "slide")]
        layout: Option<String>,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Print a slide's zone document: every region its layout declares, what
    /// fills it (frontmatter field, markdown segment, image, flavor field), and
    /// which file an edit writes to. The one-door view of what a visual editor
    /// shows; nothing is written. `--json` for the structured form.
    Zones {
        /// Slide (name, fuzzy name, or path)
        slide: String,

        /// Use this layout instead of the slide's `layout` field
        #[arg(long)]
        layout: Option<String>,

        /// Flavor to resolve style chrome against (default: config default_flavor)
        #[arg(long)]
        flavor: Option<String>,

        /// Language to resolve body and chrome for
        #[arg(long)]
        lang: Option<String>,

        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Search slides by content, tags, or metadata
    Search {
        /// Search query
        query: String,

        /// Filter by tags (comma-separated)
        #[arg(short, long)]
        tags: Option<String>,

        /// Filter by topic
        #[arg(long)]
        topic: Option<String>,

        /// Show detailed information
        #[arg(short, long)]
        long: bool,

        /// Output as JSON (for machine parsing)
        #[arg(long)]
        json: bool,
    },

    /// Pack a playlist with its slides, flavors, layouts, and media into
    /// a portable .sldr bundle (a plain zip)
    Bundle {
        /// Name of the playlist to bundle
        playlist: String,

        /// Flavor embed set (comma list; overrides playlist default)
        #[arg(short, long)]
        flavor: Option<String>,

        /// Language embed set (comma list)
        #[arg(short, long)]
        lang: Option<String>,

        /// Output file (defaults to <playlist>.sldr)
        #[arg(short, long)]
        output: Option<String>,
    },

    /// Create a new slide
    New {
        /// Name for the new slide
        name: String,

        /// Scaffold to use
        #[arg(short, long)]
        scaffold: Option<String>,

        /// Subdirectory within slides folder
        #[arg(short, long)]
        dir: Option<String>,
    },

    /// Show or edit configuration
    Config {
        /// Configuration key to show/set
        key: Option<String>,

        /// Value to set
        value: Option<String>,

        /// Open config file in editor
        #[arg(short, long)]
        edit: bool,
    },

    /// Initialize sldr directories and configuration
    Init {
        /// Initialize globally (~/.config/sldr)
        #[arg(long)]
        global: bool,

        /// Overwrite existing scaffolds and config with bundled versions
        #[arg(long)]
        force: bool,
    },

    /// Slide management commands
    Slides {
        #[command(subcommand)]
        command: SlidesCommands,
    },

    /// Playlist management commands
    Playlist {
        #[command(subcommand)]
        command: PlaylistCommands,
    },
}

#[derive(Subcommand)]
enum SkillCommands {
    /// Print a skill file (skill | reference | examples)
    Show {
        /// Which file (default: skill)
        file: Option<String>,
    },
    /// Install the skill for agents; a differing file is replaced and kept as .bak
    Install {
        /// Install into these directories instead of the defaults
        #[arg(long = "dir")]
        dirs: Vec<std::path::PathBuf>,
    },
}

#[derive(Subcommand)]
enum MediaCommands {
    /// List media files and which slides use them
    Ls {
        /// Only files no slide references
        #[arg(long)]
        unused: bool,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Copy a file into the target slide's media/ folder and print the reference
    Add {
        /// Slide that will reference the file
        slide: String,
        /// File to store
        file: std::path::PathBuf,
        /// Store under a different file name
        #[arg(long)]
        name: Option<String>,
        /// Replace an existing file of the same name
        #[arg(long)]
        overwrite: bool,
    },
}

#[derive(Subcommand)]
enum SlidesCommands {
    /// Create empty slides for all missing slides referenced in a playlist
    Derive {
        /// Name of the playlist to derive slides from
        playlist: String,

        /// Scaffold to use for new slides
        #[arg(short, long)]
        scaffold: Option<String>,

        /// Dry run - show what would be created without creating files
        #[arg(long)]
        dry_run: bool,
    },

    /// Create slides from JSON input (agent-friendly batch creation)
    Create {
        /// Read JSON from file instead of stdin
        #[arg(short, long)]
        file: Option<String>,

        /// Dry run - show what would be created without creating files
        #[arg(long)]
        dry_run: bool,

        /// Output as JSON (for machine parsing)
        #[arg(long)]
        json: bool,

        /// Overwrite existing slides
        #[arg(long)]
        force: bool,
    },
}

#[derive(Subcommand)]
enum ProposalCommands {
    /// List proposals waiting for review
    Ls {
        #[arg(long)]
        json: bool,
    },
    /// File a proposal from JSON (file, or stdin)
    Add {
        /// JSON file; omit or `-` for stdin
        file: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Apply a proposal to the library and remove it
    Keep { id: String },
    /// Discard a proposal
    Revert { id: String },
}

#[derive(Subcommand)]
enum PlaylistCommands {
    /// Create a playlist from JSON input or from a slide directory
    Create {
        /// Read JSON from file instead of stdin
        #[arg(short, long, conflicts_with = "from_dir")]
        file: Option<String>,

        /// Auto-generate playlist from all slides in a directory
        #[arg(long)]
        from_dir: Option<String>,

        /// Name for the playlist (required with --from-dir)
        #[arg(short, long)]
        name: Option<String>,

        /// Also save individual slide markdown files from JSON input
        #[arg(long)]
        save_slides: bool,

        /// Dry run - show what would be created without creating files
        #[arg(long)]
        dry_run: bool,

        /// Output as JSON (for machine parsing)
        #[arg(long)]
        json: bool,

        /// Overwrite existing playlist
        #[arg(long)]
        force: bool,
    },

    /// Validate a playlist - check all referenced slides exist
    Validate {
        /// Name of the playlist to validate
        playlist: String,

        /// Output as JSON (for machine parsing)
        #[arg(long)]
        json: bool,
    },

    /// What the library knows about each deck: languages, slides, topics,
    /// reuse, git dates and its `[about]` facts
    Overview {
        /// One deck (file name or name); all decks when omitted
        playlist: Option<String>,

        /// Output as JSON (for machine parsing)
        #[arg(long)]
        json: bool,
    },

    /// Show or change a deck's facts (`[about]` in its playlist file)
    About {
        /// Playlist file name or name (exact)
        playlist: String,
        /// When it is presented (YYYY-MM-DD)
        #[arg(long)]
        date: Option<String>,
        /// The event or reason
        #[arg(long)]
        occasion: Option<String>,
        /// Who presents it or is responsible
        #[arg(long)]
        owner: Option<String>,
        /// Who it is for
        #[arg(long)]
        audience: Option<String>,
        /// draft, presented or archived
        #[arg(long)]
        status: Option<String>,
        /// A category to group decks
        #[arg(long)]
        category: Option<String>,
        /// The client or project (private library data)
        #[arg(long)]
        client: Option<String>,
        /// Remove a field (repeatable)
        #[arg(long, value_name = "FIELD")]
        clear: Vec<String>,
        /// Output as JSON (for machine parsing)
        #[arg(long)]
        json: bool,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    // Initialize logging
    let log_level = if cli.debug { "debug" } else { "warn" };
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| format!("sldr={log_level}")),
        ))
        .with(tracing_subscriber::fmt::layer().without_time())
        .init();

    match cli.command {
        Commands::Proposal { command } => match command {
            ProposalCommands::Ls { json } => commands::proposal::ls(json),
            ProposalCommands::Add { file, json } => commands::proposal::add(file.as_deref(), json),
            ProposalCommands::Keep { id } => commands::proposal::keep(&id),
            ProposalCommands::Revert { id } => commands::proposal::revert(&id),
        },
        Commands::Check { playlist, flavor, strict } => commands::check::run(playlist.as_deref(), flavor.as_deref(), strict),
        Commands::Build {
            playlist,
            flavor,
            lang,
            pdf,
            pptx,
            output,
            single_file,
        } => commands::build::run(&playlist, flavor, lang, pdf, pptx, output, single_file),

        Commands::Bundle {
            playlist,
            flavor,
            lang,
            output,
        } => commands::bundle::create(&playlist, flavor, lang, output),

        Commands::Add {
            presentation,
            slides,
            position,
        } => commands::add::run(&presentation, &slides, position),

        Commands::Remove {
            presentation,
            slides,
            interactive,
        } => commands::rm::run(&presentation, slides.as_ref(), interactive),

        Commands::Open {
            presentation,
            port,
            rebuild,
        } => commands::open::run(&presentation, port, rebuild),

        Commands::Export {
            playlist,
            flavor,
            output,
            lang,
            format,
            scale,
            template,
            flatten,
            master_map,
            interchange,
        } => commands::export::run(
            playlist.as_deref(),
            flavor,
            output,
            lang,
            &format,
            scale,
            template,
            flatten,
            master_map.as_deref(),
            &interchange,
        ),

        Commands::Master { file, skeleton, json } => commands::master::run(&file, skeleton, json),

        Commands::Import { file, out, apply, dry_run, interchange } => {
            if apply {
                commands::import_apply::run(&file, dry_run, &interchange)
            } else {
                commands::import::run(&file, out, &interchange)
            }
        }

        Commands::Watch {
            playlist,
            flavor,
            port,
            host,
        } => commands::watch::run(&playlist, flavor, port, &host),

        Commands::Preview { slide, port } => commands::preview::run(&slide, port),

        Commands::FlavorBuilder { name, port, host } => commands::flavor_builder::run(name, port, &host),
        Commands::Serve { port, open, host } => commands::serve::run(port, open, &host),
        Commands::Sample {
            flavor,
            output,
            no_open,
        } => commands::sample::run(&flavor, output, no_open),

        Commands::List { what, long, json } => commands::list::run(&what, long, json),

        Commands::Show { what, name, json } => commands::show::run(&what, &name, json),

        Commands::Skill { command } => match command {
            None => commands::skill::show(None),
            Some(SkillCommands::Show { file }) => commands::skill::show(file.as_deref()),
            Some(SkillCommands::Install { dirs }) => commands::skill::install(&dirs),
        },

        Commands::Media { command } => match command {
            MediaCommands::Ls { unused, json } => commands::media::ls(unused, json),
            MediaCommands::Add { slide, file, name, overwrite } => {
                commands::media::add(&slide, &file, name.as_deref(), overwrite)
            }
        },

        Commands::LayoutsFor { slide, lang, limit, json } => {
            commands::zones::layouts_for(&slide, lang.as_deref(), limit, json)
        }

        Commands::Where { slide, layout, json } => {
            commands::where_used::run(slide.as_deref(), layout.as_deref(), json)
        }

        Commands::Zones { slide, layout, flavor, lang, json } => {
            commands::zones::run(&commands::zones::ZonesArgs {
                slide: &slide,
                layout: layout.as_deref(),
                flavor: flavor.as_deref(),
                lang: lang.as_deref(),
                json,
            })
        }

        Commands::Search {
            query,
            tags,
            topic,
            long,
            json,
        } => commands::search::run(&query, tags, topic, long, json),

        Commands::New {
            name,
            scaffold,
            dir,
        } => commands::new::run(&name, scaffold, dir.as_ref()),

        Commands::Config { key, value, edit } => commands::config::run(key, value, edit),

        Commands::Init { global, force } => commands::init::run(global, force),

        Commands::Slides { command } => match command {
            SlidesCommands::Derive {
                playlist,
                scaffold,
                dry_run,
            } => commands::slides::derive(&playlist, scaffold.as_deref(), dry_run),

            SlidesCommands::Create {
                file,
                dry_run,
                json,
                force,
            } => commands::slides::create(file.as_deref(), dry_run, json, force),
        },

        Commands::Playlist { command } => match command {
            PlaylistCommands::Create {
                file,
                from_dir,
                name,
                save_slides,
                dry_run,
                json,
                force,
            } => {
                if let Some(dir) = from_dir {
                    commands::playlist::create_from_dir(&dir, name.as_deref(), dry_run, json, force)
                } else {
                    commands::playlist::create(file.as_deref(), dry_run, json, force, save_slides)
                }
            }

            PlaylistCommands::Validate { playlist, json } => {
                commands::playlist::validate(&playlist, json)
            }
            PlaylistCommands::Overview { playlist, json } => commands::deck::overview(playlist.as_deref(), json),
            PlaylistCommands::About { playlist, date, occasion, owner, audience, status, category, client, clear, json } => {
                let set = [
                    ("date", date),
                    ("occasion", occasion),
                    ("owner", owner),
                    ("audience", audience),
                    ("status", status),
                    ("category", category),
                    ("client", client),
                ];
                commands::deck::about(&playlist, &set, &clear, json)
            }
        },
    }
}
