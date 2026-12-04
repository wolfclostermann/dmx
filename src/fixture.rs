//! Fixture profile for the AVSL/QTX PAR-180 (item ref 154.039UK), a 6x30W
//! RGB+UV COB par can. See the manual's DMX chart:
//!
//! 4-channel mode: CH1=R CH2=G CH3=B CH4=UV
//! 8-channel mode: CH1=R CH2=G CH3=B CH4=UV CH5=Master dim
//!                 CH6=Program(0-50 none) CH7=Program speed CH8=Strobe

use crate::dmx::Universe;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ChannelMode {
    Four,
    Eight,
}

impl ChannelMode {
    pub fn channel_count(self) -> u16 {
        match self {
            ChannelMode::Four => 4,
            ChannelMode::Eight => 8,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            ChannelMode::Four => ChannelMode::Eight,
            ChannelMode::Eight => ChannelMode::Four,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ChannelMode::Four => "4ch (R G B UV)",
            ChannelMode::Eight => "8ch (R G B UV Dim Prog Spd Strobe)",
        }
    }
}

/// A single PAR-180 fixture: its DMX start address and channel mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fixture {
    pub name: &'static str,
    /// 1-based DMX start address (1..=512).
    pub address: u16,
    pub mode: ChannelMode,
}

/// The output this fixture should produce on a given tick.
#[derive(Debug, Clone, Copy, Default)]
pub struct FixtureOutput {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub uv: u8,
    pub master: u8,
    /// Raw DMX strobe byte for CH8 (8ch mode only). 0 = no strobe/solid.
    pub strobe: u8,
}

impl Fixture {
    pub fn max_address(self) -> u16 {
        self.address + self.mode.channel_count() - 1
    }

    /// Write this fixture's channels into the shared universe buffer.
    /// `universe[0]` is DMX slot 1 (CH1 of this fixture at `address`).
    pub fn write(&self, universe: &mut Universe, out: FixtureOutput) {
        let base = (self.address - 1) as usize; // 0-based index of CH1
        if base + self.mode.channel_count() as usize > universe.len() {
            return; // address out of range for this universe; ignore
        }
        universe[base] = out.r;
        universe[base + 1] = out.g;
        universe[base + 2] = out.b;
        universe[base + 3] = out.uv;
        if self.mode == ChannelMode::Eight {
            universe[base + 4] = out.master;
            universe[base + 5] = 0; // CH6: 0-50 = no auto-program, direct RGB control
            universe[base + 6] = 0; // CH7: program speed, unused while CH6=0
            universe[base + 7] = out.strobe;
        }
    }
}
