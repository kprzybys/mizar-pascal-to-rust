// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of the part of kernel/extunit.pas (MSMExportArticle) that comes
//! after Analyze when there are no errors, up to SaveProperties:
//! SaveFormats, InConstrNum, ReadSignatureList, AddArticleConstr,
//! SaveSignature, SaveDefinitions, SaveIdentify, SaveReductions,
//! SaveProperties. They write MizFileName.dfr, .dno, .dco, .dcl, .def,
//! .did, .drd and .dpr (each only when it has something to write).

use crate::analyzer::Analyzer;
use crate::enums::{ALL_CONSTRUCTORS_KINDS, ALL_NOTATION_KINDS};
use crate::iocorrel::{read_vocs, OutVrfFile, AVAILABLE_SYMBOLS};
use crate::xmldict::*;
use mizar_parser::formats::Formats;
use mizar_parser::xml::XmlOutStream;

fn write_file(name: &str, data: &[u8]) {
    std::fs::write(name, data).unwrap_or_else(|e| panic!("Can't write {name}: {e}"))
}

/// SaveFormats: when the article added formats (gFormatsBase <
/// gFormatsColl.Count), MizFileName.dfr with the vocabularies of
/// EnvFileName.vcl and the new formats, written with the indenting
/// XMLOutStreamObj (unlike the other files). `formats` is gFormatsColl
/// (as TransferToExporter loads it from EnvFileName.frx), `formats_base`
/// gFormatsBase (the number of formats of EnvFileName.frm).
pub fn save_formats(
    env_file_name: &str,
    miz_file_name: &str,
    formats: &Formats,
    formats_base: usize,
) {
    if formats_base >= formats.count() {
        return;
    }
    let vocs = read_vocs(env_file_name);
    let mut o = XmlOutStream::open();
    o.out_x_el_start0(EL_FORMATS);
    o.out_x_el_start0(EL_VOCABULARIES);
    for v in &vocs {
        o.out_x_el_start0(EL_VOCABULARY);
        o.out_x_el_start(EL_ARTICLE_I_D);
        o.out_x_attr(AT_NAME, &v.name);
        o.out_x_el_end0();
        for &c in AVAILABLE_SYMBOLS {
            o.out_x_el_start(EL_SYMBOL_COUNT);
            o.out_x_attr(AT_KIND, &[c]);
            o.out_x_int_attr(AT_NR, v.symbol_cnt[(c - b'A') as usize] as i32);
            o.out_x_el_end0();
        }
        o.out_x_el_end(EL_VOCABULARY);
    }
    o.out_x_el_end(EL_VOCABULARIES);
    for f in &formats.items[formats_base..] {
        f.out_format(&mut o, 0);
    }
    o.out_x_el_end(EL_FORMATS);
    write_file(&format!("{miz_file_name}.dfr"), &o.out);
}

impl Analyzer {
    /// Whether some Constr[c].Count > ConstrBase[c]
    fn has_new_constructors(&self) -> bool {
        ALL_CONSTRUCTORS_KINDS
            .iter()
            .any(|c| self.k.tabs.constr[c.index()].len() as i32 > self.d.constr_base[c.index()])
    }

    /// OutSgn(gImpSgnNames, aWriteCurArticle) on `w`
    fn out_sgn(&self, w: &mut OutVrfFile, write_cur_article: bool, article_name: &str) {
        let cur = (write_cur_article && self.has_new_constructors())
            .then(|| article_name.to_ascii_uppercase());
        w.out_sgn(&self.k.imp_sgn_names, cur.as_deref().map(str::as_bytes));
    }

    /// A new OutMMLFileObj (FixedVar[i].nIdent is the analyzer's)
    fn open_mml(&self) -> OutVrfFile {
        OutVrfFile::open_mml(self.rep.fixed_var_ident.clone())
    }

    /// AddArticleConstr: gTrans\[c] gets gConstrNbr\[c]+i for each
    /// constructor i of the article
    pub fn add_article_constr(&mut self) {
        for c in ALL_CONSTRUCTORS_KINDS {
            let n = self.k.tabs.constr[c.index()].len() as i32 - self.d.constr_base[c.index()];
            for i in 1..=n {
                let v = self.k.constr_nbr[c.index()] + i;
                self.k.trans[c.index()].push(v);
            }
        }
    }

