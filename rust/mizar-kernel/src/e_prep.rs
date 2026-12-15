// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/e_prep.pas: the preparator objects of the exporter
//! (ExtPBlockObj, ExtPItemObj), which only collect the theorems and the
//! schemes of the article (gTheorem, gScheme) for SaveTheoremsAndSchemes.
//! Every other handler is PrepBlockObj's/PrepItemObj's, which does nothing.
//!
//! The preparator `Prep` (prephan.rs) runs them when its `ext` is set
//! (`prepare_ext`): the handlers of stdprep.rs and mizprep.rs then return
//! at once, and those overridden here are called instead. FinishLastItem
//! and KillPBlock keep PrepBlockObj's DisplayLine.

use crate::correl::{cp_frm, new_incor_frm, new_verum, Frm};
use crate::inout::MizXInStream;
use crate::justhan::insert_by_key;
use crate::lexicon::IK_ERROR;
use crate::mizprep::PrepHooks;
use crate::prephan::Prep;
use crate::prepobj::{Block, BlockKind, Item, ItemKind};
use crate::propcoll::PropositionKind;
use crate::schemhan::{SchRef, SchemeState};
use crate::Kernel;

/// gTheorem\[i]
pub struct ExtTheorem {
    pub definitional: bool,
    /// nDefConstr (Kind, Nr): Kind is ikError when there is none
    pub def_constr: (u8, i32),
    pub theo: Frm,
}

/// gScheme\[i]: a canceled scheme, or the label of its SchRef in Ord_Scheme
/// (nSchemeDef)
pub enum ExtScheme {
    Canceled,
    Def(i32),
}

/// The exporter's state of the preparator: gTheorem, gScheme and
/// nDefThConstr of the current definitional theorem
#[derive(Default)]
pub struct ExtPrep {
    pub theorems: Vec<ExtTheorem>,
    pub schemes: Vec<ExtScheme>,
    def_th_constr: (u8, i32),
}

impl Kernel {
    /// ExtPBlockObj.InitPrepData: Load_EnvConstructors and an Ord_Scheme
    /// with the empty scheme (gTheorem, gScheme are ExtPrep's)
    pub fn ext_init_prep_data(&mut self, env_file_name: &str) {
        self.load_env_constructors(env_file_name);
        self.ord_scheme = vec![SchRef::init1()];
    }
}

/// Prepare with the exporter's objects: the article's .xml (`xml`) read
/// with the main block; the theorems and schemes it collected
pub fn prepare_ext<C: PrepHooks>(k: &mut Kernel, chk: &mut C, xml: Vec<u8>) -> ExtPrep {
    let mut p = Prep::new(k, chk, MizXInStream::open_vrf(xml));
    p.ext = Some(ExtPrep::default());
    p.parse_main();
    p.ext.take().unwrap()
}

impl<C: PrepHooks> Prep<'_, C> {
    fn ext_mut(&mut self) -> &mut ExtPrep {
        self.ext.as_mut().expect("not the exporter's preparator")
    }

    /// The SchRef of Scheme(0, GetBlock^.nSchLab)
    fn ext_scheme(&mut self) -> &mut SchRef {
        let lab = self.block().sch_lab;
        let i = crate::justhan::object_of(&self.k.ord_scheme, |s| s.key, 0, lab)
            .expect("Scheme(0, nSchLab) is nil");
        &mut self.k.ord_scheme[i]
    }

    /// gPrep^.nLastProposition^.nSentence^.CopyFormula
    fn ext_last_sentence(&self) -> Frm {
        cp_frm(
            &self
                .last_proposition
                .as_ref()
                .expect("nLastProposition is nil")
                .sentence,
        )
    }

    /// ExtPBlockObj.CreateItem: StartItem
    pub(crate) fn ext_create_item(&mut self, kind: ItemKind) {
        assert!(
            !kind.is_top() || self.block().kind == BlockKind::Main,
            "MizAssert 7002"
        );
        self.block_mut().items.push(Item { kind, item_lab: 0 });
        match kind {
            // StartSchemeTypes: CurSchFuncTyp.Init
            ItemKind::SchemeTypes => self.k.cur_sch_func_typ.clear(),
            // StartSchemePremises: SchProps.Init, SchProps.Insert(nil)
            ItemKind::SchemePremises => self.ext_scheme().sch_props = vec![new_incor_frm()],
            // StartDefTheorem: nDefThConstr:= InFile.Current
            ItemKind::DefTheorem => {
                let c = (self.cur_kind, self.cur_nr);
                self.ext_mut().def_th_constr = c;
            }
            _ => {}
        }
    }

    /// PrepBlockObj.FinishLastItem with ExtPItemObj's FinishItem
    pub(crate) fn ext_finish_last_item(&mut self) {
        match self.item().kind {
            // FinishSchemeTypes: SchTypes gets CurSchFuncTyp
            ItemKind::SchemeTypes => {
                let t = self.k.cur_sch_func_typ.clone();
                self.ext_scheme().sch_types = t;
            }
            ItemKind::CanceledScheme => self.ext_mut().schemes.push(ExtScheme::Canceled),
            ItemKind::Canceled | ItemKind::CanceledDef => {
                let definitional = self.item().kind == ItemKind::CanceledDef;
                // nDefConstr.Kind:= ikError (Nr is not set)
                let nr = self.ext_mut().def_th_constr.1;
                self.ext_mut().theorems.push(ExtTheorem {
                    definitional,
                    def_constr: (IK_ERROR, nr),
                    theo: new_verum(),
                });
            }
            _ => {}
        }
        self.block_mut().items.pop();
        self.chk.display_line(self.k);
    }

    /// ExtPBlockObj.CreateBlock (StartBlock does nothing)
    pub(crate) fn ext_create_block(&mut self, kind: BlockKind) {
        self.blocks.push(Block::new(kind));
    }

    /// KillPBlock (FinishBlock does nothing)
    pub(crate) fn ext_kill_block(&mut self) {
        assert!(self.blocks.len() >= 2, "MizAssert 2141");
        self.blocks.pop();
        self.chk.display_line(self.k);
    }

    /// ExtPBlockObj.ProcessSchemeLabel
    pub(crate) fn ext_process_scheme_label(&mut self) {
        assert!(
            self.block().kind == BlockKind::PublicScheme,
            "MizAssert 7007"
        );
        let lab = self.cur_nr;
        self.block_mut().sch_lab = lab;
        let mut s = SchRef::init1();
        s.key = (0, lab);
        s.sch_state = SchemeState::BeingProved;
        insert_by_key(&mut self.k.ord_scheme, |x: &SchRef| x.key, s);
        self.ext_mut().schemes.push(ExtScheme::Def(lab));
    }

    /// ExtPItemObj.FinishSchemePremise
    pub(crate) fn ext_finish_scheme_premise(&mut self) {
        let f = self.ext_last_sentence();
        self.ext_scheme().sch_props.push(f);
    }

    /// ExtPItemObj.FinishSchemeThesis
    pub(crate) fn ext_finish_scheme_thesis(&mut self) {
        let f = self.ext_last_sentence();
        let s = self.ext_scheme();
        assert!(
            !s.sch_props.is_empty(),
            "SchProps.AtPut: index out of range"
        );
        s.sch_props[0] = f;
        s.sch_state = SchemeState::Quotable;
    }

    /// FinishTheoremBody (ExtPItemObj's; nothing in the other objects)
    pub fn finish_theorem_body(&mut self) {
        if self.ext.is_none() {
            return;
        }
        let theo = self.ext_last_sentence();
        let definitional = self
            .last_proposition
            .as_ref()
            .is_some_and(|p| p.kind == PropositionKind::DefTheorem);
        let def_constr = self.ext_mut().def_th_constr;
        self.ext_mut().theorems.push(ExtTheorem {
            definitional,
            def_constr,
            theo,
        });
    }
}

