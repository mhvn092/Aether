//! Optional `midir` MIDI controller input mapped to booth controls.

use std::sync::mpsc::{self, Receiver};

use midir::{Ignore, MidiInput, MidiInputConnection};

#[derive(Debug, Clone, Copy)]
pub enum MidiEvent {
    ToggleBlackout,
    SetDimmer(f32),
    ForceDrop,
    ForceBreak,
    ToggleHold,
    ToggleSceneLock,
    NextScene,
    TapTempo,
    NudgePhase(f32),
    Strobe,
}

pub struct MidiListener {
    _conns: Vec<MidiInputConnection<()>>,
    rx: Receiver<MidiEvent>,
}

impl MidiListener {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel();
        let mut conns = Vec::new();

        if let Ok(mut midi_in) = MidiInput::new("aether-v4") {
            midi_in.ignore(Ignore::None);
            let ports = midi_in.ports();
            for port in ports {
                let port_name = midi_in.port_name(&port).unwrap_or_else(|_| "MIDI".into());
                let tx_port = tx.clone();
                if let Ok(mi) = MidiInput::new("aether-v4-port") {
                    if let Ok(conn) = mi.connect(
                        &port,
                        "aether-midi",
                        move |_stamp, msg, _| {
                            if let Some(ev) = parse_midi(msg) {
                                let _ = tx_port.send(ev);
                            }
                        },
                        (),
                    ) {
                        tracing::info!(port = %port_name, "Connected MIDI input");
                        conns.push(conn);
                    }
                }
            }
        }

        Self { _conns: conns, rx }
    }

    pub fn poll(&self) -> Option<MidiEvent> {
        self.rx.try_recv().ok()
    }
}

fn parse_midi(msg: &[u8]) -> Option<MidiEvent> {
    if msg.len() < 3 {
        return None;
    }
    let status = msg[0] & 0xF0;
    let d1 = msg[1];
    let d2 = msg[2];

    match status {
        0x90 if d2 > 0 => match d1 {
            36 | 48 => Some(MidiEvent::ToggleBlackout),
            37 | 49 => Some(MidiEvent::Strobe),
            38 | 50 => Some(MidiEvent::ForceDrop),
            39 | 51 => Some(MidiEvent::ForceBreak),
            40 | 52 => Some(MidiEvent::ToggleHold),
            41 | 53 => Some(MidiEvent::ToggleSceneLock),
            42 | 54 => Some(MidiEvent::NextScene),
            43 | 55 => Some(MidiEvent::TapTempo),
            44 | 56 => Some(MidiEvent::NudgePhase(-0.04)),
            45 | 57 => Some(MidiEvent::NudgePhase(0.04)),
            _ => None,
        },
        0xB0 => match d1 {
            7 | 14 | 77 => Some(MidiEvent::SetDimmer(d2 as f32 / 127.0)),
            _ => None,
        },
        _ => None,
    }
}
