use crate::{assets::Mask, localization::AppError};
use objc2_app_kit::{
    NSFont, NSFontDescriptorSystemDesignRounded, NSFontDescriptorSystemDesignSerif,
    NSFontWeightSemibold,
};
use objc2_core_foundation::{CFAttributedString, CFDictionary, CFRange, CFString};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo, kCGColorSpaceSRGB,
};
use objc2_core_text::{CTFont, CTLine, CTRun, kCTFontAttributeName};
use objc2_foundation::NSString;
use std::ptr::NonNull;

pub const BYTE_LIMIT: usize = 4096;
fn error(reason: &str) -> AppError {
    AppError::reason("text_error", reason)
}

pub fn count(text: &str) -> Result<usize, AppError> {
    if text.len() > BYTE_LIMIT {
        return Err(error("budget"));
    }
    let string = NSString::from_str(text);
    let mut index = 0;
    let mut count = 0;
    while index < string.length() {
        let range = string.rangeOfComposedCharacterSequenceAtIndex(index);
        index = range.location + range.length;
        count += 1;
    }
    Ok(count)
}

pub fn validate(text: &str) -> Result<usize, AppError> {
    let count = count(text)?;
    if text
        .chars()
        .any(|c| matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
    {
        return Err(error("line"));
    }
    if text.trim().is_empty() {
        return Err(error("empty"));
    }
    if !(1..=4).contains(&count) {
        return Err(error("length"));
    }
    if text.chars().any(char::is_control) {
        return Err(error("control"));
    }
    Ok(count)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextStyle {
    #[default]
    System,
    Bold,
    Rounded,
    Monospace,
    Serif,
}

impl TextStyle {
    fn font(self) -> objc2::rc::Retained<NSFont> {
        const SIZE: f64 = 256.0;
        let system = || NSFont::systemFontOfSize(SIZE);
        match self {
            Self::System => system(),
            Self::Bold => NSFont::boldSystemFontOfSize(SIZE),
            Self::Monospace => {
                NSFont::monospacedSystemFontOfSize_weight(SIZE, unsafe { NSFontWeightSemibold })
            }
            Self::Rounded | Self::Serif => {
                let (base, design) = if self == Self::Rounded {
                    (NSFont::boldSystemFontOfSize(SIZE), unsafe {
                        NSFontDescriptorSystemDesignRounded
                    })
                } else {
                    (system(), unsafe { NSFontDescriptorSystemDesignSerif })
                };
                base.fontDescriptor()
                    .fontDescriptorWithDesign(design)
                    .and_then(|descriptor| NSFont::fontWithDescriptor_size(&descriptor, SIZE))
                    .unwrap_or_else(system)
            }
        }
    }
}

#[derive(Debug)]
pub struct TextRendered {
    pub mask: Mask,
    pub has_color: bool,
}

pub fn render(text: &str, style: TextStyle) -> Result<TextRendered, AppError> {
    validate(text)?;
    // Core Text owns fallback and shaping; inspect the final runs, not a character-to-glyph ratio.
    unsafe {
        let font = style.font();
        // NSFont and CTFont are toll-free bridged on macOS.
        let ct_font = &*std::ptr::from_ref(&*font).cast::<CTFont>();
        let attributes = CFDictionary::from_slices(&[kCTFontAttributeName], &[ct_font]);
        let string = CFString::from_str(text);
        let attributed = CFAttributedString::new(None, Some(&string), Some(attributes.as_opaque()))
            .ok_or_else(|| error("render"))?;
        let line = CTLine::with_attributed_string(&attributed);
        let runs = line.glyph_runs();
        for i in 0..runs.count() {
            let run = &*runs.value_at_index(i).cast::<CTRun>();
            let attributes = run.attributes();
            let font = attributes
                .value((kCTFontAttributeName as *const CFString).cast())
                .cast::<CTFont>();
            if font.is_null()
                || (*font)
                    .post_script_name()
                    .to_string()
                    .contains("LastResort")
            {
                return Err(error("missing"));
            }
            let n = run.glyph_count();
            if !(0..=4096).contains(&n) {
                return Err(error("budget"));
            }
            if n > 0 {
                let mut glyphs = vec![0; n as usize];
                run.glyphs(
                    CFRange::new(0, n),
                    NonNull::new(glyphs.as_mut_ptr()).unwrap(),
                );
                if glyphs.contains(&0) {
                    return Err(error("missing"));
                }
            }
        }
        let bounds = line.image_bounds(None);
        let width = bounds.size.width;
        let height = bounds.size.height;
        if ![width, height, bounds.origin.x, bounds.origin.y]
            .iter()
            .all(|n| n.is_finite())
            || width <= 0.0
            || height <= 0.0
        {
            return Err(error("empty"));
        }
        let scale = 992.0 / width.max(height);
        let w = (width * scale).ceil() as usize + 32;
        let h = (height * scale).ceil() as usize + 32;
        let mut rgba = vec![0u8; w * h * 4];
        let space =
            CGColorSpace::with_name(Some(kCGColorSpaceSRGB)).ok_or_else(|| error("render"))?;
        let context = CGBitmapContextCreate(
            rgba.as_mut_ptr().cast(),
            w,
            h,
            8,
            w * 4,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
        .ok_or_else(|| error("render"))?;
        CGContext::translate_ctm(
            Some(&context),
            16.0 - bounds.origin.x * scale,
            16.0 - bounds.origin.y * scale,
        );
        CGContext::scale_ctm(Some(&context), scale, scale);
        CGContext::set_text_position(Some(&context), 0.0, 0.0);
        CGContext::set_rgb_fill_color(Some(&context), 0.0, 0.0, 0.0, 1.0);
        line.draw(&context);
        drop(context);
        let mut has_color = false;
        for (i, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let a = u16::from(pixel[3]);
            if a == 0 {
                continue;
            }
            if i < w || i >= (h - 1) * w || i % w == 0 || i % w == w - 1 {
                return Err(error("render"));
            }
            if a < 255 {
                for channel in &mut pixel[..3] {
                    *channel = ((u16::from(*channel) * 255 + a / 2) / a).min(255) as u8;
                }
            }
            let [r, g, b, _] = *pixel;
            // Grayscale emoji also carry shading that an alpha-only engraving loses.
            let brightest = r.max(g).max(b);
            has_color |= a > 16 && (brightest - r.min(g).min(b) > 12 || brightest > 32);
        }
        let mask =
            crate::assets::normalize_rgba(rgba, w as u32, h as u32).map_err(|_| error("empty"))?;
        Ok(TextRendered { mask, has_color })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renders_distinct_system_designs_and_detects_color_glyphs() {
        let mut designs = std::collections::HashSet::new();
        for style in [
            TextStyle::System,
            TextStyle::Bold,
            TextStyle::Rounded,
            TextStyle::Monospace,
            TextStyle::Serif,
        ] {
            let plain = render("A中12", style).unwrap();
            assert!(!plain.has_color);
            assert!(designs.insert(plain.mask.png), "{style:?}");
            for text in ["🚀", "🔥", "A🎨", "💬", "⚪"] {
                assert!(render(text, style).unwrap().has_color, "{style:?} {text}");
            }
        }
    }
    #[test]
    fn counts_composed_characters_and_validates_without_truncating() {
        for (text, expected) in [
            ("中文", 2),
            ("a\u{301}", 1),
            ("👨‍👩‍👧‍👦", 1),
            ("🇨🇳", 1),
            ("A中12", 4),
        ] {
            assert_eq!(validate(text).unwrap(), expected);
        }
        for (text, reason) in [
            ("", "empty"),
            (" \u{3000}", "empty"),
            ("12345", "length"),
            ("a\nb", "line"),
            ("a\r", "line"),
            ("a\u{2028}", "line"),
            ("a\tb", "control"),
        ] {
            assert_eq!(validate(text).unwrap_err().params["reason"], reason);
        }
        assert_eq!(
            validate(&"a".repeat(BYTE_LIMIT + 1)).unwrap_err().params["reason"],
            "budget"
        );
    }
    #[test]
    fn renders_system_fallback_and_rejects_missing_glyphs() {
        for text in ["中文", "ABCD", "1234", "A中12", "e\u{301}", "F", "g"] {
            let mask = objc2::rc::autoreleasepool(|_| render(text, TextStyle::System))
                .unwrap()
                .mask;
            assert!((1..=1024).contains(&mask.width));
            assert!((1..=1024).contains(&mask.height));
            assert!(!mask.opaque);
            assert!(
                mask.bounds[0] > 0 && mask.bounds[1] > 0,
                "{text}: {:?} {}x{}",
                mask.bounds,
                mask.original_width,
                mask.original_height
            );
            assert!(mask.bounds[0] + mask.bounds[2] < mask.original_width);
            assert!(mask.bounds[1] + mask.bounds[3] < mask.original_height);
        }
        assert_eq!(
            render("\u{10ffff}", TextStyle::System)
                .expect_err("missing glyph must fail")
                .params["reason"],
            "missing"
        );
    }
    #[test]
    fn asymmetric_glyph_is_upright_in_the_encoded_mask() {
        use base64::Engine;
        let mask = render("F", TextStyle::System).unwrap().mask;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(mask.png)
            .unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut pixels).unwrap();
        let row = mask.width as usize * 4;
        let coverage = |y: usize| {
            pixels[y * row..(y + 1) * row]
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 0)
                .count()
        };
        assert!(coverage(mask.height as usize / 20) > 2 * coverage(mask.height as usize * 9 / 10));
    }
}
