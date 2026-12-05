//! The objects of kernel/justhan.pas the analyzer builds: the inference
//! (InferenceObj) with its references, and the iterative equality step
//! (IterStepObj). The checking of references (CollectRef, InsertRef) is
//! the checker's and is not ported.

use crate::correl::Trm;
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
