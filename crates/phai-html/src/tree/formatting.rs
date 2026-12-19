//! The list of active formatting elements (13.2.4.3) and the adoption agency algorithm (13.2.6.4.7).

use std::sync::Arc;

use super::kinds::Kinds;
use super::ordered::NONE;
use super::{Created, Element, TreeBuilder};
use crate::names::{Attribute, Name, Namespace, KNOWN_COUNT};
use crate::sink::{Place, TreeSink};
use crate::tokenizer::Tag;

/// What the Noah's Ark clause compares, and what a formatting element is made again from.
#[derive(Debug, PartialEq, Eq, Hash)]
pub(super) struct FormatKey {
    name: Name,
    /// By name: their order does not count.
    sorted: Vec<(Name, String)>,
    /// The order they were written in, as places in `sorted`.
    order: Order,
    duplicates: Duplicates,
}

/// Not part of what is compared.
#[derive(Debug)]
struct Order(Vec<u32>);

#[derive(Debug)]
struct Duplicates(bool);

macro_rules! never_compared {
    ($($type:ident)*) => {$(
        impl PartialEq for $type {
            fn eq(&self, _: &Self) -> bool {
                true
            }
        }
        impl Eq for $type {}
        impl std::hash::Hash for $type {
            fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
        }
    )*};
}
never_compared!(Order Duplicates);

impl FormatKey {
    fn new(tag: &Tag) -> FormatKey {
        let mut places: Vec<u32> = (0..tag.attributes.len() as u32).collect();
        places.sort_by(|a, b| {
            tag.attributes[*a as usize].name.as_str().cmp(tag.attributes[*b as usize].name.as_str())
        });
        let sorted = places
            .iter()
            .map(|i| {
                let a = &tag.attributes[*i as usize];
                (a.name.clone(), a.value.clone())
            })
            .collect();
        let mut order = vec![0; places.len()];
        for (sorted_at, written_at) in places.iter().enumerate() {
            order[*written_at as usize] = sorted_at as u32;
        }
        FormatKey {
            name: tag.name.clone(),
            sorted,
            order: Order(order),
            duplicates: Duplicates(tag.had_duplicate_attributes),
        }
    }

    fn created(&self) -> Created {
        let attribute = |i: &u32| {
            let (name, value) = &self.sorted[*i as usize];
            Attribute::new(name.clone(), value.clone())
        };
        Created { attributes: self.order.0.iter().map(attribute).collect(), duplicates: self.duplicates.0 }
    }
}

// Chains of the list: the first by name (markers have their own), the second by the whole tag.
const MARKER: u32 = KNOWN_COUNT as u32;
pub(super) const SLOTS: usize = KNOWN_COUNT + 1;

/// Elements the parser may make again without being asked (see `reconstruct`): this many, and more for each tag.
const REMADE: u64 = 100_000;
const REMADE_PER_TAG: u64 = 64;
/// Beyond that, so many of the last formatting elements go on.
const REMADE_AT_MOST: usize = 16;

impl<S: TreeSink> TreeBuilder<S> {
    pub(super) fn insert_marker(&mut self) {
        self.active.push(NONE, [MARKER, NONE]);
    }

    /// "Clear the list of active formatting elements up to the last marker".
    pub(super) fn clear_to_marker(&mut self) {
        while let Some(entry) = self.active.last() {
            let marker = self.active.value(entry) == NONE;
            self.remove_active(entry);
            if marker {
                break;
            }
        }
    }

    fn remove_active(&mut self, entry: u32) {
        let (index, slot) = (self.active.value(entry), self.active.slot(entry, 1));
        self.active.remove(entry);
        if index == NONE {
            return;
        }
        let element = &mut self.elements[index as usize];
        element.active = NONE;
        if self.active.last_of(slot).is_none() {
            if let Some(key) = &element.format {
                self.format_slots.remove(key);
            }
            self.free_format_slots.push(slot);
        }
        self.forget_if_unused(index);
    }

    fn format_slot(&mut self, key: &Arc<FormatKey>) -> u32 {
        if let Some(slot) = self.format_slots.get(key) {
            return *slot;
        }
        let slot = self.free_format_slots.pop().unwrap_or_else(|| self.active.add_slot());
        self.format_slots.insert(key.clone(), slot);
        slot
    }

