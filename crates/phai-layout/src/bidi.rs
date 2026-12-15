//! The Unicode Bidirectional Algorithm (UAX #9), written from the standard: paragraph levels
//! (P2, P3), explicit levels and directions (X1-X10, with isolates), weak types (W1-W7),
//! paired brackets (N0), neutrals (N1, N2), implicit levels (I1, I2) and reordering (L1's
//! line-end reset is the caller's, L2 here). Mirroring (L4) and shaping are the renderer's.
//!
//! Layout gives each character's class from the host's `TextShaper::bidi_class` (the
//! Unicode Character Database's Bidi_Class), so the engine carries no table of its own beyond
//! the small default in `text.rs`. CSS's part (css-writing-modes-4 §2.4) is in `inline.rs`:
//! `unicode-bidi` inserts control classes at the edges of inline boxes ("values other than
//! normal effectively insert the corresponding Unicode bidi control codes into the text
//! stream at the start and end of the inline element"), atomic inlines are U+FFFC (ON).
//!
//! Everything is linear in the paragraph's length, but for the reordering of a line, which
//! walks it once per level present (at most 126).

/// A character's Bidi_Class (UAX #9 Table 4).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[repr(u8)]
pub enum BidiClass {
    /// Left-to-right (strong).
    #[default]
    L,
    /// Right-to-left (strong).
    R,
    /// Arabic letter (strong).
    AL,
    /// European number.
    EN,
    /// European number separator.
    ES,
    /// European number terminator.
    ET,
    /// Arabic number.
    AN,
    /// Common number separator.
    CS,
    /// Nonspacing mark.
    NSM,
    /// Boundary neutral.
    BN,
    /// Paragraph separator.
    B,
    /// Segment separator.
    S,
    /// Whitespace.
    WS,
    /// Other neutral.
    ON,
    LRE,
    LRO,
    RLE,
    RLO,
    PDF,
    LRI,
    RLI,
    FSI,
    PDI,
}

use BidiClass::*;

/// "max_depth ... 125" (UAX #9 BD2).
pub const MAX_DEPTH: u8 = 125;

/// A paired bracket (UAX #9 BD14, BD15): the Bidi_Paired_Bracket_Type and an identity shared
/// by the two brackets of a pair (the opening bracket, canonical equivalents made one).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bracket {
    pub id: u32,
    pub opening: bool,
}

/// Removed by rule X9: "Remove all RLE, LRE, RLO, LRO, PDF, and BN characters."
pub fn removed_by_x9(c: BidiClass) -> bool {
    matches!(c, RLE | LRE | RLO | LRO | PDF | BN)
}

fn is_isolate_initiator(c: BidiClass) -> bool {
    matches!(c, LRI | RLI | FSI)
}

/// The neutral and isolate classes rules N1 and N2 resolve ("NI").
fn is_ni(c: BidiClass) -> bool {
    matches!(c, B | S | WS | ON | LRI | RLI | FSI | PDI)
}

/// For each isolate initiator, the index of its matching PDI (BD9: "the first following PDI
/// ... that is not already matched"), stopping at a paragraph separator.
fn match_isolates(classes: &[BidiClass]) -> Vec<Option<usize>> {
    let mut out = vec![None; classes.len()];
    let mut stack: Vec<usize> = Vec::new();
    for (i, &c) in classes.iter().enumerate() {
        match c {
            LRI | RLI | FSI => stack.push(i),
            PDI => {
                if let Some(o) = stack.pop() {
                    out[o] = Some(i);
                }
            }
            B => stack.clear(),
            _ => {}
        }
    }
    out
}

