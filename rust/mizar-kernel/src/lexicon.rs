// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The item kind characters of kernel/lexicon.pas that the environment
//! uses: the sorts of terms (TrmSort), types (TypSort) and formulas
//! (FrmSort). They stay bytes, since the Pascal code compares them with
//! ord(). Characters above 127 are single bytes, as in Pascal.

pub const IK_ERROR: u8 = b'?';

pub const IK_TRM_LOCUS: u8 = b'A';
pub const IK_TRM_BOUND: u8 = b'B';
pub const IK_TRM_CONSTANT: u8 = b'C';
pub const IK_TRM_INF_CONST: u8 = b'D';
pub const IK_TRM_EQ_CONST: u8 = b'E';
pub const IK_TRM_SCH_FUNC: u8 = b'F';
pub const IK_TRM_AGGREG: u8 = b'G';
pub const IK_TRM_PRIV_FUNC: u8 = b'H';
pub const IK_TRM_FUNCTOR: u8 = b'K';
pub const IK_TRM_NUMERAL: u8 = b'N';
pub const IK_TRM_SELECTOR: u8 = b'U';
pub const IK_TRM_FREE_VAR: u8 = b'X';
pub const IK_TRM_LAMBDA_VAR: u8 = b'Z';
pub const IK_TRM_QUA: u8 = 213;
pub const IK_TRM_CHOICE: u8 = 216;
pub const IK_TRM_FRAENKEL: u8 = 232;
pub const IK_TRM_IT: u8 = 234;
pub const IK_TRM_EXACTLY: u8 = 238;

pub const IK_TYP_MODE: u8 = b'M';
pub const IK_TYP_STRUCT: u8 = b'G';

pub const IK_FRM_THESIS: u8 = b'$';
pub const IK_FRM_VERUM: u8 = b'%';
pub const IK_FRM_CONJ: u8 = b'&';
pub const IK_FRM_SCH_PRED: u8 = b'P';
pub const IK_FRM_PRED: u8 = b'R';
pub const IK_FRM_PRIV_PRED: u8 = b'S';
pub const IK_FRM_ATTR: u8 = b'V';
pub const IK_FRM_QUAL: u8 = 144;
pub const IK_FRM_UNIV: u8 = 157;
pub const IK_FRM_NEG: u8 = 170;
pub const IK_FRM_FLEX_DISJ: u8 = b'a';
pub const IK_FRM_FLEX_CONJ: u8 = b'b';

// The kinds the analyzer reads from the .par file (and writes).
pub const IK_EXP_ATTR_TYP: u8 = b'a';
pub const IK_EXP_RES_DES: u8 = b'D';
pub const IK_TRM_SUB_AGREG: u8 = b'J';
pub const IK_RS_FRM_PRED: u8 = b'T';
pub const IK_MULT_FRM_PRED: u8 = b'p';
pub const IK_FRM_EX: u8 = 156;
pub const IK_FRM_OR: u8 = 167;
pub const IK_FRM_IFF: u8 = 240;
pub const IK_FRM_IMPLIES: u8 = 243;
pub const IK_INF_BY: u8 = b'\'';
pub const IK_INF_FROM: u8 = b'"';
pub const IK_BLC_REGISTRATION: u8 = b'*';
pub const IK_BLC_DEFINITION: u8 = b'+';
pub const IK_BLC_NOTATION: u8 = b'-';
pub const IK_BLC_IGNORE_PROOF: u8 = b'i';
pub const IK_BLC_PROOF: u8 = b'/';
pub const IK_BLC_DIFFUSE: u8 = b'<';
pub const IK_BLC_HEREBY: u8 = 188;
pub const IK_BLC_SUPPOSE: u8 = 205;
pub const IK_BLC_PER_CASES: u8 = 227;
pub const IK_BLC_SCHEME: u8 = 228;
pub const IK_BLC_CASE: u8 = 231;
pub const IK_BLC_SECTION: u8 = 178;
pub const IK_ITM_CANCELED: u8 = 164;
pub const IK_ITM_ITER_EQUALITY: u8 = 193;
pub const IK_ITM_GENERALIZATION: u8 = 200;
pub const IK_ITM_SIMPLE_EXEMPLIF: u8 = 201;
pub const IK_ITM_ASSUMPTION: u8 = 202;
pub const IK_ITM_CONCLUSION: u8 = 203;
pub const IK_ITM_EX_ASSUMPTION: u8 = 204;
pub const IK_ITM_CHOICE: u8 = 206;
pub const IK_ITM_EXEMPLIF_WITH_EQ: u8 = 207;
pub const IK_ITM_RESERVATION: u8 = 215;
pub const IK_ITM_PRIV_CONSTANT: u8 = 224;
pub const IK_ITM_RECONSIDERING: u8 = 230;
pub const IK_ITM_THEOREM: u8 = 236;
pub const IK_ITM_PRIV_PRED: u8 = 249;
pub const IK_ITM_PRIV_FUNC: u8 = 250;
pub const IK_MSC_END_BLOCK: u8 = b'>';
pub const IK_THEOREM_CANCELED: u8 = b'T';

// The kinds of the definitional blocks (step 2b-2).
pub const IK_ITM_CORRECTNESS: u8 = 135;
pub const IK_ITM_DEF_EXPAND_MODE: u8 = 136;
pub const IK_ITM_CLU_REGISTERED: u8 = 143;
pub const IK_ITM_DEF_PR_ATTR: u8 = 146;
pub const IK_ITM_REDEF_PR_ATTR: u8 = 148;
pub const IK_ITM_CLU_CONDITIONAL: u8 = 173;
pub const IK_ITM_CLU_FUNCTOR: u8 = b'f';
pub const IK_ITM_DEF_STRUCT: u8 = 237;
pub const IK_ITM_DEF_MODE: u8 = 239;
pub const IK_ITM_REDEF_MODE: u8 = 240;
pub const IK_ITM_DEF_FUNC: u8 = 241;
pub const IK_ITM_DEF_PRED: u8 = 242;
pub const IK_ITM_REDEF_PRED: u8 = 243;
pub const IK_ITM_REDEF_FUNC: u8 = 251;
pub const IK_MSC_SYNONYM: u8 = 196;
pub const IK_MSC_SPECIFICATION: u8 = 211;
pub const IK_MSC_PREFIX: u8 = 229;
pub const IK_DEF_THEOREM_CANCELED: u8 = b'D';
pub const IK_SCHEME_CANCELED: u8 = b'S';
pub const IK_ID_FUNCTORS: u8 = b'k';
pub const IK_ID_PREDICATES: u8 = b'r';
pub const IK_ID_ATTRIBUTES: u8 = b'v';
pub const IK_PROPERTY: u8 = b'X';
pub const IK_REDUCE_FUNCTORS: u8 = b'q';
