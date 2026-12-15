//! WGSL `#include` preprocessor, 250ms file mtime watcher, and error-scoped safe shader compilation.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

pub struct ShaderLoader {
    root: PathBuf,
    mtimes: HashMap<PathBuf, SystemTime>,
    last_check: Instant,
}

impl ShaderLoader {
    pub fn new(shader_root: impl Into<PathBuf>) -> Self {
        Self {
            root: shader_root.into(),
            mtimes: HashMap::new(),
            last_check: Instant::now(),
        }
    }

    pub fn load_preprocessed(&mut self, rel_path: &str) -> Result<String, String> {
        let full = self.root.join(rel_path);
        let mut visited = HashSet::new();
        self.expand_file(&full, &mut visited)
    }

    fn expand_file(&mut self, path: &Path, visited: &mut HashSet<PathBuf>) -> Result<String, String> {
        let canon = path.to_path_buf();
        if !visited.insert(canon.clone()) {
            return Err(format!("Cyclic #include at {}", path.display()));
        }

        if let Ok(meta) = std::fs::metadata(path) {
            if let Ok(mt) = meta.modified() {
                self.mtimes.insert(canon.clone(), mt);
            }
        }

        let src = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed reading {}: {e}", path.display()))?;

        let mut out = String::with_capacity(src.len() + 256);
        for (line_no, line) in src.lines().enumerate() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("#include") {
                let inc = rest.trim().trim_matches('"');
                let inc_path = self.root.join(inc);
                let expanded = self.expand_file(&inc_path, visited).map_err(|e| {
                    format!("{} line {}: {e}", path.display(), line_no + 1)
                })?;
                out.push_str(&expanded);
                out.push('\n');
            } else {
                out.push_str(line);
                out.push('\n');
            }
        }
        visited.remove(&canon);
        Ok(out)
    }

    /// Returns `true` if any tracked shader file changed since the last load (polls every 250ms).
    pub fn poll_changed(&mut self) -> bool {
        if self.last_check.elapsed() < Duration::from_millis(250) {
            return false;
        }
        self.last_check = Instant::now();
        for (path, old_mt) in &self.mtimes {
            if let Ok(meta) = std::fs::metadata(path) {
                if let Ok(new_mt) = meta.modified() {
                    if new_mt != *old_mt {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// Compiles a WGSL shader module using `wgpu` validation error scope so syntax errors
/// never panic or crash the running compositor.
pub fn compile_wgsl_safe(
    device: &wgpu::Device,
    label: &str,
    source: &str,
) -> Result<wgpu::ShaderModule, String> {
    device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let err = pollster::block_on(device.pop_error_scope());
    if let Some(e) = err {
        Err(format!("{label}: {e}"))
    } else {
        Ok(module)
    }
}
