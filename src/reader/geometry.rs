use crate::models::NormRect;
use eframe::egui::{self, Pos2, Rect};

impl NormRect {
    pub(super) fn screen(self, page: Rect) -> Rect {
        Rect::from_min_size(
            page.min + egui::vec2(self.x * page.width(), self.y * page.height()),
            egui::vec2(self.w * page.width(), self.h * page.height()),
        )
    }

    pub(super) fn from_screen(selection: Rect, page: Rect) -> Option<Self> {
        let s = selection.intersect(page);
        let rect = Self {
            x: (s.min.x - page.left()) / page.width(),
            y: (s.min.y - page.top()) / page.height(),
            w: s.width() / page.width(),
            h: s.height() / page.height(),
        };
        rect.valid().then_some(rect)
    }
}

#[derive(Debug, Clone)]
pub(super) struct Glyph {
    pub area: NormRect,
    pub ch: char,
}

/// Preserve PDF reading order, but never paint over line breaks or column gaps.
/// An image-only PDF still supports free rectangular marks.
pub(super) fn selection(
    page: Rect,
    start: Pos2,
    end: Pos2,
    glyphs: &[Glyph],
    area_only: bool,
) -> Option<(Vec<NormRect>, String)> {
    let bounds = Rect::from_two_pos(start, end).intersect(page);
    if bounds.width() < 3. && bounds.height() < 3. {
        return None;
    }
    let raw = NormRect::from_screen(
        bounds.expand2(egui::vec2(0.0, (2. - bounds.height() * 0.5).max(0.))),
        page,
    )?;
    let plain_area = || {
        let mut text = String::new();
        let mut prev_rect: Option<Rect> = None;
        for g in glyphs {
            let r = g.area.screen(page);
            if !bounds.contains(r.center()) {
                continue;
            }
            if let Some(prev) = prev_rect {
                let h = prev.height().max(r.height()).max(4.0);
                let same_line = (r.center().y - prev.center().y).abs() < h * 0.58;
                let gap = r.left() - prev.right();
                if !same_line || gap < -h * 0.6 {
                    if !text.ends_with('\n') && !text.is_empty() {
                        text.push('\n');
                    }
                } else if gap > h * 0.16 && !text.ends_with(' ') && !g.ch.is_whitespace() {
                    text.push(' ');
                }
            }
            text.push(g.ch);
            prev_rect = Some(r);
        }
        (vec![raw], text.trim().to_owned())
    };
    if area_only || glyphs.is_empty() {
        return Some(plain_area());
    }
    let closest = |point: Pos2| {
        glyphs
            .iter()
            .enumerate()
            .filter_map(|(index, g)| {
                let r = g.area.screen(page);
                let d = point - r.clamp(point);
                let score = d.x.abs() + d.y.abs() * 3.0;
                (score <= r.height().max(6.) * 2.0).then_some((index, score))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|v| v.0)
    };
    let (Some(a), Some(b)) = (closest(start), closest(end)) else {
        return Some(plain_area());
    };
    let mut lines: Vec<Rect> = vec![];
    let mut text = String::new();
    for g in &glyphs[a.min(b)..=a.max(b)] {
        let r = g.area.screen(page);
        let mut merged = false;
        if let Some(last) = lines.last_mut() {
            let h = last.height().max(r.height());
            let gap = (r.left() - last.right()).max(last.left() - r.right());
            if (r.center().y - last.center().y).abs() < h * 0.56 && gap < h * 1.4 {
                if gap > h * 0.18 && !text.ends_with(' ') && !g.ch.is_whitespace() {
                    text.push(' ');
                }
                *last = last.union(r);
                merged = true;
            } else {
                text.push('\n');
            }
        }
        if !merged {
            lines.push(r);
        }
        text.push(g.ch);
    }
    let rects: Vec<_> = lines
        .into_iter()
        .filter_map(|r| NormRect::from_screen(r, page))
        .collect();
    if rects.is_empty() {
        Some(plain_area())
    } else {
        Some((rects, text.trim().to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalized_geometry_is_invariant_to_zoom_and_scroll() {
        let a = NormRect {
            x: 0.125,
            y: 0.375,
            w: 0.5,
            h: 0.025,
        };
        for scale in [0.5, 1., 1.75, 2.5] {
            let page = Rect::from_min_size(egui::pos2(21., -78.), egui::vec2(720., 960.) * scale);
            let r = a.screen(page);
            let b = NormRect::from_screen(r, page).unwrap();
            assert!(
                (a.x - b.x).abs() < 1e-6
                    && (a.y - b.y).abs() < 1e-6
                    && (a.w - b.w).abs() < 1e-6
                    && (a.h - b.h).abs() < 1e-6
            );
            assert!(NormRect::from_screen(page.expand(100.), page)
                .unwrap()
                .valid());
        }
        assert!(!NormRect {
            x: 0.99,
            w: 0.2,
            ..a
        }
        .valid());
    }

    #[test]
    fn right_to_left_drag_keeps_text_order_and_separate_lines() {
        let page = Rect::from_min_size(Pos2::ZERO, egui::vec2(100., 100.));
        let glyphs: Vec<_> = [
            ('A', 0.1, 0.1),
            ('B', 0.15, 0.1),
            ('C', 0.1, 0.2),
            ('D', 0.15, 0.2),
        ]
        .into_iter()
        .map(|(ch, x, y)| Glyph {
            ch,
            area: NormRect {
                x,
                y,
                w: 0.05,
                h: 0.07,
            },
        })
        .collect();
        let (rects, text) = selection(
            page,
            egui::pos2(19., 26.),
            egui::pos2(11., 11.),
            &glyphs,
            false,
        )
        .unwrap();
        assert_eq!(rects.len(), 2);
        assert_eq!(text, "AB\nCD");
    }

    #[test]
    fn area_selection_preserves_word_spaces_and_line_breaks() {
        let page = Rect::from_min_size(Pos2::ZERO, egui::vec2(200., 200.));
        let glyphs = vec![
            Glyph { ch: 'h', area: NormRect { x: 0.10, y: 0.10, w: 0.02, h: 0.04 } },
            Glyph { ch: 'i', area: NormRect { x: 0.12, y: 0.10, w: 0.02, h: 0.04 } },
            // Word space gap (0.04 > 0.04 * 0.16)
            Glyph { ch: 'a', area: NormRect { x: 0.18, y: 0.10, w: 0.02, h: 0.04 } },
            Glyph { ch: 'i', area: NormRect { x: 0.20, y: 0.10, w: 0.02, h: 0.04 } },
            // Next line
            Glyph { ch: 'o', area: NormRect { x: 0.10, y: 0.17, w: 0.02, h: 0.04 } },
            Glyph { ch: 'k', area: NormRect { x: 0.12, y: 0.17, w: 0.02, h: 0.04 } },
        ];
        let (_rects, text) = selection(
            page,
            egui::pos2(10., 10.),
            egui::pos2(60., 50.),
            &glyphs,
            true,
        )
        .unwrap();
        assert_eq!(text, "hi ai\nok");
    }
}
