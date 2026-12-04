use crate::color::HueRange;
use crate::config::AppConfig;
use crate::dmx::{self, DmxHandle};
use crate::effects::{self, EffectKind, EffectParams, EffectSettings};
use crate::fixture::FixtureOutput;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    EffectList,
    Params,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamField {
    HueMin,
    HueMax,
    Position,
    Saturation,
    Brightness,
    Master,
    Uv,
    Speed,
    Spread,
    Duration,
}

impl ParamField {
    pub const ALL: [ParamField; 10] = [
        ParamField::HueMin,
        ParamField::HueMax,
        ParamField::Position,
        ParamField::Saturation,
        ParamField::Brightness,
        ParamField::Master,
        ParamField::Uv,
        ParamField::Speed,
        ParamField::Spread,
        ParamField::Duration,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ParamField::HueMin => "Hue range start",
            ParamField::HueMax => "Hue range end",
            ParamField::Position => "Color position",
            ParamField::Saturation => "Saturation",
            ParamField::Brightness => "Brightness",
            ParamField::Master => "Master dimmer",
            ParamField::Uv => "UV",
            ParamField::Speed => "speed",
            ParamField::Spread => "spread",
            ParamField::Duration => "duration",
        }
    }

    /// Fields stored per effect rather than shared across all effects.
    pub fn is_per_effect(self) -> bool {
        matches!(self, ParamField::Speed | ParamField::Spread | ParamField::Duration)
    }
}

/// Which field of the setup popup is focused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupField {
    Port,
    AddressA,
    AddressB,
    Mode,
}

impl SetupField {
    pub const ALL: [SetupField; 4] =
        [SetupField::Port, SetupField::AddressA, SetupField::AddressB, SetupField::Mode];
}

pub struct SetupState {
    pub available_ports: Vec<String>,
    pub port_index: usize,
    pub address_a: u16,
    pub address_b: u16,
    pub mode: crate::fixture::ChannelMode,
    pub field: SetupField,
}

impl SetupState {
    fn from_config(cfg: &AppConfig) -> Self {
        let mut ports = dmx::list_ports();
        if ports.is_empty() {
            ports.push(cfg.port.clone());
        }
        let port_index = ports.iter().position(|p| p == &cfg.port).unwrap_or(0);
        Self {
            available_ports: ports,
            port_index,
            address_a: cfg.fixture_a_address,
            address_b: cfg.fixture_b_address,
            mode: cfg.mode,
            field: SetupField::Port,
        }
    }
}

pub struct App {
    pub config: AppConfig,
    pub dmx: Option<DmxHandle>,
    pub connect_error: Option<String>,
    pub params: EffectParams,
    pub effect_index: usize,
    pub enabled: [bool; EffectKind::ALL.len()],
    pub auto_cycle: bool,
    pub settings: [EffectSettings; EffectKind::ALL.len()],
    last_switch: Instant,
    pub focus: Focus,
    pub param_field_index: usize,
    pub setup: Option<SetupState>,
    pub status_message: Option<String>,
    pub should_quit: bool,
    start: Instant,
    pub preview: [FixtureOutput; 2],
}

impl App {
    pub fn new() -> Self {
        let config = AppConfig::load();
        let (dmx, connect_error) = match dmx::start(&config.port) {
            Ok(h) => (Some(h), None),
            Err(e) => (None, Some(e.to_string())),
        };
        Self {
            config,
            dmx,
            connect_error,
            params: EffectParams::default(),
            effect_index: EffectKind::ALL.iter().position(|k| *k == EffectParams::default().kind).unwrap_or(0),
            enabled: [true; EffectKind::ALL.len()],
            auto_cycle: false,
            settings: EffectKind::ALL.map(EffectKind::default_settings),
            last_switch: Instant::now(),
            focus: Focus::EffectList,
            param_field_index: 0,
            setup: None,
            status_message: None,
            should_quit: false,
            start: Instant::now(),
            preview: [FixtureOutput::default(); 2],
        }
    }

    pub fn reconnect(&mut self) {
        self.dmx = None;
        match dmx::start(&self.config.port) {
            Ok(h) => {
                self.dmx = Some(h);
                self.connect_error = None;
            }
            Err(e) => {
                self.connect_error = Some(e.to_string());
            }
        }
    }

