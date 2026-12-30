//! Puts finished objects together to a file.
//!
//! Large documents have thousands of small objects, mostly tags for screen
//! readers. They are packed into compressed groups, which PDF calls object
//! streams. Objects that hold data, such as pages and images, stay by themselves.

use pdf_writer::{Chunk, Finish, Name, Ref, Settings, Str};
use xxhash_rust::xxh3::xxh3_128;

use crate::stream::{compress, compressed_stream};

/// PDF 1.7, and a comment that tells other programs that the file is not text.
const HEADER: &[u8] = b"%PDF-1.7\n%\x80\x80\x80\x80\n";

/// A viewer has to unpack a whole group to read one object.
const OBJECTS_PER_GROUP: usize = 200;

const SETTINGS: Settings = Settings { pretty: false };

/// Writes objects one after the other.
pub(crate) struct ObjectWriter {
    file: Vec<u8>,
    /// The object that is being written.
    current: Chunk,
    group: Group,
    /// Compressed groups, which get their numbers at the end.
    groups: Vec<Group>,
    /// Where each object is, by its number.
    places: Vec<Place>,
}

/// Small objects that are compressed together.
#[derive(Default)]
struct Group {
    /// The number of each object and its place in `body`, as text.
    index: String,
    body: Vec<u8>,
    count: usize,
}

#[derive(Clone, Copy, Debug, Default)]
enum Place {
    #[default]
    Unused,
    /// Distance from the start of the file.
    Alone(usize),
    Grouped {
        group: usize,
        index: usize,
    },
}

impl ObjectWriter {
    pub(crate) fn new() -> Self {
        Self {
            file: HEADER.to_vec(),
            current: Chunk::with_settings(SETTINGS),
            group: Group::default(),
            groups: Vec::new(),
            places: Vec::new(),
        }
    }

    /// Returns a place for exactly one object. The one before it is finished then.
    pub(crate) fn object(&mut self) -> &mut Chunk {
        self.finish_object();
        &mut self.current
    }

    /// Adds the list of all objects. `next` is the first number that is free.
    pub(crate) fn finish(mut self, catalog: Ref, info: Ref, mut next: Ref) -> Vec<u8> {
        self.finish_object();
        self.finish_group();
        let group_ids: Vec<Ref> = self.groups.iter().map(|_| next.bump()).collect();
        for (&id, group) in group_ids.iter().zip(std::mem::take(&mut self.groups)) {
            let mut stream = compressed_stream(self.object(), id, &group.body);
            stream.pair(Name(b"Type"), Name(b"ObjStm"));
            stream.pair(Name(b"N"), as_integer(group.count));
            stream.pair(Name(b"First"), as_integer(group.index.len()));
        }
        self.finish_object();
        self.write_list(catalog, info, next, &group_ids);
        self.file
    }

    fn finish_object(&mut self) {
        let Some(id) = self.current.refs().next() else {
            return;
        };
        let object = std::mem::replace(&mut self.current, Chunk::with_settings(SETTINGS));
        let bytes = object.as_bytes();
        let place = if let Some(body) = without_frame(bytes) {
            Place::Grouped {
                index: self.group.add(id, body),
                group: self.groups.len(),
            }
        } else {
            self.file.extend_from_slice(bytes);
            Place::Alone(self.file.len() - bytes.len())
        };
        self.set_place(id, place);
        if self.group.count == OBJECTS_PER_GROUP {
            self.finish_group();
        }
    }

    fn finish_group(&mut self) {
        if self.group.count > 0 {
            let mut group = std::mem::take(&mut self.group);
            let mut content = group.index.clone().into_bytes();
            content.append(&mut group.body);
            group.body = compress(&content);
            self.groups.push(group);
        }
    }

    fn set_place(&mut self, id: Ref, place: Place) {
        let number = usize::try_from(id.get()).unwrap_or_default();
        if number >= self.places.len() {
            self.places.resize(number + 1, Place::Unused);
        }
        self.places[number] = place;
    }

