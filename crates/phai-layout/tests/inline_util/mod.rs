//! Helpers for the inline layout tests: a shaper with fixed advances and a small Thai word
//! list, and a paragraph builder that reads back every fragment with its text.
//!
//! The test font (id 0) at size s: every letter s/2 wide, a space s/4, ideographs s, marks 0;
//! ascent 0.8 s, descent 0.2 s, no line gap; x-height s/2. Font 1: ascent 0.9 s, descent 0.3 s,
//! line gap s/10. At 20px (the default here) a letter is 10px, a space 5px, and
//! `line-height: normal` is 20px with the baseline 16px down.
#![allow(dead_code)]

use phai_layout::*;

/// The page-and-boxes dump for tools/chrome-check.py (`PHAI_LAYOUT_DUMP`).
#[path = "../common/html.rs"]
mod html;

/// The Thai words the test shaper knows (its "dictionary").
pub const WORDS: &[&str] = &[
    "สวัสดี", "ครับ", "ภาษา", "ไทย", "ไผ่", "เบราว์เซอร์", "ของ", "เรา", "คน", "รัก", "บ้าน", "เมือง", "สวย", "มาก", "กิน",
    "ข้าว", "น้ำ", "ใจ", "ดี", "ที่", "นี่", "ประเทศ",
];

pub struct TestShaper;

fn space_like(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\u{200B}' | '\u{3000}')
}

impl TextShaper for TestShaper {
    fn metrics(&self, font: FontKey) -> FontMetrics {
        let s = font.size;
        let (a, d, g) = if font.id == 1 { (0.9, 0.3, 0.1) } else { (0.8, 0.2, 0.0) };
        FontMetrics {
            ascent: s.scale_by(a),
            descent: s.scale_by(d),
            line_gap: s.scale_by(g),
            x_height: s / 2,
            zero_advance: s / 2,
            subscript_offset: s / 5,
            superscript_offset: s / 4,
            cap_height: s.scale_by(0.7),
            ideographic: None,
            ideographic_ink: None,
        }
    }

    fn shape(&self, text: &str, font: FontKey, out: &mut Vec<ShapedChar>) {
        for c in text.chars() {
            let combining = is_combining(c);
            let advance = if combining || c == '\u{200B}' {
                Au::ZERO
            } else if c == ' ' {
                font.size / 4
            } else if is_ideographic(c) {
                font.size
            } else {
                font.size / 2
            };
            out.push(ShapedChar { advance, cluster_start: !combining });
        }
    }

    fn break_opportunities(&self, text: &[char], options: BreakOptions, out: &mut Vec<u32>) {
        let mut ops = vec![false; text.len() + 1];
        for i in 1..text.len() {
            let (a, b) = (text[i - 1], text[i]);
            if space_like(a) && !space_like(b) {
                ops[i] = true;
            }
            if a == '-' && b.is_alphanumeric() {
                ops[i] = true;
            }
            if (is_ideographic(a) || is_ideographic(b)) && !is_combining(b) && !space_like(b) {
                ops[i] = true;
            }
        }
        // Thai: the longest dictionary word at each place; an unknown cluster is a word.
        if options.lexical {
            let mut i = 0;
            while i < text.len() {
                if !is_south_east_asian(text[i]) {
                    i += 1;
                    continue;
                }
                let start = i;
                let mut end = i;
                while end < text.len() && is_south_east_asian(text[end]) {
                    end += 1;
                }
                let mut p = start;
                while p < end {
                    let mut len = 0;
                    for w in WORDS {
                        let wc: Vec<char> = w.chars().collect();
                        if p + wc.len() <= end && text[p..p + wc.len()] == wc[..] && wc.len() > len {
                            len = wc.len();
                        }
                    }
                    if len == 0 {
                        len = 1;
                        while p + len < end && is_combining(text[p + len]) {
                            len += 1;
                        }
                    }
                    p += len;
                    if p < end {
                        ops[p] = true;
                    }
                }
                i = end;
            }
        }
        for (i, &o) in ops.iter().enumerate() {
            if o && i > 0 && i < text.len() {
                out.push(i as u32);
            }
        }
    }
}

/// The test font at 20px, everything else initial.
pub fn base() -> InlineStyle {
    InlineStyle { font: FontKey::new(0, Au::from_px(20)), ..InlineStyle::INITIAL }
}