    fn format_name_slot(name: &Name) -> u32 {
        // All formatting names are known ones.
        name.known().map_or(NONE, u32::from)
    }

    /// Inserts a formatting element, and puts it on the list.
    pub(super) fn insert_formatting(&mut self, tag: Tag) {
        let key = Arc::new(FormatKey::new(&tag));
        let index = self.insert_html(tag);
        let slot = self.format_slot(&key);
        // Noah's Ark: three of a family. Within the last marker there are never more, so three steps back tell.
        let marker = self.active.last_label(MARKER);
        let mut third = self.active.last_of(slot);
        for _ in 0..2 {
            third = third.and_then(|entry| self.active.previous_in(entry, 1));
        }
        self.elements[index as usize].format = Some(key.clone());
        self.elements[index as usize].active = self.active.push(index, [Self::format_name_slot(&key.name), slot]);
        if let Some(third) = third.filter(|entry| self.active.label(*entry) > marker) {
            self.remove_active(third);
        }
    }

    /// The last formatting element of this name after the last marker: its entry in the list.
    pub(super) fn active_element(&self, name: &Name) -> Option<u32> {
        let entry = self.active.last_of(Self::format_name_slot(name))?;
        (self.active.label(entry) > self.active.last_label(MARKER)).then_some(entry)
    }

    /// Makes an element again from a formatting element's tag, not yet in either list.
    fn remake(&mut self, key: &Arc<FormatKey>, place: &Place<S::Node>) -> u32 {
        let node = self.create(&key.name, Namespace::Html, key.created(), place);
        self.new_element(Element {
            node,
            name: key.name.clone(),
            namespace: Namespace::Html,
            kinds: Kinds::HTML,
            contents: None,
            flat_parent: None,
            open: NONE,
            active: NONE,
            format: Some(key.clone()),
        })
    }

    /// Entry `entry` of the list is now element `index`.
    fn replace_active(&mut self, entry: u32, index: u32) {
        let old = self.active.value(entry);
        self.active.set_value(entry, index);
        self.elements[index as usize].active = entry;
        self.elements[old as usize].active = NONE;
        self.forget_if_unused(old);
    }

    /// "Reconstruct the active formatting elements".
    ///
    /// The standard opens every one of them again in each new paragraph or cell, so 10,000 unclosed `<font>` with
    /// 10,000 `<p>` would be 100 million elements from a page of 200 KB. Past an allowance no real page comes near
    /// (`REMADE` and more for every tag of the page), only the last `REMADE_AT_MOST` are opened again and the ones
    /// before them are given up. It counts tags, not time or pieces, so a page always gives the same tree.
    pub(super) fn reconstruct(&mut self) {
        let closed = |entry: u32| {
            let index = self.active.value(entry);
            index != NONE && self.elements[index as usize].open == NONE
        };
        let Some(mut entry) = self.active.last().filter(|entry| closed(*entry)) else { return };
        let mut count = 1;
        while let Some(previous) = self.active.previous(entry).filter(|entry| closed(*entry)) {
            entry = previous;
            count += 1;
        }
        if count > REMADE_AT_MOST && self.remade + count as u64 > REMADE + REMADE_PER_TAG * self.tags {
            for _ in REMADE_AT_MOST..count {
                let next = self.active.next(entry);
                self.remove_active(entry);
                match next {
                    Some(next) => entry = next,
                    None => return,
                }
            }
            count = REMADE_AT_MOST;
        }
        self.remade += count as u64;
        loop {
            let index = self.active.value(entry);
            let Some(key) = self.elements[index as usize].format.clone() else { return };
            let new = self.insert_element(&key.name, Namespace::Html, key.created());
            self.elements[new as usize].format = Some(key);
            self.replace_active(entry, new);
            match self.active.next(entry) {
                Some(next) => entry = next,
                None => return,
            }
        }
    }

