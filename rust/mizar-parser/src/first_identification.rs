// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of base/first_identification.pas, the MSM stage of the verifier
//! (first identification): FirstIdentArticleObj, which walks the article
//! tree read from the .wsx file and identifies labels, variables, schemes,
//! private functors and predicates, replacing the objects of the parser by
//! the MS objects (MSLabelObj, MSVariableObj, ...; here the same tree
//! nodes with their `ms` fields set) and reporting errors; the free
//! variable passes it uses (FreeVarsInExprObj, ...); MSOutMizFileObj and
//! Write_MSMizArticle, the .msx writer; and MSMAnalyzer.
//!
//! The unit-level variables of the Pascal unit (gVariable, gLabIdents, ...)
//! are the fields of `FirstIdGlobals`; the Pascal dynamic arrays are
//! `DynArray`s, which keep the entries above the current count (the Pascal
//! code reads such stale entries, e.g. the serial number of a variable
//! that AppVar does not set). Error reports go to `Errors` as in errhan.
//!
//! MSInMizFileObj and Read_MSMizArticle, the .msx reader of the next
//! stage (kernel/trans2analyzer.pas), are the methods `ms_read_...` of
//! the .wsx reader with `ms` set, and `read_ms_miz_article`.
//!
//! MSMizarPrinterObj and Print_MSMizArticle are in `wsm_printer` (with
//! WSMizarPrinterObj); the display on screen is errhan's `progress`.

use crate::abstract_syntax::{
    Formula, MsLocalDef, MsVar, QualifiedSegment, ReservedDscrType, SegmentKind, Term, Type,
    Variable, VariableKind,
};
use crate::block_and_item::{self as bi, ProcessingArticle, ProcessingArticleObj};
use crate::errhan::Errors;
use crate::formats::Formats;
use crate::mobjects::{IntSet, NatSeq, NatSet};
use crate::pragmas::canceled_pragma;
use crate::syntax::{BlockKind, ItemKind};
use crate::within_expr::{self as we, WithinExpr};
use crate::wsm::*;
use crate::wsx::{name_at, OutWsMizFile, ScannerNames};
use crate::wsx_reader::{init_ws_lookup_tables, InWsMizFile};
use crate::xml::{XmlAttrKind as At, XmlElemKind as El};
use crate::xml_parser::ElementState::{EEnd, EStart};
use mizar_scanner::Position;
use std::io;

/// MaxArgNbr (kernel/limits.pas)
pub const MAX_ARG_NBR: i32 = 13;

/// A Pascal dynamic array as the unit uses it: zero-filled when grown,
/// never shrunk; entries past the end read as zero.
#[derive(Clone, Debug, Default)]
pub struct DynArray<T>(pub Vec<T>);

impl<T: Default + Clone> DynArray<T> {
    /// a\[i] (read)
    pub fn at(&self, i: i32) -> T {
        usize::try_from(i)
            .ok()
            .and_then(|i| self.0.get(i))
            .cloned()
            .unwrap_or_default()
    }

    /// a\[i] (write), growing the array if needed
    pub fn at_mut(&mut self, i: i32) -> &mut T {
        let i = usize::try_from(i).expect("negative index of a dynamic array");
        if i >= self.0.len() {
            self.0.resize(i + 1, T::default());
        }
        &mut self.0[i]
    }
}

/// The records of gLabIdents and gDefLabels.
#[derive(Clone, Copy, Debug, Default)]
pub struct LabIdent {
    pub lab_id: i32,
    pub prop_nr: i32,
    pub lab_nr: i32,
    pub definiens_lab: bool,
    pub pending: bool,
}

/// The records of gVariable.
#[derive(Clone, Copy, Debug, Default)]
pub struct VariableRec {
    pub var_ident: i32,
    pub var_pos: Position,
    pub origin: VariableKind,
    pub var_kind: VariableKind,
    pub serial_nr: i32,
    pub var_nr: i32,
    pub pending: bool,
}

/// The records of gPredVars and gFuncVars (nPredId/nFuncId, ...).
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalVarRec {
    pub id: i32,
    pub id_pos: Position,
    pub arity: i32,
    pub kind: VariableKind,
    pub serial_nr: i32,
    pub nr: i32,
}

/// The records of gReservedVar (nFreeVars, initialized and never used,
/// is left out).
#[derive(Clone, Copy, Debug, Default)]
pub struct ReservedVarRec {
    pub res_var_id: i32,
    pub res_var_pos: Position,
    pub res_var_nr: i32,
    pub pending: bool,
    pub res_type_nr: i32,
}

/// The records of gReservedType (nTyp, assigned and never used, is left
/// out).
#[derive(Clone, Debug, Default)]
pub struct ReservedTypeRec {
    pub free_args: NatSet,
}

/// The unit-level variables of first_identification.pas.
#[derive(Debug, Default)]
pub struct FirstIdGlobals {
    // Labels identification
    pub lab_idents: DynArray<LabIdent>,
    pub def_labels: DynArray<LabIdent>,
    pub lab_nbr: i32,
    pub lab_cntr: i32,
    pub def_lab_nbr: i32,
    pub def_lab_base: i32,
    pub props_nbr: i32,
    // Scheme identification
    pub scheme_ident: NatSeq,
    pub canceled_sch: i32,
    // Variables identification
    pub variable: DynArray<VariableRec>,
    pub var_nbr: i32,
    pub var_segment_base: i32,
    pub rec_var_segment_base: i32,
    pub def_var_base: i32,
    pub bound_var_nbr: i32,
    pub const_var_nbr: i32,
    pub bounds_serial_nbr: i32,
    pub consts_serial_nbr: i32,
    pub def_consts_serial_nbr: i32,
    pub involved: IntSet,
    pub skel_const_set: IntSet,
    // Second order variables identification
    pub pred_vars: DynArray<LocalVarRec>,
    pub func_vars: DynArray<LocalVarRec>,
    pub loc_func_nbr: i32,
    pub loc_pred_nbr: i32,
    pub available_loc_pred_nbr: i32,
    pub available_loc_func_nbr: i32,
    pub serial_priv_func_nbr: i32,
    pub serial_priv_pred_nbr: i32,
    pub priv_func_nbr: i32,
    pub priv_pred_nbr: i32,
    pub sch_func_nbr: i32,
    pub sch_pred_nbr: i32,
    pub sch_func_base: i32,
    pub sch_pred_base: i32,
    pub arity_of_local: i32,
    pub field_nbr: i32,
    pub field: DynArray<i32>,
    // Reserved variables
    pub res_var_nbr: i32,
    pub res_var_base: i32,
    pub res_type_nbr: i32,
    pub reserved_var: DynArray<ReservedVarRec>,
    pub reserved_type: DynArray<ReservedTypeRec>,
}

impl FirstIdGlobals {
    /// LookUp_Var
    pub fn look_up_var(&self, id: i32) -> i32 {
        for k in (1..=self.var_nbr).rev() {
            if self.variable.at(k).var_ident == id {
                return k;
            }
        }
        0
    }

    /// LookUp_ReservedVar
    pub fn look_up_reserved_var(&self, id: i32) -> i32 {
        for k in (1..=self.res_var_nbr).rev() {
            if self.reserved_var.at(k).res_var_id == id {
                return k;
            }
        }
        0
    }

    /// AppVar. Quirk kept: for the origins ReservedVar and the ones not
    /// listed (Bound, Constant, FreeVar, DefConstant are) nSerialNr is not
    /// set, the entry keeps the serial number of its previous occupant.
    pub fn app_var(
        &mut self,
        ident: i32,
        var_origin: VariableKind,
        var_kind: VariableKind,
        pos: Position,
    ) {
        self.var_nbr += 1;
        let n = self.var_nbr;
        {
            let v = self.variable.at_mut(n);
            v.origin = var_origin;
            v.var_kind = var_kind;
            v.var_pos = pos;
            v.var_ident = ident;
            v.pending = true;
        }
        match var_origin {
            VariableKind::Bound => {
                self.bounds_serial_nbr += 1;
                self.bound_var_nbr += 1;
                let (s, b) = (self.bounds_serial_nbr, self.bound_var_nbr);
                let v = self.variable.at_mut(n);
                v.serial_nr = s;
                v.var_nr = b;
            }
            VariableKind::Constant => {
                self.consts_serial_nbr += 1;
                self.const_var_nbr += 1;
                let (s, c) = (self.consts_serial_nbr, self.const_var_nbr);
                let v = self.variable.at_mut(n);
                v.serial_nr = s;
                v.var_nr = c;
            }
            VariableKind::ReservedVar => {
                self.variable.at_mut(n).origin = VariableKind::ReservedVar;
                match var_kind {
                    VariableKind::Bound => {
                        self.bound_var_nbr += 1;
                        let b = self.bound_var_nbr;
                        self.variable.at_mut(n).var_nr = b;
                    }
                    VariableKind::Constant => {
                        self.const_var_nbr += 1;
                        let c = self.const_var_nbr;
                        self.variable.at_mut(n).var_nr = c;
                    }
                    _ => {}
                }
            }
            VariableKind::FreeVar => {
                let r = self.res_var_nbr;
                self.variable.at_mut(n).serial_nr = r;
            }
            VariableKind::DefConstant => {
                self.def_consts_serial_nbr += 1;
                self.const_var_nbr += 1;
                let (s, c) = (self.def_consts_serial_nbr, self.const_var_nbr);
                let v = self.variable.at_mut(n);
                v.serial_nr = s;
                v.var_nr = c;
            }
            _ => {}
        }
    }

    /// Complete_FreeVars. Quirk kept: the element processed is the last
    /// one, but the one deleted afterwards is the last one *then*, which is
    /// another element if a larger one was inserted meanwhile.
    pub fn complete_free_vars(&self, free_vars: &mut NatSet) {
        let mut l_free_vars = free_vars.clone();
        while l_free_vars.count() > 0 {
            let x = l_free_vars.items[l_free_vars.count() - 1];
            let res_type_nr = self.reserved_var.at(x).res_type_nr;
            let free_args = self.reserved_type.at(res_type_nr).free_args;
            for &a in &free_args.items {
                let var_nr = self.look_up_var(self.reserved_var.at(a).res_var_id);
                if var_nr == 0 {
                    l_free_vars.insert_elem(a);
                    free_vars.insert_elem(a);
                }
            }
            let last = l_free_vars.count() - 1;
            l_free_vars.at_delete(last);
        }
    }

    /// AppFuncVar
    pub fn app_func_var(
        &mut self,
        id: i32,
        pos: Position,
        func_var_kind: VariableKind,
        nr: i32,
        func_nr: i32,
        arity: i32,
    ) {
        self.loc_func_nbr += 1;
        *self.func_vars.at_mut(self.loc_func_nbr) = LocalVarRec {
            id,
            id_pos: pos,
            arity,
            kind: func_var_kind,
            serial_nr: nr,
            nr: func_nr,
        };
    }

    /// AppPredVar
    pub fn app_pred_var(
        &mut self,
        id: i32,
        pos: Position,
        pred_var_kind: VariableKind,
        nr: i32,
        pred_nr: i32,
        arity: i32,
    ) {
        self.loc_pred_nbr += 1;
        *self.pred_vars.at_mut(self.loc_pred_nbr) = LocalVarRec {
            id,
            id_pos: pos,
            arity,
            kind: pred_var_kind,
            serial_nr: nr,
            nr: pred_nr,
        };
    }

    /// LookUp_PredVar
    pub fn look_up_pred_var(&self, id: i32, arity: i32) -> i32 {
        for k in (1..=self.available_loc_pred_nbr).rev() {
            let p = self.pred_vars.at(k);
            if p.id == id && p.arity == arity {
                return k;
            }
        }
        0
    }

    /// LookUp_FuncVar
    pub fn look_up_func_var(&self, id: i32, arity: i32) -> i32 {
        for k in (1..=self.available_loc_func_nbr).rev() {
            let f = self.func_vars.at(k);
            if f.id == id && f.arity == arity {
                return k;
            }
        }
        0
    }

