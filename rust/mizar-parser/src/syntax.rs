//! The type declarations of base/syntax.pas that the article tree needs:
//! the block, item and expression kinds. The parser logic of syntax.pas
//! (BlockObj, ItemObj, ExpressionObj and their stacks) is not ported here.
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
