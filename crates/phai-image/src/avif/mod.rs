//! AVIF (AOMedia's AV1 Image File Format 1.2): a picture coded by AV1 in a HEIF file (ISO/IEC
//! 23008-12 on the ISO base media file format, 14496-12). docs/avif.md in Phai Studio.
//!
//! What is read: the meta box's items (`pitm`, `iinf`/`infe`, `iloc` versions 0-2 from the file
//! or `idat`, `iref`, `iprp`/`ipco`/`ipma`), the AV1 image item (its `av1C`, its frame decoded by
//! phai-av1, the frame `lsel`/`ispe` names among a layered one's), the grid (`grid`, its tiles
//! put side by side), the alpha (an auxiliary item of `urn:mpeg:mpegB:cicp:systems:auxiliary:alpha`,
//! premultiplied when `prem` says so), the colours (`colr`: `nclx`'s H.273 numbers, or an ICC
//! profile, which [`crate::colours`] uses), the transforms in the order `ipma` lists them (`clap`,
//! `irot`, `imir`), the tone map item (`tmap`: its base image is shown) and the alternatives of
//! `grpl`/`altr`. A sequence (`avis`) with no image item shows its first frame (`moov`'s first
//! track of `pict` or `vide`, its alpha track by `auxl`).
//!
//! Y, Cb, Cr are made R', G', B' by the matrix and range `nclx` gives (or the AV1 sequence
//! header, when there is no `nclx`): BT.601, BT.709, BT.2020, FCC, SMPTE 240, YCgCo, the
//! identity (GBR, as lossless files are) and the chromaticity-derived matrix of their primaries
//! (the constant luminance ones by their non-constant matrix; ICtCp and ST 2085 refused).
//! High dynamic range (PQ and HLG, BT.2100) is made light (203 cd/m2 as white, BT.2408), taken
//! to BT.709's primaries, tone mapped as JPEG XR's is ([`crate::hdr`]) and shown as sRGB.
//!
//! Nothing a file says is trusted: every size is checked against the caller's pixels before any
//! memory is taken, an item's data is never more than the file's bytes, an unknown property marked
//! essential refuses its item (as AVIF asks), and AV1 data that is broken gives an [`Error`] (the
//! decoder catches its own panics too).

mod boxes;

use std::borrow::Cow;
use std::collections::HashMap;

use crate::hdr::{SrgbCurve, ToneMap};
use crate::{Error, Image};
use boxes::{boxes, Bx};

/// The most items (and properties, and references) of one file: a camera's AVIF has a few, a
/// grid of 8K tiles a few hundred.
const MOST_ITEMS: usize = 65_536;

/// Whether `b` is an AVIF file: its first box `ftyp`, with `avif` or `avis` among its brands.
pub fn is_avif(b: &[u8]) -> bool {
    let Some(f) = boxes(b, 0, b.len()).next() else { return false };
    if &f.kind != b"ftyp" {
        return false;
    }
    let brands = |at: usize| b.get(at..at + 4).filter(|_| at + 4 <= f.end);
    let is = |x: Option<&[u8]>| matches!(x, Some(b"avif") | Some(b"avis"));
    if is(brands(f.data)) {
        return true;
    }
    // the compatible brands, after major_brand and minor_version
    (f.data + 8..f.end).step_by(4).any(|at| is(brands(at)))
}

/// A bounded reader of big-endian numbers inside one box.
struct Rd<'a> {
    b: &'a [u8],
    at: usize,
    end: usize,
}

impl<'a> Rd<'a> {
    fn of(b: &'a [u8], x: &Bx) -> Rd<'a> {
        Rd { b, at: x.data, end: x.end.min(b.len()) }
    }

    /// After a full box's version and flags.
    fn full(b: &'a [u8], x: &Bx) -> Rd<'a> {
        let mut r = Rd::of(b, x);
        r.at = (r.at + 4).min(r.end);
        r
    }

    fn bytes(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let e = self.at.checked_add(n).filter(|&e| e <= self.end).ok_or(Error::Short)?;
        let s = &self.b[self.at..e];
        self.at = e;
        Ok(s)
    }

    /// An unsigned number of `n` bytes (0, 1, 2, 4 or 8).
    fn n(&mut self, n: usize) -> Result<u64, Error> {
        Ok(self.bytes(n)?.iter().fold(0u64, |v, &x| v << 8 | x as u64))
    }

    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.n(1)? as u8)
    }

    fn u16(&mut self) -> Result<u16, Error> {
        Ok(self.n(2)? as u16)
    }

    fn u32(&mut self) -> Result<u32, Error> {
        Ok(self.n(4)? as u32)
    }

    /// A string ended by a 0 (or by the box).
    fn cstr(&mut self) -> &'a [u8] {
        let rest = &self.b[self.at..self.end];
        let n = rest.iter().position(|&c| c == 0).unwrap_or(rest.len());
        self.at = (self.at + n + 1).min(self.end);
        &rest[..n]
    }
}

/// Where an item's bytes are: in the file, or in the meta box's `idat`.
#[derive(Debug, Clone, Default)]
struct Loc {
    in_idat: bool,
    extents: Vec<(u64, u64)>,
}

#[derive(Debug, Clone, Default)]
struct Item {
    kind: [u8; 4],
    hidden: bool,
    loc: Option<Loc>,
    /// The properties' indexes into `ipco` (from 1) and whether each is essential.
    props: Vec<(usize, bool)>,
}

/// The colours an `nclx` (or the AV1 sequence header) gives: H.273's primaries, transfer and
/// matrix, and the full range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cicp {
    pub primaries: u8,
    pub transfer: u8,
    pub matrix: u8,
    pub full: bool,
}

/// A file's meta box, read.
struct Meta<'a> {
    b: &'a [u8],
    items: Vec<(u32, Item)>,
    index: HashMap<u32, usize>,
    props: Vec<Bx>,
    /// (kind, from, to)
    refs: Vec<([u8; 4], u32, Vec<u32>)>,
    primary: Option<u32>,
    idat: Option<Bx>,
    altr: Vec<Vec<u32>>,
}

