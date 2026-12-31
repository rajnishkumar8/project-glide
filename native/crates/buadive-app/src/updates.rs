//! No remote updater or signing tools in the preview.
use anyhow::Result;
use std::path::{Path, PathBuf};
pub fn cleanup_stale() {}
pub async fn check() -> Result<String> {
    Ok("Automatic updates disabled in this preview".into())
}
pub fn ready() -> bool { false }
pub fn restart() {}
pub fn finish() -> Result<()> { Ok(()) }
pub fn generate_signing_keypair(_: &Path) -> Result<String> {
    anyhow::bail!("Signing disabled")
}
pub fn sign_release_file(_: &Path, _: &str, _: &Path, _: Option<&Path>) -> Result<(PathBuf, String)> {
    anyhow::bail!("Signing disabled")
}
