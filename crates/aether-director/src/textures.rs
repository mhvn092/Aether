//! Fast compiled Rust generator for crisp 2048x2048 seamless PBR texture sets
//! (`_Albedo.png`, `_Normal.png`, `_ORM.png`, `_Emissive.png`) imported into UE 5.8.

use std::path::Path;

use image::{Rgb, RgbImage};

const TEX_SIZE: u32 = 2048;

#[inline]
fn hash2(ix: i32, iy: i32, period: i32, seed: u32) -> f32 {
    let x = ix.rem_euclid(period) as u32;
    let y = iy.rem_euclid(period) as u32;
    let mut h = x.wrapping_mul(374761393)
        ^ y.wrapping_mul(668265263)
        ^ seed.wrapping_mul(1442695041);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65535.0
}

#[inline]
fn tile_noise(u: f32, v: f32, period: i32, seed: u32) -> f32 {
    let x = u * period as f32;
    let y = v * period as f32;
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);

    let a = hash2(ix, iy, period, seed);
    let b = hash2(ix + 1, iy, period, seed);
    let c = hash2(ix, iy + 1, period, seed);
    let d = hash2(ix + 1, iy + 1, period, seed);
    let ab = a + (b - a) * sx;
    let cd = c + (d - c) * sx;
    ab + (cd - ab) * sy
}

fn tile_fbm(u: f32, v: f32, base_period: i32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.5f32;
    let mut norm = 0.0f32;
    let mut p = base_period;
    for o in 0..octaves {
        sum += tile_noise(u, v, p, seed + o * 31) * amp;
        norm += amp;
        amp *= 0.5;
        p *= 2;
    }
    sum / norm.max(1e-5)
}

