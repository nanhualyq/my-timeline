//! A debug desktop build runs beside a release install — its own data and WebView2
//! directories make that possible, and `setup()` points them elsewhere — but two
//! windows that look alike are indistinguishable on screen. This module marks the
//! debug window with what the OS already draws: its icon, recoloured from the icon
//! the build ships, and its title.
//!
//! Nothing here adds an asset or a dependency. The source image is the default
//! window icon tauri already embeds: on Windows it is read back out of the
//! executable's own icon resource at the shell's large-icon size, elsewhere it is
//! the PNG compiled into the binary. See
//! `openspec/changes/dev-build-visual-identity/design.md` for what the marker can
//! and cannot reach on each platform.

use tauri::image::Image;

/// Appended to whatever title the window was created with, so the release title
/// stays exactly the product name.
const TITLE_SUFFIX: &str = " (dev)";

/// Brand purple rotated to orange. The exact angle only has to be far enough from
/// purple that the two icons are not the same colour; 120 degrees lands on the
/// orange side of the wheel and keeps the gradient's light-to-dark direction.
const DEV_HUE_DEGREES: f32 = 120.0;

/// Mark the main window as belonging to a debug build.
///
/// Only called for debug desktop builds. Every failure is reported and otherwise
/// ignored: a build that cannot recolour its icon still has to open its window.
pub fn mark(app: &tauri::App) {
    use tauri::Manager;

    let Some(window) = app.get_webview_window("main") else {
        eprintln!("debug window marker: no main window");
        return;
    };

    match app.default_window_icon() {
        Some(icon) => {
            if let Err(error) = window.set_icon(recolour(icon, DEV_HUE_DEGREES)) {
                eprintln!("debug window icon: {error}");
            }
        }
        None => eprintln!("debug window marker: no default window icon"),
    }

    // The icon is set in the title bar for certain, but on Windows tauri sends
    // `WM_SETICON` with `ICON_SMALL` only, so the taskbar and the window switcher
    // may keep the executable's icon. The title is what covers that case.
    let title = window.title().unwrap_or_default();
    if let Err(error) = window.set_title(&format!("{title}{TITLE_SUFFIX}")) {
        eprintln!("debug window title: {error}");
    }
}

/// Rotate the hue of every pixel that has one, leaving achromatic pixels and the
/// alpha channel alone.
///
/// The three rows of the rotation matrix each sum to 1, which is why white stays
/// white. Rotation is linear, though, so the dark end of a gradient can come out
/// darker than it went in (`#6D28D9` reaches `#B02E00` by the matrix alone, muddy
/// at 16 px); each pixel is therefore rescaled so its largest channel matches the
/// input's, restoring the original value and keeping the rotated hue.
fn recolour(base: &Image<'_>, degrees: f32) -> Image<'static> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut rgba = base.rgba().to_vec();

    for pixel in rgba.chunks_exact_mut(4) {
        let [r, g, b] = [pixel[0] as f32, pixel[1] as f32, pixel[2] as f32];
        let rotated = [
            (0.213 + 0.787 * cos - 0.213 * sin) * r
                + (0.715 - 0.715 * cos - 0.715 * sin) * g
                + (0.072 - 0.072 * cos + 0.928 * sin) * b,
            (0.213 - 0.213 * cos + 0.143 * sin) * r
                + (0.715 + 0.285 * cos + 0.140 * sin) * g
                + (0.072 - 0.072 * cos - 0.283 * sin) * b,
            (0.213 - 0.213 * cos - 0.787 * sin) * r
                + (0.715 - 0.715 * cos + 0.715 * sin) * g
                + (0.072 + 0.928 * cos + 0.072 * sin) * b,
        ];

        let before = r.max(g).max(b);
        let after = rotated[0].max(rotated[1]).max(rotated[2]);
        let scale = if after > 0.0 { before / after } else { 1.0 };

        // three channels only: the fourth stays the alpha it was
        for (out, channel) in pixel.iter_mut().zip(rotated) {
            *out = (channel * scale).clamp(0.0, 255.0).round() as u8;
        }
    }

    Image::new_owned(rgba, base.width(), base.height())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recoloured(source: [u8; 4]) -> [u8; 4] {
        let image = Image::new(&source, 1, 1);
        let marked = recolour(&image, DEV_HUE_DEGREES);
        let pixels = marked.rgba();
        [pixels[0], pixels[1], pixels[2], pixels[3]]
    }

    fn assert_close(actual: [u8; 4], expected: [u8; 4]) {
        for (channel, (got, want)) in actual.iter().zip(expected).enumerate() {
            assert!(
                got.abs_diff(want) <= 1,
                "channel {channel}: {got} != {want} (actual {actual:?}, expected {expected:?})"
            );
        }
    }

    /// The white shapes are the part that has to survive: if they moved, the marker
    /// would be a different logo rather than the same one in another colour.
    #[test]
    fn white_is_untouched() {
        assert_eq!(recoloured([255, 255, 255, 255]), [255, 255, 255, 255]);
        assert_eq!(recoloured([255, 255, 255, 0]), [255, 255, 255, 0]);
    }

    /// The two ends of `app-icon.svg`'s gradient, rotated by the angle the marker
    /// uses. The values are what the icon actually ships, so a redrawn logo fails
    /// this test instead of shipping two similar icons.
    #[test]
    fn the_gradient_turns_orange_at_the_same_value() {
        assert_close(recoloured([0x5B, 0x52, 0xF2, 255]), [0xF2, 0x45, 0x1C, 255]);
        assert_close(recoloured([0x6D, 0x28, 0xD9, 255]), [0xD9, 0x39, 0x00, 255]);
    }

    #[test]
    fn size_and_alpha_survive() {
        let image = Image::new(&[10, 20, 30, 128, 200, 100, 50, 0], 2, 1);
        let marked = recolour(&image, DEV_HUE_DEGREES);
        assert_eq!((marked.width(), marked.height()), (2, 1));
        assert_eq!(marked.rgba().len(), 8);
        assert_eq!(marked.rgba()[3], 128);
        assert_eq!(marked.rgba()[7], 0);
    }
}
