// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The objects of kernel/justhan.pas the analyzer builds: the inference
//! (InferenceObj) with its references, and the iterative equality step
//! (IterStepObj). For the checker stage (step 2a-1): ReferNbrLoad and
//! the library theorems (OrdTheorem, DefTheorem). For the preparator
//! (step 2a-2): the collecting of the referenced formulas (CollectRef1,
//! InsertRef into Reference, RefPos, PremNbr, InferOK).

use crate::correl::{Frm, Trm};
use crate::inout::ParInStream;
use crate::lexicon::{IK_ERROR, IK_FRM_VERUM};
use crate::limits::MAX_PREM_NBR;
use crate::Kernel;
use mizar_parser::mobjects::{BinIntFunc, IntTriplet};
use mizar_parser::Position;

/// TReference descendants (nRefSort 'l', 't', 'd')
#[derive(Clone, Debug)]
pub enum Reference {
    /// TPrivateReference
    Private {
        lab_nr: i32,
        lab_id: i32,
        pos: Position,
    },
    /// TTheoremReference
    Theorem {
        article_nr: i32,
        theo_nr: i32,
        pos: Position,
    },
    /// TDefinitionReference
    Definition {
        article_nr: i32,
        def_nr: i32,
        pos: Position,
    },
}

/// InferenceObj
#[derive(Clone, Debug, Default)]
pub struct Inference {
    /// nInferSort (ikInfBy, ikInfFrom, ikError, ikBlcIgnoreProof, ...)
    pub infer_sort: u8,
    pub sch_file_nr: i32,
    pub scheme_nr: i32,
    pub linked: bool,
    pub references: Vec<Reference>,
    pub pos: Position,
}

/// IterStepObj
#[derive(Clone, Debug)]
pub struct IterStep {
    pub inference: Inference,
    pub equated_trm: Trm,
}

/// SntRefItem: a library theorem (fKey is (article number, number))
#[derive(Clone, Debug)]
pub struct SntRef {
    pub key: (i32, i32),
    pub snt: Option<Frm>,
}

/// IntPairKeyCollection.Insert (MSortedCollection, Duplicates false): an
/// item whose key is present is not inserted
pub fn insert_by_key<T>(items: &mut Vec<T>, key: impl Fn(&T) -> (i32, i32), item: T) {
    let k = key(&item);
    if let Err(i) = items.binary_search_by(|x| key(x).cmp(&k)) {
        items.insert(i, item);
    }
}

/// ReferNbrLoad: Init, Assign(0,0,0), then the triples X1 X2 Y (each
/// after a word) up to the word ';' of InFile
pub fn refer_nbr_load(f: &mut ParInStream) -> BinIntFunc {
    let mut r = BinIntFunc::default();
    r.assign(0, 0, 0);
    f.in_word();
    while f.kind != b';' {
        let x1 = f.in_int();
        let x2 = f.in_int();
        let y = f.in_int();
        r.insert(IntTriplet { x1, x2, y });
        f.in_word();
    }
    r
}

impl Reference {
    /// RefPos
    pub fn pos(&self) -> Position {
        match self {
            Reference::Private { pos, .. }
            | Reference::Theorem { pos, .. }
            | Reference::Definition { pos, .. } => *pos,
        }
    }
}

/// EqRefs: the same reference (the same kind and numbers; the
/// positions are not compared)
pub fn eq_refs(r1: &Reference, r2: &Reference) -> bool {
    match (r1, r2) {
        (Reference::Private { lab_nr: a, .. }, Reference::Private { lab_nr: b, .. }) => a == b,
        (
            Reference::Theorem {
                article_nr: a1,
                theo_nr: n1,
                ..
            },
            Reference::Theorem {
                article_nr: a2,
                theo_nr: n2,
                ..
            },
        )
        | (
            Reference::Definition {
                article_nr: a1,
                def_nr: n1,
                ..
            },
            Reference::Definition {
                article_nr: a2,
                def_nr: n2,
                ..
            },
        ) => a1 == a2 && n1 == n2,
        _ => false,
    }
}

/// IntPairKeyCollection.FirstThat(X): the first item whose key is (X, _)
pub fn first_that<T>(items: &[T], key: impl Fn(&T) -> (i32, i32), x: i32) -> Option<&T> {
    items.iter().find(|i| key(i).0 == x)
}

/// IntPairKeyCollection.ObjectOf(X, Y)
pub fn object_of<T>(items: &[T], key: impl Fn(&T) -> (i32, i32), x: i32, y: i32) -> Option<usize> {
    items.binary_search_by(|i| key(i).cmp(&(x, y))).ok()
}

impl Kernel {
    /// PremNbr:=0; InferOK:=true (Reference and RefPos emptied)
    pub fn start_refs(&mut self) {
        self.prem_nbr = 0;
        self.infer_ok = true;
        self.reference.clear();
        self.ref_pos.clear();
    }

    /// InsertRef
    pub fn insert_ref(&mut self, pos: Position, snt: &Frm) {
        if snt.sort == IK_ERROR {
            self.infer_ok = false;
        }
        if (self.prem_nbr as usize) < MAX_PREM_NBR {
            self.prem_nbr += 1;
            self.reference.push(snt.clone());
            self.ref_pos.push(pos);
        } else if self.infer_ok {
            self.infer_ok = false;
            self.error(pos, 473);
        }
    }

    /// TReference.CollectRef1 (the library references: CollectRef)
    pub fn collect_ref1(&mut self, r: &Reference) {
        match *r {
            Reference::Private { lab_nr, pos, .. } => {
                let snt = self.propositions.get_labeled(lab_nr).sentence.clone();
                self.insert_ref(pos, &snt);
            }
            Reference::Theorem {
                article_nr,
                theo_nr,
                pos,
            } => self.collect_library_ref(false, article_nr, theo_nr, pos),
            Reference::Definition {
                article_nr,
                def_nr,
                pos,
            } => self.collect_library_ref(true, article_nr, def_nr, pos),
        }
    }

    /// TTheoremReference.CollectRef (OrdTheorem) and
    /// TDefinitionReference.CollectRef (DefTheorem)
    fn collect_library_ref(&mut self, def: bool, article_nr: i32, nr: i32, pos: Position) {
        if article_nr == 0 {
            self.infer_ok = false;
            return;
        }
        let list = if def {
            &self.def_theorem
        } else {
            &self.ord_theorem
        };
        if first_that(list, |t| t.key, article_nr).is_none() {
            self.error(pos, 190);
            self.infer_ok = false;
            return;
        }
        let snt = object_of(list, |t| t.key, article_nr, nr)
            .map(|i| list[i].snt.as_ref().expect("fSnt is nil"));
        match snt {
            Some(f) if f.sort != IK_FRM_VERUM => {
                let f = f.clone();
                self.insert_ref(pos, &f);
            }
            _ => {
                self.error(pos, 192);
                self.infer_ok = false;
            }
        }
    }

    /// ChInferObj.CollectRefs (mizprep)
    pub fn collect_refs(&mut self, inf: &Inference) {
        for r in &inf.references {
            self.collect_ref1(r);
        }
    }
}