/// `base()` changed by `f`.
pub fn ist(f: impl FnOnce(&mut InlineStyle)) -> InlineStyle {
    let mut s = base();
    f(&mut s);
    s
}

/// A block box with these text properties.
pub fn block(inline: InlineStyle) -> Style {
    Style { inline, ..Style::default() }
}

/// An inline box.
pub fn span_style(inline: InlineStyle) -> Style {
    Style { display_outer: DisplayOuter::Inline, display_inner: DisplayInner::Flow, inline, ..Style::default() }
}

/// An inline-block.
pub fn inline_block(style: Style) -> Style {
    Style { display_outer: DisplayOuter::Inline, display_inner: DisplayInner::FlowRoot, ..style }
}

pub fn pxf(v: f32) -> Au {
    Au::from_f32_px(v)
}

/// A paragraph: the root box (a block of the viewport's width) holding inline content.
pub struct P {
    pub tree: BoxTree,
    pub root: NodeId,
    pub width: i32,
}

impl P {
    pub fn new(width: i32) -> P {
        P::with(width, block(base()))
    }

    pub fn with(width: i32, style: Style) -> P {
        let mut tree: BoxTree = BoxTree::new();
        tree.set_text_shaper(Box::new(TestShaper));
        let root = tree.add_container(style);
        P { tree, root, width }
    }

    /// A run of text in `parent` with the base text style.
    pub fn text(&mut self, parent: NodeId, s: &str) -> NodeId {
        self.text_with(parent, s, base())
    }

    pub fn text_with(&mut self, parent: NodeId, s: &str, inline: InlineStyle) -> NodeId {
        let id = self.tree.add_text_run(block(inline), s);
        self.tree.append_child(parent, id);
        id
    }

    pub fn add(&mut self, parent: NodeId, style: Style) -> NodeId {
        let id = self.tree.add_container(style);
        self.tree.append_child(parent, id);
        id
    }

    pub fn span(&mut self, parent: NodeId, inline: InlineStyle) -> NodeId {
        self.add(parent, span_style(inline))
    }

    pub fn image(&mut self, parent: NodeId, w: i32, h: i32, style: Style) -> NodeId {
        let id = self.tree.add_replaced(Style { display_outer: DisplayOuter::Inline, ..style }, NaturalSize::px(w, h));
        self.tree.append_child(parent, id);
        id
    }

    pub fn layout(&self) -> L {
        let doc = layout_document(&self.tree, self.root, PhysicalSize::from_px(self.width, 600));
        html::dump(module_path!(), &self.tree, self.root, self.width, 600, &doc);
        let mut items = Vec::new();
        walk(&self.tree, &doc.root, doc.writing_mode, PhysicalRect::new(Au::ZERO, Au::ZERO, px(self.width), px(600)), &mut items);
        L { items, doc }
    }
}

pub fn px(v: i32) -> Au {
    Au::from_px(v)
}

/// One fragment, physical, in px.
#[derive(Clone, Debug)]
pub struct It {
    pub node: NodeId,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// The text of a text fragment.
    pub text: Option<String>,
    pub source: Option<std::ops::Range<usize>>,
    /// The bidi level of a text fragment.
    pub level: Option<u8>,
    /// The baseline, from the top of the viewport (horizontal) or its left (vertical).
    pub baseline: Option<f32>,
    pub depth: u32,
    /// A text fragment's caret stops: (byte offset in its text, inline offset in px).
    pub carets: Vec<(u32, f32)>,
    /// The piece itself, for `offset_at` and `next_caret`.
    pub piece: Option<TextPiece>,
}