    /// Writes where each object is, which PDF calls a cross-reference stream.
    fn write_list(&mut self, catalog: Ref, info: Ref, id: Ref, group_ids: &[Ref]) {
        let start = self.file.len();
        self.set_place(id, Place::Alone(start));

        let width = bytes_for(start);
        let mut entries = Vec::with_capacity(self.places.len() * (width + 3));
        for &place in &self.places {
            let (kind, first, second) = match place {
                Place::Unused => (0, 0, 0),
                Place::Alone(offset) => (1, offset, 0),
                Place::Grouped { group, index } => {
                    let id = usize::try_from(group_ids[group].get()).unwrap_or_default();
                    (2, id, index)
                }
            };
            entries.push(kind);
            push_number(&mut entries, first, width);
            push_number(&mut entries, second, 2);
        }

        let file_id = xxh3_128(&self.file).to_be_bytes();
        let entries = compress(&entries);
        let mut chunk = Chunk::with_settings(SETTINGS);
        let mut list = compressed_stream(&mut chunk, id, &entries);
        list.pair(Name(b"Type"), Name(b"XRef"));
        list.pair(Name(b"Size"), as_integer(self.places.len()));
        list.insert(Name(b"W"))
            .array()
            .items([1, as_integer(width), 2]);
        list.pair(Name(b"Root"), catalog);
        list.pair(Name(b"Info"), info);
        list.insert(Name(b"ID"))
            .array()
            .items([Str(&file_id), Str(&file_id)]);
        list.finish();
        self.file.extend_from_slice(chunk.as_bytes());
        let end = format!("startxref\n{start}\n%%EOF");
        self.file.extend_from_slice(end.as_bytes());
    }
}

impl Group {
    /// Returns the place of the object in the group.
    fn add(&mut self, id: Ref, object: &[u8]) -> usize {
        self.index
            .push_str(&[id.get().to_string(), self.body.len().to_string()].join(" "));
        self.index.push(' ');
        self.body.extend_from_slice(object);
        self.body.push(b' ');
        self.count += 1;
        self.count - 1
    }
}

/// Returns what is between `1 0 obj` and `endobj`, unless the object holds data.
fn without_frame(object: &[u8]) -> Option<&[u8]> {
    let start = object.iter().position(|&byte| byte == b'\n')?;
    let body = object[start..]
        .trim_ascii()
        .strip_suffix(b"endobj")?
        .trim_ascii();
    (!body.ends_with(b"endstream")).then_some(body)
}

fn bytes_for(largest: usize) -> usize {
    let used_bits = usize::BITS - largest.leading_zeros();
    usize::try_from(used_bits.div_ceil(8)).unwrap_or(8).max(3)
}

fn push_number(target: &mut Vec<u8>, number: usize, width: usize) {
    let bytes = number.to_be_bytes();
    target.extend_from_slice(&bytes[bytes.len() - width..]);
}

fn as_integer(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

#[cfg(kani)]
mod proofs {
    use super::{bytes_for, push_number};

    /// A place in the file that is cut off would make the file unreadable.
    #[kani::proof]
    #[kani::unwind(10)]
    fn places_in_the_file_are_never_cut_off() {
        let largest: usize = kani::any();
        let number: usize = kani::any();
        kani::assume(number <= largest);
        let width = bytes_for(largest);
        let mut bytes = Vec::new();
        push_number(&mut bytes, number, width);
        assert_eq!(bytes.len(), width);
        let read = bytes
            .iter()
            .fold(0, |value, &byte| (value << 8) | usize::from(byte));
        assert_eq!(read, number);
    }
}

#[cfg(test)]
mod tests {
    use super::{bytes_for, push_number, without_frame};

    #[test]
    fn objects_with_data_are_recognized() {
        assert_eq!(
            without_frame(b"12 0 obj\n<</A(endstream)>>\nendobj\n\n"),
            Some(b"<</A(endstream)>>".as_slice())
        );
        assert_eq!(
            without_frame(b"3 0 obj\n<</Length 1>>\nstream\nx\nendstream\nendobj\n"),
            None
        );
    }

    #[test]
    fn numbers_fit_in_their_bytes() {
        assert_eq!(bytes_for(0), 3);
        assert_eq!(bytes_for(0xFF_FFFF), 3);
        assert_eq!(bytes_for(0x100_0000), 4);
        let mut bytes = Vec::new();
        push_number(&mut bytes, 0x01_0203, 4);
        assert_eq!(bytes, [0, 1, 2, 3]);
    }
}
