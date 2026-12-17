//! Intl.Segmenter (ECMA-402 18): graphemes, words and sentences (`crate::intl::segment`, UAX
//! #29 with Thai words split inside runs of Thai letters), Segments objects with containing()
//! and their iterators. A Segments object finds its boundaries once, on first use, and every
//! later containing() or next() is a binary search: no work grows with the square of the text.

use std::cell::OnceCell;

use super::*;
use crate::intl::segment::{self, Granularity};

pub struct SegmenterData {
    pub locale: String,
    pub granularity: Granularity,
}

pub struct SegmentsData {
    pub granularity: Granularity,
    pub units: Vec<u16>,
    pub breaks: OnceCell<Vec<usize>>,
}

impl SegmentsData {
    fn breaks(&self) -> &[usize] {
        self.breaks.get_or_init(|| segment::breaks(&self.units, self.granularity))
    }

    /// The segment containing code unit `n` (n < length): (start, end).
    fn around(&self, n: usize) -> (usize, usize) {
        let b = self.breaks();
        let i = match b.binary_search(&n) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        (b[i], b.get(i + 1).copied().unwrap_or(self.units.len()))
    }
}

pub struct SegmentIterData {
    pub granularity: Granularity,
    pub position: usize,
}

fn name_of(g: Granularity) -> &'static str {
    match g {
        Granularity::Grapheme => "grapheme",
        Granularity::Word => "word",
        Granularity::Sentence => "sentence",
    }
}

fn ctor(agent: &mut Agent, _: Value, args: &[Value], nt: Option<ObjRef>) -> JsResult<Value> {
    let Some(nt) = nt else { return Err(agent.type_error("Constructor Intl.Segmenter requires 'new'")) };
    let proto = crate::builtins::array::proto_from_ctor(agent, Some(nt), agent.intrinsics.intl_protos[5])?;
    let requested = canonicalize_locale_list(agent, arg(args, 0))?;
    let o = get_options_object(agent, arg(args, 1))?;
    locale_matcher(agent, o)?;
    let none = std::collections::HashMap::new();
    let r = resolve_locale(agent, super::number::plural_available(), &requested, &[], &|_, _| vec![None], &none);
    let g = get_string_option(agent, o, "granularity", &["grapheme", "word", "sentence"], Some("grapheme"))?.unwrap_or_default();
    let granularity = match g.as_str() {
        "word" => Granularity::Word,
        "sentence" => Granularity::Sentence,
        _ => Granularity::Grapheme,
    };
    let data = SegmenterData { locale: r.locale, granularity };
    Ok(Value::Object(new_intl(agent, proto, IntlData::Segmenter(Box::new(data)))))
}

fn segmenter_of(agent: &Agent, v: Value) -> Option<&SegmenterData> {
    intl_of(agent, v, |d| if let IntlData::Segmenter(s) = d { Some(&**s) } else { None })
}

fn this_segmenter(agent: &mut Agent, this: Value, method: &str) -> JsResult<ObjRef> {
    match this {
        Value::Object(o) if segmenter_of(agent, this).is_some() => Ok(o),
        _ => Err(agent.type_error(&format!("Intl.Segmenter.prototype.{method} called on an incompatible receiver"))),
    }
}

fn resolved_options(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_segmenter(agent, this, "resolvedOptions")?;
    let Some(d) = segmenter_of(agent, Value::Object(s)) else { unreachable!() };
    let (locale, g) = (d.locale.clone(), d.granularity);
    let o = agent.new_plain_object();
    put_str(agent, o, "locale", &locale);
    put_str(agent, o, "granularity", name_of(g));
    Ok(Value::Object(o))
}

/// Intl.Segmenter.prototype.segment (18.3.4): a Segments object over ToString(string).
fn segment_m(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let s = this_segmenter(agent, this, "segment")?;
    let g = segmenter_of(agent, Value::Object(s)).map(|d| d.granularity).unwrap_or(Granularity::Grapheme);
    let st = agent.to_string(arg(args, 0))?;
    let units = agent.heap.units_of(st).to_vec();
    let proto = agent.intrinsics.intl_protos[6];
    let seg = new_intl(agent, proto, IntlData::Segments(Box::new(SegmentsData { granularity: g, units, breaks: OnceCell::new() })));
    if let Some(o) = intl_obj_mut(agent, seg) {
        // [[SegmentsSegmenter]] and [[SegmentsString]].
        o.refs.push(Value::Object(s));
        o.refs.push(Value::String(st));
    }
    Ok(Value::Object(seg))
}

fn segments_of(agent: &Agent, v: Value) -> Option<&SegmentsData> {
    intl_of(agent, v, |d| if let IntlData::Segments(s) = d { Some(&**s) } else { None })
}

