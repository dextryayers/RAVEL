//! RAVEL desktop binary entrypoint.
//!
//! Configuration: `RAVEL_CONFIG` env var may point at a TOML config file
//! (see `app-core::Config`); a missing/invalid file here falls back to
//! validated defaults with a log line — the shell must always open.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use app_core::{AppSettings, Config};
use app_services::AppServices;

fn main() {
    let config = match std::env::var("RAVEL_CONFIG") {
        Ok(path) if !path.trim().is_empty() => {
            match AppSettings::load_from_toml_file(std::path::Path::new(&path)) {
                Ok(settings) => settings.to_config(),
                Err(e) => {
                    eprintln!("RAVEL: ignoring invalid config {path}: {e}; using defaults");
                    Config::default()
                }
            }
        }
        _ => Config::default(),
    };
    ravel_tauri_app_lib::run_with_services(AppServices::with_config(config));
}
