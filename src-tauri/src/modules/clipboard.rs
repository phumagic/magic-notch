//! Module `clipboard` — stub registered by Phase 2, implemented in its own phase.

use super::{Module, ModuleCtx};
use async_trait::async_trait;

pub struct Stub;

#[async_trait]
impl Module for Stub {
    fn id(&self) -> &'static str {
        "clipboard"
    }
    fn label(&self) -> &'static str {
        "clipboard"
    }
    fn default_enabled(&self) -> bool {
        false
    }
    async fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<()> {
        Ok(())
    }
}
