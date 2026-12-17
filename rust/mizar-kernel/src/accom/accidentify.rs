// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The identifications, reductions and properties of Accomodate (acc_han:
//! ProcessIdentify, ProcessReductions, ProcessProperties and the unused
//! registrations 809/831 of Accomodate; inlibr: TransMMLIdentify,
//! TransMMLReduction, TransMMLProperty, AccesibleIdentify,
//! AccesibleReduction, AccesibleProperty; impobjs: ImpIdentifyObj.GetIdentify,
//! ImpReductionObj.GetReductions, ImpPropertiesObj.GetProperties): the .eid,
//! .erd and .epr.

use super::accconstr::{get_constr_names, ConstrState, RunTimeError};
use super::envhan::{DirectiveKind, EnvironmentDescr};
use crate::identify::{IdPattern, Identify, PropertyReg, Reduction};
use crate::inout::{xml_assert, MizXInStream};
use crate::iocorrel::OutVrfFile;
use crate::runtime::console::logln;
use crate::xmldict::*;
use crate::Kernel;
use mizar_parser::errhan::Errors;

/// ord(sySethood) of PropertyKind (mscanner)
const SY_SETHOOD: i32 = 12;

/// One kind of the three: its library extension, the root element of the
/// library file and of the env file, and the per-item functions
struct RegKind<T> {
    /// the header of the log
    log: &'static str,
    ext: &'static str,
    el: &'static [u8],
    read: fn(&mut Kernel, &mut MizXInStream) -> T,
    trans: fn(&ConstrState, &mut T),
    accessible: fn(&ConstrState, &T) -> bool,
    out: fn(&mut OutVrfFile, &T),
}

/// GetIdentify / GetReductions / GetProperties: the signature and the items
/// (in the file order); an empty path gives nothing
fn read_lib<T>(path: Option<&str>, k: &RegKind<T>) -> (Vec<Vec<u8>>, Vec<T>) {
    let Some(path) = path else {
        return (Vec::new(), Vec::new());
    };
    let mut s = MizXInStream::open_mml(crate::driver::read(path));
    s.next_element_state();
    xml_assert(s.el_is(k.el));
    s.next_element_state();
    let names = get_constr_names(&mut s);
    let mut kernel = Kernel::new();
    let mut items = Vec::new();
    while !s.at_end() {
        items.push((k.read)(&mut kernel, &mut s));
    }
    (names, items)
}

impl ConstrState {
    /// The common body of ProcessIdentify/Reductions/Properties. None: no
    /// registrations directive, the file is erased (EraseFile). The flags
    /// of `acc_registrations` (gAccRegistrations) are set for the
    /// directives with an accessible item.
    fn process_regs<T>(
        &mut self,
        k: &RegKind<T>,
        env: &EnvironmentDescr,
        acc_registrations: &mut [bool],
        article_id: &[u8],
    ) -> Result<Option<Vec<u8>>, RunTimeError> {
        let dirs = env.dir(DirectiveKind::Registrations);
        if dirs.is_empty() {
            return Ok(None);
        }
        logln(k.log);
        let mut acc: Vec<T> = Vec::new();
        for (i, d) in dirs.iter().enumerate() {
            let path = self.lib(&d.name, k.ext);
            let (names, mut items) = read_lib(path.as_deref(), k);
            if items.is_empty() {
                continue;
            }
            self.cur_pos.set(d.pos);
            let mut acc_nbr = 0;
            self.init_dco_bases(path.as_deref(), &names)?;
            for x in &mut items {
                (k.trans)(self, x);
            }
            for x in items {
                if (k.accessible)(self, &x) {
                    acc_nbr += 1;
                    acc.push(x);
                }
            }
            self.restore_dco_bases();
            if acc_nbr != 0 {
                acc_registrations[i] = true;
            }
        }
        let mut f = self.env_file(k.el, article_id);
        for x in &acc {
            (k.out)(&mut f, x);
        }
        f.o.el_end(k.el);
        Ok(Some(f.o.into_bytes()))
    }

