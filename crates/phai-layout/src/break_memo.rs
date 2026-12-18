//! The soft wrap opportunities a host's line breaker found, kept between layouts
//! ([`BreakMemo`]).
//!
//! Finding them (UAX #14, and for Thai, Lao, Khmer and Myanmar a dictionary or a learnt model,
//! css-text-3 §5.1) can cost far more than laying the text out. A host that makes its
//! [`BoxTree`](crate::BoxTree) again for each layout loses every cache of phai-layout's (Phai
//! Browser's bridge to Servo does, which builds its tree for each layout of a formatting
//! context). With a memo its [`TextShaper::break_opportunities`](crate::TextShaper) answers
//! text it has seen at once. The answer depends only on the text, the options and the content
//! language, so they are the key, compared in full: a hash alone could give one text another's
//! breaks.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use crate::text::BreakOptions;

#[derive(PartialEq, Eq, Hash)]
struct Key {
    text: Box<str>,
    options: BreakOptions,
    lang: Box<str>,
}

impl Key {
    /// What the entry holds: its text and language, its breaks (4 bytes each).
    fn bytes(&self, breaks: &[u32]) -> usize {
        self.text.len() + self.lang.len() + breaks.len() * 4 + std::mem::size_of::<Key>()
    }
}

#[derive(Default)]
struct Inner {
    map: HashMap<Arc<Key>, Arc<[u32]>>,
    /// The keys in the order they came: the oldest go first when the memo is full.
    order: VecDeque<Arc<Key>>,
    bytes: usize,
}

/// Soft wrap opportunities kept by text, options and language, up to a number of bytes; the
/// oldest entries go first when it is full. Shared between threads: the finding runs outside
/// the lock, so threads never wait on another's text.
pub struct BreakMemo {
    inner: Mutex<Inner>,
    max_bytes: usize,
}

impl BreakMemo {
    /// A memo that holds up to `max_bytes` of texts and their breaks.
    pub fn new(max_bytes: usize) -> BreakMemo {
        BreakMemo { inner: Mutex::new(Inner::default()), max_bytes }
    }

    /// The opportunities in `text` under `options` and content language `lang`, pushed to
    /// `out`: those kept, or those `find` pushes (to an empty vector), kept for next time.
    /// An entry larger than the whole memo is found and not kept.
    pub fn get_or_find(&self, text: &[char], options: BreakOptions, lang: &str, find: impl FnOnce(&mut Vec<u32>), out: &mut Vec<u32>) {
        let key = Key { text: text.iter().collect::<String>().into_boxed_str(), options, lang: lang.into() };
        if let Some(found) = self.lock().map.get(&key).cloned() {
            out.extend_from_slice(&found);
            return;
        }
        let mut found = Vec::new();
        find(&mut found);
        out.extend_from_slice(&found);
        let size = key.bytes(&found);
        if size > self.max_bytes {
            return;
        }
        let mut inner = self.lock();
        if inner.map.contains_key(&key) {
            // Another thread found it meanwhile.
            return;
        }
        while inner.bytes + size > self.max_bytes {
            let Some(old) = inner.order.pop_front() else { break };
            if let Some(b) = inner.map.remove(&old) {
                inner.bytes -= old.bytes(&b);
            }
        }
        let key = Arc::new(key);
        inner.map.insert(key.clone(), found.into());
        inner.order.push_back(key);
        inner.bytes += size;
    }

    /// The bytes held now.
    pub fn bytes(&self) -> usize {
        self.lock().bytes
    }

    /// The texts held now.
    pub fn len(&self) -> usize {
        self.lock().map.len()
    }

    /// No text is held.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Drop everything kept.
    pub fn clear(&self) {
        *self.lock() = Inner::default();
    }

    /// The lock; one a panicking thread left is taken as it is (every change to it is whole
    /// before anything can panic).
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}