impl<'a> Meta<'a> {
    fn read(b: &'a [u8]) -> Result<Option<Meta<'a>>, Error> {
        let Some(meta) = boxes(b, 0, b.len()).find(|x| &x.kind == b"meta") else { return Ok(None) };
        let mut m = Meta { b, items: Vec::new(), index: HashMap::new(), props: Vec::new(), refs: Vec::new(), primary: None, idat: None, altr: Vec::new() };
        // a full box: its children after version and flags
        let kids: Vec<Bx> = meta.children(b, 4).collect();
        let hdlr = kids.iter().find(|x| &x.kind == b"hdlr").ok_or(Error::Bad("AVIF: a meta box without its handler"))?;
        // FullBox, pre_defined, then handler_type
        if b.get(hdlr.data + 8..hdlr.data + 12) != Some(b"pict") || hdlr.data + 12 > hdlr.end {
            return Err(Error::Bad("AVIF: a meta box whose handler is not pict"));
        }
        for k in &kids {
            match &k.kind {
                b"pitm" => {
                    let mut r = Rd::full(b, k);
                    m.primary = Some(if k.version(b) == 0 { r.u16()? as u32 } else { r.u32()? });
                }
                b"iinf" => m.iinf(k)?,
                b"iloc" => m.iloc(k)?,
                b"iref" => m.iref(k)?,
                b"iprp" => m.iprp(k)?,
                b"idat" => m.idat = Some(*k),
                b"grpl" => {
                    for g in k.children(b, 0).filter(|g| &g.kind == b"altr") {
                        let mut r = Rd::full(b, &g);
                        let _group_id = r.u32()?;
                        let n = r.u32()? as usize;
                        let mut ids = Vec::new();
                        for _ in 0..n.min((g.end - g.data) / 4) {
                            ids.push(r.u32()?);
                        }
                        m.altr.push(ids);
                    }
                }
                _ => {}
            }
        }
        Ok(Some(m))
    }

    fn item_mut(&mut self, id: u32) -> Result<&mut Item, Error> {
        let i = match self.index.get(&id) {
            Some(&i) => i,
            None => {
                if self.items.len() >= MOST_ITEMS {
                    return Err(Error::Bad("AVIF: more items than are read here"));
                }
                self.items.push((id, Item::default()));
                self.index.insert(id, self.items.len() - 1);
                self.items.len() - 1
            }
        };
        Ok(&mut self.items[i].1)
    }

    fn item(&self, id: u32) -> Option<&Item> {
        self.index.get(&id).map(|&i| &self.items[i].1)
    }

    fn iinf(&mut self, k: &Bx) -> Result<(), Error> {
        let b = self.b;
        // entry_count is not trusted: the infe boxes there are
        let skip = if k.version(b) == 0 { 6 } else { 8 };
        for e in k.children(b, skip).filter(|e| &e.kind == b"infe") {
            let v = e.version(b);
            if v < 2 {
                continue;
            }
            let mut r = Rd::full(b, &e);
            let id = if v == 2 { r.u16()? as u32 } else { r.u32()? };
            let _protection = r.u16()?;
            let kind: [u8; 4] = r.bytes(4)?.try_into().map_err(|_| Error::Short)?;
            let hidden = e.flags(b) & 1 != 0;
            let it = self.item_mut(id)?;
            it.kind = kind;
            it.hidden = hidden;
        }
        Ok(())
    }

    fn iloc(&mut self, k: &Bx) -> Result<(), Error> {
        let b = self.b;
        let v = k.version(b);
        if v > 2 {
            return Err(Error::Bad("AVIF: an iloc of a version not read here"));
        }
        let mut r = Rd::full(b, k);
        let s = r.u16()?;
        let (off_size, len_size, base_size) = ((s >> 12) as usize, (s >> 8 & 15) as usize, (s >> 4 & 15) as usize);
        let index_size = if v >= 1 { (s & 15) as usize } else { 0 };
        for n in [off_size, len_size, base_size, index_size] {
            if !matches!(n, 0 | 4 | 8) {
                return Err(Error::Bad("AVIF: an iloc field of a size not 0, 4 or 8"));
            }
        }
        let count = if v < 2 { r.u16()? as usize } else { r.u32()? as usize };
        for _ in 0..count.min(MOST_ITEMS) {
            let id = if v < 2 { r.u16()? as u32 } else { r.u32()? };
            let method = if v >= 1 { r.u16()? & 15 } else { 0 };
            let dref = r.u16()?;
            let base = r.n(base_size)?;
            let extents = r.u16()? as usize;
            let mut loc = Loc { in_idat: method == 1, extents: Vec::new() };
            for _ in 0..extents {
                if index_size > 0 {
                    r.n(index_size)?;
                }
                let off = r.n(off_size)?;
                let len = r.n(len_size)?;
                loc.extents.push((base.checked_add(off).ok_or(Error::Bad("AVIF: an extent past any file"))?, len));
            }
            let it = self.item_mut(id)?;
            // only this file (data_reference_index 0) and its own bytes or idat (methods 0, 1)
            it.loc = if dref == 0 && method <= 1 { Some(loc) } else { None };
        }
        Ok(())
    }

    fn iref(&mut self, k: &Bx) -> Result<(), Error> {
        let b = self.b;
        let wide = k.version(b) != 0;
        for x in k.children(b, 4) {
            let mut r = Rd::of(b, &x);
            let from = if wide { r.u32()? } else { r.u16()? as u32 };
            let n = r.u16()? as usize;
            let mut to = Vec::with_capacity(n.min(256));
            for _ in 0..n {
                to.push(if wide { r.u32()? } else { r.u16()? as u32 });
            }
            if self.refs.len() >= MOST_ITEMS {
                return Err(Error::Bad("AVIF: more references than are read here"));
            }
            self.refs.push((x.kind, from, to));
        }
        Ok(())
    }

    fn iprp(&mut self, k: &Bx) -> Result<(), Error> {
        let b = self.b;
        if let Some(ipco) = k.child(b, b"ipco") {
            self.props = ipco.children(b, 0).take(MOST_ITEMS).collect();
        }
        for ipma in k.children(b, 0).filter(|x| &x.kind == b"ipma") {
            let (v, wide_index) = (ipma.version(b), ipma.flags(b) & 1 != 0);
            let mut r = Rd::full(b, &ipma);
            let n = r.u32()? as usize;
            for _ in 0..n.min(MOST_ITEMS) {
                let id = if v < 1 { r.u16()? as u32 } else { r.u32()? };
                let count = r.u8()? as usize;
                let mut list = Vec::with_capacity(count);
                for _ in 0..count {
                    let (essential, index) = if wide_index {
                        let x = r.u16()?;
                        (x & 0x8000 != 0, (x & 0x7FFF) as usize)
                    } else {
                        let x = r.u8()?;
                        (x & 0x80 != 0, (x & 0x7F) as usize)
                    };
                    if index != 0 {
                        list.push((index, essential));
                    }
                }
                self.item_mut(id)?.props.extend(list);
            }
        }
        Ok(())
    }

    /// The items `from` refers to by a reference of `kind`, in order.
    fn refs_from(&self, kind: &[u8; 4], from: u32) -> Vec<u32> {
        self.refs.iter().filter(|(k, f, _)| k == kind && *f == from).flat_map(|(_, _, to)| to.iter().copied()).collect()
    }

    /// The items that refer to `to` by a reference of `kind`.
    fn refs_to(&self, kind: &[u8; 4], to: u32) -> Vec<u32> {
        self.refs.iter().filter(|(k, _, t)| k == kind && t.contains(&to)).map(|(_, f, _)| *f).collect()
    }

    /// An item's properties, in the order `ipma` lists them.
    fn props(&self, it: &Item) -> impl Iterator<Item = (Bx, bool)> + '_ {
        let list = it.props.clone();
        list.into_iter().filter_map(|(i, e)| self.props.get(i - 1).map(|p| (*p, e)))
    }

