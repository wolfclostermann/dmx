//! Persisted setup: which serial port to use and the two fixtures' DMX
//! addresses/modes. Saved under the OS config directory so settings survive
//! between runs.

use crate::fixture::{ChannelMode, Fixture};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub port: String,
    pub fixture_a_address: u16,
    pub fixture_b_address: u16,
    pub mode: ChannelMode,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            port: default_port(),
            fixture_a_address: 1,
            fixture_b_address: 9, // first free address after an 8ch fixture at 1
            mode: ChannelMode::Eight,
        }
    }
}

fn default_port() -> String {
    crate::dmx::list_ports().into_iter().next().unwrap_or_else(|| "COM3".to_string())
}

impl AppConfig {
    pub fn fixtures(&self) -> [Fixture; 2] {
        [
            Fixture { name: "Par A", address: self.fixture_a_address, mode: self.mode },
            Fixture { name: "Par B", address: self.fixture_b_address, mode: self.mode },
        ]
    }

    fn path() -> Result<PathBuf> {
        let dirs = directories::ProjectDirs::from("", "", "dmx-tui")
            .context("could not determine config directory")?;
        let dir = dirs.config_dir();
        std::fs::create_dir_all(dir)?;
        Ok(dir.join("config.toml"))
    }

    pub fn load() -> Self {
        Self::try_load().unwrap_or_default()
    }

    fn try_load() -> Result<Self> {
        let path = Self::path()?;
        let text = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&text)?)
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        let text = toml::to_string_pretty(self)?;
        std::fs::write(path, text)?;
        Ok(())
    }
}
