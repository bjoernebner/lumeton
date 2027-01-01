//! Small Lightkey files for the tests of the reader, archived as macOS does.

/// A value in the archive.
#[derive(Clone, Debug)]
pub(crate) enum Value {
    Nothing,
    Flag(bool),
    Integer(i64),
    Real(f64),
    Text(String),
    Data(Vec<u8>),
    /// The name of its class and its fields.
    Object(&'static str, Vec<(&'static str, Value)>),
    List(Vec<Value>),
    Dictionary(Vec<(&'static str, Value)>),
    /// A link to this place, whatever is there.
    Link(u16),
    /// Archived here for [`Value::Again`].
    Shared(Box<Value>),
    /// A link to the last shared value.
    Again,
}

pub(crate) use Value::{Integer, Link, Nothing, Object, Real};

pub(crate) fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

/// A file with a device "Spot 1" by "Acme" with these modes.
pub(crate) fn device(layout: Value, modes: Vec<Value>) -> Vec<u8> {
    file(profile(layout, modes))
}

pub(crate) fn profile(layout: Value, modes: Vec<Value>) -> Value {
    Object(
        "LXFixtureProfile",
        vec![
            ("name", text("Spot 1")),
            ("manufacturer", text("Acme")),
            ("panRange", Real(540.0)),
            ("tiltRange", Real(0.0)),
            ("beamLayout", layout),
            ("personalities", Value::List(modes)),
        ],
    )
}

pub(crate) fn single() -> Value {
    Object("LXSingleBeamLayout", Vec::new())
}

pub(crate) fn strip(length: i64) -> Value {
    Object("LXStripBeamLayout", vec![("length", Integer(length))])
}

/// A mode without a name of its own.
pub(crate) fn mode(footprint: i64, capabilities: Vec<Value>) -> Value {
    Object(
        "LXPersonality",
        vec![
            ("footprint", Integer(footprint)),
            ("customName", Nothing),
            ("capabilities", Value::List(capabilities)),
        ],
    )
}

/// On this channel from 1, for the whole fixture.
pub(crate) fn capability(class: &'static str, channel: i64, settings: Vec<Value>) -> Value {
    Object(
        class,
        vec![
            ("channel", Integer(channel - 1)),
            ("settings", Value::List(settings)),
        ],
    )
}

/// The whole channel.
pub(crate) fn whole(class: &'static str, channel: i64) -> Value {
    capability(class, channel, vec![setting(0, 255, Vec::new())])
}

pub(crate) fn light(channel: i64, color: &str) -> Value {
    let params = vec![("componentName", text(color))];
    capability(
        "LXColorComponentCapability",
        channel,
        vec![setting(0, 255, params)],
    )
}

pub(crate) fn setting(from: u8, to: u8, params: Vec<(&'static str, Value)>) -> Value {
    let byte = |byte: u8| Integer(byte.cast_signed().into());
    let range = vec![("$0", byte(from)), ("$1", byte(to))];
    Object(
        "LXSetting",
        vec![
            ("$0", Object("_NSKeyedCoderOldStyleArray", range)),
            ("params", Value::Dictionary(params)),
        ],
    )
}

/// `length` numbers from `first` on.
pub(crate) fn numbers(first: i64, length: i64) -> Value {
    let fields = vec![
        ("NSRangeCount", Integer(1)),
        ("NSLocation", Integer(first)),
        ("NSLength", Integer(length)),
    ];
    Object("NSIndexSet", fields)
}

impl Value {
    /// With this field, instead of the one it has.
    pub(crate) fn with(mut self, name: &'static str, value: Value) -> Self {
        let Object(_, fields) = &mut self else {
            panic!("{self:?} has no fields");
        };
        fields.retain(|(field, _)| *field != name);
        fields.push((name, value));
        self
    }

    pub(crate) fn of_beams(self, first: i64, length: i64) -> Self {
        self.with("beamIndexes", numbers(first, length))
    }
}

/// A file with this fixture profile.
pub(crate) fn file(profile: Value) -> Vec<u8> {
    let mut archive = Archive {
        objects: Vec::new(),
        archived: Vec::new(),
        shared: 0,
    };
    let null = archive.text("$null");
    archive.archived.push(null);
    let profile = archive.link(profile);
    let top = archive.dictionary(vec![("fixtureProfile", profile)]);
    let archived = archive.archived.clone();
    let archived = archive.list(&archived);
    let whole = archive.dictionary(vec![("$objects", archived), ("$top", top)]);
    let mut file = b"bplist00".to_vec();
    let mut starts = Vec::new();
    for object in &archive.objects {
        starts.push(u32::try_from(file.len()).unwrap());
        file.extend(object);
    }
    let table = file.len() as u64;
    file.extend(starts.iter().flat_map(|start| start.to_be_bytes()));
    file.extend([0, 0, 0, 0, 0, 0, 4, 2]);
    for number in [starts.len() as u64, whole.into(), table] {
        file.extend(number.to_be_bytes());
    }
    file
}

struct Archive {
    /// The objects of the property list, each in its bytes.
    objects: Vec<Vec<u8>>,
    /// Which of them the archive lists.
    archived: Vec<u16>,
    /// The place of the last shared value.
    shared: u16,
}

impl Archive {
    fn push(&mut self, object: Vec<u8>) -> u16 {
        self.objects.push(object);
        u16::try_from(self.objects.len() - 1).unwrap()
    }

    /// `kind` is the upper half of its first byte.
    fn push_counted(&mut self, kind: u8, count: usize, content: Vec<u8>) -> u16 {
        let mut object = vec![kind << 4 | 0x0f, 0x11];
        object.extend(u16::try_from(count).unwrap().to_be_bytes());
        object.extend(content);
        self.push(object)
    }

    fn text(&mut self, text: &str) -> u16 {
        if text.is_ascii() {
            return self.push_counted(0x5, text.len(), text.as_bytes().to_vec());
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        let content = units.iter().flat_map(|unit| unit.to_be_bytes()).collect();
        self.push_counted(0x6, units.len(), content)
    }

    fn list(&mut self, items: &[u16]) -> u16 {
        let content = items.iter().flat_map(|item| item.to_be_bytes()).collect();
        self.push_counted(0xa, items.len(), content)
    }

    fn dictionary(&mut self, fields: Vec<(&str, u16)>) -> u16 {
        let mut items: Vec<u16> = fields.iter().map(|(name, _)| self.text(name)).collect();
        items.extend(fields.iter().map(|(_, value)| *value));
        let content = items.iter().flat_map(|item| item.to_be_bytes()).collect();
        self.push_counted(0xd, fields.len(), content)
    }

    /// Numbers stand in the field itself, everything else behind a link.
    fn field(&mut self, value: Value) -> u16 {
        match value {
            Value::Flag(_) | Integer(_) | Real(_) => self.object(value),
            _ => self.link(value),
        }
    }

    fn link(&mut self, value: Value) -> u16 {
        let place = match value {
            Nothing => 0,
            Link(place) => place,
            Value::Again => self.shared,
            Value::Shared(value) => {
                self.shared = self.archive(*value);
                self.shared
            }
            value => self.archive(value),
        };
        let [high, low] = place.to_be_bytes();
        self.push(vec![0x81, high, low])
    }

    /// Its place.
    fn archive(&mut self, value: Value) -> u16 {
        let object = self.object(value);
        self.archived.push(object);
        u16::try_from(self.archived.len() - 1).unwrap()
    }

    fn object(&mut self, value: Value) -> u16 {
        match value {
            Value::Flag(value) => self.push(vec![0x08 | u8::from(value)]),
            Integer(value) => {
                let bytes = value.to_be_bytes();
                self.push([&[0x13], &bytes[..]].concat())
            }
            Real(value) => {
                let bytes = value.to_be_bytes();
                self.push([&[0x23], &bytes[..]].concat())
            }
            Value::Text(text) => self.text(&text),
            Value::Data(bytes) => self.push_counted(0x4, bytes.len(), bytes),
            Object(class, fields) => {
                let class = self.text(class);
                let class = self.dictionary(vec![("$classname", class)]);
                self.archived.push(class);
                let place = u16::try_from(self.archived.len() - 1).unwrap();
                let mut written = vec![("$class", self.link(Link(place)))];
                for (name, value) in fields {
                    written.push((name, self.field(value)));
                }
                self.dictionary(written)
            }
            Value::List(items) => {
                let items: Vec<u16> = items.into_iter().map(|item| self.link(item)).collect();
                let items = self.list(&items);
                self.dictionary(vec![("NS.objects", items)])
            }
            Value::Dictionary(entries) => {
                let (keys, values): (Vec<_>, Vec<_>) = entries.into_iter().unzip();
                let keys: Vec<u16> = keys.into_iter().map(|key| self.link(text(key))).collect();
                let values: Vec<u16> = values.into_iter().map(|one| self.link(one)).collect();
                let (keys, values) = (self.list(&keys), self.list(&values));
                self.dictionary(vec![("NS.keys", keys), ("NS.objects", values)])
            }
            _ => self.link(value),
        }
    }
}
