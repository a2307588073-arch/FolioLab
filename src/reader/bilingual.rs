use super::geometry::Glyph;
use crate::models::NormRect;

/// A paragraph / heading / caption block extracted from a PDF page in normalized [0..1] coords.
#[derive(Clone, Debug)]
pub(crate) struct PageLayoutBlock {
    pub rect: NormRect,
    pub font_size_norm: f32,
    pub centered: bool,
    pub bold: bool,
    pub original: String,
}

/// A translated block paired with its original bounding box on the PDF page.
#[derive(Clone, Debug)]
pub(crate) struct TranslatedBlock {
    pub rect: NormRect,
    pub font_size_norm: f32,
    pub centered: bool,
    pub bold: bool,
    pub translated: String,
}

/// Full translated representation of a single PDF page: both layout blocks and plain text.
#[derive(Clone, Debug, Default)]
pub(crate) struct TranslatedPage {
    pub blocks: Vec<TranslatedBlock>,
    pub plain_text: String,
}

#[derive(Clone, Debug)]
struct VisualLine {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    heights: Vec<f32>,
    text: String,
    rotated_glyphs: usize,
    total_glyphs: usize,
}

impl VisualLine {
    fn from_glyph(g: &Glyph) -> Self {
        let mut s = String::with_capacity(48);
        s.push(g.ch);
        let rotated = usize::from(g.area.h > g.area.w * 2.4 && g.area.h > 0.012);
        Self {
            left: g.area.x,
            top: g.area.y,
            right: g.area.x + g.area.w,
            bottom: g.area.y + g.area.h,
            heights: vec![g.area.h],
            text: s,
            rotated_glyphs: rotated,
            total_glyphs: 1,
        }
    }

    fn center_y(&self) -> f32 {
        (self.top + self.bottom) * 0.5
    }

    fn median_h(&self) -> f32 {
        if self.heights.is_empty() {
            return (self.bottom - self.top).max(0.008);
        }
        let mut sorted = self.heights.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        sorted[sorted.len() / 2].max(0.006)
    }

    fn width(&self) -> f32 {
        (self.right - self.left).max(0.001)
    }

    fn height(&self) -> f32 {
        (self.bottom - self.top).max(0.001)
    }

    fn push_glyph(&mut self, g: &Glyph) {
        let h = self.median_h().max(g.area.h);
        let gap = g.area.x - self.right;
        if gap > h * 0.16 && !self.text.ends_with(' ') && !g.ch.is_whitespace() {
            self.text.push(' ');
        }
        self.text.push(g.ch);
        self.left = self.left.min(g.area.x);
        self.top = self.top.min(g.area.y);
        self.right = self.right.max(g.area.x + g.area.w);
        self.bottom = self.bottom.max(g.area.y + g.area.h);
        if !g.ch.is_whitespace() {
            self.heights.push(g.area.h);
        }
        if g.area.h > g.area.w * 2.4 && g.area.h > 0.012 {
            self.rotated_glyphs += 1;
        }
        self.total_glyphs += 1;
    }
}

fn is_translatable_line(line: &VisualLine) -> bool {
    let trimmed = line.text.trim();
    if trimmed.is_empty() {
        return false;
    }
    // Skip vertical rotated margin text (e.g. arXiv stamp on left border)
    if line.height() > line.width() * 2.0 && line.height() > 0.06 {
        return false;
    }
    if line.total_glyphs > 3 && line.rotated_glyphs * 2 > line.total_glyphs {
        return false;
    }
    // Skip pure URL / email / code-link lines so links stay intact on original PDF
    let low = trimmed.to_ascii_lowercase();
    if low.starts_with("http://")
        || low.starts_with("https://")
        || low.starts_with("www.")
        || (low.contains("https://") && trimmed.split_whitespace().count() <= 3)
        || (low.contains("http://") && trimmed.split_whitespace().count() <= 3)
    {
        return false;
    }
    let alpha_count = trimmed.chars().filter(|c| c.is_alphabetic()).count();
    let digit_count = trimmed.chars().filter(|c| c.is_ascii_digit()).count();
    let non_ws = trimmed.chars().filter(|c| !c.is_whitespace()).count();
    // Skip pure numbers, page numbers, table numbers, tiny chart axis labels
    if alpha_count < 2 {
        return false;
    }
    if non_ws <= 3 && !trimmed.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)) {
        return false;
    }
    // Skip dense numeric rows / axis ticks (mostly digits & symbols)
    if digit_count > alpha_count * 2 && alpha_count < 6 {
        return false;
    }
    // Skip very tiny chart tick labels (e.g. inside scatter plots)
    if line.median_h() < 0.0075 && alpha_count < 10 {
        return false;
    }
    true
}

