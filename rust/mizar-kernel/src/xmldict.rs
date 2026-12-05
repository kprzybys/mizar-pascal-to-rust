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