    fn prop(&self, it: &Item, kind: &[u8; 4]) -> Option<Bx> {
        self.props(it).find(|(p, _)| &p.kind == kind).map(|(p, _)| p)
    }

    /// An item's bytes, its extents one after another: never more than the file holds.
    fn data(&self, it: &Item) -> Result<Cow<'a, [u8]>, Error> {
        let loc = it.loc.as_ref().ok_or(Error::Bad("AVIF: an item with no place given, or in another file"))?;
        let src: &'a [u8] = if loc.in_idat {
            let d = self.idat.ok_or(Error::Bad("AVIF: an item in idat, with no idat"))?;
            &self.b[d.data..d.end.min(self.b.len())]
        } else {
            self.b
        };
        let piece = |&(off, len): &(u64, u64)| -> Result<&'a [u8], Error> {
            let s = usize::try_from(off).ok().filter(|&s| s <= src.len()).ok_or(Error::Short)?;
            let e = if len == 0 { src.len() } else { usize::try_from(len).ok().and_then(|l| s.checked_add(l)).filter(|&e| e <= src.len()).ok_or(Error::Short)? };
            Ok(&src[s..e])
        };
        match loc.extents.as_slice() {
            [] => Err(Error::Bad("AVIF: an item with no extents")),
            [one] => Ok(Cow::Borrowed(piece(one)?)),
            many => {
                let mut v = Vec::new();
                for x in many {
                    let p = piece(x)?;
                    if v.len() + p.len() > src.len() {
                        return Err(Error::Bad("AVIF: an item's extents longer than the file"));
                    }
                    v.extend_from_slice(p);
                }
                Ok(Cow::Owned(v))
            }
        }
    }
}

/// The property kinds read (or safely passed over) here; another marked essential refuses its item.
const KNOWN: [&[u8; 4]; 17] = [b"av1C", b"ispe", b"pixi", b"colr", b"irot", b"imir", b"clap", b"auxC", b"a1op", b"lsel", b"a1lx", b"clli", b"mdcv", b"cclv", b"amve", b"pasp", b"rloc"];

/// Decoded samples: Y, Cb, Cr (or G, B, R for the identity matrix) at their bit depth.
#[derive(Debug, Clone)]
struct Planes {
    w: usize,
    h: usize,
    depth: u8,
    ssx: bool,
    ssy: bool,
    mono: bool,
    /// av1C's chroma_sample_position: 0 unknown, 1 vertical (left), 2 co-located
    csp: u8,
    cicp: Cicp,
    planes: [Vec<u16>; 3],
}

impl Planes {
    fn chroma_size(&self) -> (usize, usize) {
        ((self.w + self.ssx as usize) >> self.ssx as usize, (self.h + self.ssy as usize) >> self.ssy as usize)
    }
}

/// How deep grids and tone maps may lead to other items.
const MOST_DEPTH: usize = 4;

