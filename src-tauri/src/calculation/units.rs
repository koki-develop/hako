//! The units a calculation may have: the names each is typed by, and how fend
//! is told it. The names are Hako's own, as fend's take in words that people
//! type for other things (its `cat` and `light` are units too).

/// What a unit measures, as powers of length, mass, temperature, data and
/// time, so that a length over a time is a speed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dimension([i8; 5]);

impl Dimension {
    pub const NONE: Dimension = Dimension([0, 0, 0, 0, 0]);
    pub const LENGTH: Dimension = Dimension([1, 0, 0, 0, 0]);
    pub const MASS: Dimension = Dimension([0, 1, 0, 0, 0]);
    pub const TEMPERATURE: Dimension = Dimension([0, 0, 1, 0, 0]);
    pub const DATA: Dimension = Dimension([0, 0, 0, 1, 0]);
    pub const TIME: Dimension = Dimension([0, 0, 0, 0, 1]);
    pub const AREA: Dimension = Dimension([2, 0, 0, 0, 0]);
    pub const VOLUME: Dimension = Dimension([3, 0, 0, 0, 0]);
    pub const SPEED: Dimension = Dimension([1, 0, 0, 0, -1]);
    pub const RATE: Dimension = Dimension([0, 0, 0, 1, -1]);

    pub fn times(self, other: Dimension) -> Dimension {
        Dimension(std::array::from_fn(|i| {
            self.0[i].saturating_add(other.0[i])
        }))
    }

    pub fn over(self, other: Dimension) -> Dimension {
        Dimension(std::array::from_fn(|i| {
            self.0[i].saturating_sub(other.0[i])
        }))
    }
}

#[derive(Debug)]
pub struct Unit {
    /// The name in the answer, which no other unit has.
    pub shown: &'static str,
    /// The unit fend counts it in, and how many of those one is, over a number.
    /// It is 1 over 1 but where fend's own value is rounded.
    fend: &'static str,
    size: (u32, u32),
    pub dimension: Dimension,
    /// What it is typed as. Letters match in either case where no other unit has
    /// them as they were typed, but a single letter only for degrees: 5G is not five grams.
    pub names: &'static [&'static str],
    /// The unit a measurement in this one is converted to when it is all that was
    /// typed: for the units people in Japan look up rather than use.
    pub alone: Option<&'static str>,
}

impl PartialEq for Unit {
    fn eq(&self, other: &Unit) -> bool {
        self.shown == other.shown
    }
}

impl Unit {
    const fn new(
        shown: &'static str,
        fend: &'static str,
        dimension: Dimension,
        names: &'static [&'static str],
    ) -> Unit {
        Unit {
            shown,
            fend,
            size: (1, 1),
            dimension,
            names,
            alone: None,
        }
    }

    const fn sized(self, size: (u32, u32)) -> Unit {
        Unit { size, ..self }
    }

    const fn alone_in(self, shown: &'static str) -> Unit {
        Unit {
            alone: Some(shown),
            ..self
        }
    }

    /// `number` of this unit, for fend.
    pub fn of(&self, number: &str) -> String {
        match self.size {
            (1, 1) => format!("({number} {})", self.fend),
            (many, over) => format!("({number}*{many}/{over} {})", self.fend),
        }
    }

    /// `expression` as a number of this unit, for fend.
    pub fn convert(&self, expression: &str) -> String {
        match self.size {
            (1, 1) => format!("{expression} to {}", self.fend),
            (many, over) => format!("({expression}*{over}/{many}) to {}", self.fend),
        }
    }

    /// Whether a measurement goes on in this unit after one in `larger`: 5 ft 10 in.
    /// The smaller units of a kind come first in the table.
    pub fn is_part_of(&self, larger: &Unit) -> bool {
        let place = |of: &Unit| UNITS.iter().position(|unit| unit == of);
        self.dimension == larger.dimension && place(self) < place(larger)
    }

    /// The unit shown as `shown`, which is in the table.
    pub fn shown_as(shown: &str) -> &'static Unit {
        UNITS
            .iter()
            .find(|unit| unit.shown == shown)
            .expect("a unit that is named in the code is in the table")
    }
}

use Dimension as D;

