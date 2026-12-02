extern crate alloc;

use alloc::boxed::Box;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::convert::Infallible;
use core::fmt::{self, Debug, Display};
use core::hash::{Hash, Hasher};
use core::ops::Deref;
use core::str::FromStr;

#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::RaxNmeaError;

/// NMEA sentence formatter identifier.
///
/// The identifier is the three-character field following the talker ID in an
/// NMEA sentence, for example `GGA` in `$GPGGA,...`.
#[derive(Debug, Clone, Copy, Hash, Eq, PartialEq, strum::EnumString, strum::AsRefStr)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Identifier {
    /// Delta position (DHV).
    #[strum(serialize = "DHV")]
    DHV,

    /// Datum reference.
    #[strum(serialize = "DTM")]
    DTM,

    /// Poll a standard message
    #[strum(serialize = "GBQ")]
    GBQ,

    /// GPS satellite fault detection.
    #[strum(serialize = "GBS")]
    GBS,

    /// Global Positioning System fix data.
    #[strum(serialize = "GGA")]
    GGA,

    /// Geographic position: latitude and longitude.
    #[strum(serialize = "GLL")]
    GLL,

    /// Poll a standard message
    #[strum(serialize = "GLQ")]
    GLQ,

    /// Poll a standard message
    #[strum(serialize = "GNQ")]
    GNQ,

    /// GNSS fix data.
    #[strum(serialize = "GNS")]
    GNS,

    /// Poll a standard message.
    #[strum(serialize = "GPQ")]
    GPQ,

    /// GNSS range residuals.
    #[strum(serialize = "GRS")]
    GRS,

    /// GNSS dilution of precision and active satellites.
    #[strum(serialize = "GSA")]
    GSA,

    /// GNSS pseudorange error statistics.
    #[strum(serialize = "GST")]
    GST,

    /// Satellites in view.
    #[strum(serialize = "GSV")]
    GSV,

    /// Recommended minimum specific GNSS data.
    #[strum(serialize = "RMC")]
    RMC,

    /// True heading and status.
    #[strum(serialize = "THS")]
    THS,

    /// Text transmission.
    #[strum(serialize = "TXT")]
    TXT,

    /// Dual ground/water distance.
    #[strum(serialize = "VLW")]
    VLW,

    /// Track made good and ground speed.
    #[strum(serialize = "VTG")]
    VTG,

    /// Time and date: UTC, day, month, year, and local time zone.
    #[strum(serialize = "ZDA")]
    ZDA,
}

impl Identifier {
    /// Parses a three-byte ASCII sentence identifier without allocating.
    #[inline]
    pub(crate) const fn from_bytes(b: &[u8]) -> Option<Self> {
        match b {
            b"DHV" => Some(Self::DHV),
            b"DTM" => Some(Self::DTM),
            b"GBQ" => Some(Self::GBQ),
            b"GBS" => Some(Self::GBS),
            b"GGA" => Some(Self::GGA),
            b"GLL" => Some(Self::GLL),
            b"GLQ" => Some(Self::GLQ),
            b"GNQ" => Some(Self::GNQ),
            b"GNS" => Some(Self::GNS),
            b"GPQ" => Some(Self::GPQ),
            b"GRS" => Some(Self::GRS),
            b"GSA" => Some(Self::GSA),
            b"GST" => Some(Self::GST),
            b"GSV" => Some(Self::GSV),
            b"RMC" => Some(Self::RMC),
            b"THS" => Some(Self::THS),
            b"TXT" => Some(Self::TXT),
            b"VLW" => Some(Self::VLW),
            b"VTG" => Some(Self::VTG),
            b"ZDA" => Some(Self::ZDA),
            _ => None,
        }
    }
}