impl Meta<'_> {
    fn check_props(&self, it: &Item) -> Result<(), Error> {
        for (p, essential) in self.props(it) {
            if essential && !KNOWN.contains(&&p.kind) {
                return Err(Error::Bad("AVIF: an item with a property marked essential that is not read here"));
            }
        }
        Ok(())
    }

    /// The size `ispe` gives.
    fn ispe(&self, it: &Item) -> Option<(usize, usize)> {
        let p = self.prop(it, b"ispe")?;
        let mut r = Rd::full(self.b, &p);
        Some((r.u32().ok()? as usize, r.u32().ok()? as usize))
    }

    /// The samples of item `id`: an AV1 image, or a grid of them.
    fn planes(&self, id: u32, pixels: usize, depth: usize) -> Result<Planes, Error> {
        let it = self.item(id).ok_or(Error::Bad("AVIF: a reference to an item that is not there"))?;
        self.check_props(it)?;
        if let Some((w, h)) = self.ispe(it) {
            if w.checked_mul(h).is_none_or(|n| n > pixels) {
                return Err(Error::Bad("AVIF: a picture larger than allowed"));
            }
        }
        match &it.kind {
            b"av01" => self.av1(it, pixels),
            b"grid" if depth < MOST_DEPTH => self.grid(id, it, pixels, depth),
            b"grid" => Err(Error::Bad("AVIF: grids too deep")),
            _ => Err(Error::Bad("AVIF: an item of a kind not read here")),
        }
    }

    fn av1(&self, it: &Item, pixels: usize) -> Result<Planes, Error> {
        let b = self.b;
        let c = self.prop(it, b"av1C").ok_or(Error::Bad("AVIF: an AV1 item without av1C"))?;
        let cfg = b.get(c.data..c.end).ok_or(Error::Short)?;
        if cfg.len() < 4 || cfg[0] != 0x81 {
            return Err(Error::Bad("AVIF: an av1C of a version not read here"));
        }
        let (mono, csp) = (cfg[2] & 0x10 != 0, cfg[2] & 3);
        let data = self.data(it)?;
        let mut dec = phai_av1::Decoder::new();
        // its configOBUs first (the sequence header, which the item's data also carries)
        if cfg.len() > 4 {
            let _ = dec.decode(&cfg[4..]);
        }
        let frames = dec.decode(&data).map_err(|e| match e {
            phai_av1::Error::Bad(w) => Error::Bad(w),
        })?;
        // the frame of the size ispe gives (lsel's layer), else the last (the highest layer)
        let want = self.ispe(it);
        let f = frames.iter().rev().find(|f| Some((f.width as usize, f.height as usize)) == want).or(frames.last()).ok_or(Error::Bad("AVIF: AV1 data that shows no frame"))?;
        let (w, h) = (f.width as usize, f.height as usize);
        if w * h > pixels {
            return Err(Error::Bad("AVIF: a picture larger than allowed"));
        }
        let f = f.clone();
        Ok(Planes {
            w,
            h,
            depth: f.bit_depth,
            ssx: f.subsampling_x,
            ssy: f.subsampling_y,
            mono,
            csp,
            cicp: Cicp { primaries: f.primaries, transfer: f.transfer, matrix: f.matrix, full: f.full_range },
            planes: f.planes,
        })
    }

    /// A grid (HEIF 6.6.2.3): its tiles, all of one size and kind, left to right and down, cut
    /// at the size it gives.
    fn grid(&self, id: u32, it: &Item, pixels: usize, depth: usize) -> Result<Planes, Error> {
        let d = self.data(it)?;
        let mut r = Rd { b: &d, at: 0, end: d.len() };
        let (_version, flags) = (r.u8()?, r.u8()?);
        let (rows, cols) = (r.u8()? as usize + 1, r.u8()? as usize + 1);
        let n = if flags & 1 != 0 { 4 } else { 2 };
        let (w, h) = (r.n(n)? as usize, r.n(n)? as usize);
        if w == 0 || h == 0 || w.checked_mul(h).is_none_or(|p| p > pixels) {
            return Err(Error::Bad("AVIF: a grid larger than allowed, or empty"));
        }
        let tiles = self.refs_from(b"dimg", id);
        if tiles.len() != rows * cols {
            return Err(Error::Bad("AVIF: a grid whose tiles are not rows x columns"));
        }
        let mut out: Option<Planes> = None;
        let mut first = (0, 0);
        for (k, &t) in tiles.iter().enumerate() {
            let p = self.planes(t, pixels, depth + 1)?;
            let (row, col) = (k / cols, k % cols);
            let o = match &mut out {
                Some(o) => o,
                None => {
                    // the tiles cover the grid, and no tile lies wholly outside it
                    if p.w * cols < w || p.h * rows < h || p.w * (cols - 1) >= w || p.h * (rows - 1) >= h {
                        return Err(Error::Bad("AVIF: a grid its tiles do not fit"));
                    }
                    if (p.ssx && p.w % 2 == 1) || (p.ssy && p.h % 2 == 1) {
                        return Err(Error::Bad("AVIF: a grid of tiles of an odd size with chroma halved"));
                    }
                    first = (p.w, p.h);
                    let mut o = Planes { w, h, planes: Default::default(), ..p.clone() };
                    let (cw, ch) = o.chroma_size();
                    o.planes = [vec![0; w * h], vec![0; cw * ch], vec![0; cw * ch]];
                    out.insert(o)
                }
            };
            if (p.w, p.h, p.depth, p.ssx, p.ssy, p.mono) != (first.0, first.1, o.depth, o.ssx, o.ssy, o.mono) {
                return Err(Error::Bad("AVIF: a grid of tiles that differ"));
            }
            for c in 0..3 {
                let (sx, sy) = if c == 0 { (0, 0) } else { (p.ssx as usize, p.ssy as usize) };
                let (tw, th) = if c == 0 { (p.w, p.h) } else { p.chroma_size() };
                let ow = if c == 0 { o.w } else { o.chroma_size().0 };
                let oh = if c == 0 { o.h } else { o.chroma_size().1 };
                let (x0, y0) = ((col * p.w) >> sx, (row * p.h) >> sy);
                for y in 0..th.min(oh.saturating_sub(y0)) {
                    let n = tw.min(ow.saturating_sub(x0));
                    let src = &p.planes[c][y * tw..y * tw + n];
                    o.planes[c][(y0 + y) * ow + x0..(y0 + y) * ow + x0 + n].copy_from_slice(src);
                }
            }
        }
        out.ok_or(Error::Bad("AVIF: a grid with no tiles"))
    }

    /// The `nclx` of an item, when it has one.
    fn nclx(&self, it: &Item) -> Option<Cicp> {
        self.props(it).filter(|(p, _)| &p.kind == b"colr").find_map(|(p, _)| {
            let b = self.b;
            if b.get(p.data..p.data + 4)? != b"nclx" || p.data + 11 > p.end {
                return None;
            }
            let u = |at: usize| u16::from_be_bytes([b[at], b[at + 1]]).min(255) as u8;
            Some(Cicp { primaries: u(p.data + 4), transfer: u(p.data + 6), matrix: u(p.data + 8), full: b[p.data + 10] & 0x80 != 0 })
        })
    }

    /// The ICC profile of an item, when its `colr` gives one.
    fn icc(&self, it: &Item) -> Option<Vec<u8>> {
        self.props(it).filter(|(p, _)| &p.kind == b"colr").find_map(|(p, _)| {
            let b = self.b;
            match b.get(p.data..p.data + 4)? {
                b"prof" | b"rICC" => b.get(p.data + 4..p.end).map(|s| s.to_vec()),
                _ => None,
            }
        })
    }

    /// The item shown: `pitm`'s, or for a tone map its base image, or an alternative (`altr`)
    /// read here.
    fn shown(&self) -> Result<u32, Error> {
        let readable = |id: u32| self.item(id).is_some_and(|it| matches!(&it.kind, b"av01" | b"grid"));
        let mut id = match self.primary {
            Some(p) => p,
            None => self.items.iter().find(|(id, it)| !it.hidden && readable(*id)).map(|(id, _)| *id).ok_or(Error::Bad("AVIF: no picture in the file"))?,
        };
        for _ in 0..MOST_DEPTH {
            if readable(id) {
                return Ok(id);
            }
            let it = self.item(id).ok_or(Error::Bad("AVIF: the primary item is not there"))?;
            if &it.kind == b"tmap" {
                if let Some(&base) = self.refs_from(b"dimg", id).first() {
                    id = base;
                    continue;
                }
            }
            if let Some(alt) = self.altr.iter().filter(|g| g.contains(&id)).flat_map(|g| g.iter()).find(|&&a| readable(a)) {
                return Ok(*alt);
            }
            break;
        }
        Err(Error::Bad("AVIF: a primary item of a kind not read here"))
    }

    /// The alpha item of `id`, and whether `id`'s colours are premultiplied by it.
    fn alpha(&self, id: u32) -> Option<(u32, bool)> {
        let a = self.refs_to(b"auxl", id).into_iter().find(|&a| {
            self.item(a).and_then(|it| self.prop(it, b"auxC")).is_some_and(|p| {
                let t = Rd::full(self.b, &p).cstr();
                t == b"urn:mpeg:mpegB:cicp:systems:auxiliary:alpha" || t == b"urn:mpeg:hevc:2015:auxid:1"
            })
        })?;
        Some((a, self.refs_from(b"prem", id).contains(&a)))
    }
}

