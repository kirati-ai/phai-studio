//! An ordered list that answers "which came last?" without walking it.
//!
//! The standard walks the stack of open elements again and again ("has a p element in button scope", "the last
//! table in the stack"). Over a page with 100,000 elements open that is quadratic. Here every entry has a label
//! that grows along the list, and lies in a few chains (all entries of one name, all special ones, ...), each with
//! its last entry known. So "is the last p after the last scope boundary?" compares two numbers, and an entry in
//! the middle is taken out or put in without moving the others.

pub(super) const NONE: u32 = u32::MAX;

/// Labels of neighbours are this far apart when entries are added at the end.
const GAP: u64 = 1 << 32;

#[derive(Clone, Copy, Debug)]
struct Link {
    /// Which chain, or `NONE`.
    slot: u32,
    previous: u32,
    next: u32,
}

#[derive(Clone, Debug)]
struct Entry<const CHAINS: usize> {
    value: u32,
    previous: u32,
    next: u32,
    label: u64,
    links: [Link; CHAINS],
}

#[derive(Debug)]
pub(super) struct Ordered<const CHAINS: usize> {
    entries: Vec<Entry<CHAINS>>,
    free: Vec<u32>,
    first: u32,
    last: u32,
    len: usize,
    /// The last entry of each chain.
    tails: Vec<u32>,
}

fn some(id: u32) -> Option<u32> {
    (id != NONE).then_some(id)
}

impl<const CHAINS: usize> Ordered<CHAINS> {
    pub fn new(slots: usize) -> Self {
        Ordered { entries: Vec::new(), free: Vec::new(), first: NONE, last: NONE, len: 0, tails: vec![NONE; slots] }
    }

