use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use image::{ImageBuffer, RgbaImage};

const SCREENSHOT_DIR: &str = "screenshots";

const GL_RGBA: u32 = 0x1908;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_PACK_ALIGNMENT: u32 = 0x0D05;
const GL_VIEWPORT: u32 = 0x0BA2;

#[cfg(target_os = "windows")]
#[link(name = "opengl32")]
unsafe extern "system" {
    fn glReadPixels(x: i32, y: i32, width: i32, height: i32, format: u32, ty: u32, pixels: *mut u8);
    fn glPixelStorei(pname: u32, param: i32);
    fn glGetIntegerv(pname: u32, params: *mut i32);
}

#[cfg(target_os = "linux")]
#[link(name = "GL")]
unsafe extern "system" {
    fn glReadPixels(x: i32, y: i32, width: i32, height: i32, format: u32, ty: u32, pixels: *mut u8);
    fn glPixelStorei(pname: u32, param: i32);
    fn glGetIntegerv(pname: u32, params: *mut i32);
}

#[cfg(target_os = "macos")]
#[link(name = "OpenGL", kind = "framework")]
unsafe extern "system" {
    fn glReadPixels(x: i32, y: i32, width: i32, height: i32, format: u32, ty: u32, pixels: *mut u8);
    fn glPixelStorei(pname: u32, param: i32);
    fn glGetIntegerv(pname: u32, params: *mut i32);
}

/// Capture the current GL back buffer (sized via `GL_VIEWPORT`, so DPI scaling is
/// handled correctly) and write it to `path` as PNG. Must be called while a GL
/// context is current (i.e. immediately after rendering).
///
/// Returns the saved path on success.
pub fn capture(path: &str) -> Result<String, String> {
    let mut vp = [0i32; 4];
    unsafe { glGetIntegerv(GL_VIEWPORT, vp.as_mut_ptr()) };
    let (x, y, width, height) = (vp[0], vp[1], vp[2], vp[3]);
    if width <= 0 || height <= 0 {
        return Err(format!("invalid viewport {:?}", vp));
    }

    let pixels = (width as usize) * (height as usize) * 4;
    let mut buf = vec![0u8; pixels];
    unsafe {
        glPixelStorei(GL_PACK_ALIGNMENT, 1);
        glReadPixels(x, y, width, height, GL_RGBA, GL_UNSIGNED_BYTE, buf.as_mut_ptr());
    }

    let mut img: RgbaImage = ImageBuffer::from_raw(width as u32, height as u32, buf)
        .ok_or_else(|| "buffer size mismatch".to_string())?;
    // GL's origin is bottom-left; PNG/image's is top-left.
    image::imageops::flip_vertical_in_place(&mut img);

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
