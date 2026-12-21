//! 状態ごとのアイコンの絵（specs/002-tray-resident/research.md R-06、data-model.md §5）。
//!
//! 画素（RGBA）を描く部分は Windows に依存しないので、単体テストで形を確かめる。
//! 形を 0〜1 の座標で決め、1 画素を 4×4 の点で調べて、縁をなめらかにする（拡大率に合わせた大きさで、そのまま描く）。

use morote_core::session::SessionState;

/// 1 画素（R、G、B、A）。
pub type Rgba = [u8; 4];

const BLUE: [u8; 3] = [0x1F, 0x6F, 0xD8];
const GRAY: [u8; 3] = [0x80, 0x80, 0x80];
const ORANGE: [u8; 3] = [0xE8, 0x7A, 0x1C];
const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];

/// 1 画素を調べる点の数（縦・横）。
const SAMPLES: u32 = 4;
/// 四角の外側の余白と、角の丸みの半径。
const MARGIN: f32 = 0.06;
const RADIUS: f32 = 0.22;

/// `size`×`size` 画素の絵を、上の行から順に返す。
pub fn pixels(state: SessionState, size: u32) -> Vec<Rgba> {
    // 輪郭の太さ: 1.5 画素以上
    let stroke = (1.5 / size as f32).max(0.1);
    let mut out = Vec::with_capacity((size * size) as usize);
    for y in 0..size {
        for x in 0..size {
            let mut sum = [0u32; 3];
            let mut covered = 0u32;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let u = (x as f32 + (sx as f32 + 0.5) / SAMPLES as f32) / size as f32;
                    let v = (y as f32 + (sy as f32 + 0.5) / SAMPLES as f32) / size as f32;
                    if let Some(color) = color_at(state, u, v, stroke) {
                        covered += 1;
                        for (s, c) in sum.iter_mut().zip(color) {
                            *s += u32::from(c);
                        }
                    }
                }
            }
            out.push(if covered == 0 {
                [0, 0, 0, 0]
            } else {
                let alpha = covered * 255 / (SAMPLES * SAMPLES);
                [
                    (sum[0] / covered) as u8,
                    (sum[1] / covered) as u8,
                    (sum[2] / covered) as u8,
                    alpha as u8,
                ]
            });
        }
    }
    out
}

/// 点 (u, v) の色。透明なら `None`。
fn color_at(state: SessionState, u: f32, v: f32, stroke: f32) -> Option<[u8; 3]> {
    match state {
        // 塗りつぶした角の丸い四角 + 白い親指のキー
        SessionState::Active => {
            if !in_rounded_rect(u, v, MARGIN) {
                None
            } else if in_thumb_keys(u, v, 0.0) {
                Some(WHITE)
            } else {
                Some(BLUE)
            }
        }
        // 角の丸い四角の輪郭 + 親指のキーの輪郭（中は透ける）
        SessionState::Bypassed => {
            let frame = in_rounded_rect(u, v, MARGIN) && !in_rounded_rect(u, v, MARGIN + stroke);
            let keys = in_thumb_keys(u, v, 0.0) && !in_thumb_keys(u, v, stroke * 0.8);
            (frame || keys).then_some(GRAY)
        }
        // 塗りつぶした三角 + 白い「!」
        SessionState::Failsafe => {
            if !in_triangle(u, v) {
                None
            } else if in_exclamation(u, v, stroke) {
                Some(WHITE)
            } else {
                Some(ORANGE)
            }
        }
    }
}

/// 余白 `inset` の内側の、角の丸い四角の中か。
fn in_rounded_rect(u: f32, v: f32, inset: f32) -> bool {
    let (lo, hi) = (inset, 1.0 - inset);
    if u < lo || u > hi || v < lo || v > hi {
        return false;
    }
    let r = (RADIUS - (inset - MARGIN)).max(0.0);
    let cu = u.clamp(lo + r, hi - r);
    let cv = v.clamp(lo + r, hi - r);
    (u - cu).powi(2) + (v - cv).powi(2) <= r * r
}

/// 下側の横長の 2 つの四角（親指のキー）の、内側 `inset` の中か。
fn in_thumb_keys(u: f32, v: f32, inset: f32) -> bool {
    let row = (0.60 + inset..=0.80 - inset).contains(&v);
    let left = (0.20 + inset..=0.46 - inset).contains(&u);
    let right = (0.54 + inset..=0.80 - inset).contains(&u);
    row && (left || right)
}

/// 上が頂点の三角の中か。
fn in_triangle(u: f32, v: f32) -> bool {
    const TOP: f32 = 0.06;
    const BOTTOM: f32 = 0.92;
    (TOP..=BOTTOM).contains(&v) && (u - 0.5).abs() <= (v - TOP) / (BOTTOM - TOP) * 0.46
}