    /// One more chain.
    pub fn add_slot(&mut self) -> u32 {
        self.tails.push(NONE);
        self.tails.len() as u32 - 1
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn first(&self) -> Option<u32> {
        some(self.first)
    }

    pub fn last(&self) -> Option<u32> {
        some(self.last)
    }

    pub fn previous(&self, id: u32) -> Option<u32> {
        some(self.entries[id as usize].previous)
    }

    pub fn next(&self, id: u32) -> Option<u32> {
        some(self.entries[id as usize].next)
    }

    pub fn value(&self, id: u32) -> u32 {
        self.entries[id as usize].value
    }

    pub fn set_value(&mut self, id: u32, value: u32) {
        self.entries[id as usize].value = value;
    }

    /// Grows along the list, and is never 0.
    pub fn label(&self, id: u32) -> u64 {
        self.entries[id as usize].label
    }

    /// The slot an entry was put in with, in one of its chains.
    pub fn slot(&self, id: u32, chain: usize) -> u32 {
        self.entries[id as usize].links[chain].slot
    }

    /// The entry before this one in one of its chains.
    pub fn previous_in(&self, id: u32, chain: usize) -> Option<u32> {
        some(self.entries[id as usize].links[chain].previous)
    }

    /// The last entry of a chain.
    pub fn last_of(&self, slot: u32) -> Option<u32> {
        some(self.tails[slot as usize])
    }

    /// The label of the last entry of a chain, 0 if it is empty.
    pub fn last_label(&self, slot: u32) -> u64 {
        self.last_of(slot).map_or(0, |id| self.label(id))
    }

    pub fn push(&mut self, value: u32, slots: [u32; CHAINS]) -> u32 {
        self.insert(some(self.last), value, slots)
    }

    /// Puts an entry right after `after`, or first of all.
    pub fn insert(&mut self, after: Option<u32>, value: u32, slots: [u32; CHAINS]) -> u32 {
        let next = match after {
            Some(after) => self.entries[after as usize].next,
            None => self.first,
        };
        let label = self.label_between(after, next);
        let entry = Entry {
            value,
            previous: after.unwrap_or(NONE),
            next,
            label,
            links: slots.map(|slot| Link { slot, previous: NONE, next: NONE }),
        };
        let id = match self.free.pop() {
            Some(id) => {
                self.entries[id as usize] = entry;
                id
            }
            None => {
                self.entries.push(entry);
                self.entries.len() as u32 - 1
            }
        };
        match after {
            Some(after) => self.entries[after as usize].next = id,
            None => self.first = id,
        }
        match some(next) {
            Some(next) => self.entries[next as usize].previous = id,
            None => self.last = id,
        }
        self.len += 1;
        for chain in 0..CHAINS {
            self.link(id, chain, label);
        }
        id
    }

    /// Puts an entry into one of its chains, in the list's order. Nearly always that is the chain's end.
    fn link(&mut self, id: u32, chain: usize, label: u64) {
        let slot = self.entries[id as usize].links[chain].slot;
        if slot == NONE {
            return;
        }
        let mut next = NONE;
        let mut previous = self.tails[slot as usize];
        // In the middle of a long chain, the neighbour is often in it too.
        let neighbour = self.entries[id as usize].previous;
        if neighbour != NONE && self.entries[neighbour as usize].links[chain].slot == slot {
            previous = neighbour;
            next = self.entries[neighbour as usize].links[chain].next;
        }
        while previous != NONE && self.entries[previous as usize].label > label {
            next = previous;
            previous = self.entries[previous as usize].links[chain].previous;
        }
        self.entries[id as usize].links[chain] = Link { slot, previous, next };
        if let Some(previous) = some(previous) {
            self.entries[previous as usize].links[chain].next = id;
        }
        match some(next) {
            Some(next) => self.entries[next as usize].links[chain].previous = id,
            None => self.tails[slot as usize] = id,
        }
    }

    fn label_between(&mut self, after: Option<u32>, next: u32) -> u64 {
        let before = after.map_or(0, |id| self.label(id));
        let Some(next) = some(next) else { return before + GAP };
        if self.label(next) - before < 2 {
            // No room: the crowd after this place is spread, up to where there is room again.
            let (mut at, mut label) = (next, before);
            loop {
                label += 1 << 16;
                if self.label(at) > label {
                    break;
                }
                self.entries[at as usize].label = label;
                match some(self.entries[at as usize].next) {
                    Some(next) => at = next,
                    None => break,
                }
            }
        }
        before + (self.label(next) - before) / 2
    }

    pub fn remove(&mut self, id: u32) {
        let Entry { previous, next, links, .. } = self.entries[id as usize].clone();
        match some(previous) {
            Some(previous) => self.entries[previous as usize].next = next,
            None => self.first = next,
        }
        match some(next) {
            Some(next) => self.entries[next as usize].previous = previous,
            None => self.last = previous,
        }
        for (chain, link) in links.iter().enumerate() {
            if link.slot == NONE {
                continue;
            }
            if let Some(previous) = some(link.previous) {
                self.entries[previous as usize].links[chain].next = link.next;
            }
            match some(link.next) {
                Some(next) => self.entries[next as usize].links[chain].previous = link.previous,
                None => self.tails[link.slot as usize] = link.previous,
            }
        }
        self.len -= 1;
        self.free.push(id);
    }

    /// From the last entry to the first.
    #[cfg(test)]
    pub fn backwards(&self) -> impl Iterator<Item = u32> + '_ {
        std::iter::successors(self.last(), |id| self.previous(*id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against a plain `Vec`, whole after every change.
    #[test]
    fn as_a_plain_list() {
        let mut seed = 7u64;
        let mut random = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let mut list = Ordered::<2>::new(3);
        // (id, value, slots)
        let mut plain: Vec<(u32, u32, [u32; 2])> = Vec::new();
        for step in 0..4000u32 {
            if plain.len() > 60 || (!plain.is_empty() && random(3) == 0) {
                let (id, ..) = plain.remove(random(plain.len()));
                list.remove(id);
            } else {
                let slots = [random(2) as u32, if random(2) == 0 { 2 } else { NONE }];
                // Mostly right after the first, so that the room between labels runs out.
                let at = if random(8) == 0 { random(plain.len() + 1) } else { plain.len().min(1) };
                let after = at.checked_sub(1).map(|i| plain[i].0);
                plain.insert(at, (list.insert(after, step, slots), step, slots));
            }
            assert_eq!(list.len(), plain.len());
            let values: Vec<u32> = list.backwards().map(|id| list.value(id)).collect();
            assert_eq!(values, plain.iter().rev().map(|e| e.1).collect::<Vec<_>>());
            assert!(plain.windows(2).all(|w| list.label(w[0].0) < list.label(w[1].0)));
            for slot in 0..3 {
                let chain = if slot == 2 { 1 } else { 0 };
                let mut want: Vec<u32> = plain.iter().filter(|e| e.2[chain] == slot).map(|e| e.0).collect();
                let mut at = list.last_of(slot);
                while let Some(id) = at {
                    assert_eq!(want.pop(), Some(id));
                    at = some(list.entries[id as usize].links[chain].previous);
                }
                assert!(want.is_empty());
            }
        }
    }
}
