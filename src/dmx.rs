//! DMX512 output engine.
//!
//! The interface detected on this machine is a bare FTDI FT232R USB-serial
//! converter (VID 0403 / PID 6001, generic "USB Serial Converter" product
//! string) rather than a smart interface like an Enttec DMX USB PRO. This is
//! exactly the hardware used by "Open DMX USB" style adapters: there is no
//! on-board microcontroller or packet protocol, so this program has to
//! generate the DMX512 line signal itself in software:
//!
//!   1. Open the port at 250,000 baud, 8 data bits, 2 stop bits, no parity.
//!   2. Assert a BREAK condition (line held low) for >= 92us.
//!   3. Clear the break and hold mark-after-break (line idle high) >= 12us.
//!   4. Write the 513-byte frame: start code 0x00 followed by 512 channel
//!      slots.
//!   5. Repeat continuously (~40Hz) so fixtures keep seeing fresh data.
//!
//! Windows' `Sleep`/`thread::sleep` has millisecond-scale granularity, far
//! too coarse for microsecond break/MAB timing, so those short waits are
//! busy-spun against `Instant::now()` instead. The ~25ms gap between frames
//! uses a normal sleep since jitter there doesn't matter.

use anyhow::{Context, Result};
use serialport::{DataBits, FlowControl, Parity, SerialPort, StopBits};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const UNIVERSE_SIZE: usize = 512;
pub type Universe = [u8; UNIVERSE_SIZE];

const DMX_BAUD: u32 = 250_000;
const BREAK_US: u64 = 120;
const MARK_AFTER_BREAK_US: u64 = 20;
const FRAME_PERIOD: Duration = Duration::from_millis(25); // ~40Hz refresh

fn spin_wait(duration: Duration) {
    let deadline = Instant::now() + duration;
    while Instant::now() < deadline {
        std::hint::spin_loop();
    }
}

/// Lists serial port names present on this machine (for the setup screen),
/// with USB-serial adapters (the kind actual DMX interfaces are) sorted
/// ahead of built-in/legacy ports like Windows' COM1.
pub fn list_ports() -> Vec<String> {
    let mut ports = serialport::available_ports().unwrap_or_default();
    ports.sort_by_key(|p| !matches!(p.port_type, serialport::SerialPortType::UsbPort(_)));
    ports.into_iter().map(|p| p.port_name).collect()
}

/// Shared state between the UI thread and the DMX output thread.
pub struct DmxHandle {
    pub universe: Arc<Mutex<Universe>>,
    connected: Arc<AtomicBool>,
    last_error: Arc<Mutex<Option<String>>>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl DmxHandle {
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().unwrap().clone()
    }

    /// Replace the entire universe contents in one go.
    pub fn set_universe(&self, data: Universe) {
        *self.universe.lock().unwrap() = data;
    }
}

impl Drop for DmxHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Open `port_name` and start a background thread that continuously
/// transmits the shared universe as a DMX512 stream.
pub fn start(port_name: &str) -> Result<DmxHandle> {
    let universe = Arc::new(Mutex::new([0u8; UNIVERSE_SIZE]));
    let connected = Arc::new(AtomicBool::new(false));
    let last_error = Arc::new(Mutex::new(None));
    let stop = Arc::new(AtomicBool::new(false));

    let port = serialport::new(port_name, DMX_BAUD)
        .data_bits(DataBits::Eight)
        .stop_bits(StopBits::Two)
        .parity(Parity::None)
        .flow_control(FlowControl::None)
        .timeout(Duration::from_millis(100))
        .open()
        .with_context(|| format!("failed to open DMX serial port {port_name}"))?;

    connected.store(true, Ordering::Relaxed);

    let thread_universe = Arc::clone(&universe);
    let thread_connected = Arc::clone(&connected);
    let thread_last_error = Arc::clone(&last_error);
    let thread_stop = Arc::clone(&stop);

    let worker = thread::Builder::new()
        .name("dmx-output".into())
        .spawn(move || run_output_loop(port, thread_universe, thread_connected, thread_last_error, thread_stop))
        .context("failed to spawn DMX output thread")?;

    Ok(DmxHandle {
        universe,
        connected,
        last_error,
        stop,
        worker: Some(worker),
    })
}

fn run_output_loop(
    mut port: Box<dyn SerialPort>,
    universe: Arc<Mutex<Universe>>,
    connected: Arc<AtomicBool>,
    last_error: Arc<Mutex<Option<String>>>,
    stop: Arc<AtomicBool>,
) {
    let mut frame = [0u8; UNIVERSE_SIZE + 1]; // slot 0 = DMX start code (0x00)

    while !stop.load(Ordering::Relaxed) {
        let cycle_start = Instant::now();

        {
            let data = universe.lock().unwrap();
            frame[1..].copy_from_slice(&*data);
        }

        if let Err(e) = send_frame(port.as_mut(), &frame) {
            connected.store(false, Ordering::Relaxed);
            *last_error.lock().unwrap() = Some(e.to_string());
            // Back off briefly before retrying so a pulled cable doesn't spin the CPU.
            thread::sleep(Duration::from_millis(250));
            continue;
        }
        connected.store(true, Ordering::Relaxed);

        let elapsed = cycle_start.elapsed();
        if elapsed < FRAME_PERIOD {
            thread::sleep(FRAME_PERIOD - elapsed);
        }
    }
}

fn send_frame(port: &mut dyn SerialPort, frame: &[u8]) -> Result<()> {
    port.set_break().context("failed to assert DMX break")?;
    spin_wait(Duration::from_micros(BREAK_US));
    port.clear_break().context("failed to clear DMX break")?;
    spin_wait(Duration::from_micros(MARK_AFTER_BREAK_US));
    port.write_all(frame).context("failed to write DMX frame")?;
    port.flush().context("failed to flush DMX frame")?;
    Ok(())
}
