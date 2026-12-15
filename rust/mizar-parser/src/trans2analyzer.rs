// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/trans2analyzer.pas, the transfer stage of the verifier:
//! Transfer2AnalyserObj (a BlockAndItemObj) walks the article read from
//! the .msx file and writes the .par file (MizOutStream, the global
//! OutFile of inout.pas) for the analyser, counts the library references
//! (TheoReferNbr, DefReferNbr, SchReferNbr) and writes them to the .ref
//! file, and fills the pragma tables (InsertPragma, CompletePragmas).
//! Transfer2ExporterObj, its descendant run by the exporter, writes the
//! .par file without proofs and statements, and no .ref file.
//!
//! Both are `Transfer2Analyser`; `exporter` set makes it a
//! Transfer2ExporterObj, whose overriding methods are the `t2e_` methods
//! (the `t2a_` methods are those of Transfer2AnalyserObj, which they call
//! for `inherited`). The unit-level variables (gConstVarNbr,
//! gSchemeDemonstration) and the globals the stage writes (OutFile,
//! gFormatsColl, the reference counters, the pragma tables, CurPos) are
//! fields of it or passed to the entry functions `transfer2_analyzer` and
//! `transfer2_exporter`.

use crate::abstract_syntax::{
    Adjective, Formula, QualifiedSegment, ReservedDscrType, Term, Type, VariableKind,
};
use crate::block_and_item::{self as bi, BlockAndItem, BlockAndItemObj};
use crate::errhan::Errors;
use crate::first_identification::read_ms_miz_article;
use crate::formats::Formats;
use crate::inout::MizOutStream;
use crate::lexicon::*;
use crate::mobjects::BinIntFunc;
use crate::pragmas::{canceled_pragma, PragmaTables};
use crate::syntax::{BlockKind, ExpKind, ItemKind};
use crate::within_expr::{self as we, WithinExpr};
use crate::wsm::*;
use mizar_scanner::Position;
use std::io;

/// InfFirstLetter: the letter of each InferenceKind.
const INF_FIRST_LETTER: [u8; 5] = [b'?', b'\'', b'"', b'/', b'i'];

/// MSLabelPtr(aLab)^: the MS fields of a label (a LabelObj panics).
fn ms_label(lab: &Label) -> MsLabel {
    lab.ms.expect("MSLabelPtr of a LabelObj")
}

/// MSLocusPtr(aLocus)^.nVarNr
fn locus_var_nr(locus: &Locus) -> i32 {
    locus.ms.expect("MSLocusPtr of a LocusObj").var_nr
}

/// nPredNr and nRightArgs of a RightSideOfPredicativeFormulaObj or a
/// PredicativeFormulaObj (its descendant): the casts of StoreFormula.
fn right_side(frm: &Formula) -> (i32, &[Term]) {
    match frm {
        Formula::Predicative {
            pred_nr,
            right_args,
            ..
        }
        | Formula::RightSideOfPredicative {
            pred_nr,
            right_args,
            ..
        } => (*pred_nr, right_args),
        _ => panic!("RightSideOfPredicativeFormulaPtr of another formula"),
    }
}

/// The loci of a pattern in the order StoreFormat writes them.
fn locus_list(args: &[Locus]) -> impl Iterator<Item = i32> + '_ {
    args.iter().map(locus_var_nr)
}

/// CheckClusterTermObj: reports choice (224) and Fraenkel (225) terms in
/// the term of a functorial cluster and makes them error terms. Pascal
/// only changes nTermSort of the object, so the term is then walked and
/// written as an error term; here it is replaced by one.
struct CheckClusterTerm<'a> {
    err: &'a mut Errors,
}

impl WithinExpr for CheckClusterTerm<'_> {
    fn process_term(&mut self, trm: &mut Term) {
        match trm {
            Term::Choice { pos, .. } => {
                let pos = *pos;
                self.err.error(pos, 224);
                *trm = Term::incorrect_term(pos);
            }
            Term::Fraenkel { pos, .. } => {
                let pos = *pos;
                self.err.error(pos, 225);
                *trm = Term::incorrect_term(pos);
            }
            _ => {}
        }
        we::process_term(self, trm);
    }
}

/// Transfer2AnalyserBlockObj
#[derive(Clone, Copy, Debug)]
pub struct Transfer2AnalyserBlock {
    /// nBlockKind
    pub block_kind: BlockKind,
    /// nConstVarNbr: gConstVarNbr when the block was entered
    pub const_var_nbr: i32,
}

/// Transfer2AnalyserObj, or Transfer2ExporterObj with `exporter`.
pub struct Transfer2Analyser<'a> {
    bi: BlockAndItemObj<Transfer2AnalyserBlock>,
    /// nTextProper
    text_proper: WsTextProper,
    /// Transfer2ExporterObj
    exporter: bool,
    /// gSchemeDemonstration (Transfer2ExporterObj)
    scheme_demonstration: bool,
    /// gConstVarNbr
    const_var_nbr: i32,
    /// OutFile
    pub out_file: MizOutStream,
    /// TheoReferNbr (justhan)
    pub theo_refer_nbr: BinIntFunc,
    /// DefReferNbr (justhan)
    pub def_refer_nbr: BinIntFunc,
    /// SchReferNbr (schemhan)
    pub sch_refer_nbr: BinIntFunc,
    /// The error file (errhan)
    err: &'a mut Errors,
    /// gFormatsColl
    formats: &'a mut Formats,
    /// The tables of pragmas.pas
    pragmas: &'a mut PragmaTables,
}

/// The files and globals the stage uses.
pub struct TransferFiles<'a> {
    /// EnvFileName (.msx, .frx are read from it)
    pub env_file_name: &'a str,
    /// MizFileName (.par, .ref are written to it)
    pub miz_file_name: &'a str,
    pub err: &'a mut Errors,
    pub formats: &'a mut Formats,
    pub pragmas: &'a mut PragmaTables,
}