    /// AssignFreeVars
    pub fn assign_free_vars(
        &self,
        err: &mut Errors,
        pos: Position,
        free_var: i32,
        res_subst: &mut crate::mobjects::Int2PairOfIntFunc,
    ) {
        let res_type_nr = self.reserved_var.at(free_var).res_type_nr;
        let free_args = self.reserved_type.at(res_type_nr).free_args;
        for &x in &free_args.items {
            let rv = self.reserved_var.at(x);
            let var_nr = self.look_up_var(rv.res_var_id);
            if var_nr != 0 {
                let v = self.variable.at(var_nr);
                if !matches!(v.origin, VariableKind::FreeVar | VariableKind::ReservedVar) {
                    err.error(pos, 163);
                }
                res_subst.assign(x, v.var_kind as i32, v.var_nr);
            } else {
                res_subst.assign(x, VariableKind::ReservedVar as i32, rv.res_var_nr);
            }
        }
    }

    /// AnalyzeSimpleTerm: the MSSimpleTermObj for an identifier.
    pub fn analyze_simple_term(&self, err: &mut Errors, ident: i32, term_pos: Position) -> Term {
        let mut var_nr = self.look_up_var(ident);
        let mut var_kind = VariableKind::Constant;
        let mut origin = VariableKind::Constant;
        let mut serial_nr = 0;
        let mut nr = 0;
        if var_nr != 0 {
            let v = self.variable.at(var_nr);
            if !v.pending {
                origin = v.origin;
                var_kind = v.var_kind;
                serial_nr = v.serial_nr;
                nr = v.var_nr;
            } else {
                err.error(term_pos, 160);
            }
        } else {
            var_nr = self.look_up_reserved_var(ident);
            origin = VariableKind::FreeVar;
            var_kind = VariableKind::FreeVar;
            if var_nr != 0 {
                let rv = self.reserved_var.at(var_nr);
                // PASCAL-ERROR 13 (PASCAL_ERRORS.md): Pascal keeps the number
                // of a variable that is not reserved yet, so the type of
                // `reserve p,q for Element of q` needs itself: the verifier
                // runs for ever or crashes. Number 0 as after error 140.
                if rv.pending {
                    err.error(term_pos, 160);
                } else {
                    serial_nr = rv.res_var_nr;
                }
            } else {
                err.error(term_pos, 140);
            }
        }
        Term::Simple {
            pos: term_pos,
            ident,
            ms: Some(MsVar {
                origin,
                var_kind,
                serial_nr,
                var_nr: nr,
            }),
        }
    }
}

/// MSSimpleTermPtr(aTrm)^: the MS fields of a simple term (panics for a
/// SimpleTermObj, which Pascal would read past its end).
fn ms_simple_term(trm: &mut Term) -> (&mut MsVar, i32, Position) {
    match trm {
        Term::Simple {
            ms: Some(ms),
            ident,
            pos,
        } => (ms, *ident, *pos),
        _ => panic!("MSSimpleTermPtr of another term"),
    }
}

/// MSImplicitlyQualifiedSegmentPtr(aSegm)^: (nIdentifier, nResType).
fn ms_implicit_segment(segm: &mut QualifiedSegment) -> (&mut Variable, &mut ReservedDscrType) {
    match segm {
        QualifiedSegment::Implicit {
            identifier,
            res_type: Some(res_type),
            ..
        } => (identifier, res_type),
        _ => panic!("MSImplicitlyQualifiedSegmentPtr of another segment"),
    }
}

/// `(nSegmentSort = ikImplQualifiedSegm) and
/// (MSVariablePtr(nIdentifier)^.nSerialNr = aFreeVar)`
fn binds_free_var(segm: &QualifiedSegment, free_var: i32) -> bool {
    match segm {
        QualifiedSegment::Implicit { identifier, .. } => identifier.ms().serial_nr == free_var,
        QualifiedSegment::Explicit { .. } => false,
    }
}

/// The positions of the scope index strings of AdjustFreeVarScopeObj and
/// AddFreeVarInScopeObj: nScopeIndex, nBranchNr and their updates.
#[derive(Debug)]
struct ScopeIndex {
    /// nScopeIndex
    scope_index: Vec<u8>,
    /// nBranchNr
    branch_nr: u8,
}

impl ScopeIndex {
    /// nScopeIndex:=''; nBranchNr:=pred('A')
    fn new() -> ScopeIndex {
        ScopeIndex {
            scope_index: Vec::new(),
            branch_nr: b'A' - 1,
        }
    }

    /// inc(nBranchNr); nScopeIndex:=nScopeIndex+nBranchNr;
    /// nBranchNr:=pred('A')
    fn enter(&mut self) {
        self.branch_nr = self.branch_nr.wrapping_add(1);
        self.scope_index.push(self.branch_nr);
        self.branch_nr = b'A' - 1;
    }

    /// nBranchNr:=nScopeIndex[length(nScopeIndex)];
    /// delete(nScopeIndex,length(nScopeIndex),1)
    fn leave(&mut self) {
        self.branch_nr = self.scope_index.pop().expect("empty scope index");
    }
}

/// FreeVarsInExprObj
struct FreeVarsInExpr<'g> {
    g: &'g FirstIdGlobals,
    /// nFreeVars
    free_vars: NatSet,
}

impl WithinExpr for FreeVarsInExpr<'_> {
    fn process_simple_term(&mut self, trm: &mut Term) {
        let (ms, _, _) = ms_simple_term(trm);
        if ms.origin == VariableKind::FreeVar {
            self.free_vars.insert_elem(ms.serial_nr);
        }
    }

    fn process_implicitly_qualified_variable(&mut self, segm: &mut QualifiedSegment) {
        let (identifier, res_type) = ms_implicit_segment(segm);
        self.process_variable(identifier);
        for p in &res_type.res_subst.list {
            if p.y1 == VariableKind::ReservedVar as i32 {
                self.free_vars.insert_elem(p.y2);
            }
        }
    }
}

impl FreeVarsInExpr<'_> {
    /// Complete_FreeVarsInExpr
    fn complete_free_vars_in_expr(&mut self) {
        self.g.complete_free_vars(&mut self.free_vars);
    }
}

/// Free2ResVarsInExprObj
struct Free2ResVarsInExpr {
    /// nFreeVar
    free_var: i32,
}

impl WithinExpr for Free2ResVarsInExpr {
    fn process_simple_term(&mut self, trm: &mut Term) {
        let (ms, _, _) = ms_simple_term(trm);
        if ms.origin == VariableKind::FreeVar && ms.serial_nr == self.free_var {
            ms.origin = VariableKind::ReservedVar;
        }
    }

    fn process_implicitly_qualified_variable(&mut self, segm: &mut QualifiedSegment) {
        self.process_variable(bi::implicit_identifier(segm));
    }
}

/// AdjustFreeVarScopeObj (nFreeVarSets, never used, is left out). A new
/// object stands for Initialize.
struct AdjustFreeVarScope<'g> {
    g: &'g FirstIdGlobals,
    /// nFreeVar
    free_var: i32,
    /// nAdjScopeNbr
    adj_scope_nbr: i32,
    /// nAdjScopeIndex
    adj_scope_index: Vec<u8>,
    scope: ScopeIndex,
}

impl<'g> AdjustFreeVarScope<'g> {
    /// Init and Initialize(aFreeVar)
    fn new(g: &'g FirstIdGlobals, free_var: i32) -> AdjustFreeVarScope<'g> {
        AdjustFreeVarScope {
            g,
            free_var,
            adj_scope_nbr: 0,
            adj_scope_index: Vec::new(),
            scope: ScopeIndex::new(),
        }
    }

    /// AdjustFreeVarScope: nAdjScopeIndex becomes the common prefix of the
    /// scope indices met.
    fn adjust_free_var_scope(&mut self) {
        if self.adj_scope_nbr > 0 {
            if self.adj_scope_index != self.scope.scope_index {
                let common = self
                    .adj_scope_index
                    .iter()
                    .zip(&self.scope.scope_index)
                    .take_while(|(a, b)| a == b)
                    .count();
                self.adj_scope_index.truncate(common);
            }
        } else {
            self.adj_scope_index = self.scope.scope_index.clone();
        }
        self.adj_scope_nbr += 1;
    }
}

impl WithinExpr for AdjustFreeVarScope<'_> {
    fn process_simple_term(&mut self, trm: &mut Term) {
        let (ms, _, _) = ms_simple_term(trm);
        if matches!(ms.origin, VariableKind::FreeVar | VariableKind::ReservedVar) {
            if ms.serial_nr == self.free_var {
                self.adjust_free_var_scope();
            } else {
                let g = self.g;
                let res_type_nr = g.reserved_var.at(ms.serial_nr).res_type_nr;
                for &x in &g.reserved_type.at(res_type_nr).free_args.items {
                    if g.reserved_var.at(x).res_var_nr == self.free_var {
                        self.adjust_free_var_scope();
                        return;
                    }
                }
            }
        }
    }

    fn process_implicitly_qualified_variable(&mut self, segm: &mut QualifiedSegment) {
        let (identifier, res_type) = ms_implicit_segment(segm);
        self.process_variable(identifier);
        let g = self.g;
        let res_type_nr = g.reserved_var.at(identifier.ms().serial_nr).res_type_nr;
        if g.reserved_type
            .at(res_type_nr)
            .free_args
            .has_in_dom(self.free_var)
            && !res_type.res_subst.has_in_dom(self.free_var)
        {
            self.adjust_free_var_scope();
        }
    }

    fn process_start_fraenkel_term(&mut self, _trm: &mut Term) {
        self.scope.enter();
    }

    fn process_finish_fraenkel_term(&mut self, _trm: &mut Term) {
        self.scope.leave();
    }

    fn process_fraenkel_terms_scope(&mut self, frm: &mut Formula) {
        self.scope.enter();
        self.process_formula(frm);
        self.scope.leave();
    }

    fn process_simple_fraenkel_term(&mut self, trm: &mut Term) {
        let (postqualification, sample) = we::fraenkel_parts(trm);
        for s in postqualification.iter_mut() {
            self.process_variables_segment(s);
        }
        if postqualification
            .iter()
            .any(|s| binds_free_var(s, self.free_var))
        {
            return;
        }
        self.process_term(sample);
    }

    fn process_quantified_formula(&mut self, frm: &mut Formula) {
        let (segment, scope) = we::quantified_parts(frm);
        self.process_variables_segment(segment);
        if binds_free_var(segment, self.free_var) {
            return;
        }
        self.process_formula(scope);
    }
}

/// The MSImplicitlyQualifiedSegmentObj that binds the free variable
/// aFreeVar (reserved), at aPos, with its substitution (AssignFreeVars).
fn free_var_segment(
    g: &FirstIdGlobals,
    err: &mut Errors,
    pos: Position,
    free_var: i32,
) -> QualifiedSegment {
    let rv = g.reserved_var.at(free_var);
    let var = Variable::ms_variable(
        pos,
        rv.res_var_id,
        VariableKind::ReservedVar,
        VariableKind::Bound,
        free_var,
        0,
    );
    let mut res_type = ReservedDscrType::new(pos, var.ident, rv.res_type_nr);
    g.assign_free_vars(err, pos, free_var, &mut res_type.res_subst);
    QualifiedSegment::ms_implicitly_qualified(pos, var, res_type)
}

/// AddFreeVarInScopeObj; its levels are SetBoundVarStackedObj (gVarNbr
/// and gBoundVarNbr saved and restored).
struct AddFreeVarInScope<'g> {
    g: &'g mut FirstIdGlobals,
    err: &'g mut Errors,
    /// nFreeVar
    free_var: i32,
    /// nAdjScopeIndex
    adj_scope_index: Vec<u8>,
    scope: ScopeIndex,
    levels: Vec<(i32, i32)>,
}

impl<'g> AddFreeVarInScope<'g> {
    /// Init (sets gBoundVarNbr to 0)
    fn new(
        g: &'g mut FirstIdGlobals,
        err: &'g mut Errors,
        free_var: i32,
        adj_scope_index: Vec<u8>,
    ) -> AddFreeVarInScope<'g> {
        g.bound_var_nbr = 0;
        AddFreeVarInScope {
            g,
            err,
            free_var,
            adj_scope_index,
            scope: ScopeIndex::new(),
            levels: Vec::new(),
        }
    }
}