/// CreateSegmentDataObject (18.7.1).
fn segment_data(agent: &mut Agent, seg: ObjRef, start: usize, end: usize) -> Value {
    let Some(d) = segments_of(agent, Value::Object(seg)) else { return Value::Undefined };
    let piece: Vec<u16> = d.units[start..end].to_vec();
    let g = d.granularity;
    let input = match intl_obj_mut(agent, seg).and_then(|o| o.refs.get(1).copied()) {
        Some(v) => v,
        None => Value::Undefined,
    };
    let word_like = g == Granularity::Word && segment::is_word_like(&piece);
    let o = agent.new_plain_object();
    let sv = Value::String(agent.heap.alloc_units(&piece));
    put(agent, o, "segment", sv);
    put(agent, o, "index", Value::Number(start as f64));
    put(agent, o, "input", input);
    if g == Granularity::Word {
        put(agent, o, "isWordLike", Value::Bool(word_like));
    }
    Value::Object(o)
}

/// %SegmentsPrototype%.containing (18.5.2.1).
fn containing(agent: &mut Agent, this: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::Object(seg) = this else { return Err(agent.type_error("containing called on an incompatible receiver")) };
    if segments_of(agent, this).is_none() {
        return Err(agent.type_error("containing called on an incompatible receiver"));
    }
    let n = agent.to_integer_or_infinity(arg(args, 0))?;
    let len = segments_of(agent, this).map(|d| d.units.len()).unwrap_or(0);
    if n < 0.0 || n >= len as f64 {
        return Ok(Value::Undefined);
    }
    let (a, b) = segments_of(agent, this).map(|d| d.around(n as usize)).unwrap_or((0, 0));
    Ok(segment_data(agent, seg, a, b))
}

/// %SegmentsPrototype%[@@iterator] (18.5.2.2).
fn segments_iterator(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let Value::Object(seg) = this else { return Err(agent.type_error("not a Segments object")) };
    let Some(g) = segments_of(agent, this).map(|d| d.granularity) else {
        return Err(agent.type_error("not a Segments object"));
    };
    let proto = agent.intrinsics.intl_protos[7];
    let it = new_intl(agent, proto, IntlData::SegmentIterator(Box::new(SegmentIterData { granularity: g, position: 0 })));
    if let Some(o) = intl_obj_mut(agent, it) {
        o.refs.push(Value::Object(seg));
    }
    Ok(Value::Object(it))
}

/// %SegmentIteratorPrototype%.next (18.6.2.1).
fn iterator_next(agent: &mut Agent, this: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let ok = intl_of(agent, this, |d| if let IntlData::SegmentIterator(s) = d { Some(&**s) } else { None }).map(|d| d.position);
    let (Value::Object(it), Some(pos)) = (this, ok) else {
        return Err(agent.type_error("next called on an incompatible receiver"));
    };
    let seg = match intl_obj_mut(agent, it).and_then(|o| o.refs.first().copied()) {
        Some(Value::Object(s)) => s,
        _ => return Err(agent.type_error("next called on an incompatible receiver")),
    };
    let len = segments_of(agent, Value::Object(seg)).map(|d| d.units.len()).unwrap_or(0);
    if pos >= len {
        return Ok(agent.iter_result(Value::Undefined, true));
    }
    let (_, end) = segments_of(agent, Value::Object(seg)).map(|d| d.around(pos)).unwrap_or((pos, len));
    if let Some(o) = intl_obj_mut(agent, it) {
        if let IntlData::SegmentIterator(d) = &mut o.data {
            d.position = end;
        }
    }
    let v = segment_data(agent, seg, pos, end);
    Ok(agent.iter_result(v, false))
}

fn supported_locales_of(agent: &mut Agent, _: Value, args: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    let req = canonicalize_locale_list(agent, arg(args, 0))?;
    supported_locales(agent, super::number::plural_available(), &req, arg(args, 1))
}

pub(crate) fn install(agent: &mut Agent, intl: ObjRef) {
    let (c, p) = class(
        agent,
        intl,
        "Segmenter",
        ctor,
        0,
        &[("supportedLocalesOf", supported_locales_of, 1)],
        &[("resolvedOptions", resolved_options, 0), ("segment", segment_m, 1)],
        None,
    );
    agent.intrinsics.intl_protos[5] = p;
    agent.intrinsics.intl_ctors[5] = Some(c);
    // %IntlSegmentsPrototype%.
    let op = agent.intrinsics.object_prototype;
    let sp = agent.new_object(Some(op));
    agent.define_builtin(sp, "containing", containing, 1);
    let it_key = PropertyKey::Symbol(agent.symbols.iterator);
    let f = agent.new_native_function(segments_iterator, "[Symbol.iterator]", 0, false);
    agent.heap.own_put(sp, it_key, Attrs::data(true, false, true), PropValue::Data(Value::Object(f)));
    agent.intrinsics.intl_protos[6] = sp;
    // %IntlSegmentIteratorPrototype%.
    let ip = agent.intrinsics.iterator_prototype;
    let itp = agent.new_object(Some(ip));
    agent.define_builtin(itp, "next", iterator_next, 0);
    tag(agent, itp, "Segmenter String Iterator");
    agent.intrinsics.intl_protos[7] = itp;
}
