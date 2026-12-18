// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of the kernel analyzer (analyzer.pas with generato, express,
//! ellipses, justhan; driver `anadrv`) and of the units with which it loads its environment
//! (Load_EnvConstructors, LoadDefinitions, LoadPropertiesReg of
//! kernel/iocorrel.pas, with what they reach of correl, roundcl,
//! identify, builtin) and of the iocorrel XML writer (OutVRFFileObj).
//! The driver `envdrv` writes the environment as tests/analyzer/envdrv.dpr
//! does. The exporter's steps after Analyze up to SaveProperties are
//! extunit (with inlibr's InConstrNum, outlibr's ReadSignatureList, the
//! OutMMLFileObj writers of iocorrel and formats' Out_Format).
//! One module per Pascal unit; see PORTING_NOTES.md.

/// The allocator of every program that links the kernel: mimalloc (MIT)
/// instead of the allocator of libc, since the checker allocates and frees
/// many small terms.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

pub mod accom;
pub mod analysis;
pub mod analyzer;
pub mod builtin;
pub mod checker;
pub mod correl;
pub mod driver;
pub mod e_prep;
pub mod ellipses;
pub mod enums;
pub mod equalizer;
pub mod extunit;
pub mod formats;
pub mod generato;
pub mod identify;
pub mod inf_prep;
pub mod inlibr;
pub mod inout;
pub mod iocorrel;
pub mod itr_prep;
pub mod justhan;
pub mod lexicon;
pub mod limits;
pub mod mizprep;
pub mod outlibr;
pub mod polynom;
pub mod prechecker;
pub mod prephan;
pub mod prepobj;
pub mod prepstage;
pub mod propcoll;
pub mod relpprep;
pub mod roundcl;
pub mod runtime;
pub mod schemes;
pub mod schemhan;
pub mod stdprep;
pub mod td_prep;
pub mod transfer;
pub mod unifier;
pub mod verfinit;
pub mod wsmproc;
pub mod xmldict;

use correl::{
    empty_subst, init_constructors, CCluster, FCluster, FClusterList, FixedVarRec, Frm, FuncDef,
    LexemAndListList, LocPredDef, Pattern, RCluster, Subst, TTPair, Tables, Typ,
};
use generato::{Arity, LevelRec};
use identify::{Definiens, EqualsDef, Identify, PropertyReg, Reduction};
use inout::ParInStream;
use justhan::SntRef;
use limits::{MAX_ARG_NBR, MAX_FUNC_VAR_NBR, MAX_PRED_VAR_NBR, MAX_RES_NBR, MAX_VAR_NBR};
use mizar_parser::errhan::Errors;
use mizar_parser::mobjects::{BinIntFunc, IntSet};
use mizar_parser::Position;
use roundcl::CondClList;
use schemhan::SchRef;
use std::rc::Rc;

/// The global variables of the units, as the loaders leave them.
pub struct Kernel {
    /// Whether the limits of the flex-conjunctions read from files are
    /// corrected (`ellipses::correct_limits`): in the analyzer and the
    /// checker; the accommodator copies them as they are
    pub correct_flex_limits: bool,
    /// Constr (correl) and gBuiltIn (builtin)
    pub tabs: Tables,
    /// gRevReq (builtin)
    pub rev_req: Vec<usize>,
    /// RegisteredCluster (correl)
    pub registered_cluster: Vec<RCluster>,
    /// FunctorCluster (correl)
    pub functor_cluster: FClusterList,
    /// ConditionalCluster (correl)
    pub conditional_cluster: CondClList,
    /// NonZeroTyp (correl)
    pub non_zero_typ: Option<Typ>,
    /// LocArgTyp[1..2*MaxArgNbr+1] (correl; entries are copies of the
    /// types the Pascal pointers point to)
    pub loc_arg_typ: Vec<Option<Typ>>,
    /// BoundVar[1..MaxVarNbr] (correl; copies, as LocArgTyp)
    pub bound_var: Vec<Option<Typ>>,
    /// BoundVarNbr (correl)
    pub bound_var_nbr: i32,
    /// gSubstTrm (correl)
    pub subst: Subst,
    /// gTermCollection (correl)
    pub term_collection: Vec<Rc<TTPair>>,
    /// AfterClusters (iocorrel)
    pub after_clusters: bool,
    /// Definientia (identify)
    pub definientia: Vec<Definiens>,
    /// gPropertiesList (identify)
    pub properties_list: Vec<PropertyReg>,

