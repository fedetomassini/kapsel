:: Command Prompt and Explorer launcher for Kapsel.
@echo off
cargo run --locked --manifest-path "%~dp0Cargo.toml" --bin kapsel -- %*
set "kapselExitCode=%errorlevel%"
if errorlevel 1 pause
exit /b %kapselExitCode%