    /// ProcessIdentify: the .eid (None: erased)
    pub fn process_identify(
        &mut self,
        env: &EnvironmentDescr,
        acc_registrations: &mut [bool],
        article_id: &[u8],
    ) -> Result<Option<Vec<u8>>, RunTimeError> {
        let k = RegKind {
            log: "Registrations(Identify)",
            ext: ".did",
            el: EL_IDENTIFY_REGISTRATIONS,
            read: Kernel::in_identify,
            trans: |cs: &ConstrState, x: &mut Identify| {
                cs.trans_type_coll(&mut x.primary_list);
                for p in &mut x.pattern {
                    match p {
                        IdPattern::Trm(t) => cs.trans_term(t),
                        IdPattern::Frm(f) => cs.trans_formula(f),
                    }
                }
            },
            accessible: |cs: &ConstrState, x: &Identify| {
                cs.accessible_type_coll(&x.primary_list)
                    && x.pattern.iter().all(|p| match p {
                        IdPattern::Trm(t) => cs.accessible_term(t),
                        IdPattern::Frm(f) => cs.accessible_formula(f),
                    })
            },
            out: OutVrfFile::out_identify,
        };
        self.process_regs(&k, env, acc_registrations, article_id)
    }

    /// ProcessReductions: the .erd (None: erased)
    pub fn process_reductions(
        &mut self,
        env: &EnvironmentDescr,
        acc_registrations: &mut [bool],
        article_id: &[u8],
    ) -> Result<Option<Vec<u8>>, RunTimeError> {
        let k = RegKind {
            log: "Registrations(Reduction)",
            ext: ".drd",
            el: EL_REDUCTION_REGISTRATIONS,
            read: Kernel::in_reduction,
            trans: |cs: &ConstrState, x: &mut Reduction| {
                cs.trans_type_coll(&mut x.primary_list);
                for t in &mut x.terms {
                    cs.trans_term(t);
                }
            },
            accessible: |cs: &ConstrState, x: &Reduction| {
                cs.accessible_type_coll(&x.primary_list)
                    && x.terms.iter().all(|t| cs.accessible_term(t))
            },
            out: OutVrfFile::out_reduction,
        };
        self.process_regs(&k, env, acc_registrations, article_id)
    }

    /// ProcessProperties: the .epr (None: erased). TransMMLProperty and
    /// AccesibleProperty look at the object only for sethood (the only
    /// property of the library); Out_PropertyReg writes it in any case.
    pub fn process_properties(
        &mut self,
        env: &EnvironmentDescr,
        acc_registrations: &mut [bool],
        article_id: &[u8],
    ) -> Result<Option<Vec<u8>>, RunTimeError> {
        let k = RegKind {
            log: "Registrations(Properties)",
            ext: ".dpr",
            el: EL_PROPERTY_REGISTRATION,
            read: Kernel::in_property_reg,
            trans: |cs: &ConstrState, x: &mut PropertyReg| {
                cs.trans_type_coll(&mut x.primary_list);
                if x.property_kind == SY_SETHOOD {
                    cs.trans_type(&mut x.object);
                }
            },
            accessible: |cs: &ConstrState, x: &PropertyReg| {
                cs.accessible_type_coll(&x.primary_list)
                    && (x.property_kind != SY_SETHOOD || cs.accessible_type(&x.object))
            },
            out: OutVrfFile::out_property_reg,
        };
        self.process_regs(&k, env, acc_registrations, article_id)
    }

    /// The unused registrations of Accomodate: a registrations directive
    /// none of whose clusters, identifications, reductions or properties
    /// counted (gAccRegistrations) gives 809 when the article has none of
    /// .dcl .did .drd .dpr (tested in this order, LibraryPath with
    /// short-circuit), 831 otherwise
    pub fn unused_registrations(
        &mut self,
        env: &EnvironmentDescr,
        acc_registrations: &[bool],
        err: &mut Errors,
    ) {
        for (i, d) in env.dir(DirectiveKind::Registrations).iter().enumerate() {
            if acc_registrations[i] {
                continue;
            }
            let none = [".dcl", ".did", ".drd", ".dpr"]
                .iter()
                .all(|e| self.lib(&d.name, e).is_none());
            err.error(d.pos, if none { 809 } else { 831 });
        }
    }
}
