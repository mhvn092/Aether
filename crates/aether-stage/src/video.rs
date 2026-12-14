//! Background `ffmpeg` frame-stream decoder for pre-baked `HEVC All-Intra` / `.mp4` stems.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

pub struct VideoStemPlayer {
    latest_rgba: Arc<Mutex<Vec<u8>>>,
    _child: Arc<Mutex<Option<Child>>>,
}

impl VideoStemPlayer {
    /// Spawns a looping `ffmpeg` decoder outputting `width x height` RGBA frames.
    pub fn spawn(path: &Path, width: u32, height: u32) -> std::io::Result<Self> {
        let mut child = Command::new("ffmpeg")
            .args([
                "-stream_loop",
                "-1",
                "-i",
                path.to_str().unwrap_or(""),
                "-vf",
                &format!("scale={width}:{height}"),
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;

        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| std::io::Error::other("missing ffmpeg stdout"))?;
        let frame_bytes = (width * height * 4) as usize;
        let latest_rgba = Arc::new(Mutex::new(vec![0u8; frame_bytes]));
        let latest_bg = Arc::clone(&latest_rgba);
        let child_arc = Arc::new(Mutex::new(Some(child)));

        std::thread::spawn(move || {
            let mut buf = vec![0u8; frame_bytes];
            while stdout.read_exact(&mut buf).is_ok() {
                if let Ok(mut guard) = latest_bg.lock() {
                    guard.copy_from_slice(&buf);
                }
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
        });

        Ok(Self {
            latest_rgba,
            _child: child_arc,
        })
    }

    /// Copies the newest decoded RGBA frame into `out` if available.
    pub fn read_frame(&self, out: &mut Vec<u8>) -> bool {
        if let Ok(guard) = self.latest_rgba.lock() {
            if out.len() != guard.len() {
                out.resize(guard.len(), 0);
            }
            out.copy_from_slice(&guard);
            return true;
        }
        false
    }
}

impl Drop for VideoStemPlayer {
    fn drop(&mut self) {
        if let Ok(mut guard) = self._child.lock() {
            if let Some(ref mut c) = *guard {
                let _ = c.kill();
            }
        }
    }
}