/// Two-character NMEA talker ID.
///
/// The talker identifies the source system that produced a sentence, for
/// example `GP` for a GPS receiver in `$GPGGA,...`.
#[derive(Debug, Clone, Copy, Hash, Eq, PartialEq, strum::EnumString, strum::AsRefStr)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Talker {
    /// Alarm Indicator (AIS)
    #[strum(serialize = "AI")]
    AI,

    /// Auto Pilot
    #[strum(serialize = "AP")]
    AP,

    /// `BeiDou` (China)
    #[strum(serialize = "BD")]
    BD,

    /// Digital Selective Calling (DSC)
    #[strum(serialize = "CD")]
    CD,

    /// Electronic Chart Display & Information System (ECDIS)
    #[strum(serialize = "EC")]
    EC,

    /// Galileo Positioning System
    #[strum(serialize = "GA")]
    GA,

    /// `BeiDou` (China)
    #[strum(serialize = "GB")]
    GB,

    /// `NavIC` / IRNSS (India)
    #[strum(serialize = "GI")]
    GI,

    /// GLONASS
    #[strum(serialize = "GL")]
    GL,

    /// Combination of multiple satellite systems
    #[strum(serialize = "GN")]
    GN,

    /// Global Positioning System receiver
    #[strum(serialize = "GP")]
    GP,

    /// QZSS regional GPS augmentation system (Japan)
    #[strum(serialize = "GQ")]
    GQ,

    /// Heading / Compass
    #[strum(serialize = "HC")]
    HC,

    /// Gyro, north seeking
    #[strum(serialize = "HE")]
    HE,

    /// Integrated Instrumentation
    #[strum(serialize = "II")]
    II,

    /// Integrated Navigation
    #[strum(serialize = "IN")]
    IN,

    /// Loran-C receiver (obsolete)
    #[strum(serialize = "LC")]
    LC,

    /// QZSS (Quectel quirk)
    #[strum(serialize = "PQ")]
    PQ,

    /// QZSS regional GPS augmentation system (Japan)
    #[strum(serialize = "QZ")]
    QZ,

    /// Depth Sounder
    #[strum(serialize = "SD")]
    SD,

    /// Skytraq
    #[strum(serialize = "ST")]
    ST,

    /// Turn Indicator
    #[strum(serialize = "TI")]
    TI,

    /// Transducer
    #[strum(serialize = "YX")]
    YX,

    /// Weather Instrument
    #[strum(serialize = "WI")]
    WI,
}

impl Talker {
    /// Parses a two-byte ASCII talker ID without allocating.
    #[inline]
    pub(crate) const fn from_bytes(b: &[u8]) -> Option<Self> {
        match b {
            b"AI" => Some(Self::AI),
            b"AP" => Some(Self::AP),
            b"BD" => Some(Self::BD),
            b"CD" => Some(Self::CD),
            b"EC" => Some(Self::EC),
            b"GA" => Some(Self::GA),
            b"GB" => Some(Self::GB),
            b"GI" => Some(Self::GI),
            b"GL" => Some(Self::GL),
            b"GN" => Some(Self::GN),
            b"GP" => Some(Self::GP),
            b"GQ" => Some(Self::GQ),
            b"HC" => Some(Self::HC),
            b"HE" => Some(Self::HE),
            b"II" => Some(Self::II),
            b"IN" => Some(Self::IN),
            b"LC" => Some(Self::LC),
            b"PQ" => Some(Self::PQ),
            b"QZ" => Some(Self::QZ),
            b"SD" => Some(Self::SD),
            b"ST" => Some(Self::ST),
            b"TI" => Some(Self::TI),
            b"YX" => Some(Self::YX),
            b"WI" => Some(Self::WI),
            _ => None,
        }
    }
}

