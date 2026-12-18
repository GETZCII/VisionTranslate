use crate::error::CoreError;
use crate::image_prep::PreparedImage;

/// Rectangular screen capture region in virtual desktop coordinates (`x,y,width,height`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureRegion {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl CaptureRegion {
    /// Parses `"x,y,width,height"` into a validated `CaptureRegion`.
    pub fn parse(spec: &str) -> Result<Self, CoreError> {
        let parts: Vec<&str> = spec.split(',').map(str::trim).collect();
        if parts.len() != 4 {
            return Err(CoreError::Config(format!(
                "Invalid region '{spec}'. Expected format: x,y,width,height"
            )));
        }

        let x = parts[0].parse::<i32>().map_err(|_| {
            CoreError::Config(format!("Invalid region x coordinate: '{}'", parts[0]))
        })?;
        let y = parts[1].parse::<i32>().map_err(|_| {
            CoreError::Config(format!("Invalid region y coordinate: '{}'", parts[1]))
        })?;
        let width = parts[2]
            .parse::<u32>()
            .map_err(|_| CoreError::Config(format!("Invalid region width: '{}'", parts[2])))?;
        let height = parts[3]
            .parse::<u32>()
            .map_err(|_| CoreError::Config(format!("Invalid region height: '{}'", parts[3])))?;

        if width == 0 || height == 0 {
            return Err(CoreError::Config(
                "Capture region width and height must be greater than zero".to_string(),
            ));
        }

        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }
}

/// Captures the full virtual screen (or optional `region`) and returns a normalized `PreparedImage`.
pub fn capture_screen(
    region: Option<CaptureRegion>,
    upscale_small: bool,
) -> Result<PreparedImage, CoreError> {
    capture_os_screen(region, upscale_small)
}

#[cfg(target_os = "windows")]
fn capture_os_screen(
    region: Option<CaptureRegion>,
    upscale_small: bool,
) -> Result<PreparedImage, CoreError> {
    use core::ffi::c_void;
    use std::mem::size_of;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        SRCCOPY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN,
        SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    };

    let (src_x, src_y, width, height) = if let Some(r) = region {
        let w = i32::try_from(r.width)
            .map_err(|_| CoreError::Image("Capture width exceeds i32 range".to_string()))?;
        let h = i32::try_from(r.height)
            .map_err(|_| CoreError::Image("Capture height exceeds i32 range".to_string()))?;
        (r.x, r.y, w, h)
    } else {
        // SAFETY: Querying virtual screen dimensions is safe Win32 metric lookup.
        unsafe {
            let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            if vw > 0 && vh > 0 {
                (
                    GetSystemMetrics(SM_XVIRTUALSCREEN),
                    GetSystemMetrics(SM_YVIRTUALSCREEN),
                    vw,
                    vh,
                )
            } else {
                (
                    0,
                    0,
                    GetSystemMetrics(SM_CXSCREEN),
                    GetSystemMetrics(SM_CYSCREEN),
                )
            }
        }
    };

    if width <= 0 || height <= 0 {
        return Err(CoreError::Image(
            "Screen capture dimensions must be positive".to_string(),
        ));
    }

    // SAFETY: All GDI handles (screen_dc, mem_dc, bitmap, old_obj) are checked and cleaned up on every path.
    unsafe {
        let screen_dc = GetDC(HWND::default());
        if screen_dc.is_invalid() {
            return Err(CoreError::Image("Failed to acquire screen DC".to_string()));
        }

        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_invalid() {
            let _ = ReleaseDC(HWND::default(), screen_dc);
            return Err(CoreError::Image(
                "Failed to create compatible memory DC".to_string(),
            ));
        }

        let bitmap = CreateCompatibleBitmap(screen_dc, width, height);
        if bitmap.is_invalid() {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(HWND::default(), screen_dc);
            return Err(CoreError::Image(
                "Failed to create compatible bitmap".to_string(),
            ));
        }

        let old_obj = SelectObject(mem_dc, bitmap);
        let blt_res = BitBlt(
            mem_dc, 0, 0, width, height, screen_dc, src_x, src_y, SRCCOPY,
        );
        if let Err(err) = blt_res {
            let _ = SelectObject(mem_dc, old_obj);
            let _ = DeleteObject(bitmap);
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(HWND::default(), screen_dc);
            return Err(CoreError::Image(format!(
                "BitBlt screen capture failed: {err}"
            )));
        }

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // Top-down scanlines so no vertical flip is needed.
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let byte_len = (width as usize) * (height as usize) * 4;
        let mut bgra = vec![0u8; byte_len];
        let scanlines = GetDIBits(
            mem_dc,
            bitmap,
            0,
            height as u32,
            Some(bgra.as_mut_ptr() as *mut c_void),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        let _ = SelectObject(mem_dc, old_obj);
        let _ = DeleteObject(bitmap);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(HWND::default(), screen_dc);

        if scanlines == 0 {
            return Err(CoreError::Image(
                "GetDIBits failed to read captured pixels".to_string(),
            ));
        }

        // Convert BGRA to RGBA with solid alpha.
        for px in bgra.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
            px[3] = 255;
        }

        PreparedImage::prepare_from_rgba(width as u32, height as u32, &bgra, upscale_small)
    }
}