/// P2 and P3 over `classes[from..to]`: 1 if the first strong character, skipping characters
/// between an isolate initiator and its matching PDI, is R or AL; 0 if it is L; `None` if
/// there is none ("find the first character of type L, AL, or R while skipping over any
/// characters between an isolate initiator and its matching PDI").
pub fn first_strong_level(classes: &[BidiClass], from: usize, to: usize) -> Option<u8> {
    let mut depth = 0u32;
    for &c in &classes[from..to] {
        match c {
            L if depth == 0 => return Some(0),
            R | AL if depth == 0 => return Some(1),
            LRI | RLI | FSI => depth += 1,
            PDI if depth > 0 => depth -= 1,
            B => break,
            _ => {}
        }
    }
    None
}

/// The paragraph embedding level by P2 and P3 ("If a character is found in P2 and it is of
/// type AL or R, then set the paragraph embedding level to one; otherwise, set it to zero").
pub fn paragraph_level(classes: &[BidiClass]) -> u8 {
    first_strong_level(classes, 0, classes.len()).unwrap_or(0)
}

#[derive(Clone, Copy)]
struct Status {
    level: u8,
    /// The directional override status: `Some(L)` or `Some(R)`.
    over: Option<BidiClass>,
    isolate: bool,
}

fn least_odd_above(l: u8) -> u8 {
    if l % 2 == 0 { l + 1 } else { l + 2 }
}

fn least_even_above(l: u8) -> u8 {
    if l % 2 == 0 { l + 2 } else { l + 1 }
}