impl WithinExpr for AddFreeVarInScope<'_> {
    fn create_expressions_variable_level(&mut self) {
        self.levels.push((self.g.var_nbr, self.g.bound_var_nbr));
    }

    fn dispose_expressions_variable_level(&mut self) {
        let (v, b) = self.levels.pop().expect("empty level stack");
        self.g.var_nbr = v;
        self.g.bound_var_nbr = b;
    }

    fn process_variable(&mut self, var: &mut Variable) {
        let origin = var.ms().origin;
        self.g
            .app_var(var.ident, origin, VariableKind::Bound, var.pos);
        let ms = var.ms_mut();
        ms.var_kind = VariableKind::Bound;
        ms.var_nr = self.g.bound_var_nbr;
    }

    fn process_simple_term(&mut self, trm: &mut Term) {
        let (ms, _, _) = ms_simple_term(trm);
        if ms.origin == VariableKind::FreeVar && ms.serial_nr == self.free_var {
            ms.origin = VariableKind::ReservedVar;
            ms.var_kind = VariableKind::Bound;
        }
    }

    fn process_start_fraenkel_term(&mut self, _trm: &mut Term) {
        self.scope.enter();
    }

    fn process_finish_fraenkel_term(&mut self, trm: &mut Term) {
        if self.scope.scope_index == self.adj_scope_index {
            let pos = trm.pos();
            let segm = free_var_segment(self.g, self.err, pos, self.free_var);
            let (postqualification, _) = we::fraenkel_parts(trm);
            postqualification.insert(0, segm);
            let mut f2rv = Free2ResVarsInExpr {
                free_var: self.free_var,
            };
            f2rv.process_term(trm);
        }
        self.scope.leave();
    }

    fn process_fraenkel_terms_scope(&mut self, frm: &mut Formula) {
        self.scope.enter();
        self.process_formula(frm);
        if self.scope.scope_index == self.adj_scope_index {
            let pos = frm.pos();
            let segm = free_var_segment(self.g, self.err, pos, self.free_var);
            let scope = std::mem::replace(frm, Formula::Incorrect { pos });
            *frm = Formula::universal_formula(pos, segm, scope);
            let mut f2rv = Free2ResVarsInExpr {
                free_var: self.free_var,
            };
            f2rv.process_formula(frm);
        }
        self.scope.leave();
    }

    fn process_simple_fraenkel_term(&mut self, trm: &mut Term) {
        let (postqualification, sample) = we::fraenkel_parts(trm);
        for s in postqualification.iter_mut() {
            self.process_variables_segment(s);
        }
        if postqualification
            .iter()
            .any(|s| binds_free_var(s, self.free_var))
        {
            return;
        }
        self.process_term(sample);
    }

    fn process_quantified_formula(&mut self, frm: &mut Formula) {
        let (segment, scope) = we::quantified_parts(frm);
        self.process_variables_segment(segment);
        if binds_free_var(segment, self.free_var) {
            return;
        }
        self.process_formula(scope);
    }
}

/// SetVarInExpressionObj; its levels are SetBoundVarStackedObj.
struct SetVarInExpression<'g> {
    g: &'g mut FirstIdGlobals,
    levels: Vec<(i32, i32)>,
}

impl<'g> SetVarInExpression<'g> {
    /// Init (sets gBoundVarNbr to 0)
    fn new(g: &'g mut FirstIdGlobals) -> SetVarInExpression<'g> {
        g.bound_var_nbr = 0;
        SetVarInExpression {
            g,
            levels: Vec::new(),
        }
    }
}

impl WithinExpr for SetVarInExpression<'_> {
    fn create_expressions_variable_level(&mut self) {
        self.levels.push((self.g.var_nbr, self.g.bound_var_nbr));
    }

    fn dispose_expressions_variable_level(&mut self) {
        let (v, b) = self.levels.pop().expect("empty level stack");
        self.g.var_nbr = v;
        self.g.bound_var_nbr = b;
    }

    fn process_simple_term(&mut self, trm: &mut Term) {
        let (ms, ident, _) = ms_simple_term(trm);
        if ms.var_kind == VariableKind::Bound {
            let var_nr = self.g.look_up_var(ident);
            ms.var_nr = self.g.variable.at(var_nr).var_nr;
        } else if ms.origin == VariableKind::ReservedVar {
            let var_nr = self.g.look_up_var(ident);
            let v = self.g.variable.at(var_nr);
            ms.var_kind = v.var_kind;
            ms.var_nr = v.var_nr;
        }
    }

    fn process_variable(&mut self, var: &mut Variable) {
        let origin = var.ms().origin;
        self.g
            .app_var(var.ident, origin, VariableKind::Bound, var.pos);
        let ms = var.ms_mut();
        ms.var_kind = VariableKind::Bound;
        ms.var_nr = self.g.bound_var_nbr;
    }

    fn process_implicitly_qualified_variable(&mut self, segm: &mut QualifiedSegment) {
        let (identifier, res_type) = ms_implicit_segment(segm);
        self.process_variable(identifier);
        for p in res_type.res_subst.list.iter_mut() {
            if p.y1 == VariableKind::ReservedVar as i32 || p.y1 == VariableKind::Bound as i32 {
                let var_nr = self.g.look_up_var(self.g.reserved_var.at(p.x).res_var_id);
                if var_nr != 0 {
                    let v = self.g.variable.at(var_nr);
                    p.y1 = v.var_kind as i32;
                    p.y2 = v.var_nr;
                }
            }
        }
    }
}

/// NoImplicitQualificationErrorObj
struct NoImplicitQualificationError<'g> {
    g: &'g FirstIdGlobals,
    err: &'g mut Errors,
    /// nFreeVar
    free_var: i32,
}

impl WithinExpr for NoImplicitQualificationError<'_> {
    fn process_simple_term(&mut self, trm: &mut Term) {
        let (ms, _, pos) = ms_simple_term(trm);
        if matches!(ms.origin, VariableKind::FreeVar | VariableKind::ReservedVar) {
            if self.free_var == 0 || ms.serial_nr == 0 {
                return;
            }
            if ms.serial_nr == self.free_var {
                self.err.error(pos, 143);
            } else {
                let g = self.g;
                let res_type_nr = g.reserved_var.at(ms.serial_nr).res_type_nr;
                for &x in &g.reserved_type.at(res_type_nr).free_args.items {
                    if g.reserved_var.at(x).res_var_nr == self.free_var {
                        self.err.error(pos, 143);
                        return;
                    }
                }
            }
        }
    }
}

/// The objects of the stack of FirstIdentArticleObj: FirstIdBlockObj,
/// FirstIdItemObj and FirstIdSubexprObj, in one record (fields zero when
/// created, as the Pascal constructors leave them).
#[derive(Clone, Copy, Debug, Default)]
pub struct FirstIdStacked {
    // FirstIdItemObj
    pub item_with_block: bool,
    pub last_props_nbr: i32,
    pub last_label_nbr: i32,
    // FirstIdBlockObj
    pub lab_nbr: i32,
    pub lab_cntr: i32,
    pub props_nbr: i32,
    pub label_nr: i32,
    pub loc_func_nbr: i32,
    pub loc_pred_nbr: i32,
    pub priv_func_base: i32,
    pub priv_pred_base: i32,
    /// nVarNbr (also of FirstIdSubexprObj)
    pub var_nbr: i32,
    pub const_var_nbr: i32,
}

/// FirstIdentArticleObj. The formats collection is gFormatsColl, the
/// errors those of errhan.
pub struct FirstIdentArticle<'a> {
    pub pa: ProcessingArticleObj<FirstIdStacked>,
    /// nTextProper
    pub tree: &'a mut WsTextProper,
    pub g: FirstIdGlobals,
    pub err: &'a mut Errors,
    pub formats: &'a mut Formats,
    /// nLastFreeVars
    pub last_free_vars: NatSet,
    /// nProcessingReservationSegment
    pub processing_reservation_segment: bool,
}

impl<'a> FirstIdentArticle<'a> {
    /// FirstIdentArticleObj.Init (CurPos is set to 1,1)
    pub fn new(
        tree: &'a mut WsTextProper,
        err: &'a mut Errors,
        formats: &'a mut Formats,
    ) -> FirstIdentArticle<'a> {
        let cur_pos = Position { line: 1, col: 1 };
        let mut g = FirstIdGlobals::default();
        *g.variable.at_mut(0) = VariableRec {
            var_ident: 0,
            var_pos: cur_pos,
            origin: VariableKind::FreeVar,
            var_kind: VariableKind::FreeVar,
            serial_nr: 0,
            var_nr: 0,
            pending: true,
        };
        *g.field.at_mut(0) = 0;
        *g.pred_vars.at_mut(0) = LocalVarRec {
            kind: VariableKind::PrivatePred,
            ..LocalVarRec::default()
        };
        *g.func_vars.at_mut(0) = LocalVarRec {
            kind: VariableKind::PrivateFunc,
            ..LocalVarRec::default()
        };
        *g.reserved_var.at_mut(0) = ReservedVarRec {
            res_var_id: 0,
            res_var_pos: cur_pos,
            res_var_nr: 0,
            pending: true,
            res_type_nr: 0,
        };
        *g.reserved_type.at_mut(0) = ReservedTypeRec::default();
        FirstIdentArticle {
            pa: ProcessingArticleObj::new(cur_pos),
            tree,
            g,
            err,
            formats,
            last_free_vars: NatSet::default(),
            processing_reservation_segment: false,
        }
    }

    /// ErrImm: an error at CurPos.
    fn err_imm(&mut self, nr: i32) {
        self.err.error(self.pa.cur_pos.get(), nr);
    }

    /// nStackArr[nStackCnt] as a FirstIdBlockObj, FirstIdItemObj or
    /// FirstIdSubexprObj
    fn top(&mut self) -> &mut FirstIdStacked {
        self.pa.top()
    }

    /// FirstIdBlockPtr(nBlockPtr)^
    fn block_obj(&mut self) -> &mut FirstIdStacked {
        let b = self.pa.block_ptr;
        &mut self.pa.stack[b]
    }

    /// Process_DefConstant
    pub fn process_def_constant(&mut self, var: &mut Variable) {
        self.g.app_var(
            var.ident,
            VariableKind::DefConstant,
            VariableKind::Constant,
            var.pos,
        );
        var.ms = Some(MsVar {
            origin: VariableKind::DefConstant,
            var_kind: VariableKind::Constant,
            serial_nr: self.g.variable.at(self.g.var_nbr).serial_nr,
            var_nr: self.g.const_var_nbr,
        });
    }

    /// MatchingImplicitlyQualifiedVariable
    fn matching_implicitly_qualified_variable(
        &mut self,
        segm: &mut QualifiedSegment,
        kind: VariableKind,
    ) {
        let QualifiedSegment::Implicit {
            pos,
            identifier,
            res_type,
        } = segm
        else {
            panic!("ImplicitlyQualifiedSegmentPtr of an explicitly qualified segment")
        };
        let segm_pos = *pos;
        let mut var_nr = self.g.look_up_reserved_var(identifier.ident);
        if var_nr == 0 {
            self.err.error(segm_pos, 140);
        } else if self.g.reserved_var.at(var_nr).pending {
            // PASCAL-ERROR 13 (PASCAL_ERRORS.md): not checked in Pascal; the
            // type of `reserve q for Element of {q : ...}` would need itself.
            self.err.error(segm_pos, 160);
            var_nr = 0;
        }
        identifier.ms_mut().serial_nr = var_nr;
        let n = self.g.var_nbr;
        self.g.variable.at_mut(n).serial_nr = var_nr;
        let mut res_des_type = ReservedDscrType::new(
            segm_pos,
            identifier.ident,
            self.g.reserved_var.at(var_nr).res_type_nr,
        );
        self.g
            .assign_free_vars(self.err, segm_pos, var_nr, &mut res_des_type.res_subst);
        if matches!(kind, VariableKind::Constant | VariableKind::DefConstant) {
            for p in res_des_type.res_subst.list.iter_mut() {
                if p.y1 == VariableKind::ReservedVar as i32 {
                    p.y1 = kind as i32;
                    p.y2 = 0;
                    self.err.error(segm_pos, 143);
                }
            }
        }
        *res_type = Some(Box::new(res_des_type));
    }

    /// The part of Process_ImplicitlyQualified*Variable after the
    /// variable: nOrigin:=ReservedVar and the matching.
    fn implicitly_qualified(&mut self, segm: &mut QualifiedSegment, kind: VariableKind) {
        bi::implicit_identifier(segm).ms_mut().origin = VariableKind::ReservedVar;
        let n = self.g.var_nbr;
        self.g.variable.at_mut(n).origin = VariableKind::ReservedVar;
        self.matching_implicitly_qualified_variable(segm, kind);
    }

    /// The free variable passes of Process_TypeWithFVScope and
    /// Process_TermWithFVScope (`walk` is lFV^.Process_Type etc. on the
    /// expression): AdjustFreeVarScope, then NoImplicitQualificationError
    /// or AddFreeVarInScope for every free variable, last to first.
    fn free_vars_in_scope<E>(
        &mut self,
        expr: &mut E,
        pos: Position,
        check_reservation: bool,
        walk: fn(&mut dyn WithinExpr, &mut E),
    ) {
        let mut fv = FreeVarsInExpr {
            g: &self.g,
            free_vars: NatSet::default(),
        };
        walk(&mut fv, expr);
        if fv.free_vars.count() > 0 {
            fv.complete_free_vars_in_expr();
            let free_vars = fv.free_vars.items.clone();
            for &x in free_vars.iter().rev() {
                let mut afv = AdjustFreeVarScope::new(&self.g, x);
                walk(&mut afv, expr);
                let adj_scope_index = afv.adj_scope_index;
                if adj_scope_index.is_empty() {
                    if !(check_reservation && self.processing_reservation_segment) {
                        let mut niq = NoImplicitQualificationError {
                            g: &self.g,
                            err: self.err,
                            free_var: x,
                        };
                        walk(&mut niq, expr);
                        if x != 0 {
                            self.err.error(pos, 143);
                        }
                    }
                } else {
                    let mut add_fv =
                        AddFreeVarInScope::new(&mut self.g, self.err, x, adj_scope_index);
                    walk(&mut add_fv, expr);
                }
            }
        }
        self.last_free_vars.done();
        let mut sbv = SetVarInExpression::new(&mut self.g);
        walk(&mut sbv, expr);
    }
}