fn looks_like_heading(text: &str) -> bool {
    let t = text.trim();
    let words = t.split_whitespace().count();
    if words == 0 || words > 10 || t.len() > 70 {
        return false;
    }
    let low = t.to_ascii_lowercase();
    if matches!(
        low.as_str(),
        "abstract"
            | "introduction"
            | "related work"
            | "method"
            | "methods"
            | "methodology"
            | "experiments"
            | "results"
            | "discussion"
            | "conclusion"
            | "conclusions"
            | "acknowledgements"
            | "acknowledgments"
            | "references"
            | "appendix"
    ) {
        return true;
    }
    // Numbered section heading like "1. Introduction" or "2.1. Architecture"
    let first = t.split_whitespace().next().unwrap_or("");
    let numbered = first
        .trim_end_matches('.')
        .split('.')
        .all(|seg| !seg.is_empty() && seg.chars().all(|c| c.is_ascii_digit()));
    numbered && !t.ends_with('.') && words <= 8
}

fn join_lines_cleanly(lines: &[&VisualLine]) -> String {
    let mut out = String::new();
    for line in lines {
        let piece = line.text.trim();
        if piece.is_empty() {
            continue;
        }
        if !out.is_empty() {
            if out.ends_with('-')
                && piece
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_lowercase())
            {
                out.pop();
            } else {
                out.push(' ');
            }
        }
        out.push_str(piece);
    }
    out
}

