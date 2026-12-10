@echo off
REM Build FastExplorer (needs Rust: https://rustup.rs)
cargo build --release
if errorlevel 1 exit /b 1
echo.
echo Done: target\release\fastexplorer.exe