    /// SaveSignature: MizFileName.dno (the new patterns with their
    /// formats), .dco (the new constructors), .dcl (the new clusters).
    /// `formats` is gFormatsColl.
    pub fn save_signature(
        &self,
        env_file_name: &str,
        miz_file_name: &str,
        article_name: &str,
        formats: &Formats,
    ) {
        if ALL_NOTATION_KINDS
            .iter()
            .any(|nk| self.k.notat[nk.index()].len() > self.k.notat_base[nk.index()])
        {
            let vocs = read_vocs(env_file_name);
            let mut w = self.open_mml();
            w.o.el_start0(EL_NOTATIONS);
            self.out_sgn(&mut w, true, article_name);
            w.out_vocs(&vocs);
            for nk in ALL_NOTATION_KINDS {
                for p in &self.k.notat[nk.index()][self.k.notat_base[nk.index()]..] {
                    // gFormatsColl.Items^[fFormNr-1]: out of the list it
                    // reads past the items in Pascal
                    let f = usize::try_from(p.form_nr - 1)
                        .ok()
                        .and_then(|i| formats.items.get(i))
                        .unwrap_or_else(|| {
                            panic!("gFormatsColl.Items^[{}] out of range", p.form_nr - 1)
                        });
                    w.out_pattern_with_format(p, f);
                }
            }
            w.o.el_end(EL_NOTATIONS);
            write_file(&format!("{miz_file_name}.dno"), &w.o.into_bytes());
        }
        // Constructors
        if self.has_new_constructors() {
            let mut w = self.open_mml();
            w.o.el_start0(EL_CONSTRUCTORS);
            self.out_sgn(&mut w, false, article_name);
            let mut counts = [0; 7];
            for c in ALL_CONSTRUCTORS_KINDS {
                counts[c.index()] =
                    self.k.tabs.constr[c.index()].len() as i32 - self.d.constr_base[c.index()];
            }
            w.out_constr_counts(&counts);
            for c in ALL_CONSTRUCTORS_KINDS {
                let items = &self.k.tabs.constr[c.index()];
                // the relative number is the index (item i is the
                // constructor number i)
                for (i, item) in items
                    .iter()
                    .enumerate()
                    .skip(self.d.constr_base[c.index()] as usize)
                {
                    w.out_constructor(item, i as i32);
                }
            }
            w.o.el_end(EL_CONSTRUCTORS);
            write_file(&format!("{miz_file_name}.dco"), &w.o.into_bytes());
        }
        // Clusters
        let rc = &self.k.registered_cluster;
        let fc = &self.k.functor_cluster.items;
        let cc = &self.k.conditional_cluster.items;
        let (rb, fb, cb) = (
            self.d.reg_cluster_base as usize,
            self.d.func_cluster_base as usize,
            self.d.cond_cluster_base as usize,
        );
        if rb < rc.len() || fb < fc.len() || cb < cc.len() {
            let mut w = self.open_mml();
            w.o.el_start0(EL_REGISTRATIONS);
            self.out_sgn(&mut w, true, article_name);
            for c in &rc[rb..] {
                w.out_rcluster(c);
            }
            for c in &fc[fb..] {
                w.out_fcluster(c);
            }
            for c in &cc[cb..] {
                w.out_ccluster(c);
            }
            w.o.el_end(EL_REGISTRATIONS);
            write_file(&format!("{miz_file_name}.dcl"), &w.o.into_bytes());
        }
    }

    /// SaveDefinitions: MizFileName.def, all of Definientia (the exporter
    /// does not load the environment's: Verifying is false)
    pub fn save_definitions(&self, miz_file_name: &str, article_name: &str) {
        if self.k.definientia.is_empty() {
            return;
        }
        let mut w = self.open_mml();
        w.o.el_start0(EL_DEFINIENTIA);
        self.out_sgn(&mut w, true, article_name);
        for d in &self.k.definientia {
            w.out_definiens(d, 0);
        }
        w.o.el_end(EL_DEFINIENTIA);
        write_file(&format!("{miz_file_name}.def"), &w.o.into_bytes());
    }

    /// SaveIdentify: MizFileName.did
    pub fn save_identify(&self, miz_file_name: &str, article_name: &str) {
        if self.d.identifications.is_empty() {
            return;
        }
        let mut w = self.open_mml();
        w.o.el_start0(EL_IDENTIFY_REGISTRATIONS);
        self.out_sgn(&mut w, true, article_name);
        for id in &self.d.identifications {
            w.out_identify(id);
        }
        w.o.el_end(EL_IDENTIFY_REGISTRATIONS);
        write_file(&format!("{miz_file_name}.did"), &w.o.into_bytes());
    }

    /// SaveReductions: MizFileName.drd
    pub fn save_reductions(&self, miz_file_name: &str, article_name: &str) {
        if self.d.reductions.is_empty() {
            return;
        }
        let mut w = self.open_mml();
        w.o.el_start0(EL_REDUCTION_REGISTRATIONS);
        self.out_sgn(&mut w, true, article_name);
        for r in &self.d.reductions {
            w.out_reduction(r);
        }
        w.o.el_end(EL_REDUCTION_REGISTRATIONS);
        write_file(&format!("{miz_file_name}.drd"), &w.o.into_bytes());
    }

    /// SaveProperties: MizFileName.dpr, the property registrations from
    /// RegPropertiesBase
    pub fn save_properties(&self, miz_file_name: &str, article_name: &str) {
        let base = self.d.reg_properties_base as usize;
        if base >= self.k.properties_list.len() {
            return;
        }
        let mut w = self.open_mml();
        w.o.el_start0(EL_PROPERTY_REGISTRATION);
        self.out_sgn(&mut w, true, article_name);
        for p in &self.k.properties_list[base..] {
            w.out_property_reg(p);
        }
        w.o.el_end(EL_PROPERTY_REGISTRATION);
        write_file(&format!("{miz_file_name}.dpr"), &w.o.into_bytes());
    }

    /// The steps of MSMExportArticle from SaveFormats to SaveProperties
    /// (when ErrorNbr = 0 after Analyze). They leave gTrans, gConstrNbr
    /// (Kernel::trans, constr_nbr) and gImpSgnNames (imp_sgn_names) set.
    pub fn export_signature(
        &mut self,
        env_file_name: &str,
        miz_file_name: &str,
        article_name: &str,
        formats: &Formats,
        formats_base: usize,
    ) {
        save_formats(env_file_name, miz_file_name, formats, formats_base);
        self.k.in_constr_num(env_file_name);
        self.k.read_signature_list(env_file_name);
        self.add_article_constr();
        self.save_signature(env_file_name, miz_file_name, article_name, formats);
        self.save_definitions(miz_file_name, article_name);
        self.save_identify(miz_file_name, article_name);
        self.save_reductions(miz_file_name, article_name);
        self.save_properties(miz_file_name, article_name);
    }
}