#[cfg(target_os = "macos")]
fn capture_os_screen(
    region: Option<CaptureRegion>,
    upscale_small: bool,
) -> Result<PreparedImage, CoreError> {
    let tmp = temp_capture_path();
    let mut cmd = std::process::Command::new("screencapture");
    cmd.arg("-x");
    if let Some(r) = region {
        cmd.arg("-R")
            .arg(format!("{},{},{},{}", r.x, r.y, r.width, r.height));
    }
    cmd.arg(&tmp);

    let status = cmd
        .status()
        .map_err(|e| CoreError::Image(format!("Failed to launch screencapture: {e}")))?;
    if !status.success() {
        let _ = std::fs::remove_file(&tmp);
        return Err(CoreError::Image(format!(
            "screencapture exited with {status}"
        )));
    }

    let res = PreparedImage::prepare_from_path(&tmp, upscale_small);
    let _ = std::fs::remove_file(&tmp);
    res
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn capture_os_screen(
    region: Option<CaptureRegion>,
    upscale_small: bool,
) -> Result<PreparedImage, CoreError> {
    let tmp = temp_capture_path();

    // Try Wayland (`grim`), GNOME (`gnome-screenshot`), then X11 ImageMagick (`import`).
    if let Some(r) = region {
        let grim_geom = format!("{},{} {}x{}", r.x, r.y, r.width, r.height);
        if run_capture_cmd("grim", &["-g", &grim_geom, &tmp.to_string_lossy()]) {
            let res = PreparedImage::prepare_from_path(&tmp, upscale_small);
            let _ = std::fs::remove_file(&tmp);
            return res;
        }
        let crop = format!("{}x{}+{}+{}", r.width, r.height, r.x, r.y);
        if run_capture_cmd(
            "import",
            &["-window", "root", "-crop", &crop, &tmp.to_string_lossy()],
        ) {
            let res = PreparedImage::prepare_from_path(&tmp, upscale_small);
            let _ = std::fs::remove_file(&tmp);
            return res;
        }
    } else {
        for (bin, args) in [
            ("grim", vec![tmp.to_string_lossy().to_string()]),
            (
                "gnome-screenshot",
                vec!["-f".to_string(), tmp.to_string_lossy().to_string()],
            ),
            (
                "import",
                vec![
                    "-window".to_string(),
                    "root".to_string(),
                    tmp.to_string_lossy().to_string(),
                ],
            ),
        ] {
            let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
            if run_capture_cmd(bin, &arg_refs) {
                let res = PreparedImage::prepare_from_path(&tmp, upscale_small);
                let _ = std::fs::remove_file(&tmp);
                return res;
            }
        }
    }

    let _ = std::fs::remove_file(&tmp);
    Err(CoreError::Image(
        "No Linux screen capture tool found (install grim, gnome-screenshot, or imagemagick)"
            .to_string(),
    ))
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn run_capture_cmd(bin: &str, args: &[&str]) -> bool {
    std::process::Command::new(bin)
        .args(args)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(not(target_os = "windows"))]
fn temp_capture_path() -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("vt_cap_{}_{nanos}.png", std::process::id()))
}