#[inline]
fn u8_c(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn write_pbr_set<F>(out_dir: &Path, name: &str, eval: F) -> Result<(), String>
where
    F: Fn(f32, f32) -> (f32, [f32; 3], [f32; 3], f32) + Sync,
{
    let n = TEX_SIZE as usize;
    let mut heights = vec![0.0f32; n * n];
    let mut albedo = RgbImage::new(TEX_SIZE, TEX_SIZE);
    let mut orm = RgbImage::new(TEX_SIZE, TEX_SIZE);
    let mut emissive = RgbImage::new(TEX_SIZE, TEX_SIZE);

    for y in 0..n {
        let v = y as f32 / n as f32;
        for x in 0..n {
            let u = x as f32 / n as f32;
            let (h, alb, orm_val, em) = eval(u, v);
            heights[y * n + x] = h;
            albedo.put_pixel(x as u32, y as u32, Rgb([u8_c(alb[0]), u8_c(alb[1]), u8_c(alb[2])]));
            orm.put_pixel(x as u32, y as u32, Rgb([u8_c(orm_val[0]), u8_c(orm_val[1]), u8_c(orm_val[2])]));
            let e8 = u8_c(em);
            emissive.put_pixel(x as u32, y as u32, Rgb([e8, e8, e8]));
        }
    }

    // Sobel tangent-space normal map from heightfield (seamless wrap)
    let mut normal = RgbImage::new(TEX_SIZE, TEX_SIZE);
    let strength = 6.5f32;
    let h_at = |ix: isize, iy: isize| -> f32 {
        let wx = ix.rem_euclid(n as isize) as usize;
        let wy = iy.rem_euclid(n as isize) as usize;
        heights[wy * n + wx]
    };
    for y in 0..n as isize {
        for x in 0..n as isize {
            let tl = h_at(x - 1, y - 1);
            let t = h_at(x, y - 1);
            let tr = h_at(x + 1, y - 1);
            let l = h_at(x - 1, y);
            let r = h_at(x + 1, y);
            let bl = h_at(x - 1, y + 1);
            let b = h_at(x, y + 1);
            let br = h_at(x + 1, y + 1);

            let dx = (tr + 2.0 * r + br) - (tl + 2.0 * l + bl);
            let dy = (bl + 2.0 * b + br) - (tl + 2.0 * t + tr);
            let nx = -dx * strength;
            let ny = -dy * strength;
            let nz = 1.0f32;
            let inv_len = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
            normal.put_pixel(
                x as u32,
                y as u32,
                Rgb([
                    u8_c(nx * inv_len * 0.5 + 0.5),
                    u8_c(ny * inv_len * 0.5 + 0.5),
                    u8_c(nz * inv_len * 0.5 + 0.5),
                ]),
            );
        }
    }

    albedo.save(out_dir.join(format!("T_{name}_Albedo.png"))).map_err(|e| e.to_string())?;
    normal.save(out_dir.join(format!("T_{name}_Normal.png"))).map_err(|e| e.to_string())?;
    orm.save(out_dir.join(format!("T_{name}_ORM.png"))).map_err(|e| e.to_string())?;
    emissive.save(out_dir.join(format!("T_{name}_Emissive.png"))).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn generate_all_textures(out_dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    // 1. Basalt: chiseled volcanic rock + hairline fissure emissives
    write_pbr_set(out_dir, "Basalt", |u, v| {
        let macro_n = tile_fbm(u, v, 8, 5, 11);
        let micro_n = tile_fbm(u, v, 64, 3, 97);
        let crack_f = (tile_fbm(u, v, 6, 4, 211) - 0.5).abs();
        let crack = ((0.016 - crack_f) / 0.014).clamp(0.0, 1.0);
        let h = macro_n * 0.72 + micro_n * 0.28 - crack * 0.35;
        let base = 0.04 + macro_n * 0.05 + micro_n * 0.03;
        let ao = (0.45 + 0.55 * macro_n) * (1.0 - 0.65 * crack);
        let rough = (0.48 + (1.0 - macro_n) * 0.34).clamp(0.22, 0.90);
        (h, [base, base * 1.02, base * 1.06], [ao, rough, 0.12], crack)
    })?;

    // 2. ObsidianPanel: machined dark titanium architectural plates + glowing grid seams
    write_pbr_set(out_dir, "ObsidianPanel", |u, v| {
        let gu = (u * 4.0).fract();
        let gv = (v * 4.0).fract();
        let edge_d = gu.min(1.0 - gu).min(gv.min(1.0 - gv));
        let groove = ((0.018 - edge_d) / 0.012).clamp(0.0, 1.0);
        let seam_glow = ((0.008 - edge_d) / 0.006).clamp(0.0, 1.0);
        let brush = tile_fbm(u * 2.0, v * 0.25, 32, 3, 307);
        let h = 0.85 - groove * 0.45 + brush * 0.06;
        let base = (0.045 + brush * 0.025) * (1.0 - 0.5 * groove);
        let ao = 1.0 - groove * 0.7;
        let rough = 0.18 + brush * 0.16 + groove * 0.4;
        (h, [base, base * 1.03, base * 1.08], [ao, rough, 0.78], seam_glow)
    })?;

    // 3. WetMirrorFloor: flooded dark obsidian mirror with subtle puddle roughness & damp stone ripples
    write_pbr_set(out_dir, "WetMirrorFloor", |u, v| {
        let puddle = tile_fbm(u, v, 6, 4, 419);
        let ripple = tile_fbm(u, v, 32, 3, 503);
        let wet_mask = ((puddle - 0.38) / 0.22).clamp(0.0, 1.0);
        let h = (1.0 - wet_mask) * (0.25 + 0.35 * ripple) + wet_mask * (0.20 + 0.03 * ripple);
        let rough = 0.025 + (1.0 - wet_mask) * (0.14 + 0.12 * ripple);
        let base = 0.025 + (1.0 - wet_mask) * 0.02;
        (h, [base, base, base * 1.05], [0.95, rough, 0.18], 0.0)
    })?;

    // 4. KintsugiMarble: dark obsidian marble with razor-thin gold fracture veins
    write_pbr_set(out_dir, "KintsugiMarble", |u, v| {
        let swirl = tile_fbm(u, v, 4, 4, 613);
        let vein_a = (tile_fbm(u + swirl * 0.12, v - swirl * 0.10, 8, 4, 709) - 0.49).abs();
        let vein = ((0.011 - vein_a) / 0.009).clamp(0.0, 1.0);
        let micro = tile_fbm(u, v, 48, 3, 811);
        let h = 0.65 + swirl * 0.18 + micro * 0.08 - vein * 0.18;
        let base = 0.03 + swirl * 0.04;
        let alb = [
            base + vein * 0.65,
            base + vein * 0.42,
            base * 1.05 + vein * 0.08,
        ];
        let rough = (0.12 + micro * 0.14) * (1.0 - vein) + vein * 0.08;
        let metal = 0.15 * (1.0 - vein) + vein * 0.95;
        (h, alb, [1.0 - vein * 0.3, rough, metal], vein)
    })?;

    Ok(())
}
