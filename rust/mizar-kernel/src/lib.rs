//! Port of the kernel units with which the analyzer loads its environment
//! (Load_EnvConstructors, LoadDefinitions, LoadPropertiesReg of
//! kernel/iocorrel.pas, with what they reach of correl, roundcl,
//! identify, builtin) and of the iocorrel XML writer (OutVRFFileObj).
//! The driver `envdrv` writes the environment as tests/analyzer/envdrv.dpr
//! does. One module per Pascal unit; see PORTING_NOTES.md.

pub mod builtin;
pub mod correl;
pub mod enums;
pub mod identify;
pub mod inout;
pub mod iocorrel;
pub mod lexicon;
pub mod limits;
pub mod roundcl;
pub mod xmldict;

use correl::{empty_subst, init_constructors, FClusterList, RCluster, Subst, TTPair, Tables, Typ};
use identify::{Definiens, PropertyReg};
use limits::{MAX_ARG_NBR, MAX_VAR_NBR};
use roundcl::CondClList;
use std::rc::Rc;

/// The global variables of the units, as the loaders leave them.
#[derive(Debug)]
pub struct Kernel {
    /// Constr (correl) and gBuiltIn (builtin)
    pub tabs: Tables,
    /// gRevReq (builtin)
    pub rev_req: Vec<usize>,
    /// RegisteredCluster (correl)
    pub registered_cluster: Vec<RCluster>,
    /// FunctorCluster (correl)
    pub functor_cluster: FClusterList,
    /// ConditionalCluster (correl)
    pub conditional_cluster: CondClList,
    /// NonZeroTyp (correl)
    pub non_zero_typ: Option<Typ>,
    /// LocArgTyp[1..2*MaxArgNbr+1] (correl; entries are copies of the
    /// types the Pascal pointers point to)
    pub loc_arg_typ: Vec<Option<Typ>>,
    /// BoundVar[1..MaxVarNbr] (correl; copies, as LocArgTyp)
    pub bound_var: Vec<Option<Typ>>,
    /// BoundVarNbr (correl)
    pub bound_var_nbr: i32,
    /// gSubstTrm (correl)
    pub subst: Subst,
    /// gTermCollection (correl)
    pub term_collection: Vec<Rc<TTPair>>,
    /// AfterClusters (iocorrel)
    pub after_clusters: bool,
    /// Definientia (identify)
    pub definientia: Vec<Definiens>,
    /// gPropertiesList (identify)
    pub properties_list: Vec<PropertyReg>,
}

impl Kernel {
    /// The state before Load_EnvConstructors (with the constructor tables
    /// of InitConstructors).
    pub fn new() -> Kernel {
        Kernel {
            tabs: Tables {
                constr: init_constructors(),
                builtin: builtin::initial_builtin(),
            },
            rev_req: Vec::new(),
            registered_cluster: Vec::new(),
            functor_cluster: FClusterList::default(),
            conditional_cluster: CondClList::default(),
            non_zero_typ: None,
            loc_arg_typ: vec![None; 2 * MAX_ARG_NBR + 2],
            bound_var: vec![None; MAX_VAR_NBR + 1],
            bound_var_nbr: 0,
            subst: empty_subst(),
            term_collection: Vec::new(),
            after_clusters: false,
            definientia: Vec::new(),
            properties_list: Vec::new(),
        }
    }
}

impl Default for Kernel {
    fn default() -> Self {
        Kernel::new()
    }
}