fn walk(tree: &BoxTree, root: &ChildFragment, parent_wm: WritingMode, container: PhysicalRect, out: &mut Vec<It>) {
    let mut stack: Vec<(&ChildFragment, WritingMode, PhysicalRect, u32)> = vec![(root, parent_wm, container, 0)];
    while let Some((child, wm, cont, depth)) = stack.pop() {
        let frag = &child.fragment;
        let rect = LogicalRect::new(child.offset, frag.size_in(wm)).to_physical(wm, cont.size).translate(cont.origin);
        let content = rect.deflate(&frag.physical_border_padding());
        let piece = tree.text_piece(frag);
        let baseline = frag.first_baseline.map(|b| {
            if frag.writing_mode.is_horizontal() {
                (rect.y() + b).to_f32_px()
            } else if frag.writing_mode.block_flow == BlockFlow::VerticalLr || frag.writing_mode.block_flow == BlockFlow::SidewaysLr {
                (rect.x() + b).to_f32_px()
            } else {
                (rect.x() + rect.width() - b).to_f32_px()
            }
        });
        out.push(It {
            node: frag.node,
            x: rect.x().to_f32_px(),
            y: rect.y().to_f32_px(),
            w: rect.width().to_f32_px(),
            h: rect.height().to_f32_px(),
            text: piece.as_ref().map(|p| p.text.clone()),
            level: piece.as_ref().map(|p| p.level),
            source: piece.as_ref().map(|p| p.source.clone()),
            baseline,
            depth,
            carets: piece.as_ref().map_or(Vec::new(), |p| p.carets.iter().map(|c| (c.offset, c.inline.to_f32_px())).collect()),
            piece,
        });
        for c in frag.children.iter().rev() {
            stack.push((c, frag.writing_mode, content, depth + 1));
        }
    }
}

pub struct L {
    pub items: Vec<It>,
    pub doc: DocumentLayout,
}

impl L {
    /// Every fragment of `node`, in order.
    pub fn all(&self, node: NodeId) -> Vec<&It> {
        self.items.iter().filter(|i| i.node == node).collect()
    }

    /// The first fragment of `node`.
    pub fn of(&self, node: NodeId) -> &It {
        self.items.iter().find(|i| i.node == node).unwrap_or_else(|| panic!("no fragment for {node:?}"))
    }

    /// (x, y, w, h) of the first fragment of `node`.
    pub fn r(&self, node: NodeId) -> (f32, f32, f32, f32) {
        let i = self.of(node);
        (i.x, i.y, i.w, i.h)
    }

    /// The text fragments.
    pub fn texts(&self) -> Vec<&It> {
        self.items.iter().filter(|i| i.text.is_some()).collect()
    }

    /// The lines' text: text fragments grouped by their top edge (y for horizontal text),
    /// in order.
    pub fn lines(&self) -> Vec<String> {
        let mut t: Vec<&It> = self.texts();
        t.sort_by(|a, b| a.baseline.partial_cmp(&b.baseline).unwrap().then(a.x.partial_cmp(&b.x).unwrap()));
        let mut out: Vec<(f32, String)> = Vec::new();
        for i in t {
            let b = i.baseline.unwrap();
            match out.last_mut() {
                Some((lb, s)) if (*lb - b).abs() < 0.01 => s.push_str(i.text.as_ref().unwrap()),
                _ => out.push((b, i.text.clone().unwrap())),
            }
        }
        out.into_iter().map(|(_, s)| s).collect()
    }

    /// The lines as seen, left to right: text fragments by line, by x, a right-to-left
    /// piece's text read backwards (its characters are kept in logical order).
    pub fn visual(&self) -> Vec<String> {
        let mut t: Vec<&It> = self.texts();
        t.sort_by(|a, b| a.baseline.partial_cmp(&b.baseline).unwrap().then(a.x.partial_cmp(&b.x).unwrap()));
        let mut out: Vec<(f32, String)> = Vec::new();
        for i in t {
            let b = i.baseline.unwrap();
            let text = i.text.clone().unwrap();
            let text: String = if i.level.unwrap_or(0) % 2 == 1 { text.chars().rev().collect() } else { text };
            match out.last_mut() {
                Some((lb, s)) if (*lb - b).abs() < 0.01 => s.push_str(&text),
                _ => out.push((b, text)),
            }
        }
        out.into_iter().map(|(_, s)| s).collect()
    }

    /// The baselines of the lines, in order.
    pub fn baselines(&self) -> Vec<f32> {
        let mut b: Vec<f32> = self.texts().iter().map(|i| i.baseline.unwrap()).collect();
        b.sort_by(|a, c| a.partial_cmp(c).unwrap());
        b.dedup_by(|a, c| (*a - *c).abs() < 0.01);
        b
    }

    /// The root's height.
    pub fn height(&self) -> f32 {
        self.items[0].h
    }
}
