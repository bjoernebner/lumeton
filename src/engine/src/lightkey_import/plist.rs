//! A binary property list, the file format of macOS programs. An object is read where the reader
//! goes, never the whole tree: lists can name the same child many times, so a file of 100 bytes can
//! unfold to more than the memory of the computer.

use std::borrow::Cow;

const HEADER: &[u8] = b"bplist00";
/// The sizes of the numbers in the tables, the number of objects, the top one, and where the table of
/// their places starts.
const TRAILER_BYTES: usize = 32;

/// Several times the longest real text. Short, because one text can stand in many places of a file.
const MAX_TEXT_BYTES: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PropertyListError {
    /// The file is something else.
    NoPropertyList,
    /// Its tables lie outside the file.
    BrokenTables,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct PropertyList<'a> {
    file: &'a [u8],
    /// Where each object starts.
    starts: Numbers<'a>,
    /// How many bytes the number of an object has in a list.
    number_bytes: usize,
}

/// Whole numbers of the same size, one after the other.
#[derive(Clone, Copy, Debug)]
pub(super) struct Numbers<'a> {
    bytes: &'a [u8],
    size: usize,
}

#[derive(Clone, Debug)]
pub(super) enum Object<'a> {
    Flag(bool),
    Integer(i64),
    Real(f64),
    Text(Cow<'a, str>),
    Data(&'a [u8]),
    /// The place of an object in the list of an archive.
    Link(usize),
    List(Numbers<'a>),
    Dictionary {
        keys: Numbers<'a>,
        values: Numbers<'a>,
    },
}

impl Default for Numbers<'_> {
    fn default() -> Self {
        Self {
            bytes: &[],
            size: 1,
        }
    }
}

impl<'a> Numbers<'a> {
    /// The first `count` numbers in `bytes`.
    fn at_start_of(bytes: &'a [u8], count: usize, size: usize) -> Option<Self> {
        let bytes = bytes.get(..count.checked_mul(size)?)?;
        Some(Self { bytes, size })
    }

    pub(super) fn get(self, place: usize) -> Option<usize> {
        let start = place.checked_mul(self.size)?;
        let bytes = self.bytes.get(start..)?.get(..self.size)?;
        usize::try_from(number(bytes)?).ok()
    }

    pub(super) fn len(self) -> usize {
        self.bytes.len() / self.size
    }

    pub(super) fn iter(self) -> impl Iterator<Item = usize> + use<'a> {
        (0..self.len()).map_while(move |place| self.get(place))
    }
}

/// `None` for more than 8 bytes.
fn number(bytes: &[u8]) -> Option<u64> {
    (bytes.len() <= 8).then(|| {
        let shifted = |sum: u64, byte: &u8| sum << 8 | u64::from(*byte);
        bytes.iter().fold(0, shifted)
    })
}

impl<'a> PropertyList<'a> {
    /// The list and the number of its top object.
    pub(super) fn open(file: &'a [u8]) -> Result<(Self, usize), PropertyListError> {
        if !file.starts_with(HEADER) {
            return Err(PropertyListError::NoPropertyList);
        }
        Self::with_tables(file).ok_or(PropertyListError::BrokenTables)
    }

    fn with_tables(file: &'a [u8]) -> Option<(Self, usize)> {
        let (file, trailer) = file.split_last_chunk::<TRAILER_BYTES>()?;
        let [.., start_bytes, number_bytes] = *trailer.first_chunk::<8>()?;
        let sizes = 1..=8;
        if !sizes.contains(&start_bytes) || !sizes.contains(&number_bytes) {
            return None;
        }
        let counts = Numbers::at_start_of(trailer.get(8..)?, 3, 8)?;
        let (count, top, table) = (counts.get(0)?, counts.get(1)?, counts.get(2)?);
        let list = Self {
            file,
            starts: Numbers::at_start_of(file.get(table..)?, count, usize::from(start_bytes))?,
            number_bytes: usize::from(number_bytes),
        };
        Some((list, top))
    }

    /// `None` if there is no such object or it is broken.
    pub(super) fn object(self, place: usize) -> Option<Object<'a>> {
        let (marker, rest) = self.file.get(self.starts.get(place)?..)?.split_first()?;
        let (kind, size) = (marker >> 4, usize::from(marker & 0x0f));
        Some(match kind {
            0x0 => match size {
                0x8 => Object::Flag(false),
                0x9 => Object::Flag(true),
                _ => return None,
            },
            // Only numbers of 8 bytes have a sign.
            0x1 => Object::Integer(number(rest.get(..1 << size)?)?.cast_signed()),
            0x2 if size == 2 => Object::Real(f32::from_be_bytes(*rest.first_chunk()?).into()),
            0x2 if size == 3 => Object::Real(f64::from_be_bytes(*rest.first_chunk()?)),
            0x8 => Object::Link(usize::try_from(number(rest.get(..=size)?)?).ok()?),
            _ => {
                let (count, rest) = counted(size, rest)?;
                let numbers = |bytes| Numbers::at_start_of(bytes, count, self.number_bytes);
                match kind {
                    0x4 => Object::Data(rest.get(..count)?),
                    0x5 => Object::Text(Cow::Borrowed(ascii(rest.get(..count)?)?)),
                    0x6 => Object::Text(Cow::Owned(utf16(rest.get(..count.checked_mul(2)?)?)?)),
                    0xa => Object::List(numbers(rest)?),
                    0xd => {
                        let keys = numbers(rest)?;
                        let values = numbers(rest.get(keys.bytes.len()..)?)?;
                        Object::Dictionary { keys, values }
                    }
                    _ => return None,
                }
            }
        })
    }
}

/// The length of an object and what follows it. From 15 on the length is a number of its own.
fn counted(size: usize, rest: &[u8]) -> Option<(usize, &[u8])> {
    if size < 0x0f {
        return Some((size, rest));
    }
    let (marker, rest) = rest.split_first()?;
    let (kind, size) = (marker >> 4, marker & 0x0f);
    let (count, rest) = rest.split_at_checked(1 << size)?;
    (kind == 0x1).then_some((usize::try_from(number(count)?).ok()?, rest))
}

fn ascii(bytes: &[u8]) -> Option<&str> {
    let is_short = bytes.len() <= MAX_TEXT_BYTES;
    str::from_utf8(bytes).ok().filter(|_| is_short)
}

fn utf16(bytes: &[u8]) -> Option<String> {
    let (units, _) = bytes.as_chunks::<2>();
    let units = units.iter().map(|unit| u16::from_be_bytes(*unit));
    (bytes.len() <= MAX_TEXT_BYTES)
        .then(|| char::decode_utf16(units).collect::<Result<_, _>>().ok())
        .flatten()
}