/// Resolve the embedding level of every character of one paragraph (`classes` with at most a
/// paragraph separator at its end; `brackets[i]` for the paired brackets) at paragraph
/// level `para`, by rules X1 to I2. Characters removed by X9 get the level of the embedding
/// they are in (UAX #9 §5.2, "Retaining BNs and Explicit Formatting Characters"); the caller
/// may place them otherwise, as they take no part in the result.
pub fn resolve_levels(classes: &[BidiClass], brackets: &[Option<Bracket>], para: u8, levels: &mut Vec<u8>) {
    let n = classes.len();
    levels.clear();
    levels.resize(n, para);
    if n == 0 {
        return;
    }
    let mut types: Vec<BidiClass> = classes.to_vec();
    let matching = match_isolates(classes);
    // X1-X8: explicit levels and directions.
    let mut stack: Vec<Status> = Vec::with_capacity(8);
    stack.push(Status { level: para, over: None, isolate: false });
    let mut overflow_isolates = 0u32;
    let mut overflow_embeddings = 0u32;
    let mut valid_isolates = 0u32;
    for i in 0..n {
        let c = classes[i];
        let last = *stack.last().unwrap();
        match c {
            // X2-X5: "Compute the least odd (RLE, RLO) or even (LRE, LRO) embedding level
            // greater than the embedding level of the last entry ... If this new level would
            // be valid, and the overflow isolate count and overflow embedding count are both
            // zero, ... push an entry"; "Otherwise, this is an overflow RLE. If the overflow
            // isolate count is zero, increment the overflow embedding count by one."
            RLE | LRE | RLO | LRO => {
                let lvl = if matches!(c, RLE | RLO) { least_odd_above(last.level) } else { least_even_above(last.level) };
                if lvl <= MAX_DEPTH && overflow_isolates == 0 && overflow_embeddings == 0 {
                    let over = match c {
                        RLO => Some(R),
                        LRO => Some(L),
                        _ => None,
                    };
                    stack.push(Status { level: lvl, over, isolate: false });
                } else if overflow_isolates == 0 {
                    overflow_embeddings += 1;
                }
                levels[i] = stack.last().unwrap().level;
            }
            // X5a-X5c: "Set the RLI's embedding level to the embedding level of the last
            // entry"; "If the directional override status of the last entry is not neutral,
            // reset the current character type"; FSI: "apply rules P2 and P3 to the sequence
            // of characters between the FSI and its matching PDI".
            RLI | LRI | FSI => {
                levels[i] = last.level;
                if let Some(o) = last.over {
                    types[i] = o;
                }
                let rtl = match c {
                    RLI => true,
                    LRI => false,
                    _ => {
                        let end = matching[i].unwrap_or(n);
                        first_strong_level(classes, i + 1, end) == Some(1)
                    }
                };
                let lvl = if rtl { least_odd_above(last.level) } else { least_even_above(last.level) };
                if lvl <= MAX_DEPTH && overflow_isolates == 0 && overflow_embeddings == 0 {
                    valid_isolates += 1;
                    stack.push(Status { level: lvl, over: None, isolate: true });
                } else {
                    overflow_isolates += 1;
                }
            }
            // X6a: "If the overflow isolate count is greater than zero, ... decrement it";
            // "Otherwise, if the valid isolate count is zero, do nothing"; "Otherwise ... reset
            // the overflow embedding count to zero ... pop the last entry from the directional
            // status stack" while it is not an isolate, then once more.
            PDI => {
                if overflow_isolates > 0 {
                    overflow_isolates -= 1;
                } else if valid_isolates > 0 {
                    overflow_embeddings = 0;
                    while stack.len() > 1 && !stack.last().unwrap().isolate {
                        stack.pop();
                    }
                    if stack.len() > 1 {
                        stack.pop();
                    }
                    valid_isolates -= 1;
                }
                let now = *stack.last().unwrap();
                levels[i] = now.level;
                if let Some(o) = now.over {
                    types[i] = o;
                }
            }
            // X7: "If the overflow isolate count is greater than zero, do nothing"; "Otherwise,
            // if the overflow embedding count is greater than zero, decrement it"; "Otherwise,
            // if the directional isolate status of the last entry ... is false, and the
            // directional status stack contains at least two entries, pop the last entry".
            PDF => {
                if overflow_isolates > 0 {
                } else if overflow_embeddings > 0 {
                    overflow_embeddings -= 1;
                } else if !last.isolate && stack.len() >= 2 {
                    stack.pop();
                }
                levels[i] = stack.last().unwrap().level;
            }
            // X8: "All explicit directional embeddings, overrides and isolates are completely
            // terminated at the end of each paragraph"; the separator gets the paragraph level.
            B => levels[i] = para,
            BN => levels[i] = last.level,
            // X6: "Set the current character's embedding level to the embedding level of the
            // last entry"; an override resets its type.
            _ => {
                levels[i] = last.level;
                if let Some(o) = last.over {
                    types[i] = o;
                }
            }
        }
    }
    // X9 and X10: level runs of the characters that remain, joined into isolating run
    // sequences (BD13).
    let kept: Vec<usize> = (0..n).filter(|&i| !removed_by_x9(classes[i])).collect();
    if kept.is_empty() {
        return;
    }
    // Level runs as ranges of `kept`.
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut s = 0;
    for k in 1..=kept.len() {
        if k == kept.len() || levels[kept[k]] != levels[kept[s]] {
            runs.push((s, k));
            s = k;
        }
    }
    // The run that starts with each kept character (for a matching PDI).
    let mut run_starting_at: Vec<u32> = vec![u32::MAX; n];
    for (r, &(a, _)) in runs.iter().enumerate() {
        run_starting_at[kept[a]] = r as u32;
    }
    let mut is_matched_pdi = vec![false; n];
    for m in matching.iter().flatten() {
        is_matched_pdi[*m] = true;
    }
    let mut seq: Vec<usize> = Vec::new();
    let mut work = Work::default();
    for &(a, b) in &runs {
        // "for each level run in the paragraph whose first character is not a PDI, or is a PDI
        // that does not match any isolate initiator": a new sequence.
        if classes[kept[a]] == PDI && is_matched_pdi[kept[a]] {
            continue;
        }
        seq.clear();
        let (mut a, mut b) = (a, b);
        loop {
            seq.extend_from_slice(&kept[a..b]);
            // "While the level run currently last in the sequence ends with an isolate
            // initiator that has a matching PDI, append the level run containing the matching
            // PDI".
            let last = kept[b - 1];
            match (is_isolate_initiator(classes[last]), matching[last]) {
                (true, Some(pdi)) if run_starting_at[pdi] != u32::MAX => {
                    let r = run_starting_at[pdi] as usize;
                    (a, b) = runs[r];
                }
                _ => break,
            }
        }
        resolve_sequence(&seq, classes, &mut types, brackets, levels, para, &kept, &matching, &mut work);
    }
}