impl<'a> Transfer2Analyser<'a> {
    /// Transfer2AnalyserObj.Init (Transfer2ExporterObj.Init with
    /// `exporter`): loads the formats from EnvFileName.frx and opens
    /// MizFileName.par.
    pub fn new(
        ms_text_proper: WsTextProper,
        exporter: bool,
        files: TransferFiles<'a>,
    ) -> io::Result<Transfer2Analyser<'a>> {
        let mut theo_refer_nbr = BinIntFunc::default();
        theo_refer_nbr.assign(0, 0, 0);
        let mut def_refer_nbr = BinIntFunc::default();
        def_refer_nbr.assign(0, 0, 0);
        let mut sch_refer_nbr = BinIntFunc::default();
        sch_refer_nbr.assign(0, 0, 0);
        // FileExam, gFormatsColl.LoadFormats
        let frx = std::fs::read(format!("{}.frx", files.env_file_name))?;
        *files.formats = Formats::load(&frx);
        let mut out_file = MizOutStream::default();
        out_file.open_file(&format!("{}.par", files.miz_file_name))?;
        Ok(Transfer2Analyser {
            bi: BlockAndItemObj::new(Position { line: 1, col: 1 }),
            text_proper: ms_text_proper,
            exporter,
            scheme_demonstration: false,
            const_var_nbr: 0,
            out_file,
            theo_refer_nbr,
            def_refer_nbr,
            sch_refer_nbr,
            err: files.err,
            formats: files.formats,
            pragmas: files.pragmas,
        })
    }

    /// Transfer2AnalyserObj.Done: closes the .par file, CompletePragmas
    /// (at the line of CurPos) and the .ref file. Transfer2ExporterObj.Done
    /// only closes the .par file.
    pub fn done(&mut self, miz_file_name: &str) -> io::Result<()> {
        self.out_file.out_char(b'!');
        self.out_file.done()?;
        if self.exporter {
            return Ok(());
        }
        self.pragmas.complete_pragmas(self.bi.cur_pos.line);
        self.out_file.open_file(&format!("{miz_file_name}.ref"))?;
        let out = &mut self.out_file;
        let write_list = |out: &mut MizOutStream, list: &BinIntFunc, from: usize| {
            for t in list.list.iter().skip(from) {
                out.out_char(b'.');
                out.out_int(t.x1);
                out.out_int(t.x2);
                out.out_int(t.y);
                out.out_new_line();
            }
            out.out_char(b';');
        };
        write_list(out, &self.sch_refer_nbr, 0);
        write_list(out, &self.theo_refer_nbr, 1);
        write_list(out, &self.def_refer_nbr, 1);
        self.out_file.done()
    }

    // ------------------------------------------------------------------
    // The Store procedures of the unit (they write OutFile and look the
    // formats up in gFormatsColl).

    /// StoreAdjective
    fn store_adjective(&mut self, neg: bool, attr: &Adjective) {
        match attr {
            Adjective::Positive {
                pos,
                adjective_symbol,
                args,
                ..
            } => {
                self.out_file.out_char_and_pos(b'.', *pos);
                self.out_file.out_char(if neg { b'-' } else { b'+' });
                let format_nr = self.formats.look_up_prefix_format(
                    b'V',
                    *adjective_symbol,
                    args.len() as i32 + 1,
                );
                self.out_file.out_word(IK_ATR_POS, format_nr);
                self.store_term_list(args);
            }
            Adjective::Negated { arg, .. } => self.store_adjective(true, arg),
        }
    }

    /// StoreAdjectiveList
    fn store_adjective_list(&mut self, cluster: &[Adjective]) {
        for a in cluster {
            self.store_adjective(false, a);
        }
        self.out_file.out_char(b';');
    }

    /// StoreType
    fn store_type(&mut self, typ: &Type) {
        self.out_file.out_pos(typ.pos());
        match typ {
            Type::Standard {
                mode_symbol, args, ..
            } => {
                self.out_file.out_char(IK_TYP_MODE);
                let format_nr =
                    self.formats
                        .look_up_prefix_format(b'M', *mode_symbol, args.len() as i32);
                self.out_file.out_int(format_nr);
                self.store_term_list(args);
            }
            Type::Struct {
                struct_symbol,
                args,
                ..
            } => {
                self.out_file.out_char(IK_TYP_STRUCT);
                let format_nr =
                    self.formats
                        .look_up_prefix_format(b'L', *struct_symbol, args.len() as i32);
                self.out_file.out_int(format_nr);
                self.store_term_list(args);
            }
            Type::Clustered {
                adjective_cluster,
                ty,
                ..
            } => {
                self.out_file.out_char(IK_EXP_ATTR_TYP);
                self.store_adjective_list(adjective_cluster);
                self.store_type(ty);
            }
            Type::Incorrect { .. } => self.out_file.out_char(IK_ERROR),
        }
    }

    /// StoreResDesType. The kinds are the ordinals Y1 of the substitution
    /// (VariableKind(Y1)); kinds other than the variable kinds write no
    /// letter.
    fn store_res_des_type(&mut self, typ: &ReservedDscrType) {
        const RESERVED_VAR: i32 = VariableKind::ReservedVar as i32;
        const FREE_VAR: i32 = VariableKind::FreeVar as i32;
        const BOUND: i32 = VariableKind::Bound as i32;
        const CONSTANT: i32 = VariableKind::Constant as i32;
        const DEF_CONSTANT: i32 = VariableKind::DefConstant as i32;
        self.out_file.out_pos(typ.pos);
        self.out_file.out_char(IK_EXP_RES_DES);
        self.out_file.out_int(typ.res_type_nr);
        self.out_file.out_word(b'I', typ.ident);
        for p in &typ.res_subst.list {
            if matches!(p.y1, BOUND | CONSTANT | DEF_CONSTANT) || p.y2 > 0 {
                self.out_file.out_char(b'.');
                match p.y1 {
                    FREE_VAR | RESERVED_VAR => self.out_file.out_char(IK_TRM_FREE_VAR),
                    BOUND => self.out_file.out_char(IK_TRM_BOUND),
                    CONSTANT | DEF_CONSTANT => self.out_file.out_char(IK_TRM_CONSTANT),
                    _ => {}
                }
                self.out_file.out_int(p.y2);
            }
        }
        self.out_file.out_char(b';');
    }

    /// MSImplicitlyQualifiedSegmentPtr(aSegm)^: nIdentifier^.nIdent and
    /// nResType.
    fn ms_implicit_segment(segm: &QualifiedSegment) -> (i32, &ReservedDscrType) {
        match segm {
            QualifiedSegment::Implicit {
                identifier,
                res_type: Some(res_type),
                ..
            } => (identifier.ident, res_type),
            _ => panic!("MSImplicitlyQualifiedSegmentPtr of another segment"),
        }
    }

    /// StoreVariableSegment
    fn store_variable_segment(&mut self, segm: &QualifiedSegment) {
        match segm {
            QualifiedSegment::Implicit { .. } => {
                let (ident, res_type) = Self::ms_implicit_segment(segm);
                self.out_file.out_word(b'N', 1);
                self.out_file.out_word(b'I', ident);
                self.store_res_des_type(res_type);
            }
            QualifiedSegment::Explicit {
                identifiers, ty, ..
            } => {
                self.out_file.out_word(b'N', identifiers.len() as i32);
                for v in identifiers {
                    self.out_file.out_word(b'I', v.ident);
                }
                self.store_type(ty);
            }
        }
    }

    /// StoreTermListElements
    fn store_term_list_elements(&mut self, trm_list: &[Term]) {
        for t in trm_list {
            self.out_file.out_char(b'.');
            self.store_term(t);
        }
    }

    /// StoreTermList
    fn store_term_list(&mut self, trm_list: &[Term]) {
        self.store_term_list_elements(trm_list);
        self.out_file.out_char(b';');
    }

    /// StoreFormula
    fn store_formula(&mut self, frm: &Formula) {
        self.out_file.out_pos(frm.pos());
        match frm {
            Formula::Negative { arg, .. } => {
                if let Formula::Contradiction { .. } = **arg {
                    self.out_file.out_char(IK_FRM_VERUM);
                } else {
                    self.out_file.out_char(IK_FRM_NEG);
                    self.store_formula(arg);
                }
            }
            Formula::Conjunctive {
                left_arg,
                right_arg,
                ..
            } => self.store_binary(IK_FRM_CONJ, left_arg, right_arg),
            Formula::Disjunctive {
                left_arg,
                right_arg,
                ..
            } => self.store_binary(IK_FRM_OR, left_arg, right_arg),
            Formula::Conditional {
                left_arg,
                right_arg,
                ..
            } => self.store_binary(IK_FRM_IMPLIES, left_arg, right_arg),
            Formula::Biconditional {
                left_arg,
                right_arg,
                ..
            } => self.store_binary(IK_FRM_IFF, left_arg, right_arg),
            Formula::FlexaryConjunctive {
                left_arg,
                right_arg,
                ..
            } => self.store_binary(IK_FRM_FLEX_CONJ, left_arg, right_arg),
            Formula::FlexaryDisjunctive {
                left_arg,
                right_arg,
                ..
            } => self.store_binary(IK_FRM_FLEX_DISJ, left_arg, right_arg),
            Formula::Predicative {
                pred_nr,
                left_args,
                right_args,
                ..
            } => {
                self.out_file.out_char(IK_FRM_PRED);
                let format_nr = self.formats.look_up_pred_format(
                    *pred_nr,
                    left_args.len() as i32,
                    right_args.len() as i32,
                );
                self.out_file.out_int(format_nr);
                self.store_term_list_elements(left_args);
                self.store_term_list(right_args);
            }
            Formula::MultiPredicative { scraps, .. } => {
                self.out_file.out_char(IK_MULT_FRM_PRED);
                let mut l_frm = &scraps[0];
                self.store_formula(l_frm);
                if let Formula::Negative { arg, .. } = l_frm {
                    l_frm = arg;
                }
                let mut left_args_count = right_side(l_frm).1.len() as i32;
                self.out_file.out_char(b'L');
                self.out_file.out_int(left_args_count);
                for scrap in &scraps[1..] {
                    self.out_file.out_char(b'.');
                    l_frm = scrap;
                    if let Formula::Negative { pos, arg } = scrap {
                        self.out_file.out_pos(*pos);
                        self.out_file.out_char(IK_FRM_NEG);
                        l_frm = arg;
                    }
                    let (pred_nr, right_args) = right_side(l_frm);
                    self.out_file.out_pos(l_frm.pos());
                    self.out_file.out_char(IK_RS_FRM_PRED);
                    let format_nr = self.formats.look_up_pred_format(
                        pred_nr,
                        left_args_count,
                        right_args.len() as i32,
                    );
                    self.out_file.out_int(format_nr);
                    self.store_term_list(right_args);
                    left_args_count = right_args.len() as i32;
                }
                self.out_file.out_char(b';');
            }
            Formula::PrivatePredicative { args, ms, .. } => {
                let ms = ms.expect("MSPrivatePredicativeFormulaPtr of another formula");
                if ms.kind == VariableKind::SchematicPred {
                    self.out_file.out_char(IK_FRM_SCH_PRED);
                } else {
                    self.out_file.out_char(IK_FRM_PRIV_PRED);
                }
                self.out_file.out_int(ms.nr);
                self.store_term_list(args);
            }
            Formula::Attributive {
                subject,
                adjectives,
                ..
            } => {
                self.out_file.out_char(IK_FRM_ATTR);
                self.store_term(subject);
                self.store_adjective_list(adjectives);
            }
            Formula::Qualifying { subject, ty, .. } => {
                self.out_file.out_char(IK_FRM_QUAL);
                self.store_term(subject);
                self.store_type(ty);
            }
            Formula::Universal { segment, scope, .. } => {
                self.out_file.out_char(IK_FRM_UNIV);
                self.store_variable_segment(segment);
                self.store_formula(scope);
            }
            Formula::Existential { segment, scope, .. } => {
                self.out_file.out_char(IK_FRM_EX);
                self.store_variable_segment(segment);
                self.store_formula(scope);
            }
            Formula::Contradiction { pos } => {
                self.out_file.out_char(IK_FRM_NEG);
                self.out_file.out_pos(*pos);
                self.out_file.out_char(IK_FRM_VERUM);
            }
            Formula::Thesis { .. } => self.out_file.out_char(IK_FRM_THESIS),
            Formula::Incorrect { .. } => self.out_file.out_char(IK_ERROR),
            // not in the case of StoreFormula: the position only
            Formula::RightSideOfPredicative { .. } => {}
        }
    }

    /// The binary formulas of StoreFormula.
    fn store_binary(&mut self, c: u8, left_arg: &Formula, right_arg: &Formula) {
        self.out_file.out_char(c);
        self.store_formula(left_arg);
        self.store_formula(right_arg);
    }

    /// StoreTerm
    fn store_term(&mut self, trm: &Term) {
        match trm {
            Term::Placeholder { locus_nr, .. } => {
                self.out_file.out_char(IK_TRM_LOCUS);
                self.out_file.out_int(*locus_nr);
            }
            Term::Simple { ms, .. } => {
                let ms = ms.expect("MSSimpleTermPtr of another term");
                match ms.var_kind {
                    VariableKind::FreeVar => self.out_file.out_char(IK_TRM_LOCUS),
                    VariableKind::ReservedVar => self.out_file.out_char(IK_TRM_FREE_VAR),
                    VariableKind::Bound => self.out_file.out_char(IK_TRM_BOUND),
                    VariableKind::Constant | VariableKind::DefConstant => {
                        self.out_file.out_char(IK_TRM_CONSTANT)
                    }
                    _ => {}
                }
                self.out_file.out_int(ms.var_nr);
            }
            Term::Numeral { value, .. } => {
                self.out_file.out_char(IK_TRM_NUMERAL);
                self.out_file.out_word(IK_TRM_NUMERAL, *value);
            }
            Term::Infix {
                pos,
                functor_symbol,
                left_args,
                right_args,
            } => {
                self.out_file.out_char(IK_TRM_FUNCTOR);
                let format_nr = self.formats.look_up_func_format(
                    *functor_symbol,
                    left_args.len() as i32,
                    right_args.len() as i32,
                );
                self.out_file.out_int(format_nr);
                self.out_file.out_pos(*pos);
                self.store_term_list_elements(left_args);
                self.store_term_list(right_args);
            }
            Term::Circumfix {
                pos,
                left_bracket_symbol,
                right_bracket_symbol,
                args,
            } => {
                self.out_file.out_char(IK_TRM_FUNCTOR);
                let format_nr = self.formats.look_up_bracket_format(
                    *left_bracket_symbol,
                    *right_bracket_symbol,
                    args.len() as i32,
                    0,
                    0,
                );
                self.out_file.out_int(format_nr);
                self.out_file.out_pos(*pos);
                self.store_term_list(args);
            }
            Term::PrivateFunctor { pos, args, ms, .. } => {
                let ms = ms.expect("MSPrivateFunctorTermPtr of another term");
                if ms.kind == VariableKind::SchematicFunc {
                    self.out_file.out_char(IK_TRM_SCH_FUNC);
                } else {
                    self.out_file.out_char(IK_TRM_PRIV_FUNC);
                }
                self.out_file.out_int(ms.nr);
                self.out_file.out_pos(*pos);
                self.store_term_list(args);
            }
            Term::Aggregate {
                pos,
                struct_symbol,
                args,
            } => {
                self.out_file.out_char(IK_TRM_AGGREG);
                let format_nr =
                    self.formats
                        .look_up_prefix_format(b'G', *struct_symbol, args.len() as i32);
                self.out_file.out_int(format_nr);
                self.out_file.out_pos(*pos);
                self.store_term_list(args);
            }
            Term::Selector {
                pos,
                selector_symbol,
                arg,
            } => {
                self.out_file.out_char(IK_TRM_SELECTOR);
                let format_nr = self
                    .formats
                    .look_up_prefix_format(b'U', *selector_symbol, 1);
                self.out_file.out_int(format_nr);
                self.out_file.out_pos(*pos);
                self.store_term(arg);
            }
            Term::InternalSelector { ms_var_nr, .. } => {
                self.out_file.out_char(IK_TRM_CONSTANT);
                self.out_file
                    .out_int(ms_var_nr.expect("MSInternalSelectorTermPtr of another term"));
            }
            Term::ForgetfulFunctor {
                pos,
                struct_symbol,
                arg,
            } => {
                self.out_file.out_char(IK_TRM_SUB_AGREG);
                let format_nr = self.formats.look_up_prefix_format(b'J', *struct_symbol, 1);
                self.out_file.out_int(format_nr);
                self.out_file.out_pos(*pos);
                self.store_term(arg);
            }
            Term::InternalForgetfulFunctor { .. } => {}
            Term::SimpleFraenkel {
                pos,
                postqualification,
                sample,
            }
            | Term::Fraenkel {
                pos,
                postqualification,
                sample,
                ..
            } => {
                self.out_file.out_char(IK_TRM_FRAENKEL);
                self.out_file.out_pos(*pos);
                for s in postqualification {
                    self.store_variable_segment(s);
                }
                self.out_file.out_char(b';');
                self.store_term(sample);
                if let Term::Fraenkel { formula, .. } = trm {
                    self.store_formula(formula);
                } else {
                    self.out_file.out_pos(*pos);
                    self.out_file.out_char(IK_FRM_VERUM);
                }
            }
            Term::Qualified {
                pos,
                subject,
                qualification,
            } => {
                self.out_file.out_char(IK_TRM_QUA);
                self.store_term(subject);
                self.store_type(qualification);
                self.out_file.out_pos(*pos);
            }
            Term::Exactly { pos, subject } => {
                self.out_file.out_char(IK_TRM_EXACTLY);
                self.store_term(subject);
                self.out_file.out_pos(*pos);
            }
            Term::Choice { pos, choice_type } => {
                self.out_file.out_char(IK_TRM_CHOICE);
                self.out_file.out_pos(*pos);
                self.store_type(choice_type);
            }
            Term::It { .. } => self.out_file.out_char(IK_TRM_IT),
            Term::Incorrect { .. } => self.out_file.out_char(IK_ERROR),
        }
    }

    /// StoreTypeList
    fn store_type_list(&mut self, type_list: &[Type]) {
        for t in type_list {
            self.out_file.out_char(b'.');
            self.store_type(t);
        }
        self.out_file.out_char(b';');
    }

    /// StoreInference. Quirk kept: a linked justification skips its first
    /// reference.
    fn store_inference(&mut self, inf: &Justification) {
        let mut start = 0;
        self.out_file.out_char(b'"');
        self.out_file
            .out_char(INF_FIRST_LETTER[inf.inf_sort as usize]);
        match (&inf.inf_sort, &inf.body) {
            (
                InferenceKind::InfSchemeJustification,
                JustificationBody::Scheme {
                    sch_file_nr,
                    scheme_id_nr,
                    ms_scheme_nr,
                    ..
                },
            ) => {
                self.out_file.out_int(*sch_file_nr);
                if *sch_file_nr == 0 {
                    self.out_file.out_int(
                        ms_scheme_nr.expect("MSSchemeJustificationPtr of a SchemeJustificationObj"),
                    );
                } else {
                    self.out_file.out_int(*scheme_id_nr);
                }
                self.out_file.out_bool(false);
            }
            (
                InferenceKind::InfStraightforwardJustification,
                JustificationBody::Straightforward { linked, .. },
            ) => {
                self.out_file.out_int(0);
                self.out_file.out_int(0);
                if *linked {
                    start = 1;
                }
                self.out_file.out_bool(*linked);
            }
            (InferenceKind::InfError | InferenceKind::InfSkippedProof, _) => {
                self.out_file.out_int(0);
                self.out_file.out_int(0);
                self.out_file.out_bool(false);
            }
            (InferenceKind::InfProof, _) => {}
            _ => panic!("a justification of another kind than its nInfSort"),
        }
        if !matches!(
            inf.inf_sort,
            InferenceKind::InfError | InferenceKind::InfSkippedProof
        ) {
            let refs = match &inf.body {
                JustificationBody::Straightforward { references, .. }
                | JustificationBody::Scheme { references, .. } => references,
                JustificationBody::Plain => {
                    panic!("SimpleJustificationPtr of a JustificationObj")
                }
            };
            for r in refs.iter().skip(start) {
                match r {
                    Reference::Local {
                        pos, lab_id, ms, ..
                    } => {
                        let ms = ms.expect("MSLocalReferencePtr of a LocalReferenceObj");
                        self.out_file.out_char(b'l');
                        if ms.ref_nr == 0 {
                            self.out_file.out_int(0);
                        } else {
                            self.out_file.out_int(ms.lab_nr);
                        }
                        self.out_file.out_int(*lab_id);
                        self.out_file.out_pos(*pos);
                    }
                    Reference::Theorem {
                        pos,
                        article_nr,
                        theo_nr,
                    } => {
                        self.out_file.out_char(b't');
                        self.out_file.out_int(*article_nr);
                        self.out_file.out_int(*theo_nr);
                        self.out_file.out_pos(*pos);
                    }
                    Reference::Definition {
                        pos,
                        article_nr,
                        def_nr,
                    } => {
                        self.out_file.out_char(b'd');
                        self.out_file.out_int(*article_nr);
                        self.out_file.out_int(*def_nr);
                        self.out_file.out_pos(*pos);
                    }
                }
            }
        }
        self.out_file.out_char(b';');
        self.out_file.out_pos(inf.inf_pos);
    }

    /// StoreFormat (CollectPredForm for predicates, the LookUp_ functions
    /// for the others).
    fn store_format(&mut self, patt: &Pattern) {
        let pos = patt.pattern_pos;
        match (patt.pattern_sort, &patt.body) {
            (
                ItemKind::ItDefPred,
                PatternBody::Predicate {
                    pred_symbol,
                    left_args,
                    right_args,
                },
            ) => {
                let format_nr = self.formats.collect_pred_form(
                    *pred_symbol,
                    left_args.len() as i32,
                    right_args.len() as i32,
                );
                self.out_file.out_word_and_pos(b'R', format_nr, pos);
                for v in locus_list(left_args).chain(locus_list(right_args)) {
                    self.out_file.out_word(IK_TRM_LOCUS, v);
                }
                self.out_file.out_char(b';');
            }
            (ItemKind::ItDefFunc, body) => {
                match body {
                    PatternBody::InfixFunctor {
                        oper_symb,
                        left_args,
                        right_args,
                    } => {
                        let format_nr = self.formats.look_up_func_format(
                            *oper_symb,
                            left_args.len() as i32,
                            right_args.len() as i32,
                        );
                        self.out_file.out_word_and_pos(b'K', format_nr, pos);
                        for v in locus_list(left_args).chain(locus_list(right_args)) {
                            self.out_file.out_word(IK_TRM_LOCUS, v);
                        }
                    }
                    PatternBody::CircumfixFunctor {
                        left_bracket_symb,
                        right_bracket_symb,
                        args,
                    } => {
                        let format_nr = self.formats.look_up_bracket_format(
                            *left_bracket_symb,
                            *right_bracket_symb,
                            args.len() as i32,
                            0,
                            0,
                        );
                        self.out_file.out_word_and_pos(b'K', format_nr, pos);
                        for v in locus_list(args) {
                            self.out_file.out_word(IK_TRM_LOCUS, v);
                        }
                    }
                    _ => panic!("FunctorPatternPtr of another pattern"),
                }
                self.out_file.out_char(b';');
            }
            (
                kind @ (ItemKind::ItDefMode | ItemKind::ItDefStruct),
                PatternBody::Mode { mode_symbol, args },
            ) => {
                let c = if kind == ItemKind::ItDefMode {
                    b'M'
                } else {
                    b'L'
                };
                let format_nr =
                    self.formats
                        .look_up_prefix_format(c, *mode_symbol, args.len() as i32);
                self.out_file.out_word_and_pos(c, format_nr, pos);
                for v in locus_list(args) {
                    self.out_file.out_word(IK_TRM_LOCUS, v);
                }
                self.out_file.out_char(b';');
            }
            (
                ItemKind::ItDefAttr,
                PatternBody::Attribute {
                    attr_symbol,
                    arg,
                    args,
                },
            ) => {
                let format_nr =
                    self.formats
                        .look_up_prefix_format(b'V', *attr_symbol, args.len() as i32 + 1);
                self.out_file.out_word_and_pos(b'V', format_nr, pos);
                for v in locus_list(args) {
                    self.out_file.out_word(IK_TRM_LOCUS, v);
                }
                self.out_file.out_word(IK_TRM_LOCUS, locus_var_nr(arg));
                self.out_file.out_char(b';');
            }
            (
                ItemKind::ItDefPred
                | ItemKind::ItDefMode
                | ItemKind::ItDefStruct
                | ItemKind::ItDefAttr,
                _,
            ) => panic!("a pattern of another kind than its nPatternSort"),
            _ => {}
        }
    }

    /// The expression of a DefExpressionObj (exTerm: StoreTerm,
    /// exFormula: StoreFormula, other kinds: nothing).
    fn store_def_expression(&mut self, e: &DefExpression) {
        match (e.expr_kind, &e.expr) {
            (ExpKind::ExTerm, DefExpr::Term(t)) => self.store_term(t),
            (ExpKind::ExFormula, DefExpr::Formula(f)) => self.store_formula(f),
            (ExpKind::ExTerm | ExpKind::ExFormula, _) => {
                panic!("a definiens expression of another kind than its nExprKind")
            }
            _ => {}
        }
    }

    /// StoreDefiniens (nothing for nil)
    fn store_definiens(&mut self, def: Option<&Definiens>, definiens_present: u8) {
        let Some(def) = def else { return };
        let lab = def
            .def_label
            .as_ref()
            .expect("MSLabelPtr(nDefLabel) of a nil label");
        let ms = ms_label(lab);
        self.out_file.out_char(definiens_present); // 'm' or 'e'
        self.out_file.out_word(b'E', ms.label_nr);
        self.out_file.out_int(lab.label_id_nr);
        self.out_file.out_pos(lab.pos);
        match &def.body {
            DefiniensBody::Simple { expression } => match expression.expr_kind {
                ExpKind::ExTerm => {
                    self.out_file.out_char(b'e');
                    self.out_file.out_char(b';');
                    self.out_file.out_char(b'o');
                    self.store_def_expression(expression);
                }
                ExpKind::ExFormula => {
                    self.out_file.out_char(b'm');
                    self.out_file.out_char(b';');
                    self.out_file.out_char(b'o');
                    self.store_def_expression(expression);
                }
                _ => {}
            },
            DefiniensBody::Conditional {
                conditional_definiens_list,
                otherwise,
            } => {
                if conditional_definiens_list[0].part_definiens.expr_kind == ExpKind::ExTerm {
                    self.out_file.out_char(b'e');
                } else {
                    self.out_file.out_char(b'm');
                }
                for part in conditional_definiens_list {
                    self.out_file.out_char(b'.');
                    self.store_def_expression(&part.part_definiens);
                    self.store_formula(&part.guard);
                }
                self.out_file.out_char(b';');
                if let Some(o) = otherwise {
                    self.out_file.out_char(b'o');
                    self.store_def_expression(o);
                } else {
                    self.out_file.out_char(b'n');
                }
            }
        }
    }

    // ------------------------------------------------------------------
    // The methods of Transfer2AnalyserObj that are not methods of
    // BlockAndItemObj.

    /// Process_Label (nothing for nil)
    fn process_label(&mut self, lab: Option<&Label>) {
        if let Some(lab) = lab {
            let ms = ms_label(lab);
            self.out_file.out_word(b'E', ms.label_nr);
            self.out_file.out_int(lab.label_id_nr);
            self.out_file.out_pos(lab.pos);
        }
    }

    /// Process_Proposition
    fn process_proposition(&mut self, prop: &Proposition) {
        self.process_label(prop.lab.as_ref());
        self.out_file.out_char(IK_MSC_PREFIX);
        self.store_formula(&prop.sentence);
    }

    /// Process_Conditions
    fn process_conditions(&mut self, cond: &[Proposition]) {
        for prop in cond {
            self.process_proposition(prop);
        }
        self.out_file.out_char(b';');
    }

    /// Process_AssumptionConditions
    fn process_assumption_conditions(&mut self, cond: &Assumption) {
        match (cond.assumption_sort, &cond.body) {
            (AssumptionKind::SingleAssumption, AssumptionBody::Single { prop }) => {
                self.process_proposition(prop);
                self.out_file.out_char(b';');
            }
            (
                AssumptionKind::CollectiveAssumption,
                AssumptionBody::Collective { conditions }
                | AssumptionBody::Existential { conditions, .. },
            ) => self.process_conditions(conditions),
            (AssumptionKind::ExistentialAssumption, _) => {}
            _ => panic!("an assumption of another kind than its nAssumptionSort"),
        }
    }

    /// Process_CompactStatement
    fn process_compact_statement(&mut self, c_stm: &CompactStatement) {
        self.process_label(c_stm.prop.lab.as_ref());
        self.out_file.out_char(IK_MSC_PREFIX);
        self.store_formula(&c_stm.prop.sentence);
    }

    /// Process_DiffuseStatement (Transfer2ExporterObj: nothing)
    fn process_diffuse_statement(&mut self, lab: Option<&Label>) {
        if self.exporter {
            return;
        }
        self.process_label(lab);
    }

    /// Process_RegularStatementStart
    fn process_regular_statement_start(&mut self, r_stm: &RegularStatement) {
        match r_stm {
            RegularStatement::Diffuse { lab, .. } => self.process_diffuse_statement(lab.as_ref()),
            RegularStatement::Compact(c) => self.process_compact_statement(c),
            RegularStatement::IterativeEquality(i) => self.process_compact_statement(&i.compact),
        }
    }

    /// Process_FixedVariablesSegment
    fn process_fixed_variables_segment(&mut self, segm: &QualifiedSegment) {
        match segm {
            QualifiedSegment::Implicit { .. } => {
                let (ident, res_type) = Self::ms_implicit_segment(segm);
                self.const_var_nbr += 1;
                self.out_file.out_word(b'Q', 1);
                self.out_file.out_word(b'I', ident);
                self.store_res_des_type(res_type);
            }
            QualifiedSegment::Explicit {
                identifiers, ty, ..
            } => {
                self.out_file.out_word(b'Q', identifiers.len() as i32);
                for v in identifiers {
                    self.const_var_nbr += 1;
                    self.out_file.out_word(b'I', v.ident);
                }
                self.store_type(ty);
            }
        }
    }

    /// The itPragma case of Process_ItemsContent: canceled theorems,
    /// definitions and schemes, or InsertPragma.
    fn process_pragma_canceled(&mut self, kind: u8, nbr: i32, item_pos: Position) {
        if matches!(kind, b'S' | b'T') && self.bi.block_ptr.is_some() {
            self.err.error(item_pos, 278);
        }
        for _ in 1..=nbr {
            self.out_file.out_char(IK_ITM_CANCELED);
            self.out_file.out_char(kind);
        }
    }

    /// Transfer2AnalyserObj.Process_ItemsContent (nothing for nil content)
    fn t2a_process_items_content(
        &mut self,
        item_kind: ItemKind,
        item_pos: Position,
        content: Option<&mut ItemContent>,
    ) {
        use ItemContent as C;
        use ItemKind as K;
        let Some(content) = content else { return };
        let cur_pos = self.bi.cur_pos;
        match (item_kind, content) {
            (K::ItDefinition | K::ItSchemeBlock, _) => {}
            (K::ItSchemeHead, C::Scheme(sch)) => {
                self.out_file.out_char_and_pos(IK_BLC_SCHEME, cur_pos);
                self.out_file
                    .out_word(b'S', sch.ms_scheme_nr.expect("MSSchemePtr of a SchemeObj"));
                self.out_file.out_int(sch.scheme_id_nr);
                self.out_file.out_pos(cur_pos);
                for segm in &sch.scheme_params {
                    match segm.segm_sort {
                        SchemeSegmentKind::PredicateSegment => {
                            for v in &segm.vars {
                                self.out_file.out_word(IK_FRM_SCH_PRED, v.ident);
                            }
                            self.out_file.out_char(b';');
                            self.store_type_list(&segm.type_exp_list);
                        }
                        SchemeSegmentKind::FunctorSegment => {
                            for v in &segm.vars {
                                self.out_file.out_word(IK_TRM_SCH_FUNC, v.ident);
                            }
                            self.out_file.out_char(b';');
                            self.store_type_list(&segm.type_exp_list);
                            self.out_file.out_char(IK_MSC_SPECIFICATION);
                            self.store_type(
                                segm.specification
                                    .as_ref()
                                    .expect("a FunctorSegment without specification"),
                            );
                        }
                    }
                }
                self.out_file.out_char(b';');
                self.out_file.out_char(IK_MSC_PREFIX);
                self.store_formula(&sch.scheme_conclusion);
                self.process_conditions(&sch.scheme_premises);
            }
            (K::ItTheorem, C::RegularStatement(r)) => {
                self.out_file.out_char_and_pos(IK_ITM_THEOREM, cur_pos);
                self.process_compact_statement(r.as_compact());
            }
            (K::ItAxiom, _) => self.out_file.out_char(IK_ITM_THEOREM),
            (K::ItReservation, C::ReservationSegment(res)) => {
                let ms = res
                    .ms
                    .as_ref()
                    .expect("MSReservationSegmentPtr of a ReservationSegmentObj");
                self.out_file.out_char(IK_ITM_RESERVATION);
                for v in &res.identifiers {
                    self.out_file.out_word(b'I', v.ident);
                }
                self.out_file.out_char(b';');
                for t in &ms.free_vars {
                    self.out_file.out_char(b'.');
                    self.store_res_des_type(t);
                }
                self.out_file.out_char(b';');
                self.store_type(&res.res_type);
            }
            (K::ItRegularStatement, C::RegularStatement(r)) => {
                self.process_regular_statement_start(r)
            }
            (K::ItChoice, C::ChoiceStatement(c)) => {
                self.out_file.out_char(IK_ITM_CHOICE);
                for s in &c.qual_vars {
                    self.process_fixed_variables_segment(s);
                    self.out_file.out_new_line();
                }
                self.process_conditions(&c.conditions);
            }
            (K::ItReconsider, C::TypeChangingStatement(t)) => {
                self.out_file.out_char(IK_ITM_RECONSIDERING);
                for tc in &t.type_change_list {
                    // Equating and VariableIdentifier alike
                    self.const_var_nbr += 1;
                    self.out_file.out_word(b'I', tc.var.ident);
                    self.out_file.out_char(b'.');
                    self.store_term(
                        tc.term_expr
                            .as_ref()
                            .expect("a type change without a term (nil)"),
                    );
                }
                self.out_file.out_char(b';');
                self.out_file.out_char(IK_MSC_AS);
                self.store_type(&t.type_expr);
            }
            (K::ItPrivFuncDefinition, C::PrivateFunctorDefinition(d)) => {
                // nTypeExpList^.Count > MaxArgNbr: the error (180) is
                // commented out in Pascal
                self.out_file.out_char(IK_ITM_PRIV_FUNC);
                self.out_file.out_word(IK_TRM_PRIV_FUNC, d.func_id.ident);
                self.store_type_list(&d.type_exp_list);
                self.store_term(&d.term_expr);
            }
            (K::ItPrivPredDefinition, C::PrivatePredicateDefinition(d)) => {
                self.out_file.out_char(IK_ITM_PRIV_PRED);
                self.out_file.out_word(IK_FRM_PRIV_PRED, d.pred_id.ident);
                self.store_type_list(&d.type_exp_list);
                self.store_formula(&d.sentence);
            }
            (K::ItConstantDefinition, C::ConstantDefinition(d)) => {
                self.const_var_nbr += 1;
                self.out_file.out_char(IK_ITM_PRIV_CONSTANT);
                self.out_file.out_word(b'I', d.var_id.ident);
                self.store_term(&d.term_expr);
            }
            (K::ItLociDeclaration | K::ItGeneralization, C::QualifiedSegment(s)) => {
                self.out_file
                    .out_char_and_pos(IK_ITM_GENERALIZATION, s.pos());
                self.process_fixed_variables_segment(s);
            }
            (K::ItAssumption, C::Assumption(a)) => {
                self.out_file.out_char_and_pos(IK_ITM_ASSUMPTION, cur_pos);
                self.process_assumption_conditions(a);
            }
            (K::ItExistentialAssumption, C::Assumption(a)) => {
                let AssumptionBody::Existential { q_vars, conditions } = &a.body else {
                    panic!("ExistentialAssumptionPtr of another assumption")
                };
                self.out_file
                    .out_char_and_pos(IK_ITM_EX_ASSUMPTION, cur_pos);
                for s in q_vars {
                    self.process_fixed_variables_segment(s);
                }
                self.process_conditions(conditions);
            }
            (K::ItExemplification, C::Example(e)) => {
                if let Some(var) = &e.var_id {
                    self.const_var_nbr += 1;
                    self.out_file
                        .out_char_and_pos(IK_ITM_EXEMPLIF_WITH_EQ, cur_pos);
                    self.out_file.out_word(b'I', var.ident);
                } else {
                    self.out_file
                        .out_char_and_pos(IK_ITM_SIMPLE_EXEMPLIF, cur_pos);
                }
                self.store_term(
                    e.term_expr
                        .as_ref()
                        .expect("an exemplification without a term (nil)"),
                );
            }
            (K::ItPerCases, _) => self.out_file.out_char_and_pos(IK_BLC_PER_CASES, cur_pos),
            (K::ItConclusion, C::RegularStatement(r)) => {
                self.out_file.out_char_and_pos(IK_ITM_CONCLUSION, cur_pos);
                self.process_regular_statement_start(r);
            }
            (K::ItCaseBlock, _) => {}
            (K::ItCaseHead | K::ItSupposeHead, C::Assumption(a)) => {
                self.process_assumption_conditions(a)
            }
            (K::ItCorrCond, C::CorrectnessCondition(c)) => {
                self.out_file
                    .out_word_and_pos(b'Y', c.corr_cond_sort as i32, cur_pos);
            }
            (K::ItCorrectness, _) => self.out_file.out_char_and_pos(IK_ITM_CORRECTNESS, cur_pos),
            (K::ItProperty, C::Property(p)) => {
                self.out_file
                    .out_word_and_pos(IK_TRM_FREE_VAR, p.property_sort as i32, cur_pos);
            }
            (K::ItDefMode, C::ModeDefinition(m)) => match &m.body {
                ModeDefinitionBody::Expandable { expansion } => {
                    self.out_file
                        .out_char_and_pos(IK_ITM_DEF_EXPAND_MODE, item_pos);
                    self.store_format(&m.def_mode_pattern);
                    self.store_type(expansion);
                }
                ModeDefinitionBody::Standard {
                    specification,
                    definiens,
                } => {
                    if m.redefinition {
                        self.out_file.out_char_and_pos(IK_ITM_REDEF_MODE, item_pos);
                    } else {
                        self.out_file.out_char_and_pos(IK_ITM_DEF_MODE, item_pos);
                    }
                    self.store_format(&m.def_mode_pattern);
                    if let Some(spec) = specification {
                        self.out_file.out_char(IK_MSC_SPECIFICATION);
                        self.store_type(spec);
                    }
                    self.store_definiens(definiens.as_ref(), b'm');
                }
            },
            (K::ItDefAttr, C::AttributeDefinition(d)) => {
                if d.redefinition {
                    self.out_file
                        .out_char_and_pos(IK_ITM_REDEF_PR_ATTR, item_pos);
                } else {
                    self.out_file.out_char_and_pos(IK_ITM_DEF_PR_ATTR, item_pos);
                }
                self.store_format(&d.def_attr_pattern);
                self.store_definiens(d.definiens.as_ref(), b'm');
            }
            (K::ItDefPred, C::PredicateDefinition(d)) => {
                if d.redefinition {
                    self.out_file.out_char_and_pos(IK_ITM_REDEF_PRED, item_pos);
                } else {
                    self.out_file.out_char_and_pos(IK_ITM_DEF_PRED, item_pos);
                }
                self.store_format(&d.def_pred_pattern);
                self.store_definiens(d.definiens.as_ref(), b'm');
            }
            (K::ItDefFunc, C::FunctorDefinition(d)) => {
                if d.redefinition {
                    self.out_file.out_char_and_pos(IK_ITM_REDEF_FUNC, cur_pos);
                } else {
                    self.out_file.out_char_and_pos(IK_ITM_DEF_FUNC, cur_pos);
                }
                self.store_format(&d.def_func_pattern);
                if let Some(spec) = &d.specification {
                    self.out_file.out_char(IK_MSC_SPECIFICATION);
                    self.store_type(spec);
                }
                match d.defining_way {
                    HowToDefine::DfEmpty => {}
                    HowToDefine::DfMeans => self.store_definiens(d.definiens.as_ref(), b'm'),
                    HowToDefine::DfEquals => self.store_definiens(d.definiens.as_ref(), b'e'),
                }
            }
            (K::ItDefStruct, C::StructureDefinition(d)) => {
                self.out_file.out_char_and_pos(IK_ITM_DEF_STRUCT, item_pos);
                for t in &d.ancestors {
                    self.out_file.out_char(IK_MSC_PREFIX);
                    self.store_type(t);
                }
                self.store_format(&d.def_struct_pattern);
                let PatternBody::Mode { mode_symbol, .. } = d.def_struct_pattern.body else {
                    panic!("ModePatternPtr of another pattern")
                };
                let mut fields_nbr = 0;
                for segm in &d.sgm_fields {
                    self.out_file.out_word(b'Q', segm.fields.len() as i32);
                    for _ in &segm.fields {
                        self.out_file.out_word(b'I', 0);
                        fields_nbr += 1;
                    }
                    self.store_type(&segm.specification);
                }
                let format_nr = self
                    .formats
                    .look_up_prefix_format(b'G', mode_symbol, fields_nbr);
                self.out_file.out_word_and_pos(b'G', format_nr, d.str_pos);
                let format_nr = self.formats.look_up_prefix_format(b'J', mode_symbol, 1);
                self.out_file
                    .out_word_and_pos(IK_TRM_SUB_AGREG, format_nr, d.str_pos);
                for segm in &d.sgm_fields {
                    for f in &segm.fields {
                        let format_nr = self.formats.collect_prefix_form(b'U', f.field_symbol, 1);
                        self.out_file
                            .out_word_and_pos(IK_TRM_SELECTOR, format_nr, f.field_pos);
                        self.out_file.out_word(IK_TRM_LOCUS, self.const_var_nbr + 1);
                        self.out_file.out_char(b';');
                    }
                }
                // the aggregate format: the argument added by the analyser
                // is visible
                self.formats
                    .collect_prefix_form(b'G', mode_symbol, fields_nbr);
            }
            (K::ItFuncNotation, C::NotationDeclaration(n)) => {
                self.out_file.out_char_and_pos(IK_ITM_DEF_FUNC, cur_pos);
                self.store_format(&n.new_pattern);
                self.out_file.out_char_and_pos(IK_MSC_SYNONYM, item_pos);
                self.store_format(&n.origin_pattern);
            }
            (K::ItPredSynonym, C::NotationDeclaration(n)) => {
                self.out_file.out_char_and_pos(IK_ITM_DEF_PRED, item_pos);
                self.store_format(&n.new_pattern);
                self.out_file.out_char_and_pos(IK_MSC_SYNONYM, item_pos);
                self.store_format(&n.origin_pattern);
            }
            (K::ItModeNotation, C::NotationDeclaration(n)) => {
                self.out_file.out_char_and_pos(IK_ITM_DEF_MODE, item_pos);
                self.store_format(&n.new_pattern);
                self.out_file.out_char_and_pos(IK_MSC_SYNONYM, item_pos);
                self.store_format(&n.origin_pattern);
            }
            (K::ItAttrSynonym, C::NotationDeclaration(n)) => {
                self.out_file.out_char_and_pos(IK_ITM_DEF_PR_ATTR, item_pos);
                self.store_format(&n.new_pattern);
                self.out_file.out_char(IK_MSC_SYNONYM);
                self.out_file.out_char_and_pos(IK_ITM_DEF_PR_ATTR, item_pos);
                self.store_format(&n.origin_pattern);
            }
            (K::ItPredAntonym, C::NotationDeclaration(n)) => {
                self.out_file.out_char_and_pos(IK_ITM_DEF_PRED, cur_pos);
                self.store_format(&n.new_pattern);
                self.out_file.out_char_and_pos(IK_MSC_ANTONYM, item_pos);
                self.store_format(&n.origin_pattern);
            }
            (K::ItAttrAntonym, C::NotationDeclaration(n)) => {
                self.out_file.out_char_and_pos(IK_ITM_DEF_PR_ATTR, item_pos);
                self.store_format(&n.new_pattern);
                self.out_file.out_char(IK_MSC_ANTONYM);
                self.out_file.out_char_and_pos(IK_ITM_DEF_PR_ATTR, item_pos);
                self.store_format(&n.origin_pattern);
            }
            (K::ItCluster, C::Cluster(c)) => match &mut c.body {
                ClusterBody::Existential => {
                    self.out_file
                        .out_char_and_pos(IK_ITM_CLU_REGISTERED, cur_pos);
                    self.store_adjective_list(&c.consequent);
                    self.store_type(
                        c.cluster_type
                            .as_ref()
                            .expect("an EClusterObj without a type"),
                    );
                }
                ClusterBody::Conditional { antecedent } => {
                    self.out_file
                        .out_char_and_pos(IK_ITM_CLU_CONDITIONAL, cur_pos);
                    self.store_adjective_list(antecedent);
                    self.store_adjective_list(&c.consequent);
                    self.store_type(
                        c.cluster_type
                            .as_ref()
                            .expect("a CClusterObj without a type"),
                    );
                }
                ClusterBody::Functorial { cluster_term } => {
                    self.out_file.out_char_and_pos(IK_ITM_CLU_FUNCTOR, cur_pos);
                    let mut c_trm = CheckClusterTerm {
                        err: &mut *self.err,
                    };
                    c_trm.process_term(cluster_term);
                    self.store_term(cluster_term);
                    self.store_adjective_list(&c.consequent);
                    if let Some(t) = &c.cluster_type {
                        self.out_file.out_char(b'.');
                        self.store_type(t);
                    }
                }
            },
            (K::ItIdentify, C::IdentifyRegistration(r)) => {
                self.out_file.out_char_and_pos(IK_ID_FUNCTORS, item_pos);
                self.store_format(&r.new_pattern);
                self.store_format(&r.origin_pattern);
                for eq in &r.eq_loci_list {
                    self.out_file.out_word_and_pos(
                        IK_TRM_LOCUS,
                        locus_var_nr(&eq.left_locus),
                        eq.left_locus.var_id_pos,
                    );
                    self.out_file.out_word_and_pos(
                        IK_TRM_LOCUS,
                        locus_var_nr(&eq.right_locus),
                        eq.right_locus.var_id_pos,
                    );
                }
                self.out_file.out_char(b';');
            }
            (K::ItReduction, C::ReduceRegistration(r)) => {
                self.out_file.out_char_and_pos(IK_REDUCE_FUNCTORS, item_pos);
                self.store_term(&r.origin_term);
                self.store_term(&r.new_term);
            }
            (K::ItPropertyRegistration, C::PropertyRegistration(r)) => {
                if r.property_sort == crate::mscanner::PropertyKind::SySethood {
                    self.out_file.out_word_and_pos(
                        IK_PROPERTY,
                        r.property_sort as i32,
                        r.property_pos,
                    );
                    self.store_type(
                        r.sethood_type
                            .as_ref()
                            .expect("a sethood registration without a type"),
                    );
                }
            }
            (K::ItSection, _) => self.out_file.out_char_and_pos(IK_BLC_SECTION, item_pos),
            (K::ItPragma, C::Pragma(p)) => {
                let (kind, nbr) = canceled_pragma(&p.pragma_str, 0);
                if matches!(kind, b'D' | b'S' | b'T') {
                    self.process_pragma_canceled(kind, nbr, item_pos);
                } else {
                    self.pragmas.insert_pragma(item_pos.line, &p.pragma_str);
                }
            }
            (K::ItIncorrItem | K::ItCanceled, _) => {}
            (kind, content) => panic!("item kind {kind:?} with content {content:?}"),
        }
    }

    /// Transfer2ExporterObj.Process_ItemsContent
    fn t2e_process_items_content(
        &mut self,
        item_kind: ItemKind,
        item_pos: Position,
        content: Option<&mut ItemContent>,
    ) {
        use ItemKind as K;
        match item_kind {
            K::ItRegularStatement
            | K::ItExemplification
            | K::ItGeneralization
            | K::ItConclusion
            | K::ItPerCases
            | K::ItCaseBlock
            | K::ItCaseHead
            | K::ItSupposeHead => {}
            K::ItPrivFuncDefinition
            | K::ItPrivPredDefinition
            | K::ItChoice
            | K::ItReconsider
            | K::ItConstantDefinition
            | K::ItAssumption
            | K::ItExistentialAssumption => {
                if !self.scheme_demonstration {
                    self.t2a_process_items_content(item_kind, item_pos, content);
                }
            }
            K::ItPragma => {
                let Some(ItemContent::Pragma(p)) = &content else {
                    panic!("PragmaPtr of a nil or other content")
                };
                let (kind, nbr) = canceled_pragma(&p.pragma_str, 0);
                if matches!(kind, b'D' | b'S' | b'T') {
                    self.process_pragma_canceled(kind, nbr, item_pos);
                } else if p.pragma_str.starts_with(b"$SECTION") {
                    // the section is not written
                } else {
                    self.t2a_process_items_content(item_kind, item_pos, content);
                }
            }
            _ => self.t2a_process_items_content(item_kind, item_pos, content),
        }
    }

    /// Transfer2AnalyserObj.Process_StartBlock
    fn t2a_process_start_block(&mut self, ws_block: BlockId) {
        self.bi.top().const_var_nbr = self.const_var_nbr;
        let (block_kind, block_pos) = {
            let b = self.text_proper.block(ws_block);
            (b.block_kind, b.block_pos)
        };
        let start = |out: &mut MizOutStream, c: u8| {
            out.out_new_line();
            out.out_char_and_pos(c, block_pos);
            out.out_new_line();
        };
        match block_kind {
            BlockKind::BlDiffuse | BlockKind::BlHereby => start(&mut self.out_file, IK_BLC_DIFFUSE),
            BlockKind::BlProof => start(&mut self.out_file, IK_BLC_PROOF),
            BlockKind::BlCase => start(&mut self.out_file, IK_BLC_CASE),
            BlockKind::BlSuppose => start(&mut self.out_file, IK_BLC_SUPPOSE),
            BlockKind::BlDefinition => self.out_file.out_char_and_pos(IK_BLC_DEFINITION, block_pos),
            BlockKind::BlNotation => self.out_file.out_char_and_pos(IK_BLC_NOTATION, block_pos),
            BlockKind::BlRegistration => self
                .out_file
                .out_char_and_pos(IK_BLC_REGISTRATION, block_pos),
            BlockKind::BlPublicScheme | BlockKind::BlMain => {}
        }
    }

    /// Transfer2AnalyserObj.Process_FinishBlock
    fn t2a_process_finish_block(&mut self, ws_block: BlockId) {
        let (block_kind, block_end_pos) = {
            let b = self.text_proper.block(ws_block);
            (b.block_kind, b.block_end_pos)
        };
        if block_kind != BlockKind::BlMain {
            self.bi.cur_pos = block_end_pos;
            self.out_file
                .out_char_and_pos(IK_MSC_END_BLOCK, block_end_pos);
        }
        self.const_var_nbr = self.bi.top().const_var_nbr;
    }

    /// Transfer2ExporterObj.Process_StartBlock
    fn t2e_process_start_block(&mut self, ws_block: BlockId) {
        self.bi.top().const_var_nbr = self.const_var_nbr;
        match self.text_proper.block(ws_block).block_kind {
            BlockKind::BlDiffuse
            | BlockKind::BlHereby
            | BlockKind::BlCase
            | BlockKind::BlSuppose => {}
            _ => self.t2a_process_start_block(ws_block),
        }
    }

    /// Transfer2ExporterObj.Process_FinishBlock. Quirk kept: gConstVarNbr
    /// is not restored after the blocks it skips.
    fn t2e_process_finish_block(&mut self, ws_block: BlockId) {
        match self.text_proper.block(ws_block).block_kind {
            BlockKind::BlHereby
            | BlockKind::BlDiffuse
            | BlockKind::BlCase
            | BlockKind::BlSuppose => {}
            _ => self.t2a_process_finish_block(ws_block),
        }
    }
}

