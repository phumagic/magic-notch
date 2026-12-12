//! Module `productivity` — stub registered by Phase 2, implemented in its own phase.

use super::{Module, ModuleCtx};
use async_trait::async_trait;

pub struct Stub;

#[async_trait]
impl Module for Stub {
    fn id(&self) -> &'static str {
        "productivity"
    }
    fn label(&self) -> &'static str {
        "productivity"
    }
    fn default_enabled(&self) -> bool {
        false
    }
    async fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<()> {
        Ok(())
    }
}
