use super::PreparedUpdate;
use std::path::PathBuf;

pub struct Handoff;
const UNSUPPORTED: &str = "Self-installation is supported only on Windows.";
pub fn portable_target() -> Result<PathBuf, String> {
    Err(UNSUPPORTED.into())
}
pub fn launch_helper(_: &PreparedUpdate) -> Result<Handoff, String> {
    Err(UNSUPPORTED.into())
}
pub fn permit_restart(_: &Handoff) -> Result<(), String> {
    Err(UNSUPPORTED.into())
}
pub fn acknowledge_restart(_: &str, _: &str) -> Result<(), String> {
    Err(UNSUPPORTED.into())
}
pub fn helper_main(_: u32, _: &str) -> Result<(), String> {
    Err(UNSUPPORTED.into())
}
