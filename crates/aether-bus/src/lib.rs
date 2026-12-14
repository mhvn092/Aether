//! Zero-copy 512-byte binary state bus (`AetherBus`) for 120 Hz stage sync.
//!
//! Provides a cache-aligned `#[repr(C)]` [`AetherFrame`], a lock-free atomic
//! Seqlock shared-memory transport (`Local\AetherBusSHM` on Windows), and a
//! localhost UDP broadcaster/receiver (`127.0.0.1:9800`).

use std::net::{SocketAddr, UdpSocket};

use bytemuck::{Pod, Zeroable};
use thiserror::Error;

pub mod shm;

/// Default UDP endpoint for `AetherBus` broadcasts.
pub const DEFAULT_UDP_ADDR: &str = "127.0.0.1:9800";

/// Default non-admin Windows shared memory object name.
pub const DEFAULT_SHM_NAME: &str = r"Local\AetherBusSHM";

/// Musical section enum encoded into `AetherFrame::section`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    Intro = 0,
    Build = 1,
    Drop = 2,
    Break = 3,
    Outro = 4,
}

impl From<u8> for Section {
    fn from(value: u8) -> Self {
        match value {
            1 => Self::Build,
            2 => Self::Drop,
            3 => Self::Break,
            4 => Self::Outro,
            _ => Self::Intro,
        }
    }
}

/// Errors returned by `AetherBus` SHM or UDP transports.
#[derive(Debug, Error)]
pub enum BusError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Windows shared memory error: {0}")]
    Shm(String),
    #[error("invalid frame size: expected 512 bytes, got {0}")]
    InvalidFrameSize(usize),
}

/// Fixed 512-byte cache-aligned state frame broadcast at 120 Hz.
#[repr(C, align(64))]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct AetherFrame {
    /// Atomic Seqlock counter: odd = write in progress, even = stable snapshot.
    pub seq_lock: u64,
    /// Active track playhead timestamp in milliseconds (lead-compensated).
    pub t_ms: f64,
    /// Soundcheck-tunable LED/swapchain lead-time offset (`-150.0 .. +150.0` ms).
    pub led_latency_ms: f32,
    pub bpm: f32,
    pub beat: u32,
    pub beat_phase: f32,
    pub bar: u32,
    pub phrase: u32,
    /// Bars remaining until the next Drop (`4.0 -> 0.0`, or `-1.0` when not in build).
    pub drop_in_bars: f32,
    pub beat_in_bar: u8,
    pub section: u8,
    pub active_layer_mask: u8,
    pub strobe_armed: u8,
    pub blackout: u8,
    pub scene_lock: u8,
    pub _pad0: [u8; 2],
    // Audio & stem envelopes (offset 52..108)
    pub kick: f32,
    pub snare: f32,
    pub hat: f32,
    pub vocal: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub loudness: f32,
    pub centroid: f32,
    pub flatness: f32,
    pub stem_drums: f32,
    pub stem_bass: f32,
    pub stem_vocals: f32,
    pub stem_other: f32,
    // Spectral bands & pitch classes (offset 108..220)
    pub bands_16: [f32; 16],
    pub chroma: [f32; 12],
    pub _pad1: u32,
    // Track, deck blend & palette (offset 224..324)
    pub deck_a_hash: u64,
    pub deck_b_hash: u64,
    pub deck_blend: f32,
    pub mood_id: u16,
    pub hero_id: u16,
    pub palette_rgb: [[f32; 3]; 4],
    pub accent_rgb: [f32; 3],
    pub warmth: f32,
    pub master_dimmer: f32,
    pub energy_mul: f32,
    pub cam_drift_speed: f32,
    pub _reserved: [u8; 188],
}

const _: () = {
    assert!(std::mem::size_of::<AetherFrame>() == 512);
    assert!(std::mem::align_of::<AetherFrame>() == 64);
};