/// FAA mode indicator.
///
/// The mode indicator describes the quality and provenance of the position
/// solution reported in a sentence.
#[derive(Debug, Default, Clone, Copy, Hash, Eq, PartialEq, strum::EnumString, strum::AsRefStr)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum FaaMode {
    /// Autonomous position solution.
    #[strum(serialize = "Autonomous", serialize = "A")]
    Autonomous,

    /// Differential position solution.
    #[strum(serialize = "Differential", serialize = "D")]
    Differential,

    /// Estimated (dead-reckoning) position.
    #[strum(serialize = "Estimated", serialize = "E")]
    Estimated,

    /// RTK float solution.
    #[strum(serialize = "Rtk Float", serialize = "F")]
    RtkFloat,

    /// Manual input mode.
    #[strum(serialize = "Manual Input", serialize = "M")]
    ManualInput,

    /// Position is not valid.
    #[default]
    #[strum(serialize = "Not Valid", serialize = "N")]
    NotValid,

    /// Precise (RTK fixed) solution.
    #[strum(serialize = "Precise", serialize = "P")]
    Precise,

    /// RTK integer (fixed) solution.
    #[strum(serialize = "Rtk Integer", serialize = "R")]
    RtkInteger,

    /// Simulated position.
    #[strum(serialize = "Simulator", serialize = "S")]
    Simulator,

    /// Quectel-specific mode indicator.
    #[strum(serialize = "Quectel Querk", serialize = "U")]
    QuectelQuerk,
}
impl FaaMode {
    /// Parses a single-byte FAA mode code (`A`, `D`, `E`, `F`, `M`, `N`, `P`,
    /// `R`, `S`, `U`).
    #[inline]
    pub(crate) const fn from_byte(b: u8) -> Option<Self> {
        match b {
            b'A' => Some(Self::Autonomous),
            b'D' => Some(Self::Differential),
            b'E' => Some(Self::Estimated),
            b'F' => Some(Self::RtkFloat),
            b'M' => Some(Self::ManualInput),
            b'N' => Some(Self::NotValid),
            b'P' => Some(Self::Precise),
            b'R' => Some(Self::RtkInteger),
            b'S' => Some(Self::Simulator),
            b'U' => Some(Self::QuectelQuerk),
            _ => None,
        }
    }

    /// Parses a single-byte GNS FAA mode code (also mapping `'V'` to
    /// `NotValid`).
    #[inline]
    pub(crate) const fn from_gns_byte(b: u8) -> Option<Self> {
        match b {
            b'V' => Some(Self::NotValid),
            _ => Self::from_byte(b),
        }
    }
}

impl TryFrom<&char> for FaaMode {
    type Error = RaxNmeaError;
    fn try_from(s: &char) -> Result<Self, Self::Error> {
        match *s {
            'A' => Ok(Self::Autonomous),
            'D' => Ok(Self::Differential),
            'E' => Ok(Self::Estimated),
            'F' => Ok(Self::RtkFloat),
            'M' => Ok(Self::ManualInput),
            'N' | 'V' => Ok(Self::NotValid),
            'P' => Ok(Self::Precise),
            'R' => Ok(Self::RtkInteger),
            'S' => Ok(Self::Simulator),
            'U' => Ok(Self::QuectelQuerk),

            _ => Err(RaxNmeaError::UnknownFaaMode(s.to_string().into())),
        }
    }
}

/// GNSS system identifier.
///
/// Used by sentences that report the constellation a satellite or signal
/// belongs to.
#[derive(Debug, Clone, Copy, Hash, Eq, PartialEq, strum::EnumString, strum::AsRefStr)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum SystemId {
    /// Global Positioning System (GPS).
    #[strum(serialize = "GPS", serialize = "G", serialize = "1")]
    GPS = 1,

    /// GLONASS.
    #[strum(serialize = "GLONASS", serialize = "L", serialize = "2")]
    GLONASS = 2,

    /// Galileo.
    #[strum(serialize = "Galileo", serialize = "A", serialize = "3")]
    Galileo = 3,

    /// BeiDou Navigation Satellite System (BDS).
    #[strum(serialize = "BDS", serialize = "B", serialize = "4")]
    BDS = 4,

    /// Quasi-Zenith Satellite System (QZSS).
    #[strum(serialize = "QZSS", serialize = "Q", serialize = "5")]
    QZSS = 5,

    /// Navigation with Indian Constellation (NavIC).
    #[strum(serialize = "NavIC", serialize = "I", serialize = "6")]
    NavIC = 6,
}

impl SystemId {
    /// Parses a single-byte GNSS system identifier (`1`..=`6`, `G`, `L`, `A`,
    /// `B`, `Q`, `I`).
    #[inline]
    pub(crate) const fn from_byte(b: u8) -> Option<Self> {
        match b {
            b'1' | b'G' => Some(Self::GPS),
            b'2' | b'L' => Some(Self::GLONASS),
            b'3' | b'A' => Some(Self::Galileo),
            b'4' | b'B' => Some(Self::BDS),
            b'5' | b'Q' => Some(Self::QZSS),
            b'6' | b'I' => Some(Self::NavIC),
            _ => None,
        }
    }
}

