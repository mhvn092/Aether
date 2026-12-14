//! AOV Relighting stem texture manager (Beauty RGBA + packed Normal/Depth/Emissive).

use wgpu::util::DeviceExt;

pub struct AovTextures {
    pub width: u32,
    pub height: u32,
    pub beauty_view: wgpu::TextureView,
    pub aov_view: wgpu::TextureView,
    beauty_tex: wgpu::Texture,
    aov_tex: wgpu::Texture,
}

impl AovTextures {
    pub fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let beauty_tex = create_tex(device, "aov_beauty", width, height, wgpu::TextureFormat::Rgba8UnormSrgb);
        let aov_tex = create_tex(device, "aov_data", width, height, wgpu::TextureFormat::Rgba8Unorm);
        let beauty_view = beauty_tex.create_view(&Default::default());
        let aov_view = aov_tex.create_view(&Default::default());
        Self {
            width,
            height,
            beauty_view,
            aov_view,
            beauty_tex,
            aov_tex,
        }
    }

    /// Uploads a CPU-staged Beauty + AOV frame pair to the GPU.
    pub fn upload_frame(&self, queue: &wgpu::Queue, beauty_rgba: &[u8], aov_rgba: &[u8]) {
        let size = wgpu::Extent3d {
            width: self.width,
            height: self.height,
            depth_or_array_layers: 1,
        };
        queue.write_texture(
            self.beauty_tex.as_image_copy(),
            beauty_rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.width * 4),
                rows_per_image: Some(self.height),
            },
            size,
        );
        queue.write_texture(
            self.aov_tex.as_image_copy(),
            aov_rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.width * 4),
                rows_per_image: Some(self.height),
            },
            size,
        );
    }

    /// Generates a monumental sculpted-monolith Beauty + AOV frame for offline verification.
    pub fn upload_synthetic_monolith(&self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let w = self.width as usize;
        let h = self.height as usize;
        let mut beauty = vec![0u8; w * h * 4];
        let mut aov = vec![0u8; w * h * 4];

        for y in 0..h {
            let ny = (y as f32 / h as f32) * 2.0 - 1.0;
            for x in 0..w {
                let nx = ((x as f32 / w as f32) * 2.0 - 1.0) * (w as f32 / h as f32);
                let idx = (y * w + x) * 4;

                // Sculpted cybernetic monolith / bust silhouette in center of void.
                let dx = nx / 0.24;
                let dy = (ny + 0.05) / 0.62;
                let r2 = dx * dx + dy * dy;
                if r2 < 1.0 && ny < 0.56 {
                    let nz = (1.0 - r2).sqrt();
                    let shade = (0.14 + nz * 0.28).clamp(0.0, 1.0);
                    let v = (shade * 255.0) as u8;
                    beauty[idx] = v;
                    beauty[idx + 1] = (v as f32 * 0.96) as u8;
                    beauty[idx + 2] = (v as f32 * 0.92) as u8;
                    beauty[idx + 3] = 255;

                    // Normal XY in [0..255], Depth in B, Emissive visor/veins in A.
                    aov[idx] = (((dx * 0.5) + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
                    aov[idx + 1] = (((-dy * 0.5) + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
                    aov[idx + 2] = ((1.0 - nz * 0.6) * 255.0) as u8;
                    let visor = ((ny + 0.22).abs() < 0.025 && nx.abs() < 0.14)
                        || ((nx * 14.0 + ny * 6.0).sin().abs() > 0.97 && r2 < 0.85);
                    aov[idx + 3] = if visor { 255 } else { 0 };
                }
            }
        }
        let _ = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("aov_init_fence"),
            contents: &[0u8; 4],
            usage: wgpu::BufferUsages::COPY_SRC,
        });
        self.upload_frame(queue, &beauty, &aov);
    }
}

fn create_tex(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