/// Segment page glyphs into column-respecting paragraph/heading blocks so translated text
/// can be overlaid back onto the exact PDF layout while preserving figures, charts & formulas.
pub(super) fn extract_layout_blocks(glyphs: &[Glyph]) -> Vec<PageLayoutBlock> {
    if glyphs.is_empty() {
        return Vec::new();
    }

    // 1. Group glyphs into visual lines in reading order.
    let mut lines: Vec<VisualLine> = Vec::new();
    for g in glyphs {
        if g.ch.is_control() || (g.ch.is_whitespace() && lines.is_empty()) {
            continue;
        }
        if let Some(last) = lines.last_mut() {
            let h = last.median_h().max(g.area.h);
            let same_y = (g.area.y + g.area.h * 0.5 - last.center_y()).abs() < h * 0.58;
            let gap = g.area.x - last.right;
            let same_flow = gap >= -h * 0.6 && gap < h * 2.5;
            if same_y && same_flow {
                last.push_glyph(g);
                continue;
            }
        }
        if !g.ch.is_whitespace() {
            lines.push(VisualLine::from_glyph(g));
        }
    }

    let valid_lines: Vec<VisualLine> = lines.into_iter().filter(is_translatable_line).collect();
    if valid_lines.is_empty() {
        return Vec::new();
    }

    // Compute typical body font height on this page for bold/title heuristics.
    let mut body_heights: Vec<f32> = valid_lines.iter().map(VisualLine::median_h).collect();
    body_heights.sort_by(|a, b| a.total_cmp(b));
    let page_body_h = body_heights[body_heights.len() / 2].max(0.008);

    // 2. Group consecutive visual lines into paragraph / heading blocks.
    let mut blocks: Vec<PageLayoutBlock> = Vec::new();
    let mut group: Vec<&VisualLine> = Vec::new();
    let mut group_left = 0.0_f32;
    let mut group_right = 0.0_f32;

    let flush = |group: &mut Vec<&VisualLine>, out: &mut Vec<PageLayoutBlock>| {
        if group.is_empty() {
            return;
        }
        let mut left = 1.0_f32;
        let mut top = 1.0_f32;
        let mut right = 0.0_f32;
        let mut bottom = 0.0_f32;
        let mut hs = Vec::with_capacity(group.len());
        for l in group.iter() {
            left = left.min(l.left);
            top = top.min(l.top);
            right = right.max(l.right);
            bottom = bottom.max(l.bottom);
            hs.push(l.median_h());
        }
        hs.sort_by(|a, b| a.total_cmp(b));
        let font_h = hs[hs.len() / 2].max(0.008);
        let original = join_lines_cleanly(group);
        let center_x = (left + right) * 0.5;
        let width = (right - left).max(0.01);
        let centered = (center_x - 0.5).abs() < 0.045
            && (font_h > page_body_h * 1.15
                || (group.len() <= 2 && width < 0.78 && (left > 0.14 && right < 0.86)));
        let bold = font_h > page_body_h * 1.12 || (group.len() == 1 && looks_like_heading(&original));

        let clamped_x = left.clamp(0.0, 0.99);
        let clamped_y = top.clamp(0.0, 0.99);
        let candidate = NormRect {
            x: clamped_x,
            y: clamped_y,
            w: (right - left).clamp(0.01, 1.0 - clamped_x),
            h: (bottom - top).clamp(0.008, 1.0 - clamped_y),
        };
        if candidate.valid() {
            let rect = candidate;
            // Skip tiny isolated fragments (e.g. a lone figure label word) unless heading
            let words = original.split_whitespace().count();
            if words >= 2 || bold || original.chars().count() >= 6 {
                out.push(PageLayoutBlock {
                    rect,
                    font_size_norm: font_h,
                    centered,
                    bold,
                    original,
                });
            }
        }
        group.clear();
    };

    for line in &valid_lines {
        if let Some(prev) = group.last().copied() {
            let prev_h = prev.median_h();
            let cur_h = line.median_h();
            let max_h = prev_h.max(cur_h);
            let min_h = prev_h.min(cur_h).max(0.004);
            let font_ratio = max_h / min_h;

            let dy = line.top - prev.bottom;
            let same_vertical_flow =
                line.top >= prev.top - 0.004 && dy >= -max_h * 0.5 && dy <= max_h * 1.12;

            // Check horizontal column consistency
            let overlap = (line.right.min(group_right) - line.left.max(group_left)).max(0.0);
            let min_w = line.width().min((group_right - group_left).max(0.01));
            let overlap_ratio = overlap / min_w;

            let both_centered = ((prev.left + prev.right) * 0.5 - 0.5).abs() < 0.05
                && ((line.left + line.right) * 0.5 - 0.5).abs() < 0.05;

            let left_diff = (line.left - group_left).abs();
            let col_aligned = both_centered
                || (overlap_ratio > 0.35
                    && left_diff < 0.045
                    && line.right <= group_right + 0.055);

            // Detect first-line indent of a brand new paragraph
            let prev_ended_short = prev.right < group_right - 0.035;
            let cur_indented = line.left > group_left + 0.011 && line.left < group_left + 0.045;
            let new_indented_para = group.len() >= 2 && cur_indented && prev_ended_short;

            // Keep headings and captions as their own blocks
            let prev_is_heading = group.len() == 1 && looks_like_heading(prev.text.trim());
            let cur_is_heading = looks_like_heading(line.text.trim());
            let cur_is_caption = {
                let low = line.text.trim().to_ascii_lowercase();
                low.starts_with("fig.")
                    || low.starts_with("figure ")
                    || low.starts_with("table ")
                    || low.starts_with("tab.")
            };

            let can_merge = same_vertical_flow
                && font_ratio <= 1.24
                && col_aligned
                && !new_indented_para
                && !prev_is_heading
                && !cur_is_heading
                && !cur_is_caption;

            if can_merge {
                group_left = group_left.min(line.left);
                group_right = group_right.max(line.right);
                group.push(line);
                continue;
            }
            flush(&mut group, &mut blocks);
        }
        group_left = line.left;
        group_right = line.right;
        group.push(line);
    }
    flush(&mut group, &mut blocks);

    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line_glyphs(text: &str, x: f32, y: f32, step: f32, h: f32) -> Vec<Glyph> {
        text.chars()
            .enumerate()
            .map(|(i, ch)| Glyph {
                ch,
                area: NormRect {
                    x: x + i as f32 * step,
                    y,
                    w: step * 0.85,
                    h,
                },
            })
            .collect()
    }

    #[test]
    fn preserves_two_columns_centered_title_and_dehyphenates() {
        let mut glyphs = Vec::new();
        // Centered big title
        glyphs.extend(line_glyphs("Large Kernel ConvNets", 0.22, 0.08, 0.025, 0.024));
        // Left column heading + 2 wrapped lines with hyphen
        glyphs.extend(line_glyphs("Abstract", 0.18, 0.18, 0.012, 0.014));
        glyphs.extend(line_glyphs("We study archi-", 0.08, 0.22, 0.011, 0.012));
        glyphs.extend(line_glyphs("tectures for vision.", 0.08, 0.236, 0.011, 0.012));
        // Right column paragraph starting back at top
        glyphs.extend(line_glyphs("Right column text", 0.54, 0.18, 0.011, 0.012));
        glyphs.extend(line_glyphs("continues neatly here.", 0.54, 0.196, 0.011, 0.012));
        // Isolated page number should be skipped
        glyphs.extend(line_glyphs("5513", 0.08, 0.94, 0.010, 0.010));

        let blocks = extract_layout_blocks(&glyphs);
        assert_eq!(blocks.len(), 4);
        assert!(blocks[0].centered && blocks[0].bold);
        assert_eq!(blocks[0].original, "Large Kernel ConvNets");
        assert_eq!(blocks[1].original, "Abstract");
        assert_eq!(blocks[2].original, "We study architectures for vision.");
        assert!(blocks[2].rect.x < 0.2);
        assert_eq!(blocks[3].original, "Right column text continues neatly here.");
        assert!(blocks[3].rect.x > 0.5);
    }
}