/// Validity status reported by a sentence.
#[derive(
    Debug, Clone, Copy, Hash, Eq, PartialEq, PartialOrd, Ord, strum::EnumString, strum::AsRefStr,
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Status {
    /// Data is valid.
    #[strum(serialize = "Valid", serialize = "A")]
    Valid,

    /// Data is not valid.
    #[strum(serialize = "Invalid", serialize = "V")]
    Invalid,
}

impl Status {
    /// Parses a single-byte validity status (`A` or `V`).
    #[inline]
    pub(crate) const fn from_byte(b: u8) -> Option<Self> {
        match b {
            b'A' => Some(Self::Valid),
            b'V' => Some(Self::Invalid),
            _ => None,
        }
    }
}

/// Fixed-capacity, stack-allocated vector for bounded NMEA fields.
///
/// Stores up to `N` elements inline without heap allocation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FixedVec<T, const N: usize> {
    buf: [T; N],
    len: u8,
}

impl<T: Copy + Default, const N: usize> FixedVec<T, N> {
    const _CHECK_CAP: () = assert!(N <= u8::MAX as usize, "FixedVec capacity must fit in u8");

    /// Creates an empty [`FixedVec`].
    #[inline]
    pub fn new() -> Self {
        let () = Self::_CHECK_CAP;
        Self {
            buf: [T::default(); N],
            len: 0,
        }
    }

    /// Appends `val` if capacity remains, returning `true` on success.
    #[inline]
    pub fn push(&mut self, val: T) -> bool {
        let idx = usize::from(self.len);
        if idx < N {
            self.buf[idx] = val;
            self.len += 1;
            true
        } else {
            false
        }
    }
}

impl<T, const N: usize> FixedVec<T, N> {
    /// Returns the stored elements as a slice.
    #[inline]
    pub fn as_slice(&self) -> &[T] { &self.buf[..usize::from(self.len)] }

    /// Returns the number of stored elements.
    #[inline]
    pub fn len(&self) -> usize { usize::from(self.len) }

    /// Returns `true` if no elements are stored.
    #[inline]
    pub const fn is_empty(&self) -> bool { self.len == 0 }

    /// Returns the maximum capacity `N`.
    #[inline]
    pub const fn capacity(&self) -> usize { N }
}

impl<T: Copy + Default, const N: usize> Default for FixedVec<T, N> {
    #[inline]
    fn default() -> Self { Self::new() }
}

impl<T, const N: usize> Deref for FixedVec<T, N> {
    type Target = [T];

    #[inline]
    fn deref(&self) -> &[T] { self.as_slice() }
}

impl<T, const N: usize> AsRef<[T]> for FixedVec<T, N> {
    #[inline]
    fn as_ref(&self) -> &[T] { self.as_slice() }
}

impl<T: Debug, const N: usize> Debug for FixedVec<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

impl<'a, T, const N: usize> IntoIterator for &'a FixedVec<T, N> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter { self.as_slice().iter() }
}

impl<T: PartialEq, const N: usize> PartialEq<[T]> for FixedVec<T, N> {
    fn eq(&self, other: &[T]) -> bool { self.as_slice() == other }
}

impl<T: PartialEq, const N: usize> PartialEq<&[T]> for FixedVec<T, N> {
    fn eq(&self, other: &&[T]) -> bool { self.as_slice() == *other }
}

#[cfg(feature = "serde")]
impl<T: Serialize, const N: usize> Serialize for FixedVec<T, N> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_seq(self.as_slice())
    }
}