    /// `<a>` while another is open: that one goes from both lists.
    pub(super) fn give_up_active(&mut self, name: &Name, entry: u32) {
        // The adoption agency may take it away itself, and its entry's number be used again: remember the element.
        let index = self.active.value(entry);
        let node = self.elements[index as usize].node.clone();
        self.adoption_agency(name);
        if self.elements[index as usize].node != node {
            return;
        }
        let Element { active, open, .. } = self.elements[index as usize];
        if open != NONE {
            self.remove_open(open);
        }
        if active != NONE {
            self.remove_active(active);
        }
    }

    /// The adoption agency algorithm, for a tag of this name.
    pub(super) fn adoption_agency(&mut self, subject: &Name) {
        if self.current_is(subject) && self.current().is_some_and(|e| e.active == NONE) {
            return self.pop();
        }
        for _ in 0..8 {
            let Some(formatting_entry) = self.active_element(subject) else {
                return self.any_other_end_tag(subject);
            };
            let formatting_index = self.active.value(formatting_entry);
            let formatting = &self.elements[formatting_index as usize];
            let (open, node_key) = (formatting.open, formatting.format.clone());
            if open == NONE {
                self.error("end tag for a formatting element that is closed");
                return self.remove_active(formatting_entry);
            }
            if self.open.label(open) < self.open.last_label(super::SCOPE) {
                return self.error("end tag for a formatting element out of scope");
            }
            if self.open.last() != Some(open) {
                self.error("formatting elements closed in the wrong order");
            }
            let mut furthest = self.open.next(open);
            while let Some(entry) = furthest.filter(|entry| !self.element(*entry).kinds.any(Kinds::SPECIAL)) {
                furthest = self.open.next(entry);
            }
            let Some(furthest) = furthest else {
                self.pop_from(self.open.label(open));
                return self.remove_active(formatting_entry);
            };
            let (Some(common), Some(formatting_key)) = (self.open.previous(open), node_key) else { return };

            // The new element goes into the list in the place of the formatting element, or after this one.
            let mut bookmark = formatting_entry;
            let mut last = self.element(furthest).node.clone();
            let mut above = self.open.previous(furthest);
            let mut inner = 0;
            while let Some(entry) = above.filter(|entry| *entry != open) {
                inner += 1;
                above = self.open.previous(entry);
                let index = self.open.value(entry);
                let active = self.elements[index as usize].active;
                if inner > 3 && active != NONE {
                    self.remove_active(active);
                }
                let key = self.elements[index as usize].format.clone().filter(|_| inner <= 3 && active != NONE);
                let Some(key) = key else {
                    self.remove_open(entry);
                    continue;
                };
                let place = Place::Inside(self.contents(common));
                let new = self.remake(&key, &place);
                self.sink.popped(&self.elements[index as usize].node);
                // The same name and kinds: only the element changes.
                self.open.set_value(entry, new);
                self.elements[new as usize].open = entry;
                self.elements[index as usize].open = NONE;
                self.replace_active(active, new);
                if bookmark == formatting_entry {
                    bookmark = active;
                }
                let node = self.elements[new as usize].node.clone();
                self.sink.insert(&Place::Inside(node.clone()), &last);
                last = node;
            }
            let place = self.place_in(Some(common));
            self.sink.insert(&place, &last);

            let block = self.element(furthest).node.clone();
            let place = Place::Inside(block.clone());
            let new = self.remake(&formatting_key, &place);
            let node = self.elements[new as usize].node.clone();
            self.sink.move_children(&block, &node);
            self.sink.insert(&place, &node);
            let slots = [Self::format_name_slot(subject), self.active.slot(formatting_entry, 1)];
            self.elements[new as usize].active = self.active.insert(Some(bookmark), new, slots);
            self.remove_active(formatting_entry);
            self.remove_open(open);
            self.push_after(Some(furthest), new);
        }
    }

    /// "Any other end tag" of "in body".
    pub(super) fn any_other_end_tag(&mut self, name: &Name) {
        let label = self.last(name);
        if label == 0 || self.open.last_label(super::SPECIAL) > label {
            return self.error("end tag for an element that is not open");
        }
        self.generate_implied(Some(name));
        if self.open.last().is_some_and(|entry| self.open.label(entry) != label) {
            self.error("end tag with other elements open");
        }
        self.pop_from(label);
    }
}