impl Default for AetherFrame {
    fn default() -> Self {
        let mut frame = Self::zeroed();
        frame.bpm = 128.0;
        frame.drop_in_bars = -1.0;
        frame.master_dimmer = 1.0;
        frame.energy_mul = 1.0;
        frame.cam_drift_speed = 0.08;
        frame.active_layer_mask = 0xFF;
        frame.palette_rgb = [
            [0.02, 0.02, 0.03],
            [0.85, 0.88, 0.95],
            [0.95, 0.35, 0.12],
            [0.10, 0.12, 0.18],
        ];
        frame.accent_rgb = [1.0, 0.38, 0.12];
        frame
    }
}

impl AetherFrame {
    /// Serializes this frame into a 512-byte slice.
    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        bytemuck::bytes_of(self)
    }

    /// Deserializes a 512-byte slice into an [`AetherFrame`] (alignment-safe for UDP buffers).
    #[inline]
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, BusError> {
        if bytes.len() != std::mem::size_of::<Self>() {
            return Err(BusError::InvalidFrameSize(bytes.len()));
        }
        Ok(bytemuck::pod_read_unaligned::<Self>(bytes))
    }
}

/// Non-blocking UDP broadcaster for `AetherBus`.
pub struct UdpBusSender {
    socket: UdpSocket,
    target: SocketAddr,
}

impl UdpBusSender {
    /// Creates a new UDP broadcaster targeting `addr` (e.g. `127.0.0.1:9800`).
    pub fn new(addr: &str) -> Result<Self, BusError> {
        let target: SocketAddr = addr
            .parse()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
        let socket = UdpSocket::bind("0.0.0.0:0")?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket, target })
    }

    /// Sends a 512-byte `AetherFrame` over UDP.
    #[inline]
    pub fn send(&self, frame: &AetherFrame) -> Result<usize, BusError> {
        Ok(self.socket.send_to(frame.as_bytes(), self.target)?)
    }
}

/// Non-blocking UDP receiver for `AetherBus`.
pub struct UdpBusReceiver {
    socket: UdpSocket,
}

impl UdpBusReceiver {
    /// Binds a non-blocking UDP listener on `addr` (e.g. `127.0.0.1:9800`).
    pub fn bind(addr: &str) -> Result<Self, BusError> {
        let socket = UdpSocket::bind(addr)?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket })
    }

    /// Drains pending packets and returns the newest valid [`AetherFrame`], if any.
    pub fn recv_latest(&self) -> Result<Option<AetherFrame>, BusError> {
        let mut buf = [0u8; 512];
        let mut latest = None;
        loop {
            match self.socket.recv_from(&mut buf) {
                Ok((n, _)) if n == 512 => {
                    latest = Some(AetherFrame::from_bytes(&buf)?);
                }
                Ok(_) => continue,
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(err) => return Err(BusError::Io(err)),
            }
        }
        Ok(latest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_size_and_unaligned_roundtrip() {
        assert_eq!(std::mem::size_of::<AetherFrame>(), 512);
        let mut frame = AetherFrame::default();
        frame.bpm = 132.5;
        frame.kick = 0.91;
        frame.drop_in_bars = 1.5;

        let mut unaligned = [0u8; 513];
        unaligned[1..513].copy_from_slice(frame.as_bytes());
        let decoded = AetherFrame::from_bytes(&unaligned[1..513]).expect("valid unaligned 512B");
        assert_eq!(decoded.bpm, 132.5);
        assert_eq!(decoded.kick, 0.91);
        assert_eq!(decoded.drop_in_bars, 1.5);
    }

    #[test]
    fn udp_loopback_roundtrip() {
        let rx = UdpBusReceiver::bind("127.0.0.1:0").expect("bind receiver");
        let addr = rx.socket.local_addr().expect("local addr").to_string();
        let tx = UdpBusSender::new(&addr).expect("create sender");

        let mut frame = AetherFrame::default();
        frame.seq_lock = 42;
        frame.vocal = 0.77;
        tx.send(&frame).expect("send frame");

        std::thread::sleep(std::time::Duration::from_millis(5));
        let received = rx.recv_latest().expect("recv").expect("some frame");
        assert_eq!(received.seq_lock, 42);
        assert_eq!(received.vocal, 0.77);
    }
}
