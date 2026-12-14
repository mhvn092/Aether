//! Lock-free Seqlock shared memory transport for `AetherBus`.
//!
//! Uses `Local\AetherBusSHM` on Windows (no Administrator privileges required)
//! and falls back to an in-process buffer on non-Windows targets.

use std::sync::atomic::{fence, AtomicU64, Ordering};

use crate::{AetherFrame, BusError};

#[cfg(windows)]
mod platform {
    use bytemuck::Zeroable;
    use std::ffi::c_void;
    use std::ptr::{copy_nonoverlapping, null_mut};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, MapViewOfFile, UnmapViewOfFile, FILE_MAP_ALL_ACCESS,
        MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READWRITE,
    };

    use super::*;

    pub struct ShmRegion {
        handle: HANDLE,
        view: MEMORY_MAPPED_VIEW_ADDRESS,
    }

    // SAFETY: The mapped view points to a fixed 512-byte Seqlock-protected page.
    unsafe impl Send for ShmRegion {}
    unsafe impl Sync for ShmRegion {}

    impl ShmRegion {
        pub fn open_or_create(name: &str) -> Result<Self, BusError> {
            let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let size = std::mem::size_of::<AetherFrame>() as u32;
            let handle = unsafe {
                CreateFileMappingW(
                    INVALID_HANDLE_VALUE,
                    null_mut(),
                    PAGE_READWRITE,
                    0,
                    size,
                    wide.as_ptr(),
                )
            };
            if handle.is_null() {
                return Err(BusError::Shm(format!(
                    "CreateFileMappingW failed for {name}: {}",
                    std::io::Error::last_os_error()
                )));
            }
            let view = unsafe { MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, size as usize) };
            if view.Value.is_null() {
                unsafe { CloseHandle(handle) };
                return Err(BusError::Shm(format!(
                    "MapViewOfFile failed for {name}: {}",
                    std::io::Error::last_os_error()
                )));
            }
            Ok(Self { handle, view })
        }

        #[inline]
        pub fn as_ptr(&self) -> *mut AetherFrame {
            self.view.Value as *mut AetherFrame
        }

        pub fn write_frame(&self, frame: &AetherFrame, seq: &AtomicU64) {
            let dst = self.as_ptr();
            // Odd sequence number marks write in progress.
            let next_odd = seq.load(Ordering::Relaxed).wrapping_add(1) | 1;
            unsafe {
                let seq_ptr = dst as *mut AtomicU64;
                (*seq_ptr).store(next_odd, Ordering::Release);
                fence(Ordering::SeqCst);
                let payload_bytes = std::mem::size_of::<AetherFrame>() - 8;
                copy_nonoverlapping(
                    (frame as *const AetherFrame as *const u8).add(8),
                    (dst as *mut u8).add(8),
                    payload_bytes,
                );
                fence(Ordering::SeqCst);
                let even = next_odd.wrapping_add(1);
                (*seq_ptr).store(even, Ordering::Release);
                seq.store(even, Ordering::Relaxed);
            }
        }

        pub fn read_frame(&self) -> Option<AetherFrame> {
            let src = self.as_ptr();
            for _ in 0..16 {
                let seq1 = unsafe { (*(src as *const AtomicU64)).load(Ordering::Acquire) };
                if seq1 & 1 == 1 {
                    std::hint::spin_loop();
                    continue;
                }
                let mut out = AetherFrame::zeroed();
                unsafe {
                    copy_nonoverlapping(
                        src as *const u8,
                        &mut out as *mut AetherFrame as *mut u8,
                        std::mem::size_of::<AetherFrame>(),
                    );
                }
                fence(Ordering::Acquire);
                let seq2 = unsafe { (*(src as *const AtomicU64)).load(Ordering::Acquire) };
                if seq1 == seq2 {
                    out.seq_lock = seq2;
                    return Some(out);
                }
            }
            None
        }
    }

    impl Drop for ShmRegion {
        fn drop(&mut self) {
            unsafe {
                if !self.view.Value.is_null() {
                    let _ = UnmapViewOfFile(self.view);
                    self.view = MEMORY_MAPPED_VIEW_ADDRESS { Value: null_mut() };
                }
                if !self.handle.is_null() {
                    let _ = CloseHandle(self.handle);
                    self.handle = null_mut() as *mut c_void;
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    use std::sync::Mutex;

    pub struct ShmRegion {
        buf: Mutex<AetherFrame>,
    }

    impl ShmRegion {
        pub fn open_or_create(_name: &str) -> Result<Self, BusError> {
            Ok(Self {
                buf: Mutex::new(AetherFrame::default()),
            })
        }

        pub fn write_frame(&self, frame: &AetherFrame, seq: &AtomicU64) {
            let even = seq.fetch_add(2, Ordering::Relaxed).wrapping_add(2) & !1;
            if let Ok(mut guard) = self.buf.lock() {
                *guard = *frame;
                guard.seq_lock = even;
            }
        }

        pub fn read_frame(&self) -> Option<AetherFrame> {
            self.buf.lock().ok().map(|g| *g)
        }
    }
}

/// Seqlock-protected shared-memory writer for `aether-brain`.
pub struct ShmBusWriter {
    region: platform::ShmRegion,
    seq: AtomicU64,
}

impl ShmBusWriter {
    pub fn open_or_create(name: &str) -> Result<Self, BusError> {
        Ok(Self {
            region: platform::ShmRegion::open_or_create(name)?,
            seq: AtomicU64::new(0),
        })
    }

    #[inline]
    pub fn publish(&self, frame: &AetherFrame) {
        self.region.write_frame(frame, &self.seq);
    }
}

/// Seqlock-protected shared-memory reader for `aether-stage` and `aether-hero`.
pub struct ShmBusReader {
    region: platform::ShmRegion,
}

impl ShmBusReader {
    pub fn open_or_create(name: &str) -> Result<Self, BusError> {
        Ok(Self {
            region: platform::ShmRegion::open_or_create(name)?,
        })
    }

    #[inline]
    pub fn read_snapshot(&self) -> Option<AetherFrame> {
        self.region.read_frame()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shm_seqlock_roundtrip() {
        let name = format!(r"Local\AetherBusTest_{}", std::process::id());
        let writer = ShmBusWriter::open_or_create(&name).expect("create writer");
        let reader = ShmBusReader::open_or_create(&name).expect("create reader");

        let mut frame = AetherFrame::default();
        frame.bpm = 126.0;
        frame.kick = 0.88;
        frame.led_latency_ms = -45.0;
        writer.publish(&frame);

        let snap = reader.read_snapshot().expect("snapshot");
        assert_eq!(snap.bpm, 126.0);
        assert_eq!(snap.kick, 0.88);
        assert_eq!(snap.led_latency_ms, -45.0);
        assert_eq!(snap.seq_lock & 1, 0);
    }
}