#[cfg(feature = "serde")]
impl<'de, T: Copy + Default + Deserialize<'de>, const N: usize> Deserialize<'de>
    for FixedVec<T, N>
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct FixedVecVisitor<T, const N: usize>(core::marker::PhantomData<T>);

        impl<'de, T: Copy + Default + Deserialize<'de>, const N: usize> serde::de::Visitor<'de>
            for FixedVecVisitor<T, N>
        {
            type Value = FixedVec<T, N>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "a sequence of at most {N} elements")
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::SeqAccess<'de>,
            {
                let mut out = FixedVec::new();
                while let Some(elem) = seq.next_element()? {
                    if !out.push(elem) {
                        return Err(serde::de::Error::invalid_length(N + 1, &"fewer elements"));
                    }
                }
                Ok(out)
            }
        }

        deserializer.deserialize_seq(FixedVecVisitor(core::marker::PhantomData))
    }
}

#[derive(Clone, PartialEq, Eq)]
enum SmallVecInner<T, const N: usize> {
    Inline { buf: [T; N], len: u8 },
    Heap(Vec<T>),
}

/// Inline-first vector that stores up to `N` elements on the stack and spills
/// to the heap only if more than `N` elements are pushed.
#[derive(Clone, PartialEq, Eq)]
pub struct SmallVec<T, const N: usize>(SmallVecInner<T, N>);

impl<T: Copy + Default, const N: usize> SmallVec<T, N> {
    const _CHECK_CAP: () = assert!(
        N <= u8::MAX as usize,
        "SmallVec inline capacity must fit in u8"
    );

    /// Creates an empty [`SmallVec`].
    #[inline]
    pub fn new() -> Self {
        let () = Self::_CHECK_CAP;
        Self(SmallVecInner::Inline {
            buf: [T::default(); N],
            len: 0,
        })
    }

    /// Appends `val`, spilling to a heap [`Vec`] if inline capacity `N` is
    /// exceeded.
    #[inline]
    pub fn push(&mut self, val: T) {
        match &mut self.0 {
            SmallVecInner::Inline { buf, len } => {
                let idx = usize::from(*len);
                if idx < N {
                    buf[idx] = val;
                    *len += 1;
                } else {
                    let mut vec = Vec::with_capacity(N * 2 + 1);
                    vec.extend_from_slice(&buf[..idx]);
                    vec.push(val);
                    self.0 = SmallVecInner::Heap(vec);
                }
            }
            SmallVecInner::Heap(vec) => vec.push(val),
        }
    }
}

impl<T, const N: usize> SmallVec<T, N> {
    /// Returns the stored elements as a slice.
    #[inline]
    pub fn as_slice(&self) -> &[T] {
        match &self.0 {
            SmallVecInner::Inline { buf, len } => &buf[..usize::from(*len)],
            SmallVecInner::Heap(vec) => vec.as_slice(),
        }
    }

    /// Returns the number of stored elements.
    #[inline]
    pub fn len(&self) -> usize { self.as_slice().len() }

    /// Returns `true` if no elements are stored.
    #[inline]
    pub fn is_empty(&self) -> bool { self.as_slice().is_empty() }
}

impl<T: Copy + Default, const N: usize> Default for SmallVec<T, N> {
    #[inline]
    fn default() -> Self { Self::new() }
}

impl<T, const N: usize> Deref for SmallVec<T, N> {
    type Target = [T];

    #[inline]
    fn deref(&self) -> &[T] { self.as_slice() }
}

impl<T, const N: usize> AsRef<[T]> for SmallVec<T, N> {
    #[inline]
    fn as_ref(&self) -> &[T] { self.as_slice() }
}

impl<T: Debug, const N: usize> Debug for SmallVec<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

impl<'a, T, const N: usize> IntoIterator for &'a SmallVec<T, N> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter { self.as_slice().iter() }
}

impl<T: PartialEq, const N: usize> PartialEq<[T]> for SmallVec<T, N> {
    fn eq(&self, other: &[T]) -> bool { self.as_slice() == other }
}

impl<T: PartialEq, const N: usize> PartialEq<&[T]> for SmallVec<T, N> {
    fn eq(&self, other: &&[T]) -> bool { self.as_slice() == *other }
}

#[cfg(feature = "serde")]
impl<T: Serialize, const N: usize> Serialize for SmallVec<T, N> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_seq(self.as_slice())
    }
}