    /// Advance effect state and push the result to the shared DMX universe.
    pub fn tick(&mut self) {
        if self.auto_cycle
            && self.seconds_until_next_cycle() == 0
            && let Some(next) = self.next_enabled_effect()
        {
            self.select_effect(next);
        }

        let t = self.start.elapsed().as_secs_f32();
        let outputs = effects::tick(&self.params, self.current_settings(), t);
        self.preview = outputs;

        if let Some(dmx) = &self.dmx {
            let mut universe = [0u8; dmx::UNIVERSE_SIZE];
            for (fixture, out) in self.config.fixtures().iter().zip(outputs.iter()) {
                fixture.write(&mut universe, *out);
            }
            dmx.set_universe(universe);
        }
    }

    fn select_effect(&mut self, index: usize) {
        self.effect_index = index;
        self.params.kind = EffectKind::ALL[index];
        self.last_switch = Instant::now();
    }

    /// The next enabled effect after the current one, wrapping around.
    fn next_enabled_effect(&self) -> Option<usize> {
        let len = EffectKind::ALL.len();
        (1..=len).map(|offset| (self.effect_index + offset) % len).find(|&i| self.enabled[i])
    }

    pub fn current_settings(&self) -> &EffectSettings {
        &self.settings[self.effect_index]
    }

    pub fn seconds_until_next_cycle(&self) -> u64 {
        let interval = Duration::from_secs(self.current_settings().duration_secs as u64);
        interval.saturating_sub(self.last_switch.elapsed()).as_secs_f32().ceil() as u64
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if self.setup.is_some() {
            self.handle_setup_key(key);
            return;
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            KeyCode::Char('c') => self.setup = Some(SetupState::from_config(&self.config)),
            KeyCode::Char('s') => {
                self.status_message = match self.config.save() {
                    Ok(()) => Some("Config saved".to_string()),
                    Err(e) => Some(format!("Save failed: {e}")),
                };
            }
            KeyCode::Char(' ') => self.params.blackout = !self.params.blackout,
            KeyCode::Tab => {
                self.focus = match self.focus {
                    Focus::EffectList => Focus::Params,
                    Focus::Params => Focus::EffectList,
                };
            }
            KeyCode::Char('a') => {
                self.auto_cycle = !self.auto_cycle;
                self.last_switch = Instant::now();
            }
            KeyCode::Enter if self.focus == Focus::EffectList => {
                self.enabled[self.effect_index] = !self.enabled[self.effect_index];
            }
            KeyCode::Up => match self.focus {
                Focus::EffectList => {
                    let len = EffectKind::ALL.len();
                    self.select_effect((self.effect_index + len - 1) % len);
                }
                Focus::Params => {
                    if self.param_field_index == 0 {
                        self.param_field_index = ParamField::ALL.len() - 1;
                    } else {
                        self.param_field_index -= 1;
                    }
                }
            },
            KeyCode::Down => match self.focus {
                Focus::EffectList => {
                    self.select_effect((self.effect_index + 1) % EffectKind::ALL.len());
                }
                Focus::Params => {
                    self.param_field_index = (self.param_field_index + 1) % ParamField::ALL.len();
                }
            },
            KeyCode::Left => self.adjust_param(-1, key.modifiers),
            KeyCode::Right => self.adjust_param(1, key.modifiers),
            _ => {}
        }
    }

