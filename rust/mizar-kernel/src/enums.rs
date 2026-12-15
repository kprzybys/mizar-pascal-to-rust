// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! ConstructorsKind of kernel/enums.pas and PropertyKind of
//! base/mscanner.pas.

/// ConstructorsKind, in the Pascal enumeration order (which is the order
/// of the Constr tables and of their output).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstructorsKind {
    Mode,
    StructMode,
    Attribute,
    Predicate,
    Functor,
    Selector,
    Aggregate,
}

pub const ALL_CONSTRUCTORS_KINDS: [ConstructorsKind; 7] = [
    ConstructorsKind::Mode,
    ConstructorsKind::StructMode,
    ConstructorsKind::Attribute,
    ConstructorsKind::Predicate,
    ConstructorsKind::Functor,
    ConstructorsKind::Selector,
    ConstructorsKind::Aggregate,
];

impl ConstructorsKind {
    /// Ord
    pub fn index(self) -> usize {
        self as usize
    }

    /// TypedConstrKinds: the kinds with a ConstrTypObj (fConstrTyp)
    pub fn is_typed(self) -> bool {
        matches!(
            self,
            ConstructorsKind::Functor
                | ConstructorsKind::Mode
                | ConstructorsKind::Attribute
                | ConstructorsKind::Aggregate
                | ConstructorsKind::Selector
        )
    }
}

/// ConstructorRepr
pub fn constructor_repr(kind: ConstructorsKind) -> u8 {
    match kind {
        ConstructorsKind::Mode => b'M',
        ConstructorsKind::StructMode => b'L',
        ConstructorsKind::Attribute => b'V',
        ConstructorsKind::Predicate => b'R',
        ConstructorsKind::Functor => b'K',
        ConstructorsKind::Selector => b'U',
        ConstructorsKind::Aggregate => b'G',
    }
}

/// ConstructorKind: 'G' and 'J' are both coAggregate; anything else is
/// the run-time error 2211.
pub fn constructor_kind(c: u8) -> ConstructorsKind {
    match c {
        b'M' => ConstructorsKind::Mode,
        b'L' => ConstructorsKind::StructMode,
        b'V' => ConstructorsKind::Attribute,
        b'R' => ConstructorsKind::Predicate,
        b'K' => ConstructorsKind::Functor,
        b'U' => ConstructorsKind::Selector,
        b'G' | b'J' => ConstructorsKind::Aggregate,
        _ => panic!("RunTimeError 2211: ConstructorKind of {c}"),
    }
}

/// PropertyKind (base/mscanner.pas), in the enumeration order. A set of
/// them (PropertySet) is a bit mask indexed by `PropertyKind as u16`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyKind {
    ErrProperty,
    Symmetry,
    Reflexivity,
    Irreflexivity,
    Associativity,
    Transitivity,
    Commutativity,
    Connectedness,
    Asymmetry,
    Idempotence,
    Involutiveness,
    Projectivity,
    Sethood,
    Abstractness,
}

pub const ALL_PROPERTY_KINDS: [PropertyKind; 14] = [
    PropertyKind::ErrProperty,
    PropertyKind::Symmetry,
    PropertyKind::Reflexivity,
    PropertyKind::Irreflexivity,
    PropertyKind::Associativity,
    PropertyKind::Transitivity,
    PropertyKind::Commutativity,
    PropertyKind::Connectedness,
    PropertyKind::Asymmetry,
    PropertyKind::Idempotence,
    PropertyKind::Involutiveness,
    PropertyKind::Projectivity,
    PropertyKind::Sethood,
    PropertyKind::Abstractness,
];

/// PropertySet
pub type PropertySet = u16;

pub fn prop_bit(p: PropertyKind) -> PropertySet {
    1 << (p as u16)
}

/// NotationKind, in the Pascal enumeration order
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotationKind {
    Mode,
    StructMode,
    Attribute,
    Predicate,
    Functor,
    Selector,
    Aggregate,
    ForgetFunctor,
}

pub const ALL_NOTATION_KINDS: [NotationKind; 8] = [
    NotationKind::Mode,
    NotationKind::StructMode,
    NotationKind::Attribute,
    NotationKind::Predicate,
    NotationKind::Functor,
    NotationKind::Selector,
    NotationKind::Aggregate,
    NotationKind::ForgetFunctor,
];

impl NotationKind {
    pub fn index(self) -> usize {
        self as usize
    }
}

/// NotatKind: the notation kind of a pattern kind character
pub fn notat_kind(c: u8) -> NotationKind {
    match c {
        b'K' => NotationKind::Functor,
        b'V' => NotationKind::Attribute,
        b'M' => NotationKind::Mode,
        b'R' => NotationKind::Predicate,
        b'L' => NotationKind::StructMode,
        b'G' => NotationKind::Aggregate,
        b'U' => NotationKind::Selector,
        b'J' => NotationKind::ForgetFunctor,
        _ => panic!("RunTimeError 2214: NotatKind of {c}"),
    }
}