/// Reads an AVIF file of at most `max_pixels` pixels: its primary picture, with its alpha,
/// cropped, turned and mirrored as it says.
pub fn decode_with(bytes: &[u8], max_pixels: usize) -> Result<Image, Error> {
    let max_pixels = max_pixels.min(crate::MOST_PIXELS);
    let Some(m) = Meta::read(bytes)? else {
        return sequence(bytes, max_pixels);
    };
    let id = m.shown()?;
    let it = m.item(id).ok_or(Error::Short)?;
    let colour = m.planes(id, max_pixels, 0)?;
    let alpha = match m.alpha(id) {
        Some((a, prem)) => {
            let p = m.planes(a, max_pixels, 0)?;
            Some((p, prem))
        }
        None => None,
    };
    let cicp = m.nclx(it);
    let mut img = to_rgba(&colour, cicp, alpha.as_ref().map(|(p, prem)| (p, *prem)))?;
    for (p, _) in m.props(it) {
        img = match &p.kind {
            b"clap" => clap(img, bytes, &p),
            b"irot" => {
                let a = bytes.get(p.data).map_or(0, |v| v & 3);
                // anticlockwise by a quarter turns: clockwise by 4 - a
                (0..(4 - a) % 4).fold(img, |i, _| crate::rotate(&i))
            }
            b"imir" => mirror(img, bytes.get(p.data).is_some_and(|v| v & 1 != 0)),
            _ => img,
        };
    }
    Ok(img)
}

/// The ICC profile of the picture shown, when `colr` gives one.
pub fn icc(bytes: &[u8]) -> Option<Vec<u8>> {
    let m = Meta::read(bytes).ok()??;
    m.icc(m.item(m.shown().ok()?)?)
}

/// The colours the picture shown is in when it is of standard dynamic range: `nclx`'s
/// primaries and transfer (its R', G', B', the matrix already undone), for [`crate::colours`].
pub(crate) fn code_points(bytes: &[u8]) -> Option<Cicp> {
    let m = Meta::read(bytes).ok()??;
    let it = m.item(m.shown().ok()?)?;
    m.nclx(it).filter(|c| !matches!(c.transfer, 16 | 18))
}

/// Clean aperture (HEIF 6.5.9; 14496-12 12.1.4): the picture cut to the width and height given,
/// about its centre moved by the offsets given. One that does not fit is passed over.
fn clap(img: Image, b: &[u8], p: &Bx) -> Image {
    let mut r = Rd::of(b, p);
    let mut f = || -> Option<f64> {
        let n = r.u32().ok()?;
        let d = r.u32().ok()?;
        (d != 0).then_some(n as i32 as f64 / d as f64)
    };
    let (Some(cw), Some(ch), Some(ox), Some(oy)) = (f(), f(), f(), f()) else { return img };
    let (w, h) = (img.width as f64, img.height as f64);
    let left = ox + (w - 1.0) / 2.0 - (cw - 1.0) / 2.0;
    let top = oy + (h - 1.0) / 2.0 - (ch - 1.0) / 2.0;
    let (l, t, cw, ch) = (left.round(), top.round(), cw.round(), ch.round());
    if !(l >= 0.0 && t >= 0.0 && cw >= 1.0 && ch >= 1.0 && l + cw <= w && t + ch <= h) {
        return img;
    }
    let (l, t, cw, ch) = (l as usize, t as usize, cw as usize, ch as usize);
    let mut rgba = Vec::with_capacity(cw * ch * 4);
    for y in t..t + ch {
        rgba.extend_from_slice(&img.rgba[(y * img.width + l) * 4..(y * img.width + l + cw) * 4]);
    }
    Image { width: cw, height: ch, rgba }
}