#[cfg(feature = "serde")]
impl<'de, T: Copy + Default + Deserialize<'de>, const N: usize> Deserialize<'de>
    for SmallVec<T, N>
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct SmallVecVisitor<T, const N: usize>(core::marker::PhantomData<T>);

        impl<'de, T: Copy + Default + Deserialize<'de>, const N: usize> serde::de::Visitor<'de>
            for SmallVecVisitor<T, N>
        {
            type Value = SmallVec<T, N>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a sequence")
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::SeqAccess<'de>,
            {
                let mut out = SmallVec::new();
                while let Some(elem) = seq.next_element()? {
                    out.push(elem);
                }
                Ok(out)
            }
        }

        deserializer.deserialize_seq(SmallVecVisitor(core::marker::PhantomData))
    }
}

#[derive(Clone)]
enum SmallStringInner {
    Inline { buf: [u8; 15], len: u8 },
    Heap(Box<str>),
}

/// Compact string that stores up to 15 UTF-8 bytes inline without heap
/// allocation, falling back to `Box<str>` for longer strings.
#[derive(Clone)]
pub struct SmallString(SmallStringInner);

impl SmallString {
    /// Creates a [`SmallString`] from `s` without allocating when `s.len() <=
    /// 15`.
    #[inline]
    pub fn from_str_slice(s: &str) -> Self {
        let bytes = s.as_bytes();
        if bytes.len() <= 15 {
            let mut buf = [0_u8; 15];
            match bytes {
                [] => {}
                [a] => buf[0] = *a,
                [a, b] => {
                    buf[0] = *a;
                    buf[1] = *b;
                }
                [a, b, c] => {
                    buf[0] = *a;
                    buf[1] = *b;
                    buf[2] = *c;
                }
                [a, b, c, d] => {
                    buf[0] = *a;
                    buf[1] = *b;
                    buf[2] = *c;
                    buf[3] = *d;
                }
                _ => buf[..bytes.len()].copy_from_slice(bytes),
            }
            Self(SmallStringInner::Inline {
                buf,
                len: bytes.len() as u8,
            })
        } else {
            Self(SmallStringInner::Heap(Box::from(s)))
        }
    }

    /// Returns the string contents as `&str`.
    #[inline]
    pub fn as_str(&self) -> &str {
        match &self.0 {
            SmallStringInner::Inline { buf, len } => {
                core::str::from_utf8(&buf[..usize::from(*len)]).unwrap_or("")
            }
            SmallStringInner::Heap(s) => s,
        }
    }
}

impl Default for SmallString {
    #[inline]
    fn default() -> Self { Self::from_str_slice("") }
}

impl Deref for SmallString {
    type Target = str;

    #[inline]
    fn deref(&self) -> &str { self.as_str() }
}

impl AsRef<str> for SmallString {
    #[inline]
    fn as_ref(&self) -> &str { self.as_str() }
}

impl PartialEq for SmallString {
    #[inline]
    fn eq(&self, other: &Self) -> bool { self.as_str() == other.as_str() }
}

impl Eq for SmallString {}

impl Hash for SmallString {
    #[inline]
    fn hash<H>(&self, state: &mut H)
    where
        H: Hasher,
    {
        self.as_str().hash(state);
    }
}

impl PartialEq<str> for SmallString {
    #[inline]
    fn eq(&self, other: &str) -> bool { self.as_str() == other }
}

impl PartialEq<&str> for SmallString {
    #[inline]
    fn eq(&self, other: &&str) -> bool { self.as_str() == *other }
}

impl Debug for SmallString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { Debug::fmt(self.as_str(), f) }
}

impl Display for SmallString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.as_str()) }
}

impl FromStr for SmallString {
    type Err = Infallible;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> { Ok(Self::from_str_slice(s)) }
}

impl From<&str> for SmallString {
    #[inline]
    fn from(s: &str) -> Self { Self::from_str_slice(s) }
}

#[cfg(feature = "serde")]
impl Serialize for SmallString {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for SmallString {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct SmallStringVisitor;

        impl serde::de::Visitor<'_> for SmallStringVisitor {
            type Value = SmallString;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string")
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(SmallString::from_str_slice(v))
            }
        }

        deserializer.deserialize_str(SmallStringVisitor)
    }
}