#[derive(Default)]
struct Work {
    pos_in_kept: Vec<usize>,
    /// The levels from X1-X8, which sos and eos compare (I1 and I2 change `levels` sequence by
    /// sequence).
    explicit: Vec<u8>,
}

/// W1-W7, N0-N2 and I1-I2 over one isolating run sequence.
#[allow(clippy::too_many_arguments)]
fn resolve_sequence(
    seq: &[usize],
    classes: &[BidiClass],
    types: &mut [BidiClass],
    brackets: &[Option<Bracket>],
    levels: &mut [u8],
    para: u8,
    kept: &[usize],
    matching: &[Option<usize>],
    work: &mut Work,
) {
    if work.explicit.len() != levels.len() {
        work.explicit = levels.to_vec();
    }
    let level = work.explicit[seq[0]];
    // sos and eos (X10): "compare the level of the first character in the sequence with the
    // level of the character preceding it in the paragraph (not counting characters removed by
    // X9), and if there is none, with the paragraph embedding level"; for eos the character
    // following, "and if there is none or the last character of the sequence is an isolate
    // initiator (lacking a matching PDI), with the paragraph embedding level". "If the higher
    // level is odd, the sos or eos is R; otherwise, it is L."
    if work.pos_in_kept.len() != classes.len() {
        work.pos_in_kept = vec![usize::MAX; classes.len()];
        for (p, &k) in kept.iter().enumerate() {
            work.pos_in_kept[k] = p;
        }
    }
    let first = seq[0];
    let last = *seq.last().unwrap();
    let pf = work.pos_in_kept[first];
    let before = if pf == 0 { para } else { work.explicit[kept[pf - 1]] };
    let pl = work.pos_in_kept[last];
    let after = if pl + 1 >= kept.len() || (is_isolate_initiator(classes[last]) && matching[last].is_none()) {
        para
    } else {
        work.explicit[kept[pl + 1]]
    };
    let dir = |l: u8| if l % 2 == 1 { R } else { L };
    let sos = dir(level.max(before));
    let eos = dir(level.max(after));
    let len = seq.len();
    let t = |types: &[BidiClass], j: usize| types[seq[j]];

    // W1: "Examine each nonspacing mark (NSM) in the isolating run sequence, and change the
    // type of the NSM to Other Neutral if the previous character is an isolate initiator or
    // PDI, and to the type of the previous character otherwise. If the NSM is at the start of
    // the isolating run sequence, it will get the type of sos."
    for j in 0..len {
        if t(types, j) == NSM {
            types[seq[j]] = if j == 0 {
                sos
            } else {
                let p = t(types, j - 1);
                if is_isolate_initiator(p) || p == PDI { ON } else { p }
            };
        }
    }
    // W2: "Search backward from each instance of a European number until the first strong type
    // (R, L, AL, or sos) is found. If an AL is found, change the type of the European number
    // to Arabic number." W3: "Change all ALs to R."
    let mut strong = sos;
    for j in 0..len {
        match t(types, j) {
            c @ (L | R | AL) => strong = c,
            EN if strong == AL => types[seq[j]] = AN,
            _ => {}
        }
    }
    for j in 0..len {
        if t(types, j) == AL {
            types[seq[j]] = R;
        }
    }
    // W4: "A single European separator between two European numbers changes to a European
    // number. A single common separator between two numbers of the same type changes to that
    // type."
    for j in 1..len.saturating_sub(1) {
        let (p, c, nx) = (t(types, j - 1), t(types, j), t(types, j + 1));
        if c == ES && p == EN && nx == EN {
            types[seq[j]] = EN;
        } else if c == CS && p == nx && (p == EN || p == AN) {
            types[seq[j]] = p;
        }
    }
    // W5: "A sequence of European terminators adjacent to European numbers changes to all
    // European numbers."
    let mut j = 0;
    while j < len {
        if t(types, j) == ET {
            let s = j;
            while j < len && t(types, j) == ET {
                j += 1;
            }
            let adjacent = (s > 0 && t(types, s - 1) == EN) || (j < len && t(types, j) == EN);
            if adjacent {
                for k in s..j {
                    types[seq[k]] = EN;
                }
            }
        } else {
            j += 1;
        }
    }
    // W6: "Otherwise, separators and terminators change to Other Neutral."
    for j in 0..len {
        if matches!(t(types, j), ES | ET | CS) {
            types[seq[j]] = ON;
        }
    }
    // W7: "Search backward from each instance of a European number until the first strong type
    // (R, L, or sos) is found. If an L is found, then change the type of the European number
    // to L."
    let mut strong = sos;
    for j in 0..len {
        match t(types, j) {
            c @ (L | R) => strong = c,
            EN if strong == L => types[seq[j]] = L,
            _ => {}
        }
    }
    // N0: paired brackets.
    let e = dir(level);
    resolve_brackets(seq, classes, types, brackets, sos, e);
    // N1 and N2: "A sequence of NIs takes the direction of the surrounding strong text if the
    // text on both sides has the same direction. European and Arabic numbers act as if they
    // were R"; "Any remaining NIs take the embedding direction."
    let strong_of = |c: BidiClass| match c {
        L => Some(L),
        R | EN | AN => Some(R),
        _ => None,
    };
    let mut j = 0;
    while j < len {
        if is_ni(t(types, j)) {
            let s = j;
            while j < len && is_ni(t(types, j)) {
                j += 1;
            }
            let prev = if s == 0 { sos } else { strong_of(t(types, s - 1)).unwrap_or(e) };
            let next = if j >= len { eos } else { strong_of(t(types, j)).unwrap_or(e) };
            let to = if prev == next { prev } else { e };
            for k in s..j {
                types[seq[k]] = to;
            }
        } else {
            j += 1;
        }
    }
    // I1: "For all characters with an even (left-to-right) embedding level, those of type R
    // go up one level and those of type AN or EN go up two levels." I2: "For all characters
    // with an odd (right-to-left) embedding level, those of type L, EN or AN go up one level."
    for &i in seq {
        let l = levels[i];
        let ty = types[i];
        levels[i] = if l % 2 == 0 {
            match ty {
                R => l + 1,
                AN | EN => l + 2,
                _ => l,
            }
        } else {
            match ty {
                L | EN | AN => l + 1,
                _ => l,
            }
        };
    }
}