/// `imir` (HEIF 6.5.12): mode 0 exchanges the top and the bottom (about a horizontal axis), mode 1
/// (`left_right`) the left and the right; checked against Link-U's kimono files.
fn mirror(mut img: Image, left_right: bool) -> Image {
    let (w, h) = (img.width, img.height);
    if left_right {
        for row in img.rgba.chunks_exact_mut(w * 4) {
            for x in 0..w / 2 {
                for k in 0..4 {
                    row.swap(x * 4 + k, (w - 1 - x) * 4 + k);
                }
            }
        }
    } else {
        for y in 0..h / 2 {
            let (a, b) = img.rgba.split_at_mut((h - 1 - y) * w * 4);
            a[y * w * 4..(y + 1) * w * 4].swap_with_slice(&mut b[..w * 4]);
        }
    }
    img
}

/// H.273's colour primaries (x, y of white, red, green, blue).
fn primaries(code: u8) -> Option<[[f32; 2]; 4]> {
    const D65: [f32; 2] = [0.3127, 0.3290];
    Some(match code {
        1 => [D65, [0.64, 0.33], [0.30, 0.60], [0.15, 0.06]],
        4 => [[0.310, 0.316], [0.67, 0.33], [0.21, 0.71], [0.14, 0.08]],
        5 => [D65, [0.64, 0.33], [0.29, 0.60], [0.15, 0.06]],
        6 | 7 => [D65, [0.630, 0.340], [0.310, 0.595], [0.155, 0.070]],
        8 => [[0.310, 0.316], [0.681, 0.319], [0.243, 0.692], [0.145, 0.049]],
        9 => [D65, [0.708, 0.292], [0.170, 0.797], [0.131, 0.046]],
        10 => [[1.0 / 3.0, 1.0 / 3.0], [1.0, 0.0], [0.0, 1.0], [0.0, 0.0]],
        11 => [[0.314, 0.351], [0.680, 0.320], [0.265, 0.690], [0.150, 0.060]],
        12 => [D65, [0.680, 0.320], [0.265, 0.690], [0.150, 0.060]],
        22 => [D65, [0.630, 0.340], [0.295, 0.605], [0.155, 0.077]],
        _ => return None,
    })
}

/// RGB to XYZ of primaries (Y of white 1): the columns are R, G and B.
fn rgb_to_xyz(p: [[f32; 2]; 4]) -> Option<[[f32; 3]; 3]> {
    let xyz = |c: [f32; 2]| [c[0] / c[1], 1.0, (1.0 - c[0] - c[1]) / c[1]];
    if p.iter().any(|c| c[1] <= 0.0) {
        return None;
    }
    let (w, r, g, b) = (xyz(p[0]), xyz(p[1]), xyz(p[2]), xyz(p[3]));
    let m = [[r[0], g[0], b[0]], [r[1], g[1], b[1]], [r[2], g[2], b[2]]];
    let s = mul_v(invert(m)?, w);
    Some([0, 1, 2].map(|i| [m[i][0] * s[0], m[i][1] * s[1], m[i][2] * s[2]]))
}

fn invert(m: [[f32; 3]; 3]) -> Option<[[f32; 3]; 3]> {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if det.abs() < 1e-12 {
        return None;
    }
    let c = |a: usize, b: usize, c: usize, d: usize| m[a][b] * m[c][d] - m[a][d] * m[c][b];
    Some([
        [c(1, 1, 2, 2) / det, -c(0, 1, 2, 2) / det, c(0, 1, 1, 2) / det],
        [-c(1, 0, 2, 2) / det, c(0, 0, 2, 2) / det, -c(0, 0, 1, 2) / det],
        [c(1, 0, 2, 1) / det, -c(0, 0, 2, 1) / det, c(0, 0, 1, 1) / det],
    ])
}

fn mul_v(m: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2])
}

fn mul(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j]))
}

/// How Y, Cb, Cr become R', G', B' (H.273 8.3).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Matrix {
    /// Kr and Kb
    Ycc(f32, f32),
    /// G, B, R as they are (matrix 0)
    Identity,
    YCgCo,
}

impl Matrix {
    fn of(c: Cicp) -> Result<Matrix, Error> {
        Ok(match c.matrix {
            0 => Matrix::Identity,
            1 => Matrix::Ycc(0.2126, 0.0722),
            4 => Matrix::Ycc(0.30, 0.11),
            7 => Matrix::Ycc(0.212, 0.087),
            8 => Matrix::YCgCo,
            // BT.2020's constant luminance shown by its non-constant matrix (files mark it so by
            // mistake, as Microsoft's HDR test file; the difference is small, a picture is better
            // than none)
            9 | 10 => Matrix::Ycc(0.2627, 0.0593),
            // chromaticity-derived constant luminance (13) likewise by the non-constant (12)
            12 | 13 => {
                // chromaticity-derived, non-constant luminance (H.273 E-22..E-23): the Y row of
                // the primaries' RGB to XYZ
                let m = primaries(c.primaries).and_then(rgb_to_xyz).ok_or(Error::Bad("AVIF: a chromaticity-derived matrix of unknown primaries"))?;
                Matrix::Ycc(m[1][0], m[1][2])
            }
            11 | 14 | 15..=255 => return Err(Error::Bad("AVIF: YCC of SMPTE ST 2085, ICtCp or another matrix not shown here")),
            // 5 and 6 are BT.601; 2 unspecified and 3 reserved shown as BT.601, as libavif does
            _ => Matrix::Ycc(0.299, 0.114),
        })
    }
}

