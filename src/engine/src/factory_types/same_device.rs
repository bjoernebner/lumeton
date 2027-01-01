//! What the OFL and QLC+ write differently. When in doubt, two names are two devices.

/// First as in QLC+, then as in the OFL. Other case, spaces and signs need no line.
const MANUFACTURERS: &[(&str, &str)] = &[
    ("Blizzard Lighting", "Blizzard"),
    ("Flash-Butrym", "Flash Professional"),
    ("GLX Lighting", "GLX"),
    ("Ibiza", "Ibiza light"),
    // QLC+ has both.
    ("IMG Stage Line", "IMG Stageline"),
];

/// Two manufacturers of the OFL that are one in QLC+. Which of them a device belongs to, its file
/// does not say.
const CHAUVET: &str = "Chauvet";
const CHAUVETS: &[&str] = &["Chauvet DJ", "Chauvet Professional"];

/// By manufacturer: the name in QLC+, then that in the OFL.
const DEVICES: &[(&str, &[(&str, &str)])] = &[
    (
        "American DJ",
        &[
            ("ECO UV BAR DMX", "UV Eco Bar"),
            ("Mega Tri Par", "Mega TRIPAR Profile"),
            ("VBar", "VBar Pak"),
        ],
    ),
    ("Astera", &[("Titan Tube FP1", "FP1 Titan Tube")]),
    (
        "Cameo",
        &[
            ("LED Gobo Scanner 80", "Gobo Scanner 80"),
            ("LED MultiPAR CLM-PAR-COB1", "Multi PAR COB 1"),
        ],
    ),
    (
        CHAUVET,
        &[("Intimidator Spot LED 260", "Intimidator Spot 260")],
    ),
    (
        "Eurolite",
        &[
            ("LED H2O Water Effect", "LED H2O"),
            ("LED PIX-12 HCL Bar", "LED PIX-12 HCL"),
            ("Party TCL Spot RGB", "LED PARty TCL Spot"),
            ("THA-100F COB", "LED THA-100F"),
            ("TMH-14", "LED TMH-14"),
            ("TMH-8", "LED TMH-8"),
            ("TS-2", "TS-2 DMX-Scanner"),
        ],
    ),
    (
        "Fun Generation",
        &[
            // The OFL has it once for each lens.
            (
                "LED Pot 12x1W QCL RGB WW",
                "LED Pot 12x1W QCL RGB WW 15\u{b0}",
            ),
            ("LED Pot 12x1W RGBW", "LED Pot 12\u{d7}1W RGBW"),
            ("PicoBeam 60", "PicoBeam 60 COB RGBW"),
            ("PicoSpot 20", "PicoSpot 20 LED"),
            ("SePar Quad UV", "SePar Quad LED RGB UV"),
        ],
    ),
    ("GLP", &[("Impression FR1 TM", "impression FR1")]),
    (
        "Lixada",
        &[("Mini Gobo Moving Head", "Mini Gobo Moving Head Light")],
    ),
    (
        "Martin",
        &[
            ("MH2 Wash", "Rush MH 2 Wash"),
            ("Rush MH3", "Rush MH 3 Beam"),
            ("SCX-500", "Mania SCX500"),
        ],
    ),
    (
        "Robe",
        &[
            ("Robin 100 LEDBeam", "Robin LEDBeam 100"),
            ("Robin 150 LEDBeam", "Robin LEDBeam 150"),
            ("Robin 600E Spot (v1.1)", "Robin 600E Spot"),
        ],
    ),
    (
        "Shehds",
        &[
            ("LED Flat Par 18x18W RGBWA+UV", "LED Flat Par 18x18W"),
            (
                "LED Flat Par 7x18W RGBWA+UV",
                "LED Flat Par 7x18W RGBWA+UV Light",
            ),
        ],
    ),
    ("Showtec", &[("Phantom 50", "Phantom 50 LED Spot")]),
    (
        "Stairville",
        &[
            ("AF-180 LED Fogger Co2 FX", "AF-180 LED Fogger"),
            ("LED Bar 240/8 RGB", "LED Bar 240/8"),
            ("LED PAR56", "PAR 56"),
            ("M-Fog 1000 DMX", "M-Fog 1000"),
            ("MH-100 Beam 36x3 LED", "MH-100"),
            ("SC-100", "maTrixx SC-100"),
            ("Stage TRI LED Bundle Complete", "Stage TRI LED"),
            ("Wild Wash 132 RGB LED", "Wild Wash 132 LED RGB DMX"),
            ("xBrick Full-Colour 16X3W", "xBrick Full-Colour"),
        ],
    ),
    (
        "U`King",
        &[
            (
                "ZQ-B117 Par Can 4in1 RGBW",
                "B117 Par Can 4in1 RGBW 18 LEDs",
            ),
            ("ZQ-B20 Mini Spider", "ZQ-B20 Mini Spider Light"),
        ],
    ),
    ("Varytec", &[("LED Hellball 3", "LED Hellball 3 RGB")]),
];

/// The name the library lists a manufacturer of QLC+ under: as the OFL writes it, if it has it.
pub(super) fn own_manufacturer<'a>(name: &'a str, in_ofl: &'a [String]) -> &'a str {
    let other = MANUFACTURERS.iter().find(|(qlc, _)| *qlc == name);
    let name = other.map_or(name, |(_, own)| own);
    let same = in_ofl.iter().find(|ofl| plain(ofl) == plain(name));
    same.map_or(name, String::as_str)
}

/// The same for a device in both sources, whatever case, spaces and signs its names have.
pub(super) fn device_key(manufacturer: &str, device: &str) -> (String, String) {
    let manufacturer = if CHAUVETS.contains(&manufacturer) {
        CHAUVET
    } else {
        manufacturer
    };
    let of_manufacturer = DEVICES
        .iter()
        .find(|(name, _)| plain(name) == plain(manufacturer));
    let same = of_manufacturer
        .and_then(|(_, devices)| devices.iter().find(|(qlc, _)| *qlc == device))
        .map_or(device, |(_, ofl)| ofl);
    (plain(manufacturer), plain(same))
}

fn plain(name: &str) -> String {
    let letters = name.chars().filter(|letter| letter.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}
