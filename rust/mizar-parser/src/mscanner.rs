//! The declarations of base/mscanner.pas that the article tree and its
//! writer use: the correctness condition and property kinds with their
//! names, the homonymic built-in symbol numbers and the placeholder names.
//! The scanner interface of mscanner.pas itself is not ported here.

/// CorrectnessKind
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CorrectnessKind {
    SyCorrectness,
    SyCoherence,
    SyCompatibility,
    SyConsistency,
    SyExistence,
    SyUniqueness,
    SyReducibility,
}

impl CorrectnessKind {
    /// All kinds in their Pascal (ordinal) order.
    pub const ALL: [CorrectnessKind; 7] = [
        CorrectnessKind::SyCorrectness,
        CorrectnessKind::SyCoherence,
        CorrectnessKind::SyCompatibility,
        CorrectnessKind::SyConsistency,
        CorrectnessKind::SyExistence,
        CorrectnessKind::SyUniqueness,
        CorrectnessKind::SyReducibility,
    ];

    /// CorrectnessKind(aNr)
    pub fn from_ordinal(nr: i32) -> CorrectnessKind {
        CorrectnessKind::ALL[nr as usize]
    }

    /// CorrectnessName[self]
    pub fn name(self) -> &'static [u8] {
        CORRECTNESS_NAME[self as usize]
    }
}

/// CorrectnessName
pub const CORRECTNESS_NAME: [&[u8]; 7] = [
    b"correctness",
    b"coherence",
    b"compatibility",
    b"consistency",
    b"existence",
    b"uniqueness",
    b"reducibility",
];

/// PropertyKind
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PropertyKind {
    SErrProperty,
    SySymmetry,
    SyReflexivity,
    SyIrreflexivity,
    SyAssociativity,
    SyTransitivity,
    SyCommutativity,
    SyConnectedness,
    SyAsymmetry,
    SyIdempotence,
    SyInvolutiveness,
    SyProjectivity,
    SySethood,
    SyAbstractness,
}

impl PropertyKind {
    /// All kinds in their Pascal (ordinal) order.
    pub const ALL: [PropertyKind; 14] = [
        PropertyKind::SErrProperty,
        PropertyKind::SySymmetry,
        PropertyKind::SyReflexivity,
        PropertyKind::SyIrreflexivity,
        PropertyKind::SyAssociativity,
        PropertyKind::SyTransitivity,
        PropertyKind::SyCommutativity,
        PropertyKind::SyConnectedness,
        PropertyKind::SyAsymmetry,
        PropertyKind::SyIdempotence,
        PropertyKind::SyInvolutiveness,
        PropertyKind::SyProjectivity,
        PropertyKind::SySethood,
        PropertyKind::SyAbstractness,
    ];

    /// PropertyKind(aNr)
    pub fn from_ordinal(nr: i32) -> PropertyKind {
        PropertyKind::ALL[nr as usize]
    }

    /// PropertyName[self]
    pub fn name(self) -> &'static [u8] {
        PROPERTY_NAME[self as usize]
    }
}

/// PropertyName
pub const PROPERTY_NAME: [&[u8]; 14] = [
    b"",
    b"symmetry",
    b"reflexivity",
    b"irreflexivity",
    b"associativity",
    b"transitivity",
    b"commutativity",
    b"connectedness",
    b"asymmetry",
    b"idempotence",
    b"involutiveness",
    b"projectivity",
    b"sethood",
    b"abstractness",
];

/// Homonymic selector symbol "strict" (StrictSym).
pub const STRICT_SYM: i32 = 1;
/// Homonymic mode symbol 'set' (SetSym).
pub const SET_SYM: i32 = 1;
/// Homonymic predicate symbol '=' (EqualitySym).
pub const EQUALITY_SYM: i32 = 1;
/// Homonymic circumfix symbols '[' ']' (SquareBracket).
pub const SQUARE_BRACKET: i32 = 1;
/// Homonymic circumfix symbols '{' '}' (CurlyBracket).
pub const CURLY_BRACKET: i32 = 2;
/// Homonymic circumfix symbols '(' ')' (RoundedBracket).
pub const ROUNDED_BRACKET: i32 = 3;

/// PlaceHolderName: array[1..10]; index 0 here is PlaceHolderName[1].
pub const PLACE_HOLDER_NAME: [&[u8]; 10] = [
    b"$1", b"$2", b"$3", b"$4", b"$5", b"$6", b"$7", b"$8", b"$9", b"$10",
];