/// A transfer function's light by a table of 4097 points (straight between them): one look up
/// per sample instead of powers.
struct Curve(Vec<f32>);

impl Curve {
    fn new(f: impl Fn(f32) -> f32) -> Curve {
        Curve((0..=4096).map(|k| f(k as f32 / 4096.0)).collect())
    }

    fn at(&self, e: f32) -> f32 {
        let x = e.clamp(0.0, 1.0) * 4096.0;
        let i = (x as usize).min(4095);
        let t = x - i as f32;
        self.0[i] + (self.0[i + 1] - self.0[i]) * t
    }
}

/// Planes to 8-bit RGBA: the matrix and range undone, chroma brought to every pixel (straight
/// between its samples), high dynamic range made sRGB, alpha joined (taken out of the colours
/// when they were premultiplied by it).
fn to_rgba(p: &Planes, nclx: Option<Cicp>, alpha: Option<(&Planes, bool)>) -> Result<Image, Error> {
    let c = nclx.unwrap_or(p.cicp);
    let matrix = Matrix::of(c)?;
    let (w, h) = (p.w, p.h);
    if let Some((a, _)) = alpha {
        if (a.w, a.h) != (w, h) {
            return Err(Error::Bad("AVIF: an alpha of another size than its picture"));
        }
    }
    if !(8..=16).contains(&p.depth) || p.planes[0].len() < w * h {
        return Err(Error::Bad("AVIF: samples of a depth not read here"));
    }
    let (cw, ch) = p.chroma_size();
    if !p.mono && (p.planes[1].len() < cw * ch || p.planes[2].len() < cw * ch) {
        return Err(Error::Short);
    }
    let max = ((1u32 << p.depth) - 1) as f32;
    let half = (1u32 << (p.depth - 1)) as f32;
    let scale8 = (1u32 << (p.depth - 8)) as f32;
    let full = c.full;
    let luma = move |v: f32| if full { v / max } else { (v / scale8 - 16.0) / 219.0 };
    let chroma = move |v: f32| if full { (v - half) / max } else { (v / scale8 - 128.0) / 224.0 };
    // where each output column's and row's chroma is: the two samples it lies between, and how
    // far from the first (co-sited at the left for positions 1 and 2, at the top for 2; else
    // centred, as JPEG's)
    let place = |n: usize, cn: usize, sub: bool, cosited: bool| -> Vec<(usize, usize, f32)> {
        (0..n)
            .map(|x| {
                if !sub {
                    return (x.min(cn - 1), x.min(cn - 1), 0.0);
                }
                let f = if cosited { x as f32 / 2.0 } else { (x as f32 - 0.5) / 2.0 };
                let f = f.clamp(0.0, (cn - 1) as f32);
                let i = f as usize;
                ((i).min(cn - 1), (i + 1).min(cn - 1), f - i as f32)
            })
            .collect()
    };
    let cols = place(w, cw.max(1), p.ssx, matches!(p.csp, 1 | 2));
    let rows = place(h, ch.max(1), p.ssy, p.csp == 2);
    // R', G', B' of a pixel, each 0 to 1 (before clipping)
    let pixel = |x: usize, y: usize| -> [f32; 3] {
        let yv = luma(p.planes[0][y * w + x] as f32);
        if p.mono {
            return [yv; 3];
        }
        let (x0, x1, fx) = cols[x];
        let (y0, y1, fy) = rows[y];
        let s = |pl: &Vec<u16>| {
            let a = pl[y0 * cw + x0] as f32 + (pl[y0 * cw + x1] as f32 - pl[y0 * cw + x0] as f32) * fx;
            let b = pl[y1 * cw + x0] as f32 + (pl[y1 * cw + x1] as f32 - pl[y1 * cw + x0] as f32) * fx;
            a + (b - a) * fy
        };
        let (cb, cr) = (s(&p.planes[1]), s(&p.planes[2]));
        match matrix {
            Matrix::Identity => [luma(cr), yv, luma(cb)],
            Matrix::YCgCo => {
                let (cg, co) = (chroma(cb), chroma(cr));
                let t = yv - cg;
                [t + co, yv + cg, t - co]
            }
            Matrix::Ycc(kr, kb) => {
                let (pb, pr) = (chroma(cb), chroma(cr));
                let r = yv + 2.0 * (1.0 - kr) * pr;
                let b = yv + 2.0 * (1.0 - kb) * pb;
                [r, (yv - kr * r - kb * b) / (1.0 - kr - kb), b]
            }
        }
    };
    // alpha, 0 to 1
    let alpha_of = |i: usize| -> f32 {
        match alpha {
            None => 1.0,
            Some((a, _)) => {
                let amax = ((1u32 << a.depth.clamp(8, 16)) - 1) as f32;
                let v = a.planes[0].get(i).copied().unwrap_or(0) as f32;
                let s8 = (1u32 << (a.depth.clamp(8, 16) - 8)) as f32;
                let l = if a.cicp.full { v / amax } else { (v / s8 - 16.0) / 219.0 };
                l.clamp(0.0, 1.0)
            }
        }
    };
    let prem = alpha.is_some_and(|(_, p)| p);
    let unprem = |mut v: [f32; 3], a: f32| {
        if prem && a < 1.0 {
            v = if a <= 0.0 { [0.0; 3] } else { v.map(|c| c / a) };
        }
        v
    };
    let to8 = |e: f32| (e.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let mut rgba = vec![0u8; w * h * 4];
    let hdr = matches!(c.transfer, 16 | 18);
    if !hdr {
        crate::par::rows(&mut rgba, w * 4, |first, band| {
            for (k, px) in band.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let i = first * w + k;
                let (x, y) = (i % w, i / w);
                let a = alpha_of(i);
                let v = unprem(pixel(x, y), a);
                px.copy_from_slice(&[to8(v[0]), to8(v[1]), to8(v[2]), to8(a)]);
            }
        });
        return Ok(Image { width: w, height: h, rgba });
    }
    // PQ or HLG: light relative to SDR's white, in BT.709's primaries
    let prim = primaries(c.primaries).or(primaries(9)).ok_or(Error::Short)?;
    let to709 = mul(invert(rgb_to_xyz(primaries(1).ok_or(Error::Short)?).ok_or(Error::Short)?).ok_or(Error::Short)?, rgb_to_xyz(prim).ok_or(Error::Bad("AVIF: primaries that make no colours"))?);
    let lw = rgb_to_xyz(prim).map_or([0.2627, 0.678, 0.0593], |m| m[1]);
    let pq = c.transfer == 16;
    let curve = if pq { Curve::new(crate::hdr::pq) } else { Curve::new(crate::hdr::hlg_scene) };
    let light = |i: usize| -> [f32; 3] {
        let v = unprem(pixel(i % w, i / w), alpha_of(i));
        let l = v.map(|e| curve.at(e));
        let l = if pq { l } else { crate::hdr::hlg_display(l, lw) };
        mul_v(to709, l)
    };
    let map = ToneMap::of_peaks((0..w * h).map(|i| {
        let l = light(i);
        l[0].max(l[1]).max(l[2])
    }));
    let srgb = SrgbCurve::new();
    crate::par::rows(&mut rgba, w * 4, |first, band| {
        for (k, px) in band.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let i = first * w + k;
            let mut l = light(i);
            if let Some(m) = map {
                m.apply(&mut l);
            }
            px.copy_from_slice(&[srgb.encode(l[0]), srgb.encode(l[1]), srgb.encode(l[2]), to8(alpha_of(i))]);
        }
    });
    Ok(Image { width: w, height: h, rgba })
}

