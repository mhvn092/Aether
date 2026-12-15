//! Offscreen render targets for raymarch, temporal ping-pong, particles, 5-level bloom, and capture.

use bytemuck::{Pod, Zeroable};

pub const BLOOM_LEVELS: usize = 5;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct BloomParamsUniform {
    pub texel_size: [f32; 4],
}

pub struct TextureSlot {
    pub tex: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub width: u32,
    pub height: u32,
}

impl TextureSlot {
    pub fn create(
        device: &wgpu::Device,
        label: &str,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        usage: wgpu::TextureUsages,
    ) -> Self {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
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
            usage,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            tex,
            view,
            width: width.max(1),
            height: height.max(1),
        }
    }
}

pub struct RenderTargets {
    pub width: u32,
    pub height: u32,
    pub ray_w: u32,
    pub ray_h: u32,
    pub ray_hdr: TextureSlot,
    pub ray_depth: TextureSlot,
    pub temporal_hist: [TextureSlot; 2],
    pub part_hdr: TextureSlot,
    pub bloom_mips: Vec<TextureSlot>,
    pub capture_ldr: TextureSlot,
    pub ref_tex: TextureSlot,
}

impl RenderTargets {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, width: u32, height: u32, render_scale: f32) -> Self {
        let w = width.max(16);
        let h = height.max(16);
        let ray_w = ((w as f32 * render_scale).round() as u32).clamp(16, w);
        let ray_h = ((h as f32 * render_scale).round() as u32).clamp(16, h);

        let hdr_usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let ray_hdr = TextureSlot::create(device, "ray_hdr", ray_w, ray_h, wgpu::TextureFormat::Rgba16Float, hdr_usage);
        let ray_depth = TextureSlot::create(device, "ray_depth", ray_w, ray_h, wgpu::TextureFormat::R32Float, hdr_usage);

        let temporal_hist = [
            TextureSlot::create(device, "temporal_0", w, h, wgpu::TextureFormat::Rgba16Float, hdr_usage),
            TextureSlot::create(device, "temporal_1", w, h, wgpu::TextureFormat::Rgba16Float, hdr_usage),
        ];

        let part_hdr = TextureSlot::create(device, "part_hdr", w, h, wgpu::TextureFormat::Rgba16Float, hdr_usage);

        let mut bloom_mips = Vec::with_capacity(BLOOM_LEVELS);
        let mut bw = (w / 2).max(1);
        let mut bh = (h / 2).max(1);
        for i in 0..BLOOM_LEVELS {
            bloom_mips.push(TextureSlot::create(
                device,
                &format!("bloom_{i}"),
                bw,
                bh,
                wgpu::TextureFormat::Rgba16Float,
                hdr_usage,
            ));
            bw = (bw / 2).max(1);
            bh = (bh / 2).max(1);
        }

        let capture_ldr = TextureSlot::create(
            device,
            "capture_ldr",
            w,
            h,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );

        let ref_tex = Self::create_dummy_ref(device, queue);

        Self {
            width: w,
            height: h,
            ray_w,
            ray_h,
            ray_hdr,
            ray_depth,
            temporal_hist,
            part_hdr,
            bloom_mips,
            capture_ldr,
            ref_tex,
        }
    }

    pub fn create_dummy_ref(device: &wgpu::Device, queue: &wgpu::Queue) -> TextureSlot {
        let slot = TextureSlot::create(
            device,
            "ref_dummy",
            1,
            1,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &slot.tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[0, 0, 0, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        slot
    }

    pub fn load_ref_png(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, path: &std::path::Path) -> Result<(), String> {
        let img = image::open(path).map_err(|e| format!("Failed opening {}: {e}", path.display()))?.to_rgba8();
        let (iw, ih) = img.dimensions();
        let slot = TextureSlot::create(
            device,
            "ref_png",
            iw,
            ih,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &slot.tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            img.as_raw(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * iw),
                rows_per_image: Some(ih),
            },
            wgpu::Extent3d {
                width: iw,
                height: ih,
                depth_or_array_layers: 1,
            },
        );
        self.ref_tex = slot;
        Ok(())
    }
}
