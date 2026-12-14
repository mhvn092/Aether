//! Lightweight stdlib HTTP server (`http://127.0.0.1:3000`) for the Web DJ Deck.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::{Arc, Mutex};

use aether_bus::AetherFrame;
use serde::Serialize;

const INDEX_HTML: &str = include_str!("../../../web-deck/index.html");

#[derive(Serialize)]
struct TelemetryJson {
    bpm: f32,
    beat: u32,
    bar: u32,
    beat_phase: f32,
    section: u8,
    drop_in_bars: f32,
    led_latency_ms: f32,
    kick: f32,
    vocal: f32,
    bass: f32,
    blackout: bool,
    strobe: bool,
}

pub fn spawn_web_deck(shared_frame: Arc<Mutex<AetherFrame>>) {
    std::thread::spawn(move || {
        let Ok(listener) = TcpListener::bind("127.0.0.1:3000") else {
            tracing::warn!("Web Deck could not bind 127.0.0.1:3000");
            return;
        };
        let Ok(cmd_sock) = UdpSocket::bind("127.0.0.1:0") else {
            return;
        };
        tracing::info!("Web DJ Deck listening at http://127.0.0.1:3000");

        for stream in listener.incoming().flatten() {
            handle_conn(stream, &shared_frame, &cmd_sock);
        }
    });
}

fn handle_conn(mut stream: TcpStream, shared: &Arc<Mutex<AetherFrame>>, cmd_sock: &UdpSocket) {
    let mut buf = [0u8; 4096];
    let Ok(n) = stream.read(&mut buf) else {
        return;
    };
    let req = String::from_utf8_lossy(&buf[..n]);
    let first_line = req.lines().next().unwrap_or("");

    if first_line.starts_with("GET /api/state") {
        let f = shared.lock().map(|g| *g).unwrap_or_default();
        let body = serde_json::to_string(&TelemetryJson {
            bpm: f.bpm,
            beat: f.beat,
            bar: f.bar,
            beat_phase: f.beat_phase,
            section: f.section,
            drop_in_bars: f.drop_in_bars,
            led_latency_ms: f.led_latency_ms,
            kick: f.kick,
            vocal: f.vocal,
            bass: f.bass,
            blackout: f.blackout != 0,
            strobe: f.strobe_armed != 0,
        })
        .unwrap_or_else(|_| "{}".into());
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = stream.write_all(resp.as_bytes());
    } else if first_line.starts_with("POST /api/cmd") {
        if let Some((_, body)) = req.split_once("\r\n\r\n") {
            let _ = cmd_sock.send_to(body.trim().as_bytes(), "127.0.0.1:9801");
        }
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
    } else {
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            INDEX_HTML.len(),
            INDEX_HTML
        );
        let _ = stream.write_all(resp.as_bytes());
    }
}
