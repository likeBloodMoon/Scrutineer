use std::sync::Arc;

use egui::{FontData, FontDefinitions, FontFamily};

const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");

/// Bundle Inter (SIL OFL 1.1, full Latin Extended for HU/SR/DE) into an egui context,
/// keeping egui's bundled symbol/emoji fallback fonts behind Inter in both regular and semibold.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let default_fallbacks = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    fonts.font_data.insert(
        "inter_regular".into(),
        Arc::new(FontData::from_static(INTER_REGULAR)),
    );
    fonts.font_data.insert(
        "inter_semibold".into(),
        Arc::new(FontData::from_static(INTER_SEMIBOLD)),
    );

    let mut proportional = vec!["inter_regular".to_string()];
    proportional.extend(default_fallbacks.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Proportional, proportional);

    let mut semibold = vec!["inter_semibold".to_string(), "inter_regular".to_string()];
    semibold.extend(default_fallbacks);
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), semibold);

    ctx.set_fonts(fonts);
}

pub fn semibold_family() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// Strip characters that cannot render in our bundled Inter + fallback fonts (such as
/// Unicode format sort-hacks like `U+1D17A` or Private Use Area codepoints).
pub fn sanitize_for_display(text: &str) -> String {
    scrutineer_content::sanitize_display_text(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, Context, FontId, RawInput};

    #[test]
    fn bundled_fonts_render_status_symbols_and_latin_extended() {
        let ctx = Context::default();
        install_fonts(&ctx);

        // Run one headless frame so epaint initializes the font atlas.
        let _ = ctx.run(RawInput::default(), |ctx| {
            let required = [
                // Status & UI symbols
                '✓', '!', '×', 'i', '…', '·', '–', // Hungarian
                'ő', 'ű', 'Ő', 'Ű', // Serbian (Latin)
                'č', 'ć', 'đ', 'š', 'ž', 'Č', 'Ć', 'Đ', // German
                'ä', 'ö', 'ü', 'ß', 'Ä', 'Ö', 'Ü',
            ];

            ctx.fonts(|fonts| {
                for family in [FontFamily::Proportional, semibold_family()] {
                    let font_id = FontId::new(13.0, family.clone());
                    let replacement = fonts.layout_no_wrap(
                        "\u{FFFD}".to_string(),
                        font_id.clone(),
                        Color32::WHITE,
                    );
                    let rep_uv = replacement
                        .rows
                        .first()
                        .and_then(|r| r.glyphs.first())
                        .map(|g| g.uv_rect);

                    for ch in required {
                        let galley =
                            fonts.layout_no_wrap(ch.to_string(), font_id.clone(), Color32::WHITE);
                        let glyph = galley
                            .rows
                            .first()
                            .and_then(|r| r.glyphs.first())
                            .unwrap_or_else(|| panic!("missing glyph for '{ch}' in {family:?}"));
                        assert!(
                            glyph.size().x > 0.0 && glyph.size().y > 0.0,
                            "zero-size glyph for '{ch}' in {family:?}"
                        );
                        if let Some(ruv) = rep_uv {
                            assert_ne!(
                                glyph.uv_rect, ruv,
                                "glyph '{ch}' rendered as replacement box in {family:?}"
                            );
                        }
                    }
                }
            });
        });
    }
}