impl BlockAndItem for Transfer2Analyser<'_> {
    type Stacked = Transfer2AnalyserBlock;

    fn bi(&mut self) -> &mut BlockAndItemObj<Transfer2AnalyserBlock> {
        &mut self.bi
    }

    fn text_proper(&mut self) -> &mut WsTextProper {
        &mut self.text_proper
    }

    /// CreateBlock: a Transfer2AnalyserBlockObj
    fn create_block(&mut self, block_kind: BlockKind) -> Transfer2AnalyserBlock {
        Transfer2AnalyserBlock {
            block_kind,
            const_var_nbr: 0,
        }
    }

    fn process_start_block(&mut self, ws_block: BlockId) {
        if self.exporter {
            self.t2e_process_start_block(ws_block)
        } else {
            self.t2a_process_start_block(ws_block)
        }
    }

    fn process_finish_block(&mut self, ws_block: BlockId) {
        if self.exporter {
            self.t2e_process_finish_block(ws_block)
        } else {
            self.t2a_process_finish_block(ws_block)
        }
    }

    /// Transfer2ExporterObj.Process_Scheme
    fn process_scheme(&mut self, ws_block: Option<BlockId>) {
        if self.exporter {
            self.scheme_demonstration = true;
            self.process_block(ws_block);
            self.scheme_demonstration = false;
        } else {
            self.process_block(ws_block)
        }
    }

    fn process_items_content(
        &mut self,
        item_kind: ItemKind,
        item_pos: Position,
        content: Option<&mut ItemContent>,
    ) {
        if self.exporter {
            self.t2e_process_items_content(item_kind, item_pos, content)
        } else {
            self.t2a_process_items_content(item_kind, item_pos, content)
        }
    }

    /// Process_FinishItem
    fn process_finish_item(&mut self, _ws_item: ItemId) {
        self.out_file.out_new_line();
    }

    /// Process_LibraryReference
    fn process_library_reference(&mut self, r: &mut Reference) {
        match *r {
            Reference::Theorem {
                article_nr,
                theo_nr,
                ..
            } => self.theo_refer_nbr.up(article_nr, theo_nr),
            Reference::Definition {
                article_nr, def_nr, ..
            } => self.def_refer_nbr.up(article_nr, def_nr),
            Reference::Local { .. } => {}
        }
    }

    /// Process_SchemeJustification: counts the scheme (its references are
    /// not walked).
    fn process_scheme_justification(&mut self, inf: &mut Justification) {
        let JustificationBody::Scheme {
            sch_file_nr,
            scheme_id_nr,
            ms_scheme_nr,
            ..
        } = inf.body
        else {
            panic!("MSSchemeJustificationPtr of another justification")
        };
        if sch_file_nr > 0 {
            if scheme_id_nr > 0 {
                self.sch_refer_nbr.up(sch_file_nr, scheme_id_nr);
            }
        } else if scheme_id_nr > 0 {
            let scheme_nr =
                ms_scheme_nr.expect("MSSchemeJustificationPtr of a SchemeJustificationObj");
            if scheme_nr > 0 {
                self.sch_refer_nbr.up(0, scheme_nr);
            }
        }
    }

    /// Process_Justification: Transfer2AnalyserObj walks it and stores it
    /// (unless it is a proof); Transfer2ExporterObj only walks the
    /// references.
    fn process_justification(&mut self, inf: &mut Justification, block: Option<BlockId>) {
        if self.exporter {
            match inf.inf_sort {
                InferenceKind::InfStraightforwardJustification => {
                    self.process_straightforward_justification(inf)
                }
                InferenceKind::InfSchemeJustification => self.process_scheme_justification(inf),
                InferenceKind::InfProof
                | InferenceKind::InfError
                | InferenceKind::InfSkippedProof => {}
            }
            return;
        }
        bi::bi_process_justification(self, inf, block);
        if inf.inf_sort != InferenceKind::InfProof {
            self.store_inference(inf);
        }
    }

    /// Transfer2ExporterObj.Process_RegularStatement: nothing.
    fn process_regular_statement(&mut self, r_stm: &mut RegularStatement, block: Option<BlockId>) {
        if self.exporter {
            return;
        }
        bi::bi_process_regular_statement(self, r_stm, block)
    }

    /// Process_IterartiveEquality
    fn process_iterartive_equality(&mut self, r_stm: &mut IterativeEquality) {
        for step in r_stm.iter_steps.iter_mut() {
            self.out_file
                .out_char_and_pos(IK_ITM_ITER_EQUALITY, step.iter_pos);
            self.store_term(&step.term);
            self.process_justification(&mut step.justification, None);
        }
    }
}

/// Transfer2Analyzer (Transfer2Exporter with `exporter`): reads
/// EnvFileName.msx, walks it writing MizFileName.par and (not for the
/// exporter) MizFileName.ref.
/// The result is CurPos as the transfer leaves it (the last item's
/// end), where Pascal's in-memory Analyze starts.
pub fn transfer2(exporter: bool, files: TransferFiles) -> io::Result<Position> {
    let miz_file_name = files.miz_file_name.to_string();
    let ws_text_proper = read_ms_miz_article(&format!("{}.msx", files.env_file_name))?;
    let mut miz_article = Transfer2Analyser::new(ws_text_proper, exporter, files)?;
    miz_article.process_article();
    miz_article.done(&miz_file_name)?;
    Ok(miz_article.bi.cur_pos)
}

/// Transfer2Analyzer
pub fn transfer2_analyzer(files: TransferFiles) -> io::Result<()> {
    transfer2(false, files).map(|_| ())
}

/// Transfer2Exporter
pub fn transfer2_exporter(files: TransferFiles) -> io::Result<()> {
    transfer2(true, files).map(|_| ())
}