/// 三角の中の「!」の中か。
fn in_exclamation(u: f32, v: f32, stroke: f32) -> bool {
    let half = (stroke * 0.7).max(0.07);
    (u - 0.5).abs() <= half && ((0.32..=0.66).contains(&v) || (0.74..=0.84).contains(&v))
}

/// 絵を Windows のアイコンにする。作れなければ `None`。使い終わったら `DestroyIcon` で壊す。
pub fn create_icon(
    state: SessionState,
    size: u32,
) -> Option<windows_sys::Win32::UI::WindowsAndMessaging::HICON> {
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
        DeleteObject,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, ICONINFO};

    let pixels = pixels(state, size);
    let side = i32::try_from(size).ok()?;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            // 負の高さで、上の行から並べる
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    // SAFETY: info は 32 ビットの DIB の正しい形。bits に画素の領域の先頭が入る。
    let color = unsafe {
        CreateDIBSection(
            std::ptr::null_mut(),
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        )
    };
    if color.is_null() || bits.is_null() {
        return None;
    }
    // SAFETY: bits は size×size 画素（1 画素 4 バイト）の領域で、color を壊すまで有効。
    let dst = unsafe { std::slice::from_raw_parts_mut(bits.cast::<[u8; 4]>(), pixels.len()) };
    for (d, [r, g, b, a]) in dst.iter_mut().zip(pixels) {
        // DIB の並びは B、G、R、A
        *d = [b, g, r, a];
    }
    // 透明の部分は色の画像のアルファで決まるので、マスクはすべて 0 でよい
    let mask_bytes = vec![0u8; (size.div_ceil(16) * 2 * size) as usize];
    // SAFETY: 1 ビットの単色の画像。mask_bytes は行ごとに 2 バイト境界にそろえた大きさ。
    let mask = unsafe { CreateBitmap(side, side, 1, 1, mask_bytes.as_ptr().cast()) };
    let icon = if mask.is_null() {
        std::ptr::null_mut()
    } else {
        let icon_info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        // SAFETY: 2 つの画像は有効。アイコンは画像を写すので、この後に画像を壊してよい。
        unsafe { CreateIconIndirect(&icon_info) }
    };
    // SAFETY: どちらもここで作った画像で、ほかでは使わない。
    unsafe {
        DeleteObject(color);
        if !mask.is_null() {
            DeleteObject(mask);
        }
    }
    (!icon.is_null()).then_some(icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [u32; 4] = [16, 20, 24, 32];

    fn at(p: &[Rgba], size: u32, x: u32, y: u32) -> Rgba {
        p[(y * size + x) as usize]
    }

    #[test]
    /// 変換中は、中央が不透明（塗りつぶし）。
    fn active_is_filled() {
        for size in SIZES {
            let p = pixels(SessionState::Active, size);
            assert_eq!(p.len(), (size * size) as usize);
            assert_eq!(at(&p, size, size / 2, size / 2)[3], 255, "{size}");
        }
    }

    #[test]
    /// 素通しは、中央が透明で、輪郭（中央の列の上側）が不透明。
    fn bypassed_is_outline() {
        for size in SIZES {
            let p = pixels(SessionState::Bypassed, size);
            assert_eq!(at(&p, size, size / 2, size / 2)[3], 0, "{size}");
            let top = (0..size / 4)
                .map(|y| at(&p, size, size / 2, y)[3])
                .max()
                .unwrap();
            assert_eq!(top, 255, "{size}");
        }
    }

    #[test]
    /// エラーは、三角の外の左上の角が透明で、中央（「!」）が白い。
    fn failsafe_is_triangle_with_mark() {
        for size in SIZES {
            let p = pixels(SessionState::Failsafe, size);
            assert_eq!(at(&p, size, 0, 0)[3], 0, "{size}");
            assert_eq!(at(&p, size, 1, size / 4)[3], 0, "{size}");
            let center = at(&p, size, size / 2, size / 2);
            assert_eq!(center, [0xFF, 0xFF, 0xFF, 255], "{size}");
        }
    }

    #[test]
    /// どの状態も Windows のアイコンにできる。
    fn creates_windows_icons() {
        use windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon;
        for state in [
            SessionState::Active,
            SessionState::Bypassed,
            SessionState::Failsafe,
        ] {
            let icon = create_icon(state, 20).expect("アイコンを作れない");
            // SAFETY: create_icon で作ったアイコン。
            unsafe { DestroyIcon(icon) };
        }
    }

    #[test]
    /// 3 つの状態の絵は、どの大きさでも互いに違う。
    fn states_differ() {
        for size in SIZES {
            let a = pixels(SessionState::Active, size);
            let b = pixels(SessionState::Bypassed, size);
            let f = pixels(SessionState::Failsafe, size);
            assert_ne!(a, b);
            assert_ne!(b, f);
            assert_ne!(a, f);
        }
    }
}
