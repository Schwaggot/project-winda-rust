use std::fs;
use std::path::Path;
use std::sync::mpsc;
use std::time::{SystemTime, UNIX_EPOCH};

use image::{ImageBuffer, RgbaImage};
use piston_window::wgpu;

const SCREENSHOT_DIR: &str = "screenshots";

/// Copy the contents of a wgpu texture to a CPU buffer and write it to `path`
/// as PNG. The texture must have been created with `COPY_SRC` usage and
/// rendering to it must have been queue-submitted before this call.
///
/// Handles BGRA <-> RGBA channel swap and the 256-byte row-alignment that
/// `copy_texture_to_buffer` requires.
pub fn capture(
    path: &str,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> Result<String, String> {
    if width == 0 || height == 0 {
        return Err(format!("invalid dimensions {}x{}", width, height));
    }

    let (bgra, srgb) = match format {
        wgpu::TextureFormat::Bgra8UnormSrgb => (true, true),
        wgpu::TextureFormat::Bgra8Unorm => (true, false),
        wgpu::TextureFormat::Rgba8UnormSrgb => (false, true),
        wgpu::TextureFormat::Rgba8Unorm => (false, false),
        other => return Err(format!("unsupported surface format {:?}", other)),
    };

    let bytes_per_pixel = 4u32;
    let unpadded_bytes_per_row = width * bytes_per_pixel;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_bytes_per_row = ((unpadded_bytes_per_row + align - 1) / align) * align;
    let buffer_size = (padded_bytes_per_row as u64) * (height as u64);

    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("screenshot-readback"),
        size: buffer_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("screenshot-encoder"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(std::iter::once(encoder.finish()));

    let slice = buffer.slice(..);
    let (tx, rx) = mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| format!("device poll: {:?}", e))?;
    rx.recv()
        .map_err(|e| format!("map_async channel: {}", e))?
        .map_err(|e| format!("buffer map: {:?}", e))?;

    let mapped = slice.get_mapped_range();

    // Strip row padding, swap BGRA -> RGBA if needed, and undo the GPU's
    // sRGB encoding so the saved PNG bytes round-trip the colors that piston
    // was originally given (rather than the encoded surface representation).
    let row_bytes = (width * bytes_per_pixel) as usize;
    let mut rgba = Vec::with_capacity(row_bytes * height as usize);
    let lut: [u8; 256] = if srgb { build_srgb_decode_lut() } else { identity_lut() };
    for y in 0..height as usize {
        let start = y * padded_bytes_per_row as usize;
        let row = &mapped[start..start + row_bytes];
        for px in row.chunks_exact(4) {
            let (r, g, b, a) = if bgra {
                (px[2], px[1], px[0], px[3])
            } else {
                (px[0], px[1], px[2], px[3])
            };
            rgba.extend_from_slice(&[lut[r as usize], lut[g as usize], lut[b as usize], a]);
        }
    }
    drop(mapped);
    buffer.unmap();

    let img: RgbaImage = ImageBuffer::from_raw(width, height, rgba)
        .ok_or_else(|| "rgba buffer size mismatch".to_string())?;

    if let Some(parent) = Path::new(path).parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir {:?}: {}", parent, e))?;
        }
    }
    img.save(path).map_err(|e| format!("save: {}", e))?;
    Ok(path.to_string())
}

/// Build a default path like `screenshots/screenshot-2026-05-06_21-30-18.png`
/// using the current UTC time. Used when a client requests a snapshot without
/// specifying a path.
pub fn default_filename() -> String {
    format!("{}/screenshot-{}.png", SCREENSHOT_DIR, utc_timestamp())
}

fn utc_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let s = secs % 60;
    let m = (secs / 60) % 60;
    let h = (secs / 3600) % 24;
    let days = (secs / 86400) as i64;
    let (year, month, day) = days_to_ymd(days);
    format!("{:04}-{:02}-{:02}_{:02}-{:02}-{:02}", year, month, day, h, m, s)
}

fn identity_lut() -> [u8; 256] {
    let mut lut = [0u8; 256];
    for i in 0..256 {
        lut[i] = i as u8;
    }
    lut
}

/// Lookup table mapping an sRGB-encoded byte to its linear-light equivalent
/// (also as a byte). Used to undo the GPU's auto-conversion when reading back
/// from an sRGB-format surface so the saved PNG matches the input colors.
fn build_srgb_decode_lut() -> [u8; 256] {
    let mut lut = [0u8; 256];
    for i in 0..256 {
        let f = i as f32 / 255.0;
        let linear = if f <= 0.04045 {
            f / 12.92
        } else {
            ((f + 0.055) / 1.055).powf(2.4)
        };
        lut[i] = (linear * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    lut
}

// Howard Hinnant's "days from civil" inverse, see
// https://howardhinnant.github.io/date_algorithms.html#civil_from_days
fn days_to_ymd(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if m <= 2 { y + 1 } else { y };
    (year, m, d)
}