/// SaveTheoremsAndSchemes (extunit.pas): MizFileName.the when the article
/// has theorems, MizFileName.sch when it has schemes. `k` is the kernel of
/// the preparator (Constr, Ord_Scheme, gImpSgnNames), `constr_base` the
/// analyzer's ConstrBase. Transf is the identity (DoCtrans is false) and
/// FixedVar\[i].nIdent are 0 (the analyzer's live in its own kernel).
pub fn save_theorems_and_schemes(
    k: &Kernel,
    ext: &ExtPrep,
    constr_base: &[i32; 7],
    article_name: &str,
    miz_file_name: &str,
) -> std::io::Result<()> {
    use crate::enums::ALL_CONSTRUCTORS_KINDS;
    use crate::iocorrel::OutVrfFile;
    use crate::xmldict::*;
    let new_constr = ALL_CONSTRUCTORS_KINDS
        .iter()
        .any(|c| k.tabs.constr[c.index()].len() as i32 > constr_base[c.index()]);
    let cur = new_constr.then(|| article_name.to_ascii_uppercase());
    let open = || OutVrfFile::open_mml(vec![0; crate::limits::MAX_VAR_NBR + 1]);
    if !ext.theorems.is_empty() {
        let mut w = open();
        w.o.el_start0(EL_THEOREMS);
        w.out_sgn(&k.imp_sgn_names, cur.as_deref().map(str::as_bytes));
        for t in &ext.theorems {
            w.o.el_start(EL_THEOREM);
            if t.definitional {
                w.o.attr(AT_KIND, b"D");
                if t.def_constr.0 != IK_ERROR {
                    w.o.attr(AT_CONSTR_KIND, &[t.def_constr.0]);
                    w.o.int_attr(AT_CONSTR_NR, t.def_constr.1);
                }
            } else {
                w.o.attr(AT_KIND, b"T");
            }
            w.o.attr_end();
            w.out_formula(&t.theo);
            w.o.el_end(EL_THEOREM);
        }
        w.o.el_end(EL_THEOREMS);
        std::fs::write(format!("{miz_file_name}.the"), w.o.into_bytes())?;
    }
    if !ext.schemes.is_empty() {
        let mut w = open();
        w.o.el_start0(EL_SCHEMES);
        w.out_sgn(&k.imp_sgn_names, cur.as_deref().map(str::as_bytes));
        for s in &ext.schemes {
            match *s {
                ExtScheme::Canceled => w.o.el1(EL_CANCELED),
                ExtScheme::Def(lab) => {
                    let i = crate::justhan::object_of(&k.ord_scheme, |s| s.key, 0, lab)
                        .expect("nSchemeDef is nil");
                    let d = &k.ord_scheme[i];
                    w.o.el_start0(EL_SCHEME);
                    w.out_arg_types(&d.sch_types);
                    for f in &d.sch_props {
                        w.out_formula(f);
                    }
                    w.o.el_end(EL_SCHEME);
                }
            }
        }
        w.o.el_end(EL_SCHEMES);
        std::fs::write(format!("{miz_file_name}.sch"), w.o.into_bytes())?;
    }
    Ok(())
}