impl ProcessingArticle for FirstIdentArticle<'_> {
    type Stacked = FirstIdStacked;

    /// MSMAnalyzer sets nDisplayInformationOnScreen
    fn display_item_line(&mut self, line: i32) {
        crate::errhan::progress(line, self.err.error_nbr);
    }

    fn pa(&mut self) -> &mut ProcessingArticleObj<FirstIdStacked> {
        &mut self.pa
    }

    fn text_proper(&mut self) -> &mut WsTextProper {
        self.tree
    }

    fn create_block(&mut self, _block_kind: BlockKind) -> FirstIdStacked {
        FirstIdStacked::default()
    }

    fn create_item(&mut self, _item_kind: ItemKind) -> FirstIdStacked {
        FirstIdStacked::default()
    }

    fn create_expressions_variable_level(&mut self) -> FirstIdStacked {
        FirstIdStacked {
            var_nbr: self.g.var_nbr,
            ..FirstIdStacked::default()
        }
    }

    fn process_private_reference(&mut self, r: &mut Reference) {
        let Reference::Local { pos, lab_id, .. } = *r else {
            panic!("Process_PrivateReference of a library reference")
        };
        let mut found = None;
        for k in (1..=self.g.lab_nbr).rev() {
            let l = self.g.lab_idents.at(k);
            if l.lab_id == lab_id {
                found = Some(l);
                break;
            }
        }
        let (ref_nr, lab_nr) = match found {
            Some(l) if l.pending => {
                self.err.error(pos, 145);
                (0, 0)
            }
            Some(l) => (l.prop_nr, l.lab_nr),
            None => {
                self.err.error(pos, 144);
                (0, 0)
            }
        };
        *r = Reference::ms_local_reference(lab_id, pos, ref_nr, lab_nr);
    }

    fn process_label(&mut self, lab: &mut Option<Label>) {
        self.g.props_nbr += 1;
        let g = &mut self.g;
        match lab {
            Some(l) => {
                let mut label_nr = 0;
                if l.label_id_nr > 0 {
                    g.lab_nbr += 1;
                    g.lab_cntr += 1;
                    label_nr = g.lab_nbr - g.def_lab_nbr;
                    *g.lab_idents.at_mut(g.lab_nbr) = LabIdent {
                        lab_id: l.label_id_nr,
                        prop_nr: g.props_nbr,
                        lab_nr: g.lab_cntr,
                        pending: true,
                        definiens_lab: false,
                    };
                }
                *l = Label::ms_label(l.label_id_nr, l.pos, g.props_nbr, label_nr);
            }
            None => *lab = Some(Label::ms_label(0, self.pa.cur_pos.get(), g.props_nbr, 0)),
        }
    }

    fn process_definiens_label(&mut self, lab: &mut Option<Label>) {
        self.g.props_nbr += 1;
        let g = &mut self.g;
        let l = lab.as_mut().expect("Process_DefiniensLabel of a nil label");
        let mut label_nr = 0;
        if l.label_id_nr > 0 {
            g.def_lab_nbr += 1;
            label_nr = g.def_lab_base + g.def_lab_nbr;
            let d = LabIdent {
                lab_id: l.label_id_nr,
                prop_nr: g.props_nbr,
                lab_nr: 0,
                pending: true,
                definiens_lab: true,
            };
            *g.def_labels.at_mut(g.def_lab_nbr) = d;
            g.lab_nbr += 1;
            *g.lab_idents.at_mut(g.lab_nbr) = d;
        }
        *l = Label::ms_label(l.label_id_nr, l.pos, g.props_nbr, label_nr);
    }

    fn process_straightforward_justification(&mut self, inf: &mut Justification) {
        bi::process_references(self, inf.references_mut());
        let props_nbr = self.block_obj().props_nbr;
        let lab_cntr = self.g.lab_cntr;
        let JustificationBody::Straightforward {
            references,
            linked,
            link_pos,
        } = &mut inf.body
        else {
            panic!("StraightforwardJustificationPtr of another justification")
        };
        if *linked {
            references.insert(
                0,
                Reference::ms_local_reference(0, *link_pos, props_nbr, lab_cntr),
            );
        }
    }

    fn process_scheme_justification(&mut self, inf: &mut Justification) {
        let inf_pos = inf.inf_pos;
        let JustificationBody::Scheme {
            sch_file_nr,
            scheme_id_nr,
            scheme_inf_pos,
            ms_scheme_nr,
            ..
        } = &mut inf.body
        else {
            panic!("SchemeJustificationPtr of another justification")
        };
        // MSSchemeJustificationObj.Init: nSchemeInfPos:=nInfPos
        *scheme_inf_pos = inf_pos;
        *ms_scheme_nr = Some(0);
        let (sch_file_nr, scheme_id_nr) = (*sch_file_nr, *scheme_id_nr);
        if sch_file_nr > 0 {
            if scheme_id_nr == 0 {
                self.err_imm(146);
            }
        } else if scheme_id_nr > 0 {
            let nr = self.g.scheme_ident.index_of(scheme_id_nr) + 1 + self.g.canceled_sch;
            if let JustificationBody::Scheme { ms_scheme_nr, .. } = &mut inf.body {
                *ms_scheme_nr = Some(nr);
            }
            if nr == 0 {
                self.err_imm(191);
            }
        }
        self.process_references(inf.references_mut());
    }

    fn process_scheme_head(&mut self, sch: &mut Scheme) {
        self.g.sch_func_base = self.g.sch_func_nbr;
        self.g.sch_pred_base = self.g.sch_pred_nbr;
        self.g.scheme_ident.insert_elem(sch.scheme_id_nr);
        sch.ms_scheme_nr = Some(self.g.scheme_ident.count() + self.g.canceled_sch);
        bi::process_scheme_head(self, sch);
    }

    fn process_start_block(&mut self, ws_block: BlockId) {
        let (lab_nbr, lab_cntr, props_nbr) = (self.g.lab_nbr, self.g.lab_cntr, self.g.props_nbr);
        let (loc_func_nbr, loc_pred_nbr) = (self.g.loc_func_nbr, self.g.loc_pred_nbr);
        let (var_nbr, const_var_nbr) = (self.g.var_nbr, self.g.const_var_nbr);
        let (priv_func_nbr, priv_pred_nbr) = (self.g.priv_func_nbr, self.g.priv_pred_nbr);
        let top = self.top();
        top.lab_nbr = lab_nbr;
        top.lab_cntr = lab_cntr;
        top.props_nbr = props_nbr + 1;
        top.loc_func_nbr = loc_func_nbr;
        top.loc_pred_nbr = loc_pred_nbr;
        top.var_nbr = var_nbr;
        top.const_var_nbr = const_var_nbr;
        top.priv_func_base = priv_func_nbr;
        top.priv_pred_base = priv_pred_nbr;
        self.g.available_loc_func_nbr = loc_func_nbr;
        self.g.available_loc_pred_nbr = loc_pred_nbr;
        let (block_kind, block_pos) = {
            let b = self.tree.block(ws_block);
            (b.block_kind, b.block_pos)
        };
        match block_kind {
            BlockKind::BlNotation | BlockKind::BlRegistration | BlockKind::BlDefinition => {
                self.g.def_lab_nbr = 0;
                self.g.def_lab_base = self.g.lab_nbr;
                self.g.def_var_base = self.g.var_nbr;
                self.g.skel_const_set.clear();
            }
            BlockKind::BlProof if self.last_free_vars.count() > 0 => {
                let mut items = Vec::new();
                for &x in &self.last_free_vars.items {
                    let rv = self.g.reserved_var.at(x);
                    let mut item = WsItem::new(ItemKind::ItGeneralization, block_pos);
                    let var = Variable::new(block_pos, rv.res_var_id);
                    item.content = Some(ItemContent::QualifiedSegment(Box::new(
                        QualifiedSegment::implicitly_qualified(block_pos, var),
                    )));
                    self.tree.items.push(item);
                    items.push(ItemId(self.tree.items.len() - 1));
                }
                let b = self.tree.block_mut(ws_block);
                items.append(&mut b.items);
                b.items = items;
                self.last_free_vars.done();
            }
            _ => {}
        }
    }

    fn process_finish_block(&mut self, ws_block: BlockId) {
        let top = *self.top();
        self.g.lab_nbr = top.lab_nbr;
        self.g.lab_cntr = top.lab_cntr;
        self.g.props_nbr = top.props_nbr;
        let cnt = self.pa.stack_cnt();
        if cnt > 0 {
            self.pa.stack[cnt - 1].item_with_block = true;
        }
        if self.tree.block(ws_block).block_kind == BlockKind::BlDefinition {
            let g = &mut self.g;
            for i in 1..=g.def_lab_nbr {
                g.lab_nbr += 1;
                g.lab_cntr += 1;
                let mut d = g.def_labels.at(i);
                d.lab_nr = g.lab_cntr;
                d.pending = false;
                *g.lab_idents.at_mut(g.lab_nbr) = d;
            }
            g.def_lab_nbr = 0;
        }
        self.g.var_nbr = top.var_nbr;
        self.g.const_var_nbr = top.const_var_nbr;
        self.g.loc_func_nbr = top.loc_func_nbr;
        self.g.loc_pred_nbr = top.loc_pred_nbr;
        self.g.available_loc_func_nbr = self.g.loc_func_nbr;
        self.g.available_loc_pred_nbr = self.g.loc_pred_nbr;
        self.g.priv_func_nbr = top.priv_func_base;
        self.g.priv_pred_nbr = top.priv_pred_base;
    }

    fn process_pragma(&mut self, pragma: &mut Pragma) {
        let (kind, nbr) = canceled_pragma(&pragma.pragma_str, 0);
        if kind == b'S' {
            self.g.canceled_sch += nbr;
        }
    }

    fn process_implicitly_redefined_variable(&mut self, res: &mut TypeChange) {
        res.term_expr = Some(
            self.g
                .analyze_simple_term(self.err, res.var.ident, res.var.pos),
        );
        res.type_change_kind = TypeChangeSort::Equating;
        self.process_def_constant(&mut res.var);
    }

    fn process_redefined_variable(&mut self, res: &mut TypeChange) {
        self.process_def_constant(&mut res.var);
        self.process_term_with_fv_scope(
            res.term_expr
                .as_mut()
                .expect("an Equating type change without a term"),
        );
    }

    fn process_exemplifying_variable(&mut self, exampl: &mut Example) {
        let var = exampl
            .var_id
            .as_mut()
            .expect("Process_ExemplifyingVariable without a variable");
        let l_trm = if exampl.term_expr.is_none() {
            Some(self.g.analyze_simple_term(self.err, var.ident, var.pos))
        } else {
            None
        };
        self.process_def_constant(var);
        match exampl.term_expr.as_mut() {
            Some(t) => self.process_term_with_fv_scope(t),
            None => exampl.term_expr = l_trm,
        }
    }

    fn process_implicit_examplification(&mut self, exampl: &mut Example) {
        bi::process_implicit_examplification(self, exampl)
    }

    fn process_field_in_structure_definition(&mut self, field: &mut FieldSymbol) {
        let format_nr = self
            .formats
            .collect_prefix_form(b'U', field.field_symbol, 1);
        self.g.field_nbr += 1;
        *self.g.field.at_mut(self.g.field_nbr) = format_nr;
    }

    fn process_fields_in_structure_definition(&mut self, strukt: &mut StructureDefinition) {
        self.g.field_nbr = 0;
        bi::process_fields_in_structure_definition(self, strukt);
    }

    fn process_constant_definition(&mut self, def: &mut ConstantDefinition) {
        self.process_def_constant(&mut def.var_id);
        self.process_term_with_fv_scope(&mut def.term_expr);
    }

    fn process_start_item(&mut self, ws_item: ItemId) {
        let lab_nbr = self.g.lab_nbr;
        let props_nbr = self.g.props_nbr;
        let item_kind = self.tree.item(ws_item).item_kind;
        let top = self.top();
        top.item_with_block = false;
        top.last_label_nbr = lab_nbr;
        if matches!(
            item_kind,
            ItemKind::ItRegularStatement | ItemKind::ItConclusion | ItemKind::ItTheorem
        ) {
            top.last_props_nbr = props_nbr + 1;
        }
    }

    fn process_finish_item(&mut self, ws_item: ItemId) {
        let item_kind = self.tree.item(ws_item).item_kind;
        let top = *self.top();
        let props_nbr = self.g.props_nbr;
        self.block_obj().props_nbr = match item_kind {
            ItemKind::ItRegularStatement | ItemKind::ItConclusion | ItemKind::ItTheorem => {
                if !top.item_with_block {
                    props_nbr
                } else {
                    top.last_props_nbr
                }
            }
            ItemKind::ItAssumption | ItemKind::ItCaseHead | ItemKind::ItSupposeHead => props_nbr,
            _ => props_nbr + 1,
        };
        for i in top.last_label_nbr + 1..=self.g.lab_nbr {
            if !self.g.lab_idents.at(i).definiens_lab {
                self.g.lab_idents.at_mut(i).pending = false;
            }
        }
    }

    fn process_variable(&mut self, var: &mut Variable) {
        self.g
            .app_var(var.ident, VariableKind::Bound, VariableKind::Bound, var.pos);
        var.ms = Some(MsVar {
            origin: VariableKind::Bound,
            var_kind: VariableKind::Bound,
            serial_nr: self.g.variable.at(self.g.var_nbr).serial_nr,
            var_nr: self.g.bound_var_nbr,
        });
    }

    fn process_implicitly_qualified_variable(&mut self, segm: &mut QualifiedSegment) {
        self.process_variable(bi::implicit_identifier(segm));
        self.implicitly_qualified(segm, VariableKind::Bound);
    }

    fn process_fixed_variable(&mut self, var: &mut Variable) {
        self.process_choice_variable(var);
        self.g.skel_const_set.insert(self.g.var_nbr);
    }

    fn process_implicitly_qualified_fixed_variable(&mut self, segm: &mut QualifiedSegment) {
        self.process_fixed_variable(bi::implicit_identifier(segm));
        self.implicitly_qualified(segm, VariableKind::Constant);
    }

    fn process_choice_variable(&mut self, var: &mut Variable) {
        self.g.app_var(
            var.ident,
            VariableKind::Constant,
            VariableKind::Constant,
            var.pos,
        );
        var.ms = Some(MsVar {
            origin: VariableKind::Constant,
            var_kind: VariableKind::Constant,
            serial_nr: self.g.variable.at(self.g.var_nbr).serial_nr,
            var_nr: self.g.const_var_nbr,
        });
    }

    fn process_implicitly_qualified_choice_variable(&mut self, segm: &mut QualifiedSegment) {
        self.process_choice_variable(bi::implicit_identifier(segm));
        self.implicitly_qualified(segm, VariableKind::Constant);
    }

    fn process_start_variable_segment(&mut self) {
        self.g.var_segment_base = self.g.var_nbr;
    }

    fn process_finish_variable_segment(&mut self) {
        for k in self.g.var_segment_base + 1..=self.g.var_nbr {
            self.g.variable.at_mut(k).pending = false;
        }
        self.g.var_segment_base = self.g.var_nbr;
    }

    fn process_start_reconsidering_variable_segment(&mut self) {
        self.g.rec_var_segment_base = self.g.var_nbr;
    }

    fn process_finish_reconsidering_variable_segment(&mut self) {
        for k in self.g.rec_var_segment_base + 1..=self.g.var_nbr {
            self.g.variable.at_mut(k).pending = false;
        }
        self.g.rec_var_segment_base = self.g.var_nbr;
    }

    fn process_finish_one_variable_segment(&mut self) {
        let n = self.g.var_nbr;
        self.g.variable.at_mut(n).pending = false;
    }

    fn process_simple_term(&mut self, trm: &mut Term) {
        let Term::Simple { pos, ident, .. } = *trm else {
            panic!("Process_SimpleTerm of another term")
        };
        *trm = self.g.analyze_simple_term(self.err, ident, pos);
    }

    fn process_private_functor_term(&mut self, trm: &mut Term) {
        let Term::PrivateFunctor {
            pos,
            functor_ident,
            args,
            ms,
        } = trm
        else {
            panic!("PrivateFunctorTermPtr of another term")
        };
        let func_nr = self.g.look_up_func_var(*functor_ident, args.len() as i32);
        if func_nr == 0 {
            self.err.error(*pos, 148);
        }
        self.process_term_list(args);
        let f = self.g.func_vars.at(func_nr);
        *ms = Some(MsLocalDef {
            kind: f.kind,
            serial_nr: f.serial_nr,
            nr: f.nr,
        });
    }

    fn process_internal_selector_term(&mut self, trm: &mut Term) {
        let Term::InternalSelector {
            pos,
            selector_symbol,
            ms_var_nr,
        } = trm
        else {
            panic!("InternalSelectorTermPtr of another term")
        };
        let format_nr = self
            .formats
            .look_up_prefix_format(b'U', *selector_symbol, 1);
        let var_nr = match (1..=self.g.field_nbr).find(|&k| self.g.field.at(k) == format_nr) {
            Some(k) => k,
            None => {
                self.err.error(*pos, 154);
                0
            }
        };
        *ms_var_nr = Some(self.g.const_var_nbr + var_nr);
    }

    fn process_start_fraenkel_term(&mut self, _trm: &mut Term) {
        let v = self.g.var_nbr;
        self.top().var_nbr = v;
    }

    fn process_finish_fraenkel_term(&mut self, _trm: &mut Term) {
        self.g.var_nbr = self.top().var_nbr;
    }

    fn process_start_quantified_formula(&mut self, _frm: &mut Formula) {
        let v = self.g.var_nbr;
        self.top().var_nbr = v;
    }

    fn process_finish_quantified_formula(&mut self, _frm: &mut Formula) {
        self.g.var_nbr = self.top().var_nbr;
    }

    fn process_private_predicate_formula(&mut self, frm: &mut Formula) {
        let Formula::PrivatePredicative {
            pos,
            pred_id_nr,
            args,
            ms,
        } = frm
        else {
            panic!("PrivatePredicativeFormulaPtr of another formula")
        };
        let pred_nr = self.g.look_up_pred_var(*pred_id_nr, args.len() as i32);
        if pred_nr == 0 {
            self.err.error(*pos, 149);
        }
        self.process_term_list(args);
        let p = self.g.pred_vars.at(pred_nr);
        *ms = Some(MsLocalDef {
            kind: p.kind,
            serial_nr: p.serial_nr,
            nr: p.nr,
        });
    }

    fn process_start_reserved_variables(&mut self, _res_vars: &mut ReservationSegment) {
        self.g.res_var_base = self.g.res_var_nbr;
        self.g.var_segment_base = self.g.var_nbr;
        self.processing_reservation_segment = true;
    }

    fn process_locus(&mut self, locus: &mut Locus) {
        let g = &mut self.g;
        let var_nr = g.look_up_var(locus.var_id);
        if var_nr == 0 {
            self.err.error(locus.var_id_pos, 140);
        }
        let v = g.variable.at(var_nr);
        locus.ms = Some(MsVar {
            origin: v.origin,
            var_kind: v.var_kind,
            serial_nr: v.serial_nr,
            var_nr: v.var_nr,
        });
        for k in (g.def_var_base + 1..=g.var_nbr).rev() {
            let vk = g.variable.at(k);
            if vk.var_ident == locus.var_id {
                if g.skel_const_set.is_in_set(k) {
                    if g.involved.is_in_set(vk.var_nr) {
                        self.err.error(locus.var_id_pos, 141);
                        locus.ms.as_mut().unwrap().var_nr = 0;
                    }
                    g.involved.insert(vk.var_nr);
                } else {
                    self.err.error(locus.var_id_pos, 179);
                    locus.ms.as_mut().unwrap().var_nr = 0;
                }
                return;
            }
        }
        self.err.error(locus.var_id_pos, 142);
        locus.ms.as_mut().unwrap().var_nr = 0;
    }

    fn process_pattern(&mut self, pattern: &mut Pattern) {
        self.g.involved.clear();
        bi::process_pattern(self, pattern);
        if pattern.pattern_sort == ItemKind::ItDefAttr {
            let PatternBody::Attribute { arg, .. } = &pattern.body else {
                panic!("AttributePatternPtr of another pattern")
            };
            if arg.ms.expect("MSLocusPtr of a LocusObj").var_nr != self.g.var_nbr {
                self.err.error(arg.var_id_pos, 374);
            }
        }
    }

    fn process_loci_equalities(&mut self, eq_loci_list: &mut [LociEquality]) {
        self.g.involved.clear();
        bi::process_loci_equalities(self, eq_loci_list);
    }

    fn process_reserved_variable(&mut self, var: &mut Variable) {
        let g = &mut self.g;
        g.res_var_nbr += 1;
        let n = g.res_var_nbr;
        *g.reserved_var.at_mut(n) = ReservedVarRec {
            res_var_id: var.ident,
            res_var_pos: var.pos,
            res_var_nr: n,
            pending: true,
            res_type_nr: g.res_type_nbr + 1,
        };
        var.ms = Some(MsVar {
            origin: VariableKind::ReservedVar,
            var_kind: VariableKind::ReservedVar,
            serial_nr: n,
            var_nr: 0,
        });
    }

    fn process_finish_reserved_variables(&mut self, res_vars: &mut ReservationSegment) {
        self.g.res_type_nbr += 1;
        let mut fv = FreeVarsInExpr {
            g: &self.g,
            free_vars: NatSet::default(),
        };
        fv.process_type(&mut res_vars.res_type);
        if fv.free_vars.count() > 0 {
            fv.complete_free_vars_in_expr();
        }
        let mut fv_free_vars = fv.free_vars;
        for &x in &fv_free_vars.items {
            let mut f2rv = Free2ResVarsInExpr { free_var: x };
            f2rv.process_type(&mut res_vars.res_type);
        }
        let var_nbr = self.g.var_nbr;
        let mut free_vars = Vec::new();
        for &x in &fv_free_vars.items {
            let rv = self.g.reserved_var.at(x);
            if rv.res_var_id > 0 {
                self.g.app_var(
                    rv.res_var_id,
                    VariableKind::ReservedVar,
                    VariableKind::Bound,
                    rv.res_var_pos,
                );
                let r_var_nr = self.g.look_up_reserved_var(rv.res_var_id);
                if r_var_nr == 0 {
                    self.err.error(rv.res_var_pos, 140);
                }
                let n = self.g.var_nbr;
                self.g.variable.at_mut(n).var_nr = self.g.bound_var_nbr;
                let mut res_type =
                    ReservedDscrType::new(rv.res_var_pos, rv.res_var_id, rv.res_type_nr);
                for &a in &self.g.reserved_type.at(rv.res_type_nr).free_args.items {
                    let ra = self.g.reserved_var.at(a);
                    let v = self.g.variable.at(self.g.look_up_var(ra.res_var_id));
                    if !matches!(v.origin, VariableKind::FreeVar | VariableKind::ReservedVar) {
                        self.err.error(ra.res_var_pos, 163);
                    }
                    res_type.res_subst.assign(a, v.var_kind as i32, v.var_nr);
                }
                free_vars.push(res_type);
            }
        }
        let mut sbv = SetVarInExpression::new(&mut self.g);
        sbv.process_type(&mut res_vars.res_type);
        self.g.var_nbr = var_nbr;
        self.g.bound_var_nbr = 0;
        // Quirk kept: the element deleted is the last one after EnlargeBy,
        // not necessarily the one processed (see Complete_FreeVars).
        let mut vars = fv_free_vars.clone();
        while vars.count() > 0 {
            let x = vars.items[vars.count() - 1];
            let free_args = self
                .g
                .reserved_type
                .at(self.g.reserved_var.at(x).res_type_nr)
                .free_args;
            vars.enlarge_by(&free_args);
            fv_free_vars.enlarge_by(&free_args);
            let last = vars.count() - 1;
            vars.at_delete(last);
        }
        res_vars.ms = Some(MsReservation {
            res_vars: fv_free_vars.items.clone(),
            free_vars,
        });
        let t = self.g.res_type_nbr;
        self.g
            .reserved_type
            .at_mut(t)
            .free_args
            .move_nat_set(&mut fv_free_vars);
        for k in self.g.res_var_base + 1..=self.g.res_var_nbr {
            self.g.reserved_var.at_mut(k).pending = false;
        }
        self.g.res_var_base = self.g.res_var_nbr;
        self.processing_reservation_segment = false;
    }

    fn process_start_scheme_segment(&mut self, _sgm: &mut SchemeSegment) {
        self.g.available_loc_pred_nbr = self.g.loc_pred_nbr;
        self.g.available_loc_func_nbr = self.g.loc_func_nbr;
    }

    fn process_finish_scheme_segment(&mut self, _sgm: &mut SchemeSegment) {
        self.g.available_loc_pred_nbr = self.g.loc_pred_nbr;
        self.g.available_loc_func_nbr = self.g.loc_func_nbr;
    }

    fn process_scheme_predicate_variable(&mut self, var: &mut Variable, arg_nbr: i32) {
        if arg_nbr > MAX_ARG_NBR {
            self.err.error(var.pos, 180);
        }
        let g = &mut self.g;
        g.sch_pred_nbr += 1;
        let (nr, pred_nr) = (g.sch_pred_nbr, g.sch_pred_nbr - g.sch_pred_base);
        var.ms = Some(MsVar {
            origin: VariableKind::SchematicPred,
            var_kind: VariableKind::SchematicPred,
            serial_nr: nr,
            var_nr: pred_nr,
        });
        g.app_pred_var(
            var.ident,
            var.pos,
            VariableKind::SchematicPred,
            nr,
            pred_nr,
            arg_nbr,
        );
    }

    fn process_scheme_functor_variable(&mut self, var: &mut Variable, arg_nbr: i32) {
        if arg_nbr > MAX_ARG_NBR {
            self.err.error(var.pos, 180);
        }
        let g = &mut self.g;
        g.sch_func_nbr += 1;
        let (nr, func_nr) = (g.sch_func_nbr, g.sch_func_nbr - g.sch_func_base);
        var.ms = Some(MsVar {
            origin: VariableKind::SchematicFunc,
            var_kind: VariableKind::SchematicFunc,
            serial_nr: nr,
            var_nr: func_nr,
        });
        g.app_func_var(
            var.ident,
            var.pos,
            VariableKind::SchematicFunc,
            nr,
            func_nr,
            arg_nbr,
        );
    }

    fn process_scheme_conclusion(&mut self, frm: &mut Formula) {
        self.process_formula_with_fv_scope(frm);
        self.last_free_vars.done();
    }

    fn process_start_private_functor(&mut self) {
        self.g.available_loc_func_nbr = self.g.loc_func_nbr;
    }

    fn process_finish_private_functor(&mut self) {
        self.g.available_loc_func_nbr = self.g.loc_func_nbr;
        self.g.arity_of_local = 0;
    }

    fn process_local_functor_variable(&mut self, var: &mut Variable, arg_nbr: i32) {
        self.g.arity_of_local = arg_nbr;
        if arg_nbr > MAX_ARG_NBR {
            self.err.error(var.pos, 180);
        }
        let g = &mut self.g;
        g.serial_priv_func_nbr += 1;
        g.priv_func_nbr += 1;
        let (nr, func_nr) = (g.serial_priv_func_nbr, g.priv_func_nbr);
        var.ms = Some(MsVar {
            origin: VariableKind::PrivateFunc,
            var_kind: VariableKind::PrivateFunc,
            serial_nr: nr,
            var_nr: func_nr,
        });
        g.app_func_var(
            var.ident,
            var.pos,
            VariableKind::PrivateFunc,
            nr,
            func_nr,
            arg_nbr,
        );
    }

    fn process_start_private_predicate(&mut self) {
        self.g.available_loc_pred_nbr = self.g.loc_pred_nbr;
    }

    fn process_finish_private_predicate(&mut self) {
        self.g.available_loc_pred_nbr = self.g.loc_pred_nbr;
        self.g.arity_of_local = 0;
        self.last_free_vars.done();
    }

    fn process_local_predicate_variable(&mut self, var: &mut Variable, arg_nbr: i32) {
        self.g.arity_of_local = arg_nbr;
        if arg_nbr > MAX_ARG_NBR {
            self.err.error(var.pos, 180);
        }
        let g = &mut self.g;
        g.serial_priv_pred_nbr += 1;
        g.priv_pred_nbr += 1;
        let (nr, pred_nr) = (g.serial_priv_pred_nbr, g.priv_pred_nbr);
        var.ms = Some(MsVar {
            origin: VariableKind::PrivatePred,
            var_kind: VariableKind::PrivatePred,
            serial_nr: nr,
            var_nr: pred_nr,
        });
        g.app_pred_var(
            var.ident,
            var.pos,
            VariableKind::PrivatePred,
            nr,
            pred_nr,
            arg_nbr,
        );
    }

    fn process_compact_statement(&mut self, c_stm: &mut CompactStatement, block: Option<BlockId>) {
        self.process_label(&mut c_stm.prop.lab);
        self.process_formula_with_fv_scope(&mut c_stm.prop.sentence);
        if c_stm.justification.inf_sort != InferenceKind::InfProof {
            self.last_free_vars.done();
        }
        self.process_justification(&mut c_stm.justification, block);
    }

    fn process_proposition(&mut self, prop: &mut Proposition) {
        self.process_label(&mut prop.lab);
        self.process_formula_with_fv_scope(&mut prop.sentence);
        self.last_free_vars.done();
    }

    fn process_definiens_formula(&mut self, frm: &mut Formula) {
        self.process_formula_with_fv_scope(frm);
        self.last_free_vars.done();
    }

    fn process_term(&mut self, trm: &mut Term) {
        if let Term::Placeholder { pos, locus_nr } = *trm {
            if locus_nr > self.g.arity_of_local {
                *trm = Term::Incorrect { pos };
                self.err_imm(181);
            }
        }
        bi::process_term(self, trm);
    }

    fn process_type_with_fv_scope(&mut self, typ: &mut Type) {
        self.process_type(typ);
        let pos = typ.pos();
        self.free_vars_in_scope(typ, pos, true, |w, t| w.process_type(t));
    }

    fn process_term_with_fv_scope(&mut self, trm: &mut Term) {
        self.process_term(trm);
        let pos = trm.pos();
        self.free_vars_in_scope(trm, pos, false, |w, t| w.process_term(t));
    }

    fn process_formula_with_fv_scope(&mut self, frm: &mut Formula) {
        self.process_formula(frm);
        let pos = frm.pos();
        let mut fv = FreeVarsInExpr {
            g: &self.g,
            free_vars: NatSet::default(),
        };
        fv.process_formula(frm);
        let mut free_vars = fv.free_vars;
        if free_vars.count() > 0 {
            self.g.complete_free_vars(&mut free_vars);
            let mut i = free_vars.count() as isize - 1;
            while i >= 0 && free_vars.count() > 0 {
                let x = free_vars.items[i as usize];
                let mut afv = AdjustFreeVarScope::new(&self.g, x);
                afv.process_formula(frm);
                let adj_scope_index = afv.adj_scope_index;
                if adj_scope_index.is_empty() {
                    // the leading quantifiers (and negations) already bind it?
                    let mut l_frm: &Formula = frm;
                    let mut bound = false;
                    loop {
                        match l_frm {
                            Formula::Negative { arg, .. } => l_frm = arg,
                            Formula::Universal { segment, scope, .. }
                            | Formula::Existential { segment, scope, .. } => {
                                if binds_free_var(segment, x) {
                                    bound = true;
                                    break;
                                }
                                l_frm = scope;
                            }
                            _ => break,
                        }
                    }
                    if bound {
                        free_vars.at_delete(i as usize);
                    } else {
                        let segm = free_var_segment(&self.g, self.err, pos, x);
                        let scope = std::mem::replace(frm, Formula::Incorrect { pos });
                        *frm = Formula::universal_formula(pos, segm, scope);
                        let mut f2rv = Free2ResVarsInExpr { free_var: x };
                        f2rv.process_formula(frm);
                    }
                } else {
                    let mut add_fv =
                        AddFreeVarInScope::new(&mut self.g, self.err, x, adj_scope_index);
                    add_fv.process_formula(frm);
                    free_vars.at_delete(i as usize);
                }
                i -= 1;
            }
        }
        if free_vars.count() > 0 {
            self.last_free_vars.move_nat_set(&mut free_vars);
        }
        let mut sbv = SetVarInExpression::new(&mut self.g);
        sbv.process_formula(frm);
    }
}

