//! Server state - shared across all routes

use std::sync::Arc;

use anyhow::Result;
use sldr_core::config::Config;

use crate::export::Exporter;
use crate::preview::PreviewManager;

#[derive(Clone)]
pub struct SldrState {
    pub config: Arc<Config>,
    pub preview: PreviewManager,
    /// Runs `sldr export` for PDF/PPTX downloads.
    pub exporter: Exporter,
    /// Where assistants' proposals wait for review (`<data_dir>/proposals`).
    pub proposals_dir: std::path::PathBuf,
}

impl SldrState {
    pub fn new(config: Config) -> Self {
        Self {
            config: Arc::new(config),
            preview: PreviewManager::new(),
            exporter: Exporter::discover(),
            proposals_dir: sldr_core::proposal::default_dir(),
        }
    }

    pub fn load() -> Result<Self> {
        let config = Config::load()?;
        Ok(Self::new(config))
    }

    #[must_use]
    pub fn load_or_default() -> Self {
        match Config::load() {
            Ok(config) => Self::new(config),
            Err(_) => Self::new(Config::default()),
        }
    }
}
