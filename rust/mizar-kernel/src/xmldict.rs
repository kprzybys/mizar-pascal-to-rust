// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The XML element and attribute names of kernel/xmldict.pas that the
//! environment files and the writer use (XMLElemName, XMLAttrName), the
//! element kind sets and Prop2XmlElem / XmlElem2Prop. An element kind
//! (nElKind) is represented by the element name.

use crate::enums::PropertyKind;

pub const EL_ADJECTIVE: &[u8] = b"Adjective";
pub const EL_AND: &[u8] = b"And";
pub const EL_ARG_TYPES: &[u8] = b"ArgTypes";
pub const EL_C_CLUSTER: &[u8] = b"CCluster";
pub const EL_CHOICE: &[u8] = b"Choice";
pub const EL_CLUSTER: &[u8] = b"Cluster";
pub const EL_CONST: &[u8] = b"Const";
pub const EL_CONSTRUCTOR: &[u8] = b"Constructor";
pub const EL_CONSTRUCTORS: &[u8] = b"Constructors";
pub const EL_DEF_MEANING: &[u8] = b"DefMeaning";
pub const EL_DEFINIENS: &[u8] = b"Definiens";
pub const EL_DEFINIENTIA: &[u8] = b"Definientia";
pub const EL_ENVIRON: &[u8] = b"Environ";
pub const EL_ERROR_CLUSTER: &[u8] = b"ErrorCluster";
pub const EL_ERROR_FRM: &[u8] = b"ErrorFrm";
pub const EL_ERROR_TRM: &[u8] = b"ErrorTrm";
pub const EL_ESSENTIALS: &[u8] = b"Essentials";
pub const EL_F_CLUSTER: &[u8] = b"FCluster";
pub const EL_FIELD: &[u8] = b"Field";
pub const EL_FIELDS: &[u8] = b"Fields";
pub const EL_FLEX: &[u8] = b"FlexFrm";
pub const EL_FOR: &[u8] = b"For";
pub const EL_FRAENKEL: &[u8] = b"Fraenkel";
pub const EL_FREE_VAR: &[u8] = b"FreeVar";
pub const EL_FUNC: &[u8] = b"Func";
pub const EL_INF_CONST: &[u8] = b"InfConst";
pub const EL_INT: &[u8] = b"Int";
pub const EL_IS: &[u8] = b"Is";
pub const EL_IT: &[u8] = b"It";
pub const EL_LAMBDA_VAR: &[u8] = b"LambdaVar";
pub const EL_LOCUS_VAR: &[u8] = b"LocusVar";
pub const EL_NOT: &[u8] = b"Not";
pub const EL_NUM: &[u8] = b"Num";
pub const EL_PARTIAL_DEF: &[u8] = b"PartialDef";
pub const EL_PRED: &[u8] = b"Pred";
pub const EL_PRIV_FUNC: &[u8] = b"PrivFunc";
pub const EL_PRIV_PRED: &[u8] = b"PrivPred";
pub const EL_PROPERTIES: &[u8] = b"Properties";
pub const EL_PROPERTY: &[u8] = b"Property";
pub const EL_PROPERTY_REGISTRATION: &[u8] = b"PropertyRegistration";
pub const EL_QUA_TRM: &[u8] = b"QuaTrm";
pub const EL_R_CLUSTER: &[u8] = b"RCluster";
pub const EL_REGISTRATIONS: &[u8] = b"Registrations";
pub const EL_REQUIREMENTS: &[u8] = b"Requirements";
pub const EL_TOKEN: &[u8] = b"Token";
pub const EL_TOKENS: &[u8] = b"Tokens";
pub const EL_TYP: &[u8] = b"Typ";
pub const EL_VAR: &[u8] = b"Var";
pub const EL_VERUM: &[u8] = b"Verum";

pub const AT_AGGREG_BASE: &[u8] = b"aggregbase";
pub const AT_AID: &[u8] = b"aid";
pub const AT_CONSTR_KIND: &[u8] = b"constrkind";
pub const AT_CONSTR_NR: &[u8] = b"constrnr";
pub const AT_DEF_NR: &[u8] = b"defnr";
pub const AT_KIND: &[u8] = b"kind";
pub const AT_NR: &[u8] = b"nr";
pub const AT_PID: &[u8] = b"pid";
pub const AT_PROPERTY_ARG1: &[u8] = b"propertyarg1";
pub const AT_PROPERTY_ARG2: &[u8] = b"propertyarg2";
pub const AT_REDEF_NR: &[u8] = b"redefnr";
pub const AT_REL_NR: &[u8] = b"relnr";
pub const AT_STRUCT_MODE_AGGR_NR: &[u8] = b"structmodeaggrnr";
pub const AT_SUPERFLUOUS: &[u8] = b"superfluous";
pub const AT_VALUE: &[u8] = b"value";
pub const AT_VID: &[u8] = b"vid";
pub const AT_X: &[u8] = b"x";