// The methods of MSOutMizFileObj, the .msx writer: OutWsMizFile with `ms`
// set dispatches to them.
impl OutWsMizFile<'_> {
    fn out_ms_var_attrs(&mut self, ms: &MsVar, kind: VariableKind) {
        self.stream
            .out_x_attr(At::AtOrigin.name(), ms.origin.name());
        self.stream.out_x_attr(At::AtKind.name(), kind.name());
        self.stream
            .out_x_int_attr(At::AtSerialNr.name(), ms.serial_nr);
        self.stream.out_x_int_attr(At::AtVarNr.name(), ms.var_nr);
    }

    fn out_substitution(&mut self, res_type: &ReservedDscrType) {
        for p in &res_type.res_subst.list {
            self.stream.out_x_el_start(El::ElSubstitution.name());
            self.stream.out_x_int_attr(At::AtX.name(), p.x);
            self.stream.out_x_int_attr(At::AtY1.name(), p.y1);
            self.stream.out_x_int_attr(At::AtY2.name(), p.y2);
            self.stream.out_x_el_end0();
        }
    }

    /// MSOutMizFileObj.Out_Label
    pub(crate) fn ms_out_label(&mut self, lab: Option<&Label>) {
        if let Some(lab) = lab {
            let ms = lab.ms.expect("MSLabelPtr of a LabelObj");
            self.stream.out_x_el_start(El::ElLabel.name());
            self.stream
                .out_x_int_attr(At::AtIdNr.name(), lab.label_id_nr);
            if self.mizar_appearance {
                self.spelling(self.names.ident_repr(lab.label_id_nr));
            }
            self.stream.out_pos_as_attrs(lab.pos);
            self.stream
                .out_x_int_attr(At::AtSerialNr.name(), ms.serial_nr);
            self.stream
                .out_x_int_attr(At::AtLabelNr.name(), ms.label_nr);
            self.stream.out_x_el_end0();
        }
    }

    /// MSOutMizFileObj.Out_LocalReference
    pub(crate) fn ms_out_local_reference(&mut self, r: &Reference) {
        let Reference::Local {
            pos,
            lab_id,
            ms: Some(ms),
        } = *r
        else {
            panic!("MSLocalReferencePtr of another reference")
        };
        self.stream
            .out_x_el_start(REFERENCE_KIND_NAME[ReferenceKind::LocalReference as usize]);
        self.stream.out_pos_as_attrs(pos);
        self.stream.out_x_int_attr(At::AtIdNr.name(), lab_id);
        if self.mizar_appearance {
            self.spelling(self.names.ident_repr(lab_id));
        }
        self.stream.out_x_int_attr(At::AtSerialNr.name(), ms.ref_nr);
        self.stream.out_x_int_attr(At::AtLabelNr.name(), ms.lab_nr);
        self.stream.out_x_el_end0();
    }

    /// MSOutMizFileObj.Out_Link. Quirk kept: the justification is never
    /// an MSStraightforwardJustificationObj, so nLabelNr is read past the
    /// object; the Pascal program writes 0.
    pub(crate) fn ms_out_link(&mut self, linked: bool, link_pos: Position) {
        if linked {
            self.stream.out_x_el_start(El::ElLink.name());
            self.stream.out_pos_as_attrs(link_pos);
            self.stream.out_x_int_attr(At::AtLabelNr.name(), 0);
            self.stream.out_x_el_end0();
        }
    }

    /// MSOutMizFileObj.Out_SchemeJustification
    pub(crate) fn ms_out_scheme_justification(&mut self, inf: &Justification) {
        let JustificationBody::Scheme {
            references,
            sch_file_nr,
            scheme_id_nr,
            scheme_inf_pos,
            ms_scheme_nr,
        } = &inf.body
        else {
            panic!("MSSchemeJustificationPtr of another justification")
        };
        let name = INFERENCE_NAME[InferenceKind::InfSchemeJustification as usize];
        self.stream.out_x_el_start(name);
        self.stream.out_x_int_attr(At::AtNr.name(), *sch_file_nr);
        self.stream.out_x_int_attr(At::AtIdNr.name(), *scheme_id_nr);
        self.stream.out_x_int_attr(
            At::AtSchNr.name(),
            ms_scheme_nr.expect("MSSchemeJustificationPtr of a SchemeJustificationObj"),
        );
        if self.mizar_appearance {
            if *sch_file_nr > 0 {
                self.spelling(name_at(&self.names.mml_identifier_name, *sch_file_nr));
            } else if *scheme_id_nr > 0 {
                self.spelling(self.names.ident_repr(*scheme_id_nr));
            }
        }
        self.stream.out_pos_as_attrs(inf.inf_pos);
        self.stream
            .out_x_int_attr(At::AtPosLine.name(), scheme_inf_pos.line);
        self.stream
            .out_x_int_attr(At::AtPosCol.name(), scheme_inf_pos.col);
        self.stream.out_x_attr_end();
        self.out_references(references);
        self.stream.out_x_el_end(name);
    }

    /// MSOutMizFileObj.Out_Variable
    pub(crate) fn ms_out_variable(&mut self, var: &Variable) {
        let ms = *var.ms();
        self.stream.out_x_el_start(El::ElVariable.name());
        self.stream.out_x_int_attr(At::AtIdNr.name(), var.ident);
        if self.mizar_appearance {
            self.spelling(self.names.ident_repr(var.ident));
        }
        self.stream.out_pos_as_attrs(var.pos);
        self.out_ms_var_attrs(&ms, ms.var_kind);
        self.stream.out_x_el_end0();
    }

    /// MSOutMizFileObj.Out_ImplicitlyQualifiedVariable
    pub(crate) fn ms_out_implicitly_qualified_variable(&mut self, segm: &QualifiedSegment) {
        let QualifiedSegment::Implicit {
            pos,
            identifier,
            res_type: Some(res_type),
        } = segm
        else {
            panic!("MSImplicitlyQualifiedSegmentPtr of another segment")
        };
        let name = SEGMENT_KIND_NAME[SegmentKind::IkImplQualifiedSegm as usize];
        self.stream.out_x_el_start(name);
        self.stream.out_pos_as_attrs(*pos);
        self.stream
            .out_x_int_attr(At::AtNr.name(), res_type.res_type_nr);
        self.stream.out_x_attr_end();
        self.out_variable(identifier);
        self.out_substitution(res_type);
        self.stream.out_x_el_end(name);
    }

    /// MSOutMizFileObj.Out_SimpleTerm
    pub(crate) fn ms_out_simple_term(&mut self, trm: &Term) {
        let Term::Simple {
            pos,
            ident,
            ms: Some(ms),
        } = *trm
        else {
            panic!("MSSimpleTermPtr of another term")
        };
        self.stream.out_x_el_start(TERM_NAME[trm.sort() as usize]);
        self.stream.out_x_int_attr(At::AtIdNr.name(), ident);
        if self.mizar_appearance {
            self.spelling(self.names.ident_repr(ident));
        }
        self.stream.out_pos_as_attrs(pos);
        self.out_ms_var_attrs(&ms, ms.var_kind);
        self.stream.out_x_el_end0();
    }

    /// MSOutMizFileObj.Out_Locus. Quirk kept: the kind written is nOrigin.
    pub(crate) fn ms_out_locus(&mut self, locus: &Locus) {
        let ms = locus.ms.expect("MSLocusPtr of a LocusObj");
        self.stream.out_x_el_start(El::ElLocus.name());
        self.stream.out_x_int_attr(At::AtIdNr.name(), locus.var_id);
        if self.mizar_appearance {
            self.spelling(self.names.ident_repr(locus.var_id));
        }
        self.stream.out_pos_as_attrs(locus.var_id_pos);
        self.out_ms_var_attrs(&ms, ms.origin);
        self.stream.out_x_el_end0();
    }

    /// MSOutMizFileObj.Out_PrivateFunctorTerm
    pub(crate) fn ms_out_private_functor_term(&mut self, trm: &Term) {
        let Term::PrivateFunctor {
            pos,
            functor_ident,
            args,
            ms: Some(ms),
        } = trm
        else {
            panic!("MSPrivateFunctorTermPtr of another term")
        };
        let name = TERM_NAME[trm.sort() as usize];
        self.out_ms_local_def(name, *functor_ident, *pos, ms, args);
    }

    /// MSOutMizFileObj.Out_PrivatePredicativeFormula
    pub(crate) fn ms_out_private_predicative_formula(&mut self, frm: &Formula) {
        let Formula::PrivatePredicative {
            pos,
            pred_id_nr,
            args,
            ms: Some(ms),
        } = frm
        else {
            panic!("MSPrivatePredicativeFormulaPtr of another formula")
        };
        let name = FORMULA_NAME[frm.sort() as usize];
        self.out_ms_local_def(name, *pred_id_nr, *pos, ms, args);
    }

    /// The common body of Out_PrivateFunctorTerm and
    /// Out_PrivatePredicativeFormula.
    fn out_ms_local_def(
        &mut self,
        name: &[u8],
        id: i32,
        pos: Position,
        ms: &MsLocalDef,
        args: &[Term],
    ) {
        self.stream.out_x_el_start(name);
        self.stream.out_x_int_attr(At::AtIdNr.name(), id);
        if self.mizar_appearance {
            self.spelling(self.names.ident_repr(id));
        }
        self.stream.out_pos_as_attrs(pos);
        self.stream.out_x_attr(At::AtShape.name(), ms.kind.name());
        self.stream
            .out_x_int_attr(At::AtSerialNr.name(), ms.serial_nr);
        self.stream.out_x_int_attr(At::AtNr.name(), ms.nr);
        if args.is_empty() {
            self.stream.out_x_el_end0();
        } else {
            self.stream.out_x_attr_end();
            self.out_term_list(args);
            self.stream.out_x_el_end(name);
        }
    }

    /// MSOutMizFileObj.Out_InternalSelectorTerm
    pub(crate) fn ms_out_internal_selector_term(&mut self, trm: &Term) {
        let Term::InternalSelector {
            pos,
            selector_symbol,
            ms_var_nr: Some(var_nr),
        } = *trm
        else {
            panic!("MSInternalSelectorTermPtr of another term")
        };
        self.stream.out_x_el_start(TERM_NAME[trm.sort() as usize]);
        self.stream.out_x_int_attr(At::AtNr.name(), selector_symbol);
        self.stream.out_x_int_attr(At::AtVarNr.name(), var_nr);
        if self.mizar_appearance {
            self.spelling(name_at(&self.names.selector_name, selector_symbol));
        }
        self.stream.out_pos_as_attrs(pos);
        self.stream.out_x_el_end0();
    }

    /// MSOutMizFileObj.Out_Type of an MSReservedDscrTypeObj (the other
    /// types are written by Out_Type).
    fn ms_out_reserved_dscr_type(&mut self, res_type: &ReservedDscrType) {
        let name = TYPE_NAME[crate::abstract_syntax::TypeSort::WsReservedDscrType as usize];
        self.stream.out_x_el_start(name);
        self.stream
            .out_x_int_attr(At::AtIdNr.name(), res_type.ident);
        self.stream
            .out_x_int_attr(At::AtNr.name(), res_type.res_type_nr);
        self.stream.out_pos_as_attrs(res_type.pos);
        if res_type.res_subst.list.is_empty() {
            self.stream.out_x_el_end0();
        } else {
            self.stream.out_x_attr_end();
            self.out_substitution(res_type);
            self.stream.out_x_el_end(name);
        }
    }

    /// MSOutMizFileObj.Out_ReservationSegment
    pub(crate) fn ms_out_reservation_segment(&mut self, res: &ReservationSegment) {
        let ms = res
            .ms
            .as_ref()
            .expect("MSReservationSegmentPtr of a ReservationSegmentObj");
        self.stream.out_x_el_start0(El::ElVariables.name());
        for v in &res.identifiers {
            self.out_reserved_variable(v);
        }
        self.stream.out_x_el_end(El::ElVariables.name());
        // Out_TypeList(nFreeVars)
        self.stream.out_x_el_start0(El::ElTypeList.name());
        for t in &ms.free_vars {
            self.ms_out_reserved_dscr_type(t);
        }
        self.stream.out_x_el_end(El::ElTypeList.name());
        self.out_type(&res.res_type);
        for &x in &ms.res_vars {
            self.stream.out_x_el_start(El::ElSetMember.name());
            self.stream.out_x_int_attr(At::AtX.name(), x);
            self.stream.out_x_el_end0();
        }
    }

    /// MSOutMizFileObj.Out_SchemeNameInSchemeHead
    pub(crate) fn ms_out_scheme_name_in_scheme_head(&mut self, sch: &Scheme) {
        self.stream
            .out_x_int_attr(At::AtIdNr.name(), sch.scheme_id_nr);
        if self.mizar_appearance {
            self.spelling(self.names.ident_repr(sch.scheme_id_nr));
        }
        self.stream.out_x_int_attr(
            At::AtNr.name(),
            sch.ms_scheme_nr.expect("MSSchemePtr of a SchemeObj"),
        );
    }
}

