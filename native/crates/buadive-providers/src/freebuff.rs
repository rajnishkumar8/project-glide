//! Fail closed for legacy provider configuration. No embedded helper.
use crate::types::TurnRequest;
use anyhow::Result;
use buadive_core::ByokConfig;
pub const MODEL: &str = "disabled";
pub async fn probe(_: &ByokConfig, _: &str) -> Result<()> {
    anyhow::bail!("Freebuff disabled")
}
pub async fn send(_: &ByokConfig, _: &TurnRequest, _: &[(String,String)]) -> Result<(String,String)> {
    anyhow::bail!("Freebuff disabled")
}
