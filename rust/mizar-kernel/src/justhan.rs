//! The objects of kernel/justhan.pas the analyzer builds: the inference
//! (InferenceObj) with its references, and the iterative equality step
//! (IterStepObj). For the checker stage (step 2a-1): ReferNbrLoad and
//! the library theorems (OrdTheorem, DefTheorem). The checking of
//! references (CollectRef, InsertRef) is not ported yet.

use crate::correl::{Frm, Trm};
use crate::inout::ParInStream;
use mizar_parser::mobjects::{BinIntFunc, IntTriplet};
use mizar_parser::Position;

/// TReference descendants (nRefSort 'l', 't', 'd')
#[derive(Clone, Debug)]
pub enum Reference {
    /// TPrivateReference
    Private { lab_nr: i32, lab_id: i32, pos: Position },
    /// TTheoremReference
    Theorem { article_nr: i32, theo_nr: i32, pos: Position },
    /// TDefinitionReference
    Definition { article_nr: i32, def_nr: i32, pos: Position },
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