/// Str2VariableKind: Constant for an unknown name.
pub fn str2_variable_kind(name: &[u8]) -> VariableKind {
    use VariableKind::*;
    let mut result = Constant;
    for k in [
        FreeVar,
        ReservedVar,
        Bound,
        Constant,
        DefConstant,
        SchematicFunc,
        PrivateFunc,
        SchematicPred,
        PrivatePred,
    ] {
        if name == k.name() {
            result = k;
            break;
        }
    }
    result
}

// The methods of MSInMizFileObj, the .msx reader: InWsMizFile with `ms`
// set dispatches to them.
impl InWsMizFile {
    /// MSInMizFileObj.Read_ReservationSegment
    pub(crate) fn ms_read_reservation_segment(&mut self) -> ReservationSegment {
        let mut list = Vec::new();
        self.next(); // elVariables
        while self.state() == EStart && self.el_is(El::ElVariable.name()) {
            list.push(self.read_variable());
        }
        self.next();
        // Read_TypeList: the types of the free variables, all of them
        // ReservedDscr-Type elements (MSReservedDscrTypeObj)
        self.next();
        let mut typ_list = Vec::new();
        while self.state() != EEnd {
            typ_list.push(self.ms_read_reserved_dscr_type());
        }
        self.next();
        let typ = self.read_type();
        let mut vars = NatSet::default();
        while self.state() == EStart && self.el_is(El::ElSetMember.name()) {
            vars.insert_elem(self.int_attr(At::AtX));
            self.next();
            self.next();
        }
        let mut result = ReservationSegment::new(list, typ);
        result.ms = Some(MsReservation {
            res_vars: vars.items,
            free_vars: typ_list,
        });
        result
    }