/// N0 (BD16 and the rule's steps a-d).
fn resolve_brackets(seq: &[usize], classes: &[BidiClass], types: &mut [BidiClass], brackets: &[Option<Bracket>], sos: BidiClass, e: BidiClass) {
    if brackets.is_empty() {
        return;
    }
    // BD16: "a stack with room for 63 elements"; "If an opening paired bracket is found and
    // there is no room in the stack, stop processing BD16 for the remainder of the isolating
    // run sequence"; a closing bracket matches the nearest opening one of its pair below it
    // on the stack, which is popped with all above it; "the current bidirectional character
    // type of [the brackets] is ON" (N0: "whose current bidirectional character type is ON").
    let mut stack: Vec<(u32, usize)> = Vec::with_capacity(63);
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (j, &i) in seq.iter().enumerate() {
        let Some(b) = brackets.get(i).copied().flatten() else { continue };
        if types[i] != ON {
            continue;
        }
        if b.opening {
            if stack.len() == 63 {
                break;
            }
            stack.push((b.id, j));
        } else if let Some(p) = stack.iter().rposition(|&(id, _)| id == b.id) {
            pairs.push((stack[p].1, j));
            stack.truncate(p);
        }
    }
    if pairs.is_empty() {
        return;
    }
    // "in the logical order of the opening paired brackets".
    pairs.sort_unstable();
    let strong = |c: BidiClass| match c {
        L => Some(L),
        R | EN | AN => Some(R),
        _ => None,
    };
    for &(o, c) in &pairs {
        // b: "If any strong type (either L or R) matching the embedding direction is found,
        // set the type for both brackets in the pair to match the embedding direction."
        // c: "Otherwise, if there is a strong type it must be opposite the embedding
        // direction. Therefore, test for an established context with a preceding strong type
        // by checking backwards before the opening paired bracket until the first strong type
        // (L, R, or sos) is found. 1. If the preceding strong type is also opposite the
        // embedding direction, context is established, so set the type for both brackets to
        // that direction. 2. Otherwise set the type for both brackets to the embedding
        // direction." d: "Otherwise, there are no strong types within the bracket pair.
        // Therefore, do not set the type for that bracket pair."
        let mut found_e = false;
        let mut found_opp = false;
        for &i in &seq[o + 1..c] {
            match strong(types[i]) {
                Some(d) if d == e => {
                    found_e = true;
                    break;
                }
                Some(_) => found_opp = true,
                None => {}
            }
        }
        let to = if found_e {
            Some(e)
        } else if found_opp {
            let mut ctx = sos;
            for &i in seq[..o].iter().rev() {
                if let Some(d) = strong(types[i]) {
                    ctx = d;
                    break;
                }
            }
            Some(ctx)
        } else {
            None
        };
        if let Some(d) = to {
            for j in [o, c] {
                types[seq[j]] = d;
                // "Any number of characters that had original bidirectional character type
                // NSM prior to the application of W1 that immediately follow a paired bracket
                // which changed to L or R under N0 should change to match the type of their
                // paired bracket."
                for &k in &seq[j + 1..] {
                    if classes[k] != NSM {
                        break;
                    }
                    types[k] = d;
                }
            }
        }
    }
}