    // The globals the analyzer adds (correl, generato, errhan, inout).
    /// The errors file and ErrorNbr (errhan)
    pub err: Errors,
    /// StopOnError (mconsole): errhan's Error halts the program at the
    /// first error; here it panics "StopOnError" after recording it
    pub stop_on_error: bool,
    /// SwitchOffUnifier (mconsole, the verifier's option -u): Unification
    /// skips the unifier proper (the pairs of universal formulas)
    pub switch_off_unifier: bool,
    /// CurPos (errhan), set by InFile.InPos
    pub cur_pos: Position,
    /// InFile (inout): the .par file
    pub infile: Option<ParInStream>,
    /// gTermScope (correl)
    pub term_scope: i32,
    /// gExactly[1..2*MaxArgNbr] (correl)
    pub exactly: Vec<bool>,
    /// FixedVar[1..MaxVarNbr] (correl; nIdent is OutVrfFile::fixed_var_ident)
    pub fixed_var: Vec<FixedVarRec>,
    /// LocFuncDef (correl)
    pub loc_func_def: Vec<FuncDef>,
    /// LocPredDef (correl)
    pub loc_pred_def: Vec<LocPredDef>,
    /// The number of defpreds in force (checker stage, which does not keep
    /// their definitions)
    pub loc_pred_count: i32,
    /// CurSchFuncTyp (correl)
    pub cur_sch_func_typ: Vec<Typ>,
    /// ItTyp (correl)
    pub it_typ: Option<Typ>,
    /// g (generato)
    pub g: LevelRec,
    /// gExportableItem (generato)
    pub exportable_item: bool,
    /// gConstInExportableItemOcc (generato)
    pub const_in_exportable_item_occ: bool,
    /// gFraenkelTermAllowed (generato)
    pub fraenkel_term_allowed: bool,
    /// SchFuncArity[1..MaxFuncVarNbr] (generato)
    pub sch_func_arity: Vec<Arity>,
    /// SchPredArity[1..MaxPredVarNbr] (generato)
    pub sch_pred_arity: Vec<Arity>,
    /// ReservedVar[1..MaxResNbr] (generato)
    pub reserved_var: Vec<Option<Typ>>,
    /// Notat (generato)
    pub notat: [Vec<Pattern>; 8],
    /// NotatBase (generato)
    pub notat_base: [usize; 8],
    /// The extension items of Notat (Items^[Count..Count+fExtCount-1]):
    /// the patterns of the open definitional block, invisible to the
    /// lookups until CloseDef adds them (AddExtItems)
    pub notat_ext: [Vec<Pattern>; 8],
    /// gDefBase (correl)
    pub def_base: i32,
    /// The extension items of RegisteredCluster
    pub registered_cluster_ext: Vec<RCluster>,
    /// The extension items of ConditionalCluster
    pub conditional_cluster_ext: Vec<CCluster>,
    /// The extension items of FunctorCluster (in the order of InsertExt)
    pub functor_cluster_ext: Vec<Rc<FCluster>>,

    // The globals the exporter adds (extunit).
    /// gTrans\[c] (iocorrel): the renumbering of the constructors
    pub trans: [Vec<i32>; 7],
    /// gConstrNbr (inoutmml)
    pub constr_nbr: [i32; 7],
    /// gImpSgnNames (inoutmml): the imported signature
    pub imp_sgn_names: Vec<Vec<u8>>,

    // The globals the checker stage adds (InitPrepData; InferConstDef is
    // in `tabs`).
    /// EqDefinientia (identify)
    pub eq_definientia: Vec<Definiens>,
    /// ExDefinientia (identify)
    pub ex_definientia: Vec<Definiens>,
    /// gIdentifications (identify)
    pub identifications: Vec<std::rc::Rc<Identify>>,
    /// gReductions (identify)
    pub reductions: Vec<Reduction>,
    /// gEquals (identify)
    pub equals: LexemAndListList<std::rc::Rc<EqualsDef>>,
    /// gFuncIds (identify): indices into gIdentifications
    pub func_ids: LexemAndListList<usize>,
    /// gEqualsExpansionLevel (identify)
    pub equals_expansion_level: i32,
    /// InferConsts (correl)
    pub infer_consts: IntSet,
    /// gOnlyConstants (correl)
    pub only_constants: bool,
    /// TheoReferNbr (justhan)
    pub theo_refer_nbr: BinIntFunc,
    /// DefReferNbr (justhan)
    pub def_refer_nbr: BinIntFunc,
    /// SchReferNbr (schemhan)
    pub sch_refer_nbr: BinIntFunc,
    /// OrdTheorem (justhan), sorted by the key
    pub ord_theorem: Vec<SntRef>,
    /// DefTheorem (justhan), sorted by the key
    pub def_theorem: Vec<SntRef>,
    /// Ord_Scheme (schemhan), sorted by the key
    pub ord_scheme: Vec<SchRef>,
    /// Propositions (propcoll)
    pub propositions: propcoll::PropList,
    /// PremNbr (justhan)
    pub prem_nbr: i32,
    /// InferOK (justhan)
    pub infer_ok: bool,
    /// Reference[1..PremNbr] (justhan): copies of the formulas (the
    /// Pascal keeps pointers to them; nothing changes them before the
    /// checker, see PORTING_NOTES.md)
    pub reference: Vec<Frm>,
    /// RefPos[1..PremNbr] (justhan)
    pub ref_pos: Vec<Position>,
    /// VerifyPragmaIntervals (pragmas): the line intervals of ::$V-
    pub verify_pragma_intervals: Vec<(i32, i32)>,
    /// SchemePragmaIntervals (pragmas)
    pub scheme_pragma_intervals: Vec<(i32, i32)>,