pub static UNITS: &[Unit] = &[
    Unit::new(
        "mm",
        "mm",
        D::LENGTH,
        &[
            "mm",
            "millimeter",
            "millimeters",
            "ミリ",
            "ミリメートル",
            "ミリメーター",
        ],
    ),
    Unit::new(
        "cm",
        "cm",
        D::LENGTH,
        &[
            "cm",
            "centimeter",
            "centimeters",
            "センチ",
            "センチメートル",
            "センチメーター",
        ],
    ),
    Unit::new(
        "m",
        "meter",
        D::LENGTH,
        &[
            "m",
            "meter",
            "meters",
            "metre",
            "metres",
            "メートル",
            "メーター",
        ],
    ),
    Unit::new(
        "km",
        "km",
        D::LENGTH,
        &[
            "km",
            "kilometer",
            "kilometers",
            "キロメートル",
            "キロメーター",
        ],
    ),
    Unit::new(
        "in",
        "inch",
        D::LENGTH,
        &["in", "inch", "inches", "\"", "インチ"],
    )
    .alone_in("cm"),
    Unit::new(
        "ft",
        "foot",
        D::LENGTH,
        &["ft", "foot", "feet", "'", "フィート"],
    )
    .alone_in("m"),
    Unit::new("yd", "yard", D::LENGTH, &["yd", "yard", "yards", "ヤード"]).alone_in("m"),
    Unit::new("mi", "mile", D::LENGTH, &["mi", "mile", "miles", "マイル"]).alone_in("km"),
    Unit::new(
        "mg",
        "mg",
        D::MASS,
        &["mg", "milligram", "milligrams", "ミリグラム"],
    ),
    Unit::new("g", "gram", D::MASS, &["g", "gram", "grams", "グラム"]),
    Unit::new(
        "kg",
        "kg",
        D::MASS,
        &[
            "kg",
            "kilogram",
            "kilograms",
            "kilo",
            "kilos",
            "キロ",
            "キログラム",
        ],
    ),
    Unit::new("t", "tonne", D::MASS, &["t", "tonne", "tonnes", "トン"]),
    Unit::new("oz", "ounce", D::MASS, &["oz", "ounce", "ounces", "オンス"]).alone_in("g"),
    Unit::new(
        "lb",
        "pound",
        D::MASS,
        &["lb", "lbs", "pound", "pounds", "ポンド"],
    )
    .alone_in("kg"),
    Unit::new(
        "°C",
        "celsius",
        D::TEMPERATURE,
        &["°C", "C", "celsius", "度", "摂氏", "摂氏何度"],
    ),
    Unit::new(
        "°F",
        "fahrenheit",
        D::TEMPERATURE,
        &["°F", "F", "fahrenheit", "華氏", "華氏何度"],
    )
    .alone_in("°C"),
    Unit::new("K", "kelvin", D::TEMPERATURE, &["K", "kelvin"]),
    Unit::new("B", "byte", D::DATA, &["B", "byte", "bytes", "バイト"]),
    Unit::new(
        "KB",
        "kilobyte",
        D::DATA,
        &["KB", "kB", "kilobyte", "kilobytes", "キロバイト"],
    ),
    Unit::new(
        "MB",
        "megabyte",
        D::DATA,
        &["MB", "megabyte", "megabytes", "メガ", "メガバイト"],
    ),
    Unit::new(
        "GB",
        "gigabyte",
        D::DATA,
        &["GB", "gigabyte", "gigabytes", "ギガ", "ギガバイト"],
    ),
    Unit::new(
        "TB",
        "terabyte",
        D::DATA,
        &["TB", "terabyte", "terabytes", "テラ", "テラバイト"],
    ),
    Unit::new("KiB", "kibibyte", D::DATA, &["KiB"]),
    Unit::new("MiB", "mebibyte", D::DATA, &["MiB"]),
    Unit::new("GiB", "gibibyte", D::DATA, &["GiB"]),
    Unit::new("TiB", "tebibyte", D::DATA, &["TiB"]),
    Unit::new("bit", "bit", D::DATA, &["bit", "bits", "ビット"]),
    Unit::new("Kbit", "kilobit", D::DATA, &["Kbit", "Kb"]),
    Unit::new("Tbit", "terabit", D::DATA, &["Tbit", "Tb"]),
    Unit::new("Mbit", "megabit", D::DATA, &["Mbit", "Mb"]),
    Unit::new("Gbit", "gigabit", D::DATA, &["Gbit", "Gb"]),
    // Before those of bits, as mb/s is more often of bytes, like mb.
    Unit::new("KB/s", "(kilobyte/second)", D::RATE, &["KB/s", "kB/s"]),
    Unit::new("MB/s", "(megabyte/second)", D::RATE, &["MB/s"]),
    Unit::new("GB/s", "(gigabyte/second)", D::RATE, &["GB/s"]),
    Unit::new("kbps", "(kilobit/second)", D::RATE, &["kbps", "kb/s"]),
    Unit::new("Mbps", "(megabit/second)", D::RATE, &["Mbps", "Mb/s"]),
    Unit::new("Gbps", "(gigabit/second)", D::RATE, &["Gbps", "Gb/s"]),
    Unit::new("ミリ秒", "ms", D::TIME, &["ms", "ミリ秒"]),
    Unit::new(
        "秒",
        "second",
        D::TIME,
        &["s", "sec", "secs", "second", "seconds", "秒", "秒間"],
    ),
    Unit::new(
        "分",
        "minute",
        D::TIME,
        &["min", "mins", "minute", "minutes", "分", "分間"],
    ),
    Unit::new(
        "時間",
        "hour",
        D::TIME,
        &["h", "hr", "hrs", "hour", "hours", "時間"],
    ),
    Unit::new("日", "day", D::TIME, &["day", "days", "日", "日間"]),
    Unit::new("週間", "week", D::TIME, &["week", "weeks", "週", "週間"]),
    Unit::new(
        "cm²",
        "(cm^2)",
        D::AREA,
        &["cm2", "cm^2", "平方センチ", "平方センチメートル"],
    ),
    Unit::new(
        "m²",
        "(meter^2)",
        D::AREA,
        &[
            "m2",
            "m^2",
            "sqm",
            "sq m",
            "square meter",
            "square meters",
            "平米",
            "平方メートル",
        ],
    ),
    Unit::new(
        "km²",
        "(km^2)",
        D::AREA,
        &["km2", "km^2", "平方キロ", "平方キロメートル"],
    ),
    Unit::new(
        "ha",
        "hectare",
        D::AREA,
        &["ha", "hectare", "hectares", "ヘクタール"],
    ),
    Unit::new("ac", "acre", D::AREA, &["acre", "acres", "エーカー"]).alone_in("m²"),
    Unit::new(
        "ft²",
        "(foot^2)",
        D::AREA,
        &["ft2", "ft^2", "sqft", "sq ft", "square foot", "square feet"],
    )
    .alone_in("m²"),
    Unit::new("坪", "(meter^2)", D::AREA, &["坪"])
        .sized((400, 121))
        .alone_in("m²"),
    Unit::new(
        "mL",
        "ml",
        D::VOLUME,
        &[
            "ml",
            "mL",
            "cc",
            "milliliter",
            "milliliters",
            "ミリリットル",
        ],
    ),
    Unit::new(
        "L",
        "liter",
        D::VOLUME,
        &["l", "L", "liter", "liters", "litre", "litres", "リットル"],
    ),
    Unit::new(
        "cm³",
        "(cm^3)",
        D::VOLUME,
        &["cm3", "cm^3", "立方センチ", "立方センチメートル"],
    ),
    Unit::new(
        "m³",
        "(meter^3)",
        D::VOLUME,
        &["m3", "m^3", "立方メートル", "立米"],
    ),
    Unit::new(
        "ft³",
        "(foot^3)",
        D::VOLUME,
        &["ft3", "ft^3", "cubic foot", "cubic feet"],
    )
    .alone_in("m³"),
    Unit::new(
        "gal",
        "gallon",
        D::VOLUME,
        &["gal", "gallon", "gallons", "ガロン"],
    )
    .alone_in("L"),
    Unit::new("m/s", "(meter/second)", D::SPEED, &["m/s"]),
    Unit::new(
        "km/h",
        "(km/hour)",
        D::SPEED,
        &["km/h", "kmh", "kph", "km/hr"],
    ),
    Unit::new("mph", "(mile/hour)", D::SPEED, &["mph"]).alone_in("km/h"),
];
