//! A long text of a work ([`Text`]): held in memory, or left in the store and read from it when it is wanted.
//!
//! A text is held only until the store has it: once a save that wrote it has committed, the store puts the text out for
//! its own row, in every copy of the work that shares it, and a work read from the store holds none of them (decision
//! `a-long-text-is-held-only-until-it-is-saved`). So what the engine holds does not grow with the texts its works have
//! written. A text left in the store knows its length, and is read through a [`TextSource`] (principle
//! `outside-behind-interfaces`). Reading it can fail, and no reader takes a failed read for an empty or a missing text.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use decide::{BlockId, HaltId, RunId, Seq};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// [`HELD_RESULT_BYTES`] as a literal, for the text of a query, which `concat!` builds.
#[macro_export]
macro_rules! held_result_bytes {
    () => {
        512
    };
}

/// The longest result, in bytes, that a work read from the store holds and does not leave in it: what a result holds in
/// place of a text a datum gives ([`crate::gave`]) and the engine's short sentences, which readers parse.
pub const HELD_RESULT_BYTES: usize = held_result_bytes!();

/// Where a stored text is, in the store.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TextKey {
    /// The content of a version of a block.
    Version { work: u64, block: BlockId, at: Seq },
    /// The result of a call.
    Result { work: u64, call: HaltId },
    /// The content of a block a round handed in, or the carrier read, as what came back of the round holds it: the
    /// `index`th of the texts of that round in the order [`crate::Back::texts`] gives them.
    Handed {
        work: u64,
        run: RunId,
        round: usize,
        index: usize,
    },
}

impl fmt::Display for TextKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TextKey::Version { work, block, at } => {
                write!(f, "the version of `{block}` at place {} of work {work}", at.0)
            }
            TextKey::Result { work, call } => write!(f, "the result of call {} of work {work}", call.0),
            TextKey::Handed {
                work,
                run,
                round,
                index,
            } => write!(f, "text {index} of round {round} of run {} of work {work}", run.0),
        }
    }
}

/// Where stored texts are read from.
pub trait TextSource: Send + Sync {
    /// The text the key names, or why it cannot be given.
    fn read(&self, key: &TextKey) -> Result<Arc<str>, String>;
}

/// A text that could not be read: which, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreadable {
    pub key: TextKey,
    pub why: String,
}

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} cannot be read: {}", self.key, self.why)
    }
}

impl std::error::Error for Unreadable {}

impl From<Unreadable> for String {
    fn from(unreadable: Unreadable) -> String {
        unreadable.to_string()
    }
}

/// A long text of a work. Its copies share it, so that leaving it to the store takes it out of every one of them.
#[derive(Clone)]
pub struct Text(Arc<Slot>);

struct Slot {
    /// Its length in bytes, so that a length needs no read.
    len: usize,
    /// Whether it is nothing but space ([`Text::is_blank`]).
    blank: bool,
    place: Mutex<Place>,
}

#[derive(Clone)]
enum Place {
    Held(Arc<str>),
    Stored(TextKey, Arc<dyn TextSource>),
}

impl Text {
    fn of(len: usize, blank: bool, place: Place) -> Text {
        Text(Arc::new(Slot {
            len,
            blank,
            place: Mutex::new(place),
        }))
    }

    /// The text left in the store under this key, of this many bytes.
    pub fn stored(key: TextKey, len: usize, source: Arc<dyn TextSource>) -> Text {
        Text::of(len, len == 0, Place::Stored(key, source))
    }

    /// Leaves the text to the store, which has it under this key: it is held no more, in any copy.
    pub fn stow(&self, key: TextKey, source: Arc<dyn TextSource>) {
        let mut place = self.place();
        if matches!(*place, Place::Held(_)) {
            *place = Place::Stored(key, source);
        }
    }

    /// A thread that stopped while it had the place left it whole, as each change of it is one assignment.
    fn place(&self) -> MutexGuard<'_, Place> {
        // default: a thread that stopped while it had the place left it whole, as each change of it is one assignment.
        self.0.place.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The text, read from the store where it is left there; a held text is shared, not copied.
    pub fn read(&self) -> Result<Arc<str>, Unreadable> {
        // The source is asked with the place let go, so that no other reader of this text waits for the read.
        let place = self.place().clone();
        match place {
            Place::Held(text) => Ok(text),
            Place::Stored(key, source) => source.read(&key).map_err(|why| Unreadable { key, why }),
        }
    }

    /// Its length in bytes, known without reading it.
    pub fn len(&self) -> usize {
        self.0.len
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether it is nothing but space, without a read: known of a text from when it was held, and of one that was
    /// never held only where it is empty. Every text of what came back of a round was held when it was made.
    pub fn is_blank(&self) -> bool {
        self.0.blank
    }

    pub fn is_stored(&self) -> bool {
        matches!(*self.place(), Place::Stored(..))
    }
}

impl Default for Text {
    fn default() -> Text {
        Text::from("")
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Text {
        Text::from(Arc::<str>::from(text))
    }
}

impl From<String> for Text {
    fn from(text: String) -> Text {
        Text::from(Arc::<str>::from(text))
    }
}

impl From<Arc<str>> for Text {
    fn from(text: Arc<str>) -> Text {
        Text::of(text.len(), text.trim().is_empty(), Place::Held(text))
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &*self.place() {
            Place::Held(text) => fmt::Debug::fmt(text, f),
            Place::Stored(key, _) => write!(f, "Stored({key}, {} bytes)", self.len()),
        }
    }
}

/// Two texts are equal where they read the same: a text and its copy are, and two left in the store under one key,
/// without a read; and a text that cannot be read equals no other.
impl PartialEq for Text {
    fn eq(&self, other: &Text) -> bool {
        if Arc::ptr_eq(&self.0, &other.0) {
            return true;
        }
        if self.len() != other.len() {
            return false;
        }
        let (one, two) = (self.place().clone(), other.place().clone());
        if let (Place::Stored(a, x), Place::Stored(b, y)) = (&one, &two)
            && a == b
            && Arc::ptr_eq(x, y)
        {
            return true;
        }
        matches!((self.read(), other.read()), (Ok(a), Ok(b)) if a == b)
    }
}

impl Eq for Text {}

impl Serialize for Text {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let text = self.read().map_err(serde::ser::Error::custom)?;
        serializer.serialize_str(&text)
    }
}

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Text, D::Error> {
        String::deserialize(deserializer).map(Text::from)
    }
}
/// Physical lines, with their LF or CRLF delimiters where present and no empty line after the last delimiter.
pub fn physical_lines(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive('\n')
}
