//! U24. Optional local Han glyphs for egui. No system font is bundled.
use eframe::egui::{
    Context, FontData, FontDefinitions, FontFamily, FontId,
    epaint::text::{FontInsert, FontPriority, Fonts, InsertFontFamily},
};
use std::{fs::File, io::Read, sync::Arc};

// The Noto CJK collection's third face is Simplified Chinese. Use only
// known system locations. Project files never supply paths or font bytes.
#[cfg(target_os = "linux")]
const FACES: &[(&str, u32)] = &[
    ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
    ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 2),
    (
        "/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc",
        2,
    ),
    ("/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc", 2),
    ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0),
];
#[cfg(target_os = "macos")]
const FACES: &[(&str, u32)] = &[
    ("/System/Library/Fonts/PingFang.ttc", 0),
    ("/System/Library/Fonts/STHeiti Medium.ttc", 0),
    ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", 0),
];
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
const FACES: &[(&str, u32)] = &[];

const NAME: &str = "Meridian system CJK";
const LIMIT: u64 = 64 * 1024 * 1024;

fn read_face((path, index): (&str, u32)) -> Option<FontData> {
    let file = File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || !(12..=LIMIT).contains(&meta.len()) {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 != meta.len() {
        return None;
    }
    let mut face = FontData::from_owned(bytes);
    face.index = index;
    let face = Arc::new(face);
    // epaint 0.33 panics on invalid font data. Check the face in isolation
    // before registering it with the running app on the next frame.
    let mut definitions = FontDefinitions::empty();
    definitions.font_data.insert(NAME.into(), face.clone());
    definitions
        .families
        .insert(FontFamily::Monospace, vec![NAME.into()]);
    let covered = std::panic::catch_unwind(move || {
        Fonts::new(1024, Default::default(), definitions)
            .has_glyphs(&FontId::monospace(14.), "光学你好")
    })
    .ok()?;
    covered.then(|| Arc::unwrap_or_clone(face))
}

/// Call once from the eframe creation callback. If no suitable face is
/// installed, retain egui's original font set and report false.
pub fn install(ctx: &Context) -> bool {
    let Some(face) = FACES.iter().copied().find_map(read_face) else {
        return false;
    };
    let families = [FontFamily::Monospace, FontFamily::Proportional]
        .into_iter()
        .map(|family| InsertFontFamily {
            family,
            priority: FontPriority::Lowest,
        })
        .collect();
    ctx.add_font(FontInsert::new(NAME, face, families));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_file_is_skipped() {
        assert!(read_face(("", 0)).is_none());
    }

    #[test]
    #[ignore = "requires a supported CJK system font"]
    fn local_face_covers_the_ime_sample_and_preserves_existing_metrics() {
        let ctx = Context::default();
        let measure = |require_coverage| {
            let mut metrics = Vec::new();
            let _ = ctx.run(Default::default(), |ctx| {
                ctx.fonts_mut(|fonts| {
                    for id in [FontId::monospace(14.), FontId::proportional(14.)] {
                        if require_coverage {
                            assert!(fonts.has_glyphs(&id, "光学你好"));
                        }
                        metrics.push(fonts.row_height(&id));
                        for c in "50.125 ± µm".chars() {
                            metrics.push(fonts.glyph_width(&id, c));
                        }
                    }
                });
            });
            metrics
        };
        let before = measure(false);
        assert!(install(&ctx));
        assert_eq!(measure(true), before);
    }
}