/// TermElKinds
pub fn is_term_el(el: &[u8]) -> bool {
    [
        EL_LOCUS_VAR,
        EL_VAR,
        EL_CONST,
        EL_CHOICE,
        EL_INF_CONST,
        EL_FREE_VAR,
        EL_LAMBDA_VAR,
        EL_NUM,
        EL_FUNC,
        EL_PRIV_FUNC,
        EL_FRAENKEL,
        EL_QUA_TRM,
        EL_IT,
        EL_ERROR_TRM,
    ]
    .contains(&el)
}

/// FrmElKinds
pub fn is_frm_el(el: &[u8]) -> bool {
    [
        EL_NOT,
        EL_AND,
        EL_FOR,
        EL_PRED,
        EL_PRIV_PRED,
        EL_IS,
        EL_FLEX,
        EL_VERUM,
        EL_ERROR_FRM,
    ]
    .contains(&el)
}

/// ClusterElKinds
pub fn is_cluster_el(el: &[u8]) -> bool {
    [EL_R_CLUSTER, EL_C_CLUSTER, EL_F_CLUSTER].contains(&el)
}

/// Prop2XmlElem
pub fn prop_2_xml_elem(p: PropertyKind) -> &'static [u8] {
    match p {
        PropertyKind::ErrProperty => b"UnexpectedProp",
        PropertyKind::Symmetry => b"Symmetry",
        PropertyKind::Reflexivity => b"Reflexivity",
        PropertyKind::Irreflexivity => b"Irreflexivity",
        PropertyKind::Associativity => b"Associativity",
        PropertyKind::Transitivity => b"Transitivity",
        PropertyKind::Commutativity => b"Commutativity",
        PropertyKind::Connectedness => b"Connectedness",
        PropertyKind::Asymmetry => b"Asymmetry",
        PropertyKind::Idempotence => b"Idempotence",
        PropertyKind::Involutiveness => b"Involutiveness",
        PropertyKind::Projectivity => b"Projectivity",
        PropertyKind::Sethood => b"Sethood",
        PropertyKind::Abstractness => b"Abstractness",
    }
}

/// XmlElem2Prop: another element is the error errWrongXMLElement (7503).
pub fn xml_elem_2_prop(el: &[u8]) -> PropertyKind {
    crate::enums::ALL_PROPERTY_KINDS
        .into_iter()
        .find(|&p| prop_2_xml_elem(p) == el)
        .unwrap_or_else(|| {
            panic!(
                "MizAssert 7503: {} is not a property element",
                String::from_utf8_lossy(el)
            )
        })
}

