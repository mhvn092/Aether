//! Art-Net 4 `OpDmx` (`0x5000`) UDP broadcaster (`:6454`) for stage fixtures.

use std::net::{SocketAddr, UdpSocket};

use aether_bus::AetherFrame;

/// Builds a valid Art-Net 4 OpDmx packet (18-byte header + up to 512 DMX channels).
pub fn build_artnet_dmx(universe: u16, sequence: u8, channels: &[u8]) -> Vec<u8> {
    let len = channels.len().clamp(2, 512);
    let len_even = if len % 2 == 1 { len + 1 } else { len };
    let mut pkt = Vec::with_capacity(18 + len_even);
    pkt.extend_from_slice(b"Art-Net\0");
    pkt.extend_from_slice(&0x5000u16.to_le_bytes()); // OpDmx
    pkt.extend_from_slice(&14u16.to_be_bytes()); // Protocol v14
    pkt.push(sequence);
    pkt.push(0); // Physical
    pkt.extend_from_slice(&universe.to_le_bytes());
    pkt.extend_from_slice(&(len_even as u16).to_be_bytes());
    pkt.extend_from_slice(&channels[..len]);
    if len_even > len {
        pkt.push(0);
    }
    pkt
}

/// Maps `AetherFrame` palette, kick, and dimmer into a 16-channel moving-head/laser universe.
pub fn frame_to_dmx(frame: &AetherFrame) -> [u8; 16] {
    if frame.blackout != 0 {
        return [0u8; 16];
    }
    let dim = frame.master_dimmer.clamp(0.0, 1.0);
    let to_u8 = |v: f32| -> u8 { (v.clamp(0.0, 1.0) * dim * 255.0).round() as u8 };

    let primary = frame.palette_rgb[1];
    let accent = frame.accent_rgb;
    let strobe = if frame.strobe_armed != 0 { 220 } else { 0 };
    let pan = ((frame.beat_phase * std::f32::consts::TAU).sin() * 0.5 + 0.5) * 255.0;
    let tilt = (frame.kick * 180.0 + 40.0).clamp(0.0, 255.0);

    [
        to_u8(1.0),          // Ch 1: Master Dimmer
        strobe,              // Ch 2: Shutter / Strobe
        to_u8(primary[0]),   // Ch 3: Group A Red
        to_u8(primary[1]),   // Ch 4: Group A Green
        to_u8(primary[2]),   // Ch 5: Group A Blue
        to_u8(accent[0]),    // Ch 6: Accent Red
        to_u8(accent[1]),    // Ch 7: Accent Green
        to_u8(accent[2]),    // Ch 8: Accent Blue
        pan.round() as u8,   // Ch 9: Pan sweep
        tilt.round() as u8,  // Ch 10: Tilt kick
        to_u8(frame.vocal),  // Ch 11: Haze / Wash intensity
        to_u8(frame.bass),   // Ch 12: Laser power
        0,
        0,
        0,
        0,
    ]
}

pub struct ArtNetSender {
    socket: UdpSocket,
    target: SocketAddr,
    universe: u16,
    seq: u8,
}

impl ArtNetSender {
    pub fn new(target_addr: &str, universe: u16) -> std::io::Result<Self> {
        let target: SocketAddr = target_addr
            .parse()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
        let socket = UdpSocket::bind("0.0.0.0:0")?;
        socket.set_nonblocking(true)?;
        socket.set_broadcast(true)?;
        Ok(Self {
            socket,
            target,
            universe,
            seq: 1,
        })
    }

    pub fn send_frame(&mut self, frame: &AetherFrame) {
        let dmx = frame_to_dmx(frame);
        let pkt = build_artnet_dmx(self.universe, self.seq, &dmx);
        self.seq = self.seq.wrapping_add(1).max(1);
        let _ = self.socket.send_to(&pkt, self.target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artnet_packet_header_and_blackout() {
        let mut frame = AetherFrame::default();
        frame.blackout = 1;
        let dmx = frame_to_dmx(&frame);
        assert_eq!(dmx, [0u8; 16]);

        let pkt = build_artnet_dmx(0, 7, &dmx);
        assert_eq!(&pkt[0..8], b"Art-Net\0");
        assert_eq!(u16::from_le_bytes([pkt[8], pkt[9]]), 0x5000);
        assert_eq!(pkt.len(), 18 + 16);
    }
}
