//! Windows Shell file-type icon lookup using `SHGFI_USEFILEATTRIBUTES` (never touches CSV paths on disk).

pub const DIR_ICON_KEY: &str = "__dir__";
pub const MAX_KEYS_PER_REQUEST: usize = 256;
const MAX_EXTENSION_LEN: usize = 64;

/// Normalize a requested icon key into `"__dir__"`, `""` (generic file), or lowercase `".ext"`.
pub fn normalize_key(raw: &str) -> String {
    if raw == DIR_ICON_KEY {
        return DIR_ICON_KEY.to_owned();
    }
    if raw.is_empty() || raw.len() > MAX_EXTENSION_LEN + 1 || !raw.starts_with('.') {
        return String::new();
    }
    let suffix = &raw[1..];
    if suffix.is_empty()
        || suffix.contains(['\\', '/', ':', '\0', '*', '?', '"', '<', '>', '|', '.'])
    {
        return String::new();
    }
    let mut out = String::with_capacity(raw.len());
    out.push('.');
    if suffix.is_ascii() {
        out.push_str(suffix);
        out[1..].make_ascii_lowercase();
    } else {
        out.push_str(&suffix.to_lowercase());
        if out.len() > MAX_EXTENSION_LEN + 1 {
            return String::new();
        }
    }
    out
}

pub struct IconImage {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}
pub fn load(keys: &[String]) -> Vec<(String, Option<IconImage>)> {
    let keys = keys
        .iter()
        .take(MAX_KEYS_PER_REQUEST)
        .map(|k| normalize_key(k))
        .collect::<Vec<_>>();
    fetch_system_icons(&keys)
}
#[cfg(windows)]
fn fetch_system_icons(normalized_keys: &[String]) -> Vec<(String, Option<IconImage>)> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::{S_FALSE, S_OK},
        Graphics::Gdi::{
            CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
            BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC, HGDIOBJ,
        },
        Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL},
        System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
        UI::{
            Shell::{
                SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_USEFILEATTRIBUTES,
            },
            WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO},
        },
    };

    struct ComGuard(bool);
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }
    struct IconGuard(HICON);
    impl Drop for IconGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { DestroyIcon(self.0) };
            }
        }
    }
    struct GdiObjGuard(HGDIOBJ);
    impl Drop for GdiObjGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { DeleteObject(self.0) };
            }
        }
    }
    struct DcGuard(HDC);
    impl Drop for DcGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { DeleteDC(self.0) };
            }
        }
    }

    fn read_icon(hicon: HICON) -> Option<IconImage> {
        let mut info: ICONINFO = unsafe { std::mem::zeroed() };
        if unsafe { GetIconInfo(hicon, &mut info) } == 0 {
            return None;
        }
        let _color_guard = GdiObjGuard(info.hbmColor as HGDIOBJ);
        let _mask_guard = GdiObjGuard(info.hbmMask as HGDIOBJ);

        let mut bmp: BITMAP = unsafe { std::mem::zeroed() };
        let (width, height, has_color) = if !info.hbmColor.is_null() {
            if unsafe {
                GetObjectW(
                    info.hbmColor as HGDIOBJ,
                    std::mem::size_of::<BITMAP>() as i32,
                    &mut bmp as *mut _ as *mut _,
                )
            } == 0
            {
                return None;
            }
            (bmp.bmWidth as u32, bmp.bmHeight.unsigned_abs(), true)
        } else if !info.hbmMask.is_null() {
            if unsafe {
                GetObjectW(
                    info.hbmMask as HGDIOBJ,
                    std::mem::size_of::<BITMAP>() as i32,
                    &mut bmp as *mut _ as *mut _,
                )
            } == 0
            {
                return None;
            }
            (bmp.bmWidth as u32, bmp.bmHeight.unsigned_abs() / 2, false)
        } else {
            return None;
        };

        if width == 0 || height == 0 || width > 256 || height > 256 {
            return None;
        }

        let hdc = DcGuard(unsafe { CreateCompatibleDC(std::ptr::null_mut()) });
        if hdc.0.is_null() {
            return None;
        }

        let make_bmi = |h: u32| -> BITMAPINFO {
            let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = width as i32;
            bmi.bmiHeader.biHeight = -(h as i32); // top-down DIB
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            bmi
        };

        let byte_len = (width as usize) * (height as usize) * 4;
        let mut pixels = vec![0u8; byte_len];

        if has_color {
            let mut bmi = make_bmi(height);
            let lines = unsafe {
                GetDIBits(
                    hdc.0,
                    info.hbmColor,
                    0,
                    height,
                    pixels.as_mut_ptr() as *mut _,
                    &mut bmi,
                    DIB_RGB_COLORS,
                )
            };
            if lines == 0 {
                return None;
            }
            let has_alpha = pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
            if !has_alpha && !info.hbmMask.is_null() {
                // Legacy icon without embedded alpha channel: derive transparency from AND mask.
                let mut mask = vec![0u8; byte_len];
                let mut mask_bmi = make_bmi(height);
                let mask_lines = unsafe {
                    GetDIBits(
                        hdc.0,
                        info.hbmMask,
                        0,
                        height,
                        mask.as_mut_ptr() as *mut _,
                        &mut mask_bmi,
                        DIB_RGB_COLORS,
                    )
                };
                if mask_lines == 0 {
                    return None;
                }
                for (p, m) in pixels
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(mask.as_chunks::<4>().0)
                {
                    if m[0] == 0 {
                        p[3] = 255;
                    } else {
                        p.copy_from_slice(&[0, 0, 0, 0]);
                    }
                }
            } else if !has_alpha {
                for p in pixels.as_chunks_mut::<4>().0 {
                    p[3] = 255;
                }
            }
        } else {
            // Monochrome icon: hbmMask holds top half = AND mask, bottom half = XOR mask.
            let mut mask = vec![0u8; byte_len * 2];
            let mut mask_bmi = make_bmi(height * 2);
            let mask_lines = unsafe {
                GetDIBits(
                    hdc.0,
                    info.hbmMask,
                    0,
                    height * 2,
                    mask.as_mut_ptr() as *mut _,
                    &mut mask_bmi,
                    DIB_RGB_COLORS,
                )
            };
            if mask_lines == 0 {
                return None;
            }
            let (and_half, xor_half) = mask.split_at(byte_len);
            for ((dst, and_px), xor_px) in pixels
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(and_half.as_chunks::<4>().0)
                .zip(xor_half.as_chunks::<4>().0)
            {
                if and_px[0] == 0 {
                    let v = xor_px[0];
                    dst.copy_from_slice(&[v, v, v, 255]);
                } else if xor_px[0] != 0 {
                    dst.copy_from_slice(&[0, 0, 0, 255]);
                }
            }
        }

        Some(IconImage {
            width,
            height,
            bgra: pixels,
        })
    }

    let hr = unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
    let _com_guard = ComGuard(hr == S_OK || hr == S_FALSE);

    let mut results = Vec::with_capacity(normalized_keys.len());
    for key in normalized_keys {
        let (dummy, attrs) = if key == DIR_ICON_KEY {
            ("folder".to_owned(), FILE_ATTRIBUTE_DIRECTORY)
        } else if key.is_empty() {
            ("file".to_owned(), FILE_ATTRIBUTE_NORMAL)
        } else {
            (format!("file{key}"), FILE_ATTRIBUTE_NORMAL)
        };
        let wide: Vec<u16> = OsStr::new(&dummy).encode_wide().chain(Some(0)).collect();
        let mut shfi: SHFILEINFOW = unsafe { std::mem::zeroed() };
        let ok = unsafe {
            SHGetFileInfoW(
                wide.as_ptr(),
                attrs,
                &mut shfi,
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES,
            )
        };
        let icon_image = if ok != 0 && !shfi.hIcon.is_null() {
            let icon = IconGuard(shfi.hIcon);
            read_icon(icon.0)
        } else {
            None
        };
        results.push((key.clone(), icon_image));
    }
    results
}