    /// MSInMizFileObj.Read_SchemeNameInSchemeHead (with nSchemeNr)
    pub(crate) fn ms_read_scheme_name_in_scheme_head(&mut self) -> (i32, Position, Option<i32>) {
        let pos = self.get_attr_pos();
        let id_nr = self.int_attr(At::AtIdNr);
        let nr = self.int_attr(At::AtNr);
        (id_nr, pos, Some(nr))
    }

    /// MSInMizFileObj.Read_Label
    pub(crate) fn ms_read_label(&mut self) -> Option<Label> {
        let mut result = None;
        if self.state() == EStart && self.el_is(El::ElLabel.name()) {
            let lab_id = self.int_attr(At::AtIdNr);
            let lab_pos = self.get_attr_pos();
            let nr = self.int_attr(At::AtSerialNr);
            let label_nr = self.int_attr(At::AtLabelNr);
            self.next();
            self.next();
            result = Some(Label::ms_label(lab_id, lab_pos, nr, label_nr));
        }
        result
    }

    /// MSInMizFileObj.Read_StraightforwardJustification. The nLabelNr of
    /// the MSStraightforwardJustificationObj (the labelnr attribute of the
    /// Link) is read but not kept: the tree has no field for it and no
    /// stage reads it.
    pub(crate) fn ms_read_straightforward_justification(&mut self) -> Justification {
        let pos = self.get_attr_pos();
        self.next();
        let mut linked = false;
        let mut link_pos = pos;
        if self.el_is(El::ElLink.name()) {
            linked = true;
            link_pos = self.get_attr_pos();
            let _label_nr = self.int_attr(At::AtLabelNr);
            self.next();
            self.next();
        }
        let mut result = Justification::straightforward(pos, linked, link_pos);
        *result.references_mut() = self.read_references();
        self.next();
        result
    }

