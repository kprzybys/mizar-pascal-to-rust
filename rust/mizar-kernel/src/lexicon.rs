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
