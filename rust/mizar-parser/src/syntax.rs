// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of base/syntax.pas: the block, item and expression kinds, and the
//! object stacks the parser drives (KillBlock, KillItem, KillExpression,
//! KillSubexpression; the stacks themselves are in
//! `parseraddition::Addition`). The verifier's descendants
//! (parseraddition.pas) are methods of `Parser`, see parseraddition.rs;
//! the tools built on plain BlockObj/ItemObj (absedt, chklab, ...) get the
//! virtuals they override as `Hooks` (hooks.rs, `Parser<H: Hooks>`, static
//! dispatch); with `H::ADDITION = false` KillBlock/KillItem call the hooks'
//! Pop. The other empty methods of BlockObj, ItemObj and SubexpObj are not
//! ported.
//!
//! Variant names are the Pascal identifiers with the first letter
//! capitalised (blMain -> BlMain); the order is the Pascal order.

/// MaxVisArgNbr
pub const MAX_VIS_ARG_NBR: i32 = 10;

/// BlockKind
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BlockKind {
    BlMain,
    BlDiffuse,
    BlHereby,
    BlProof,
    BlDefinition,
    BlNotation,
    BlRegistration,
    BlCase,
    BlSuppose,
    BlPublicScheme,
}

impl BlockKind {
    /// All kinds in their Pascal (ordinal) order.
    pub const ALL: [BlockKind; 10] = [
        BlockKind::BlMain,
        BlockKind::BlDiffuse,
        BlockKind::BlHereby,
        BlockKind::BlProof,
        BlockKind::BlDefinition,
        BlockKind::BlNotation,
        BlockKind::BlRegistration,
        BlockKind::BlCase,
        BlockKind::BlSuppose,
        BlockKind::BlPublicScheme,
    ];
}

/// ItemKind
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ItemKind {
    ItIncorrItem,
    ItDefinition,
    ItSchemeBlock,
    ItSchemeHead,
    ItTheorem,
    ItAxiom,
    ItReservation,
    ItCanceled,
    ItSection,
    ItRegularStatement,
    ItChoice,
    ItReconsider,
    ItPrivFuncDefinition,
    ItPrivPredDefinition,
    ItConstantDefinition,
    ItGeneralization,
    ItLociDeclaration,
    ItExistentialAssumption,
    ItExemplification,
    ItPerCases,
    ItConclusion,
    ItCaseBlock,
    ItCaseHead,
    ItSupposeHead,
    ItAssumption,
    ItCorrCond,
    ItCorrectness,
    ItProperty,
    ItDefPred,
    ItDefFunc,
    ItDefMode,
    ItDefAttr,
    ItDefStruct,
    ItPredSynonym,
    ItPredAntonym,
    ItFuncNotation,
    ItModeNotation,
    ItAttrSynonym,
    ItAttrAntonym,
    ItCluster,
    ItIdentify,
    ItReduction,
    ItPropertyRegistration,
    ItPragma,
}

impl ItemKind {
    /// All kinds in their Pascal (ordinal) order.
    pub const ALL: [ItemKind; 44] = [
        ItemKind::ItIncorrItem,
        ItemKind::ItDefinition,
        ItemKind::ItSchemeBlock,
        ItemKind::ItSchemeHead,
        ItemKind::ItTheorem,
        ItemKind::ItAxiom,
        ItemKind::ItReservation,
        ItemKind::ItCanceled,
        ItemKind::ItSection,
        ItemKind::ItRegularStatement,
        ItemKind::ItChoice,
        ItemKind::ItReconsider,
        ItemKind::ItPrivFuncDefinition,
        ItemKind::ItPrivPredDefinition,
        ItemKind::ItConstantDefinition,
        ItemKind::ItGeneralization,
        ItemKind::ItLociDeclaration,
        ItemKind::ItExistentialAssumption,
        ItemKind::ItExemplification,
        ItemKind::ItPerCases,
        ItemKind::ItConclusion,
        ItemKind::ItCaseBlock,
        ItemKind::ItCaseHead,
        ItemKind::ItSupposeHead,
        ItemKind::ItAssumption,
        ItemKind::ItCorrCond,
        ItemKind::ItCorrectness,
        ItemKind::ItProperty,
        ItemKind::ItDefPred,
        ItemKind::ItDefFunc,
        ItemKind::ItDefMode,
        ItemKind::ItDefAttr,
        ItemKind::ItDefStruct,
        ItemKind::ItPredSynonym,
        ItemKind::ItPredAntonym,
        ItemKind::ItFuncNotation,
        ItemKind::ItModeNotation,
        ItemKind::ItAttrSynonym,
        ItemKind::ItAttrAntonym,
        ItemKind::ItCluster,
        ItemKind::ItIdentify,
        ItemKind::ItReduction,
        ItemKind::ItPropertyRegistration,
        ItemKind::ItPragma,
    ];
}

/// ExpKind
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExpKind {
    ExNull,
    ExType,
    ExTerm,
    ExFormula,
    ExResType,
    ExAdjectiveCluster,
}

impl ExpKind {
    /// All kinds in their Pascal (ordinal) order.
    pub const ALL: [ExpKind; 6] = [
        ExpKind::ExNull,
        ExpKind::ExType,
        ExpKind::ExTerm,
        ExpKind::ExFormula,
        ExpKind::ExResType,
        ExpKind::ExAdjectiveCluster,
    ];
}

impl<H: crate::hooks::Hooks> crate::parser::Parser<H> {
    /// KillBlock
    pub fn kill_block(&mut self) {
        if H::ADDITION {
            let b = self.add.blocks.pop().expect("RunTimeError(2141)");
            self.blk_pop(b);
        } else {
            H::block_pop(self);
        }
        // KillBlock: DisplayLine
        crate::errhan::progress(self.scan.cur_pos.line, self.err.error_nbr);
    }

    /// KillItem
    pub fn kill_item(&mut self) {
        if H::ADDITION {
            let it = self.add.items.pop().expect("RunTimeError(2142)");
            self.itm_pop(it);
            // ItemObj.Pop (inherited by extItemObj.Pop)
            crate::errhan::progress(self.scan.cur_pos.line, self.err.error_nbr);
        } else {
            H::item_pop(self);
        }
        // ItemObj.Done and KillItem: DisplayLine twice
        for _ in 0..2 {
            crate::errhan::progress(self.scan.cur_pos.line, self.err.error_nbr);
        }
    }

    /// KillExpression
    pub fn kill_expression(&mut self) {
        if H::ADDITION {
            assert!(self.add.exp_created, "RunTimeError(2143)");
        }
    }

    /// KillSubexpression
    pub fn kill_subexpression(&mut self) {
        if H::ADDITION {
            self.add.subexps.pop().expect("RunTimeError(2144)");
        }
    }
}
