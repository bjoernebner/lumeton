//! The objects of a Lightkey file, as `NSKeyedArchiver` of macOS writes them: a flat list in which
//! one object names another by its place. A link is only followed along the fixed way from the
//! fixture to its settings, so a circle of links ends where that way does.

use super::plist::{Numbers, Object, PropertyList, PropertyListError};

/// Far more than any object of a Lightkey file has.
const MAX_FIELDS: usize = 256;

/// The place that stands for "nothing".
const NOTHING: usize = 0;

/// A value that is not of its form, or a link that leads nowhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Unreadable;

pub(super) type Written<T> = Result<T, Unreadable>;

#[derive(Clone, Copy, Debug)]
struct Archive<'a> {
    list: PropertyList<'a>,
    objects: Numbers<'a>,
}

/// An object with named fields. A field it lacks, or that links to nothing, reads as `None`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Record<'a> {
    archive: Archive<'a>,
    keys: Numbers<'a>,
    values: Numbers<'a>,
}

/// The record that names what the archive was made for.
pub(super) fn opened(file: &[u8]) -> Result<Record<'_>, PropertyListError> {
    let (list, top) = PropertyList::open(file)?;
    let top = || {
        // The outermost object holds no links.
        let objects = Numbers::default();
        let outermost = Record::of(Archive { list, objects }, list.object(top)?).ok()?;
        let Ok(Some(Object::List(objects))) = outermost.field("$objects") else {
            return None;
        };
        let archive = Archive { list, objects };
        Record::of(archive, outermost.field("$top").ok()??).ok()
    };
    top().ok_or(PropertyListError::NoPropertyList)
}

impl<'a> Archive<'a> {
    fn followed(self, object: Object<'a>) -> Written<Option<Object<'a>>> {
        let Object::Link(place) = object else {
            return Ok(Some(object));
        };
        if place == NOTHING {
            return Ok(None);
        }
        let object = self.objects.get(place);
        match object.and_then(|object| self.list.object(object)) {
            None | Some(Object::Link(_)) => Err(Unreadable),
            object => Ok(object),
        }
    }

    /// An object of a list or a dictionary, where "nothing" has no meaning.
    fn object(self, number: usize) -> Written<Object<'a>> {
        let object = self.list.object(number).ok_or(Unreadable)?;
        self.followed(object)?.ok_or(Unreadable)
    }
}

impl<'a> Record<'a> {
    fn of(archive: Archive<'a>, object: Object<'a>) -> Written<Self> {
        match object {
            Object::Dictionary { keys, values } if keys.len() <= MAX_FIELDS => Ok(Self {
                archive,
                keys,
                values,
            }),
            _ => Err(Unreadable),
        }
    }

    fn field(self, name: &str) -> Written<Option<Object<'a>>> {
        let list = self.archive.list;
        let is_named = |key| matches!(list.object(key), Some(Object::Text(text)) if text == name);
        let Some(place) = self.keys.iter().position(is_named) else {
            return Ok(None);
        };
        let value = self.values.get(place);
        let object = value.and_then(|value| list.object(value));
        self.archive.followed(object.ok_or(Unreadable)?)
    }

    /// The field as `read` takes it from its object.
    fn read<T>(self, name: &str, read: impl FnOnce(Object<'a>) -> Option<T>) -> Written<Option<T>> {
        let field = self.field(name)?;
        field
            .map(|object| read(object).ok_or(Unreadable))
            .transpose()
    }

    pub(super) fn text(self, name: &str) -> Written<Option<String>> {
        let field = self.field(name)?;
        field.map(|object| self.text_in(object)).transpose()
    }

    /// The text of an object of the same archive. Some texts are a record of their own
    /// (`NSMutableString`).
    pub(super) fn text_in(self, object: Object<'a>) -> Written<String> {
        if let Object::Text(text) = object {
            return Ok(text.into_owned());
        }
        let text = Self::of(self.archive, object)?.read("NS.string", |object| match object {
            Object::Text(text) => Some(text.into_owned()),
            _ => None,
        })?;
        text.ok_or(Unreadable)
    }

    pub(super) fn integer(self, name: &str) -> Written<Option<i64>> {
        self.read(name, |object| match object {
            Object::Integer(value) => Some(value),
            _ => None,
        })
    }

    pub(super) fn real(self, name: &str) -> Written<Option<f64>> {
        self.read(name, |object| match object {
            Object::Real(value) => Some(value),
            Object::Integer(value) => Some(value as f64),
            _ => None,
        })
    }

    pub(super) fn data(self, name: &str) -> Written<Option<&'a [u8]>> {
        self.read(name, |object| match object {
            Object::Data(bytes) => Some(bytes),
            _ => None,
        })
    }

    pub(super) fn record(self, name: &str) -> Written<Option<Self>> {
        self.read(name, |object| Self::of(self.archive, object).ok())
    }

    /// What the array or set in this field holds; nothing without the field.
    pub(super) fn items(
        self,
        name: &str,
    ) -> Written<impl Iterator<Item = Written<Self>> + use<'a>> {
        let archive = self.archive;
        let items = match self.record(name)? {
            Some(list) => list.numbers("NS.objects")?,
            None => Numbers::default(),
        };
        Ok(items
            .iter()
            .map(move |item| Self::of(archive, archive.object(item)?)))
    }

    /// The numbers of the array in this field, none of them below 0.
    pub(super) fn counts(self, name: &str) -> Written<Option<Vec<usize>>> {
        let Some(list) = self.record(name)? else {
            return Ok(None);
        };
        let items = list.numbers("NS.objects")?;
        if items.len() > MAX_FIELDS {
            return Err(Unreadable);
        }
        let counts = items.iter().map(|item| match self.archive.object(item)? {
            Object::Integer(count) => usize::try_from(count).map_err(|_| Unreadable),
            _ => Err(Unreadable),
        });
        counts.collect::<Written<_>>().map(Some)
    }

    /// The names and values of the dictionary in this field; none without the field.
    pub(super) fn entries(self, name: &str) -> Written<Vec<(String, Written<Object<'a>>)>> {
        let Some(dictionary) = self.record(name)? else {
            return Ok(Vec::new());
        };
        let keys = dictionary.numbers("NS.keys")?;
        let values = dictionary.numbers("NS.objects")?;
        if keys.len() != values.len() || keys.len() > MAX_FIELDS {
            return Err(Unreadable);
        }
        let named = keys.iter().zip(values.iter()).map(|(key, value)| {
            let key = self.text_in(self.archive.object(key)?)?;
            Ok((key, self.archive.object(value)))
        });
        named.collect()
    }

    /// An object of the same archive as a record.
    pub(super) fn record_in(self, object: Object<'a>) -> Written<Self> {
        Self::of(self.archive, object)
    }

    /// The name of the class the record was made from.
    pub(super) fn class(self) -> Written<String> {
        let class = self.record("$class")?.ok_or(Unreadable)?;
        class.text("$classname")?.ok_or(Unreadable)
    }

    fn numbers(self, name: &str) -> Written<Numbers<'a>> {
        let numbers = self.read(name, |object| match object {
            Object::List(numbers) => Some(numbers),
            _ => None,
        })?;
        numbers.ok_or(Unreadable)
    }
}