/// L1 for one line: reset to the paragraph level `para` "Segment separators", "Paragraph
/// separators", "Any sequence of whitespace characters and/or isolate formatting characters
/// preceding a segment separator or paragraph separator, and any sequence of whitespace
/// characters and/or isolate formatting characters at the end of the line" (characters
/// removed by X9 in such a sequence are part of it). `classes` are the original classes.
pub fn reset_line_end(classes: &[BidiClass], levels: &mut [u8], para: u8) {
    let ws = |c: BidiClass| matches!(c, WS | LRI | RLI | FSI | PDI) || removed_by_x9(c);
    let mut trailing = true;
    for i in (0..classes.len()).rev() {
        let c = classes[i];
        if matches!(c, S | B) {
            levels[i] = para;
            trailing = true;
        } else if trailing && ws(c) {
            levels[i] = para;
        } else {
            trailing = false;
        }
    }
}

/// L2: "From the highest level found in the text to the lowest odd level on each line ...
/// reverse any contiguous sequence of characters that are at that level or higher." Writes
/// the visual order, left to right, as indices into `levels`.
pub fn reorder(levels: &[u8], out: &mut Vec<usize>) {
    out.clear();
    out.extend(0..levels.len());
    let Some(&max) = levels.iter().max() else { return };
    let min_odd = levels.iter().map(|&l| if l % 2 == 1 { l } else { l + 1 }).min().unwrap_or(1);
    let mut lvl = max;
    while lvl >= min_odd && lvl > 0 {
        let mut i = 0;
        while i < levels.len() {
            if levels[out[i]] >= lvl {
                let s = i;
                while i < levels.len() && levels[out[i]] >= lvl {
                    i += 1;
                }
                out[s..i].reverse();
            } else {
                i += 1;
            }
        }
        lvl -= 1;
    }
}