    fn adjust_param(&mut self, dir: i32, modifiers: KeyModifiers) {
        if self.focus != Focus::Params {
            return;
        }
        let big = modifiers.contains(KeyModifiers::SHIFT);
        let field = ParamField::ALL[self.param_field_index];
        let d = dir as f32;
        match field {
            ParamField::HueMin => {
                let step = if big { 15.0 } else { 3.0 };
                self.params.hue_range = HueRange::new(self.params.hue_range.min_deg + d * step, self.params.hue_range.max_deg);
            }
            ParamField::HueMax => {
                let step = if big { 15.0 } else { 3.0 };
                self.params.hue_range = HueRange::new(self.params.hue_range.min_deg, self.params.hue_range.max_deg + d * step);
            }
            ParamField::Position => {
                let step = if big { 0.1 } else { 0.02 };
                self.params.position = (self.params.position + d * step).rem_euclid(1.0);
            }
            ParamField::Saturation => {
                let step = if big { 0.1 } else { 0.02 };
                self.params.saturation = (self.params.saturation + d * step).clamp(0.0, 1.0);
            }
            ParamField::Brightness => {
                let step = if big { 0.1 } else { 0.02 };
                self.params.brightness = (self.params.brightness + d * step).clamp(0.0, 1.0);
            }
            ParamField::Master => {
                let step: i32 = if big { 25 } else { 5 };
                self.params.master = (self.params.master as i32 + dir * step).clamp(0, 255) as u8;
            }
            ParamField::Uv => {
                let step: i32 = if big { 25 } else { 5 };
                self.params.uv = (self.params.uv as i32 + dir * step).clamp(0, 255) as u8;
            }
            ParamField::Speed => {
                let step = if big { 0.25 } else { 0.01 };
                let s = &mut self.settings[self.effect_index];
                s.speed = (s.speed + d * step).clamp(0.0, 5.0);
            }
            ParamField::Spread => {
                let step = if big { 0.25 } else { 0.05 };
                let s = &mut self.settings[self.effect_index];
                s.spread = (s.spread + d * step).clamp(0.0, 1.0);
            }
            ParamField::Duration => {
                let step: i32 = if big { 30 } else { 5 };
                let s = &mut self.settings[self.effect_index];
                s.duration_secs = (s.duration_secs as i32 + dir * step).clamp(5, 3600) as u32;
            }
        }
    }

    fn handle_setup_key(&mut self, key: KeyEvent) {
        let Some(setup) = &mut self.setup else { return };
        match key.code {
            KeyCode::Esc => {
                self.setup = None;
            }
            KeyCode::Enter => {
                let setup = self.setup.take().unwrap();
                let port_changed = self
                    .config
                    .port
                    != setup.available_ports.get(setup.port_index).cloned().unwrap_or(self.config.port.clone());
                self.config.port = setup.available_ports.get(setup.port_index).cloned().unwrap_or(self.config.port.clone());
                self.config.fixture_a_address = setup.address_a;
                self.config.fixture_b_address = setup.address_b;
                self.config.mode = setup.mode;
                if port_changed || self.dmx.is_none() {
                    self.reconnect();
                }
                let [a, b] = self.config.fixtures();
                if a.address <= b.max_address() && b.address <= a.max_address() {
                    self.status_message = Some(format!(
                        "Warning: fixture address ranges overlap ({}-{} vs {}-{})",
                        a.address, a.max_address(), b.address, b.max_address()
                    ));
                }
            }
            KeyCode::Tab | KeyCode::Down => {
                let i = SetupField::ALL.iter().position(|f| *f == setup.field).unwrap_or(0);
                setup.field = SetupField::ALL[(i + 1) % SetupField::ALL.len()];
            }
            KeyCode::BackTab | KeyCode::Up => {
                let i = SetupField::ALL.iter().position(|f| *f == setup.field).unwrap_or(0);
                setup.field = SetupField::ALL[(i + SetupField::ALL.len() - 1) % SetupField::ALL.len()];
            }
            KeyCode::Left | KeyCode::Right => {
                let dir: i32 = if key.code == KeyCode::Left { -1 } else { 1 };
                match setup.field {
                    SetupField::Port => {
                        if !setup.available_ports.is_empty() {
                            let len = setup.available_ports.len() as i32;
                            setup.port_index = ((setup.port_index as i32 + dir).rem_euclid(len)) as usize;
                        }
                    }
                    SetupField::AddressA => {
                        setup.address_a = (setup.address_a as i32 + dir).clamp(1, 512) as u16;
                    }
                    SetupField::AddressB => {
                        setup.address_b = (setup.address_b as i32 + dir).clamp(1, 512) as u16;
                    }
                    SetupField::Mode => {
                        setup.mode = setup.mode.toggle();
                    }
                }
            }
            _ => {}
        }
    }
}