/// A sequence with no image items (`avis`): the first frame of its first picture track, with
/// the first frame of the track whose `auxl` points to it as alpha.
fn sequence(b: &[u8], pixels: usize) -> Result<Image, Error> {
    let moov = boxes(b, 0, b.len()).find(|x| &x.kind == b"moov").ok_or(Error::Bad("AVIF: neither image items nor a sequence"))?;
    struct Track {
        id: u32,
        auxl: Vec<u32>,
        cfg: Bx,
        sample: (usize, usize),
    }
    let mut tracks = Vec::new();
    for t in moov.children(b, 0).filter(|x| &x.kind == b"trak").take(64) {
        let Some(t) = (|| -> Option<Track> {
            let tkhd = t.child(b, b"tkhd")?;
            let id = if tkhd.version(b) == 1 { boxes::u32at(b, tkhd.data + 20) } else { boxes::u32at(b, tkhd.data + 12) };
            let auxl = t.child(b, b"tref").and_then(|r| r.child(b, b"auxl")).map_or(Vec::new(), |a| (a.data..a.end).step_by(4).take(64).map(|at| boxes::u32at(b, at)).collect());
            let mdia = t.child(b, b"mdia")?;
            let hdlr = mdia.child(b, b"hdlr")?;
            if !matches!(b.get(hdlr.data + 8..hdlr.data + 12)?, b"pict" | b"vide" | b"auxv") {
                return None;
            }
            let stbl = mdia.child(b, b"minf")?.child(b, b"stbl")?;
            let stsd = stbl.child(b, b"stsd")?;
            // the first sample entry: av01, its visual fields (78 bytes) then its boxes
            let entry = stsd.children(b, 8).next()?;
            if &entry.kind != b"av01" {
                return None;
            }
            let cfg = boxes(b, entry.data + 78, entry.end).find(|x| &x.kind == b"av1C")?;
            let stsz = stbl.child(b, b"stsz")?;
            let fixed = boxes::u32at(b, stsz.data + 4) as usize;
            let size = if fixed != 0 { fixed } else { boxes::u32at(b, stsz.data + 12) as usize };
            let off = if let Some(c) = stbl.child(b, b"stco") {
                boxes::u32at(b, c.data + 8) as usize
            } else {
                let c = stbl.child(b, b"co64")?;
                usize::try_from(boxes::u64at(b, c.data + 8)).ok()?
            };
            Some(Track { id, auxl, cfg, sample: (off, size) })
        })() else {
            continue;
        };
        tracks.push(t);
    }
    let decode = |t: &Track| -> Result<Planes, Error> {
        let (off, size) = t.sample;
        let data = off.checked_add(size).and_then(|e| b.get(off..e)).ok_or(Error::Short)?;
        let cfg = b.get(t.cfg.data..t.cfg.end).ok_or(Error::Short)?;
        if cfg.len() < 4 || cfg[0] != 0x81 {
            return Err(Error::Bad("AVIF: an av1C of a version not read here"));
        }
        let mut dec = phai_av1::Decoder::new();
        if cfg.len() > 4 {
            let _ = dec.decode(&cfg[4..]);
        }
        let frames = dec.decode(data).map_err(|e| match e {
            phai_av1::Error::Bad(w) => Error::Bad(w),
        })?;
        let f = frames.into_iter().last().ok_or(Error::Bad("AVIF: AV1 data that shows no frame"))?;
        let (w, h) = (f.width as usize, f.height as usize);
        if w * h > pixels {
            return Err(Error::Bad("AVIF: a picture larger than allowed"));
        }
        Ok(Planes { w, h, depth: f.bit_depth, ssx: f.subsampling_x, ssy: f.subsampling_y, mono: cfg[2] & 0x10 != 0, csp: cfg[2] & 3, cicp: Cicp { primaries: f.primaries, transfer: f.transfer, matrix: f.matrix, full: f.full_range }, planes: f.planes })
    };
    let colour = tracks.iter().find(|t| t.auxl.is_empty()).ok_or(Error::Bad("AVIF: a sequence with no picture track read here"))?;
    let p = decode(colour)?;
    let a = match tracks.iter().find(|t| t.auxl.contains(&colour.id)) {
        Some(t) => decode(t).ok(),
        None => None,
    };
    to_rgba(&p, None, a.as_ref().map(|a| (a, false)))
}

#[cfg(test)]
mod tests;
