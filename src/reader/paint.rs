use super::*;

pub(super) fn mark(
    ui: &egui::Ui,
    ann: &PdfAnnotation,
    r: egui::Rect,
    p: &ThemePalette,
    is_sel: bool,
) {
    match ann.kind.as_str() {
        "underline" => {
            ui.painter().line_segment(
                [r.left_bottom(), r.right_bottom()],
                egui::Stroke::new(2.5_f32, hex_to_color32(&ann.color, 255)),
            );
        }
        "strikeout" => {
            let mid_y = r.center().y;
            ui.painter().line_segment(
                [egui::pos2(r.left(), mid_y), egui::pos2(r.right(), mid_y)],
                egui::Stroke::new(2.0_f32, hex_to_color32(&ann.color, 255)),
            );
        }
        "area" => {
            ui.painter().rect(
                r,
                egui::CornerRadius::same(2),
                hex_to_color32(&ann.color, 45),
                egui::Stroke::new(2.0_f32, hex_to_color32(&ann.color, 230)),
                egui::StrokeKind::Inside,
            );
        }
        "note" => {
            ui.painter()
                .circle_filled(r.left_top(), 8.0, hex_to_color32(&ann.color, 240));
            ui.painter()
                .circle_stroke(r.left_top(), 8.0, egui::Stroke::new(1.2_f32, p.ink));
        }
        _ => {
            // highlight
            ui.painter().rect_filled(
                r,
                egui::CornerRadius::same(2),
                hex_to_color32(&ann.color, if is_sel { 93 } else { 74 }),
            );
        }
    }
    if is_sel {
        ui.painter().rect_stroke(
            r.expand(2.0),
            egui::CornerRadius::same(2),
            egui::Stroke::new(1.5_f32, p.primary),
            egui::StrokeKind::Outside,
        );
    }
}

/// Keep a group author label beside its mark, never on top of another line of
/// typeset text. The canvas can be narrower than the PDF when the user zooms.
pub(super) fn author_slot(
    page: egui::Rect,
    viewport: egui::Rect,
    line: egui::Rect,
    size: egui::Vec2,
    glyphs: &[geometry::Glyph],
    used: &[egui::Rect],
) -> Option<egui::Rect> {
    let y = line.center().y - size.y / 2.;
    let right = line.right() + 5.;
    let left = line.left() - 5. - size.x;
    let x = right.min(page.right() - size.x - 3.);
    let row_above = line.top() - 3. - size.y;
    [
        (right, y),
        (left, y),
        (page.right() + 5., y),
        (page.left() - size.x - 5., y),
        (page.right() - size.x - 3., y),
        (page.left() + 3., y),
        (x, row_above),
    ]
    .into_iter()
    .map(|(x, y)| egui::Rect::from_min_size(egui::pos2(x, y), size))
    .find(|tag| {
        viewport.contains_rect(*tag)
            && !tag.intersects(line)
            && !used.iter().any(|other| other.expand(1.).intersects(*tag))
            && (!tag.intersects(page)
                || !glyphs.iter().any(|glyph| {
                    !glyph.ch.is_whitespace() && tag.intersects(glyph.area.screen(page))
                }))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2, Rect};

    #[test]
    fn author_labels_avoid_glyphs_and_other_names_even_on_a_narrow_page() {
        let page = Rect::from_min_size(pos2(0., 0.), vec2(400., 600.));
        let line = Rect::from_min_size(pos2(85., 120.), vec2(110., 18.));
        let next = Rect::from_min_size(pos2(198., 120.), vec2(140., 18.));
        let glyphs = [geometry::Glyph {
            ch: '文',
            area: NormRect::from_screen(next, page).unwrap(),
        }];
        let slot = |used: &[Rect]| author_slot(page, page, line, vec2(48., 18.), &glyphs, used);
        let a = slot(&[]).unwrap();
        let b = slot(&[a]).unwrap();
        assert!(!a.intersects(b));
        for tag in [a, b] {
            assert!(!tag.intersects(next) && !tag.intersects(line));
        }
        for (_, ink) in ANNOTATION_COLORS {
            let color = hex_to_color32(ink, 74);
            assert!(color.r().max(color.g()).max(color.b()) <= color.a());
        }
    }
}