    /// MSInMizFileObj.Read_SchemeJustification
    pub(crate) fn ms_read_scheme_justification(&mut self) -> Justification {
        let inf_pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtNr);
        let id_nr = self.int_attr(At::AtIdNr);
        let sch_nr = self.int_attr(At::AtSchNr);
        let pos = Position {
            line: self.int_attr(At::AtPosLine),
            col: self.int_attr(At::AtPosCol),
        };
        self.next();
        let mut result = Justification::scheme(inf_pos, nr, id_nr);
        if let JustificationBody::Scheme {
            scheme_inf_pos,
            ms_scheme_nr,
            ..
        } = &mut result.body
        {
            *ms_scheme_nr = Some(sch_nr);
            *scheme_inf_pos = pos;
        }
        *result.references_mut() = self.read_references();
        self.next();
        result
    }

    /// MSInMizFileObj.Read_LocalReference
    pub(crate) fn ms_read_local_reference(&mut self) -> Reference {
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtIdNr);
        let ref_nr = self.int_attr(At::AtSerialNr);
        let lab_nr = self.int_attr(At::AtLabelNr);
        self.next();
        self.next();
        Reference::ms_local_reference(nr, pos, ref_nr, lab_nr)
    }

    /// The origin, kind, serialnr and varnr attributes.
    fn ms_var_attrs(&self) -> MsVar {
        MsVar {
            origin: str2_variable_kind(&self.p.get_attr(At::AtOrigin.name())),
            var_kind: str2_variable_kind(&self.p.get_attr(At::AtKind.name())),
            serial_nr: self.int_attr(At::AtSerialNr),
            var_nr: self.int_attr(At::AtVarNr),
        }
    }

    /// MSInMizFileObj.Read_Locus
    pub(crate) fn ms_read_locus(&mut self) -> Locus {
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtIdNr);
        let ms = self.ms_var_attrs();
        self.next();
        let mut result = Locus::new(pos, nr);
        result.ms = Some(ms);
        self.next();
        result
    }

    /// MSInMizFileObj.Read_Variable
    pub(crate) fn ms_read_variable(&mut self) -> Variable {
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtIdNr);
        let ms = self.ms_var_attrs();
        self.next();
        let result =
            Variable::ms_variable(pos, nr, ms.origin, ms.var_kind, ms.serial_nr, ms.var_nr);
        self.next();
        result
    }

    /// The substitution of an MSReservedDscrTypeObj (the Substitution
    /// elements).
    fn ms_read_substitution(&mut self, res_type: &mut ReservedDscrType) {
        while self.state() == EStart && self.el_is(El::ElSubstitution.name()) {
            res_type.res_subst.assign(
                self.int_attr(At::AtX),
                self.int_attr(At::AtY1),
                self.int_attr(At::AtY2),
            );
            self.next();
            self.next();
        }
    }

    /// MSInMizFileObj.Read_ImplicitlyQualifiedSegment
    pub(crate) fn ms_read_implicitly_qualified_segment(&mut self) -> QualifiedSegment {
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtNr);
        self.next();
        let var = self.read_variable();
        let mut res_des_type = ReservedDscrType::new(pos, var.ident, nr);
        self.ms_read_substitution(&mut res_des_type);
        let result = QualifiedSegment::ms_implicitly_qualified(pos, var, res_des_type);
        self.next();
        result
    }

    /// MSInMizFileObj.Read_SimpleTerm. The attributes are read after
    /// NextElementState, i.e. at the end tag of the (empty) element, which
    /// keeps the attributes of its start tag.
    pub(crate) fn ms_read_simple_term(&mut self) -> Term {
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtIdNr);
        self.next();
        let ms = self.ms_var_attrs();
        let result = Term::Simple {
            pos,
            ident: nr,
            ms: Some(ms),
        };
        self.next();
        result
    }

    /// The shape, serialnr and nr attributes of a private functor term or
    /// predicate formula: PrivateFunc/PrivatePred if the shape names it,
    /// else SchematicFunc/SchematicPred.
    fn ms_local_def_attrs(&self, private: VariableKind, schematic: VariableKind) -> MsLocalDef {
        let kind_name = self.p.get_attr(At::AtShape.name());
        let kind = if kind_name == private.name() {
            private
        } else {
            schematic
        };
        MsLocalDef {
            kind,
            serial_nr: self.int_attr(At::AtSerialNr),
            nr: self.int_attr(At::AtNr),
        }
    }

    /// MSInMizFileObj.Read_PrivateFunctorTerm
    pub(crate) fn ms_read_private_functor_term(&mut self) -> Term {
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtIdNr);
        let ms = self.ms_local_def_attrs(VariableKind::PrivateFunc, VariableKind::SchematicFunc);
        self.next();
        let result = Term::PrivateFunctor {
            pos,
            functor_ident: nr,
            args: self.read_term_list(),
            ms: Some(ms),
        };
        self.next();
        result
    }

    /// MSInMizFileObj.Read_InternalSelectorTerm
    pub(crate) fn ms_read_internal_selector_term(&mut self) -> Term {
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtNr);
        let var_nr = self.int_attr(At::AtVarNr);
        self.next();
        let result = Term::InternalSelector {
            pos,
            selector_symbol: nr,
            ms_var_nr: Some(var_nr),
        };
        self.next();
        result
    }

    /// MSInMizFileObj.Read_PrivatePredicativeFormula
    pub(crate) fn ms_read_private_predicative_formula(&mut self) -> Formula {
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtIdNr);
        let ms = self.ms_local_def_attrs(VariableKind::PrivatePred, VariableKind::SchematicPred);
        self.next();
        let result = Formula::PrivatePredicative {
            pos,
            pred_id_nr: nr,
            args: self.read_term_list(),
            ms: Some(ms),
        };
        self.next();
        result
    }

    /// MSInMizFileObj.Read_Type of a ReservedDscr-Type element (the
    /// other types are read by Read_Type).
    fn ms_read_reserved_dscr_type(&mut self) -> ReservedDscrType {
        assert!(
            self.el_is(TYPE_NAME[crate::abstract_syntax::TypeSort::WsReservedDscrType as usize]),
            "a type expression where an MSReservedDscrTypeObj is expected"
        );
        let pos = self.get_attr_pos();
        let id_nr = self.int_attr(At::AtIdNr);
        let nr = self.int_attr(At::AtNr);
        self.next();
        let mut result = ReservedDscrType::new(pos, id_nr, nr);
        self.ms_read_substitution(&mut result);
        self.next();
        result
    }
}

/// Read_MSMizArticle on the contents of an .msx file: the article tree and
/// the value the reader leaves in the global CurPos (`cur_pos` is its
/// value before).
pub fn read_msx(data: Vec<u8>, cur_pos: Position) -> (WsTextProper, Position) {
    let tables = init_ws_lookup_tables();
    let mut in_file = InWsMizFile::open(data, tables, cur_pos);
    in_file.ms = true;
    let result = in_file.read_text_proper();
    (result, in_file.cur_pos.get())
}

/// Read_MSMizArticle(aFileName)
pub fn read_ms_miz_article(file_name: &str) -> io::Result<WsTextProper> {
    let data = std::fs::read(file_name)?;
    Ok(read_msx(data, Position::default()).0)
}

/// Write_MSMizArticle(aMSTextProper, aFileName): InitScannerNames (from
/// `<miz_file_name>.dct` and `.idx`) and the .msx file `file_name`.
pub fn write_ms_miz_article(
    tree: &WsTextProper,
    file_name: &str,
    miz_file_name: &str,
) -> io::Result<()> {
    let names = ScannerNames::load(miz_file_name)?;
    let mut w = OutWsMizFile::open(tree, &names);
    w.ms = true;
    w.mizar_appearance = true;
    w.out_text_proper();
    std::fs::write(file_name, &w.stream.out)
}

/// MSMAnalyzer: reads `<miz_file_name>.wsx`, runs the first
/// identification on it (errors to `err`, formats of the fields to
/// `formats`) and writes `<miz_file_name>.msx`.
pub fn msm_analyzer(
    miz_file_name: &str,
    err: &mut Errors,
    formats: &mut Formats,
) -> io::Result<()> {
    let mut tree = crate::wsx_reader::read_ws_miz_article(&format!("{miz_file_name}.wsx"))?;
    let mut article = FirstIdentArticle::new(&mut tree, err, formats);
    article.process_article();
    write_ms_miz_article(&tree, &format!("{miz_file_name}.msx"), miz_file_name)
}