    // The globals of the checker (prechecker, ellipses).
    /// ConstOvfl, LatOvfl, TrivialError, gVarNbr, ConstBase, Basic
    /// (prechecker), gZeroFunctor (ellipses)
    pub pre: prechecker::PreGlobals,
    /// The globals of the equalizer
    pub eq: equalizer::EqState,
    /// The globals of the unifier set by InitUnifier
    pub uni: unifier::UniTables,
}

impl Kernel {
    /// The state before Load_EnvConstructors (with the constructor tables
    /// of InitConstructors).
    pub fn new() -> Kernel {
        Kernel {
            correct_flex_limits: false,
            tabs: Tables {
                constr: init_constructors(),
                builtin: builtin::initial_builtin(),
                infer_const_def: Default::default(),
            },
            rev_req: Vec::new(),
            registered_cluster: Vec::new(),
            functor_cluster: FClusterList::default(),
            conditional_cluster: CondClList::default(),
            non_zero_typ: None,
            loc_arg_typ: vec![None; 2 * MAX_ARG_NBR + 2],
            bound_var: vec![None; MAX_VAR_NBR + 1],
            bound_var_nbr: 0,
            subst: empty_subst(),
            term_collection: Vec::new(),
            after_clusters: false,
            definientia: Vec::new(),
            properties_list: Vec::new(),
            err: Errors::default(),
            stop_on_error: false,
            switch_off_unifier: false,
            cur_pos: Position { line: 1, col: 1 },
            infile: None,
            term_scope: 0,
            exactly: vec![false; 2 * MAX_ARG_NBR + 1],
            fixed_var: vec![FixedVarRec::default(); MAX_VAR_NBR + 1],
            loc_func_def: Vec::new(),
            loc_pred_def: Vec::new(),
            loc_pred_count: 0,
            cur_sch_func_typ: Vec::new(),
            it_typ: None,
            g: LevelRec::default(),
            exportable_item: false,
            const_in_exportable_item_occ: false,
            fraenkel_term_allowed: true,
            sch_func_arity: vec![Arity::default(); MAX_FUNC_VAR_NBR + 1],
            sch_pred_arity: vec![Arity::default(); MAX_PRED_VAR_NBR + 1],
            reserved_var: vec![None; MAX_RES_NBR + 1],
            notat: Default::default(),
            notat_base: [0; 8],
            notat_ext: Default::default(),
            def_base: 0,
            registered_cluster_ext: Vec::new(),
            conditional_cluster_ext: Vec::new(),
            functor_cluster_ext: Vec::new(),
            trans: Default::default(),
            constr_nbr: [0; 7],
            imp_sgn_names: Vec::new(),
            eq_definientia: Vec::new(),
            ex_definientia: Vec::new(),
            identifications: Vec::new(),
            reductions: Vec::new(),
            equals: Default::default(),
            func_ids: Default::default(),
            equals_expansion_level: 0,
            infer_consts: IntSet::default(),
            only_constants: true,
            theo_refer_nbr: BinIntFunc::default(),
            def_refer_nbr: BinIntFunc::default(),
            sch_refer_nbr: BinIntFunc::default(),
            ord_theorem: Vec::new(),
            def_theorem: Vec::new(),
            ord_scheme: Vec::new(),
            propositions: propcoll::PropList::new(),
            prem_nbr: 0,
            infer_ok: true,
            reference: Vec::new(),
            ref_pos: Vec::new(),
            verify_pragma_intervals: Vec::new(),
            scheme_pragma_intervals: Vec::new(),
            pre: prechecker::PreGlobals::default(),
            eq: equalizer::EqState::default(),
            uni: unifier::UniTables::default(),
        }
    }
}

impl Kernel {
    /// Error (errhan, with PutError = WriteError)
    pub fn error(&mut self, pos: Position, nr: i32) {
        self.err.error(pos, nr);
        if self.stop_on_error {
            panic!("StopOnError");
        }
    }

    /// ErrImm: an error at CurPos
    pub fn err_imm(&mut self, nr: i32) {
        self.error(self.cur_pos, nr);
    }

    /// InFile
    pub fn inf(&mut self) -> &mut ParInStream {
        self.infile.as_mut().expect("InFile is not open")
    }

    /// InFile.InWord
    pub fn in_word(&mut self) {
        self.inf().in_word();
    }

    /// InFile.Current.Kind
    pub fn cur_kind(&self) -> u8 {
        self.infile.as_ref().expect("InFile is not open").kind
    }

    /// InFile.Current.Nr
    pub fn cur_nr(&self) -> i32 {
        self.infile.as_ref().expect("InFile is not open").nr
    }

    /// InFile.InInt
    pub fn in_int(&mut self) -> i32 {
        self.inf().in_int()
    }

    /// InFile.InPos: reads a position and sets CurPos to it
    pub fn in_pos(&mut self) -> Position {
        let p = self.inf().in_pos_raw();
        self.cur_pos = p;
        p
    }
}

impl Default for Kernel {
    fn default() -> Self {
        Kernel::new()
    }
}
