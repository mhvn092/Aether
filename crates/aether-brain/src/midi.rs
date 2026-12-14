//! Physical USB MIDI controller listener (`midir`) for booth panic & sync controls.

use std::net::UdpSocket;

use midir::{Ignore, MidiInput, MidiInputConnection};

/// Opens the first available MIDI input port and forwards pad/knob events to `127.0.0.1:9801`.
pub fn start_midi_listener() -> Option<MidiInputConnection<()>> {
    let mut midi_in = MidiInput::new("aether-booth-midi").ok()?;
    midi_in.ignore(Ignore::None);
    let ports = midi_in.ports();
    let port = ports.first()?;
    let port_name = midi_in.port_name(port).unwrap_or_else(|_| "unknown".into());
    let sock = UdpSocket::bind("127.0.0.1:0").ok()?;

    let conn = midi_in
        .connect(
            port,
            "aether-midi-in",
            move |_stamp, msg, _| {
                if msg.len() < 3 {
                    return;
                }
                let status = msg[0] & 0xF0;
                let data1 = msg[1];
                let data2 = msg[2];
                // Note On (0x90) or CC (0xB0) mappings for APC40 / LaunchControl / pads:
                let cmd = match (status, data1, data2) {
                    (0x90, 36, v) if v > 0 => Some(r#"{"cmd":"tap"}"#.to_string()),
                    (0x90, 37, v) if v > 0 => Some(r#"{"cmd":"nudge","beats":-0.05}"#.to_string()),
                    (0x90, 38, v) if v > 0 => Some(r#"{"cmd":"nudge","beats":0.05}"#.to_string()),
                    (0x90, 39, v) => Some(format!(r#"{{"cmd":"blackout","active":{}}}"#, v > 0)),
                    (0xB0, 1, v) => {
                        let ms = ((v as f32 / 127.0) * 300.0) - 150.0;
                        Some(format!(r#"{{"cmd":"led_latency","ms":{ms:.1}}}"#))
                    }
                    _ => None,
                };
                if let Some(json) = cmd {
                    let _ = sock.send_to(json.as_bytes(), "127.0.0.1:9801");
                }
            },
            (),
        )
        .ok()?;

    tracing::info!(port = %port_name, "Connected physical MIDI booth controller");
    Some(conn)
}