#[cfg(not(windows))]
fn fetch_system_icons(normalized_keys: &[String]) -> Vec<(String, Option<IconImage>)> {
    normalized_keys.iter().map(|k| (k.clone(), None)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_sanitizes_icon_keys() {
        assert_eq!(normalize_key("__dir__"), "__dir__");
        assert_eq!(normalize_key(""), "");
        assert_eq!(normalize_key(".DLL"), ".dll");
        assert_eq!(normalize_key(".Ps1"), ".ps1");
        assert_eq!(normalize_key("no-dot"), "");
        assert_eq!(normalize_key("."), "");
        assert_eq!(normalize_key(".a\\b"), "");
        assert_eq!(normalize_key(".a/b"), "");
        assert_eq!(normalize_key(".tar.gz"), "");
        // Lowercasing can increase the encoded length. Keys must stay idempotent.
        assert_eq!(normalize_key(&format!(".{}", "İ".repeat(30))), "");
        assert_eq!(normalize_key(&format!(".{}", "x".repeat(65))), "");
    }

    #[cfg(windows)]
    #[test]
    fn shell_returns_bgra_pixels_from_file_types() {
        let keys = ["__dir__", "", ".exe", ".DLL", ".txt"].map(str::to_owned);
        let icons = load(&keys);
        assert_eq!(icons.len(), keys.len());
        for ((key, image), input) in icons.into_iter().zip(keys) {
            assert_eq!(key, normalize_key(&input));
            let image = image.unwrap_or_else(|| panic!("expected system icon for {key:?}"));
            assert_eq!(image.bgra.len(), (image.width * image.height * 4) as usize);
            assert!(image.bgra.as_chunks::<4>().0.iter().any(|p| p[3] != 0));
        }
    }
}