// The remaining names of XMLElemName and XMLAttrName (generated)
pub const EL_ABSTRACTNESS: &[u8] = b"Abstractness";
pub const EL_ASYMMETRY: &[u8] = b"Asymmetry";
pub const EL_ARTICLE: &[u8] = b"Article";
pub const EL_ARTICLE_I_D: &[u8] = b"ArticleID";
pub const EL_ASSOCIATIVITY: &[u8] = b"Associativity";
pub const EL_ASSUME: &[u8] = b"Assume";
pub const EL_BLOCK_THESIS: &[u8] = b"BlockThesis";
pub const EL_BY: &[u8] = b"By";
pub const EL_BY_EXPLANATIONS: &[u8] = b"ByExplanations";
pub const EL_CANCELED: &[u8] = b"Canceled";
pub const EL_CASE: &[u8] = b"Case";
pub const EL_CASE_BLOCK: &[u8] = b"CaseBlock";
pub const EL_COHERENCE: &[u8] = b"Coherence";
pub const EL_COMMUTATIVITY: &[u8] = b"Commutativity";
pub const EL_COMPATIBILITY: &[u8] = b"Compatibility";
pub const EL_COMPLEX_NR: &[u8] = b"ComplexNr";
pub const EL_CONCLUSION: &[u8] = b"Conclusion";
pub const EL_CONNECTEDNESS: &[u8] = b"Connectedness";
pub const EL_CONSIDER: &[u8] = b"Consider";
pub const EL_CONSISTENCY: &[u8] = b"Consistency";
pub const EL_CONSTR_COUNT: &[u8] = b"ConstrCount";
pub const EL_CONSTR_COUNTS: &[u8] = b"ConstrCounts";
pub const EL_CONSTR_DEF: &[u8] = b"ConstrDef";
pub const EL_CORRECTNESS: &[u8] = b"Correctness";
pub const EL_DEF_FUNC: &[u8] = b"DefFunc";
pub const EL_DEF_PRED: &[u8] = b"DefPred";
pub const EL_DEF_THEOREM: &[u8] = b"DefTheorem";
pub const EL_DEFINITION: &[u8] = b"Definition";
pub const EL_DEFINITION_BLOCK: &[u8] = b"DefinitionBlock";
pub const EL_DIRECTIVE: &[u8] = b"Directive";
pub const EL_END_POSITION: &[u8] = b"EndPosition";
pub const EL_EQ_ARGS: &[u8] = b"EqArgs";
pub const EL_ERROR_IDENTIFY: &[u8] = b"ErrorIdentify";
pub const EL_ERROR_INF: &[u8] = b"ErrorInf";
pub const EL_ERROR_REDUCTION: &[u8] = b"ErrorReduction";
pub const EL_EXISTENCE: &[u8] = b"Existence";
pub const EL_EXPANSION: &[u8] = b"Expansion";
pub const EL_FORMAT: &[u8] = b"Format";
pub const EL_FORMATS: &[u8] = b"Formats";
pub const EL_FROM: &[u8] = b"From";
pub const EL_FROM_EXPLANATIONS: &[u8] = b"FromExplanations";
pub const EL_FUNC_INSTANCE: &[u8] = b"FuncInstance";
pub const EL_GIVEN: &[u8] = b"Given";
pub const EL_HEREBY: &[u8] = b"Hereby";
pub const EL_IDEMPOTENCE: &[u8] = b"Idempotence";
pub const EL_IDENT: &[u8] = b"Ident";
pub const EL_IDENTIFY: &[u8] = b"Identify";
pub const EL_IDENTIFY_REGISTRATION: &[u8] = b"IdentifyRegistration";
pub const EL_IDENTIFY_REGISTRATIONS: &[u8] = b"IdentifyRegistrations";
pub const EL_IDENTIFY_WITH_EXP: &[u8] = b"IdentifyWithExp";
pub const EL_INVOLUTIVENESS: &[u8] = b"Involutiveness";
pub const EL_IRREFLEXIVITY: &[u8] = b"Irreflexivity";
pub const EL_ITER_EQUALITY: &[u8] = b"IterEquality";
pub const EL_ITER_STEP: &[u8] = b"IterStep";
pub const EL_JUSTIFIED_PROPERTY: &[u8] = b"JustifiedProperty";
pub const EL_JUSTIFIED_THEOREM: &[u8] = b"JustifiedTheorem";
pub const EL_LET: &[u8] = b"Let";
pub const EL_MONOMIAL: &[u8] = b"Monomial";
pub const EL_NOTATION_BLOCK: &[u8] = b"NotationBlock";
pub const EL_NOTATIONS: &[u8] = b"Notations";
pub const EL_NOW: &[u8] = b"Now";
pub const EL_PAIR: &[u8] = b"Pair";
pub const EL_PARSER: &[u8] = b"Parser";
pub const EL_PATTERN: &[u8] = b"Pattern";
pub const EL_PER_CASES: &[u8] = b"PerCases";
pub const EL_PER_CASES_REASONING: &[u8] = b"PerCasesReasoning";
pub const EL_POLY_EVAL: &[u8] = b"PolyEval";
pub const EL_POLYNOMIAL: &[u8] = b"Polynomial";
pub const EL_POS: &[u8] = b"Pos";
pub const EL_POWERED_VAR: &[u8] = b"PoweredVar";
pub const EL_PRED_INSTANCE: &[u8] = b"PredInstance";
pub const EL_PRIORITY: &[u8] = b"Priority";
pub const EL_PROJECTIVITY: &[u8] = b"Projectivity";
pub const EL_PROOF: &[u8] = b"Proof";
pub const EL_PROPOSITION: &[u8] = b"Proposition";
pub const EL_RATIONAL_NR: &[u8] = b"RationalNr";
pub const EL_RECONSIDER: &[u8] = b"Reconsider";
pub const EL_REDUCIBILITY: &[u8] = b"Reducibility";
pub const EL_REDUCTION: &[u8] = b"Reduction";
pub const EL_REDUCTION_REGISTRATION: &[u8] = b"ReductionRegistration";
pub const EL_REDUCTION_REGISTRATIONS: &[u8] = b"ReductionRegistrations";
pub const EL_REF: &[u8] = b"Ref";
pub const EL_REFLEXIVITY: &[u8] = b"Reflexivity";
pub const EL_REGISTRATION: &[u8] = b"Registration";
pub const EL_REGISTRATION_BLOCK: &[u8] = b"RegistrationBlock";
pub const EL_REQUIREMENT: &[u8] = b"Requirement";
pub const EL_RESERVATION: &[u8] = b"Reservation";
pub const EL_SECTION: &[u8] = b"Section";
pub const EL_SCHEME: &[u8] = b"Scheme";
pub const EL_SCHEME_BLOCK: &[u8] = b"SchemeBlock";
pub const EL_SCHEME_FUNC_DECL: &[u8] = b"SchemeFuncDecl";
pub const EL_SCHEME_INSTANTIATION: &[u8] = b"SchemeInstantiation";
pub const EL_SCHEME_PRED_DECL: &[u8] = b"SchemePredDecl";
pub const EL_SCHEME_PREMISES: &[u8] = b"SchemePremises";
pub const EL_SCHEMES: &[u8] = b"Schemes";
pub const EL_SET: &[u8] = b"Set";
pub const EL_SETHOOD: &[u8] = b"Sethood";
pub const EL_SIGNATURE: &[u8] = b"Signature";
pub const EL_SIGNATURE_WITH_COUNTS: &[u8] = b"SignatureWithCounts";
pub const EL_SKIPPED_PROOF: &[u8] = b"SkippedProof";
pub const EL_STRUCT_LOCI: &[u8] = b"StructLoci";
pub const EL_SUPPOSE: &[u8] = b"Suppose";
pub const EL_SUPPOSE_BLOCK: &[u8] = b"SupposeBlock";
pub const EL_SYMBOL: &[u8] = b"Symbol";
pub const EL_SYMBOL_COUNT: &[u8] = b"SymbolCount";
pub const EL_SYMBOLS: &[u8] = b"Symbols";
pub const EL_SYMMETRY: &[u8] = b"Symmetry";
pub const EL_TAKE: &[u8] = b"Take";
pub const EL_TAKE_AS_VAR: &[u8] = b"TakeAsVar";
pub const EL_THEOREM: &[u8] = b"Theorem";
pub const EL_THEOREMS: &[u8] = b"Theorems";
pub const EL_THESIS: &[u8] = b"Thesis";
pub const EL_THESIS_EXPANSIONS: &[u8] = b"ThesisExpansions";
pub const EL_TRANSITIVITY: &[u8] = b"Transitivity";
pub const EL_UNEXPECTED_PROP: &[u8] = b"UnexpectedProp";
pub const EL_UNIQUENESS: &[u8] = b"Uniqueness";
pub const EL_UNKNOWN_CORR_COND: &[u8] = b"UnknownCorrCond";
pub const EL_VISIBLE: &[u8] = b"Visible";
pub const EL_VOCABULARIES: &[u8] = b"Vocabularies";
pub const EL_VOCABULARY: &[u8] = b"Vocabulary";
pub const AT_ABS_NR: &[u8] = b"absnr";
pub const AT_ABS_REDEF_NR: &[u8] = b"absredefnr";
pub const AT_ANTONYMIC: &[u8] = b"antonymic";
pub const AT_ARG_NR: &[u8] = b"argnr";
pub const AT_ARTICLE_NR: &[u8] = b"articlenr";
pub const AT_COL: &[u8] = b"col";
pub const AT_DENOMINATOR: &[u8] = b"denominator";
pub const AT_EXPANDABLE: &[u8] = b"expandable";
pub const AT_EXPONENT: &[u8] = b"exponent";
pub const AT_FORMAT_NR: &[u8] = b"formatnr";
pub const AT_INFINITIVE: &[u8] = b"infinitive";
pub const AT_INST_NR: &[u8] = b"instnr";
pub const AT_LEFT_ARG_NR: &[u8] = b"leftargnr";
pub const AT_LINE: &[u8] = b"line";
pub const AT_LINKED: &[u8] = b"linked";
pub const AT_MIZFILES: &[u8] = b"mizfiles";
pub const AT_NAME: &[u8] = b"name";
pub const AT_NUMERATOR: &[u8] = b"numerator";
pub const AT_PRIORITY: &[u8] = b"priority";
pub const AT_REDEF_AID: &[u8] = b"redefaid";
pub const AT_REDEFINITION: &[u8] = b"redefinition";
pub const AT_SPELLING: &[u8] = b"spelling";
pub const AT_REQ_NAME: &[u8] = b"reqname";
pub const AT_RIGHT_SYMBOL_NR: &[u8] = b"rightsymbolnr";
pub const AT_SCHEME_NR: &[u8] = b"schemenr";
pub const AT_SYMBOL_NR: &[u8] = b"symbolnr";
pub const AT_Y: &[u8] = b"y";
