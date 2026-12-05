//! The containers of base/mobjects.pas that the MSM stage uses, with the
//! Pascal semantics of the operations it calls:
//!
//! - `NatSet`: a sorted set of integers (the X of its IntPair items; the
//!   MSM stage only inserts elements with Y = 0)
//! - `IntSet`: a sorted set of integers (IntSequence descendant)
//! - `NatSeq`: a sequence of integers (pairs (index, value) in Pascal)
//! - `Int2PairOfIntFunc`: a function X -> (Y1, Y2), sorted by X
//!
//! Run-time errors of these objects (RunError) are panics.

/// NatSet (Duplicates false): the elements in ascending order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NatSet {
    /// Items^[i].X
    pub items: Vec<i32>,
}

impl NatSet {
    /// Count
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// SearchPair: (found, index of the first element not less than x).
    fn search_pair(&self, x: i32) -> (bool, usize) {
        let i = self.items.partition_point(|&e| e < x);
        (i < self.items.len() && self.items[i] == x, i)
    }

    /// InsertElem: nothing if x is present.
    pub fn insert_elem(&mut self, x: i32) {
        let (found, i) = self.search_pair(x);
        if !found {
            self.items.insert(i, x);
        }
    }

    /// AtDelete
    pub fn at_delete(&mut self, index: usize) {
        assert!(index < self.items.len(), "NatSet.AtDelete: index error");
        self.items.remove(index);
    }

    /// HasInDom
    pub fn has_in_dom(&self, x: i32) -> bool {
        self.search_pair(x).0
    }

    /// EnlargeBy
    pub fn enlarge_by(&mut self, another: &NatSet) {
        for &x in &another.items {
            self.insert_elem(x);
        }
    }

    /// Done (Count := 0; the set stays usable)
    pub fn done(&mut self) {
        self.items.clear();
    }

    /// MoveNatSet: takes over the elements of `from`, which becomes empty.
    pub fn move_nat_set(&mut self, from: &mut NatSet) {
        self.items = std::mem::take(&mut from.items);
    }
}

/// IntSet: the elements in ascending order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IntSet {
    /// fList^[0..fCount-1]
    pub list: Vec<i32>,
}

impl IntSet {
    /// Insert: nothing if present.
    pub fn insert(&mut self, x: i32) {
        let i = self.list.partition_point(|&e| e < x);
        if !(i < self.list.len() && self.list[i] == x) {
            self.list.insert(i, x);
        }
    }

    /// IsInSet
    pub fn is_in_set(&self, x: i32) -> bool {
        self.list.binary_search(&x).is_ok()
    }

    /// fCount := 0
    pub fn clear(&mut self) {
        self.list.clear();
    }
}

/// NatSeq: InsertElem appends, IndexOf searches from the end.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NatSeq {
    /// Items^[i].Y (Items^[i].X = i)
    pub items: Vec<i32>,
}

impl NatSeq {
    /// Count
    pub fn count(&self) -> i32 {
        self.items.len() as i32
    }

    /// InsertElem
    pub fn insert_elem(&mut self, y: i32) {
        self.items.push(y);
    }

    /// IndexOf: the last index with value y, -1 if none.
    pub fn index_of(&self, y: i32) -> i32 {
        self.items
            .iter()
            .rposition(|&e| e == y)
            .map_or(-1, |i| i as i32)
    }
}

/// Int2PairOfInt
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Int2PairOfInt {
    pub x: i32,
    pub y1: i32,
    pub y2: i32,
}

/// Int2PairOfIntFunc: sorted by X.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Int2PairOfIntFunc {
    /// fList^[0..fCount-1]
    pub list: Vec<Int2PairOfInt>,
}

impl Int2PairOfIntFunc {
    /// Search: (found, index of the first X not less than x).
    fn search(&self, x: i32) -> (bool, usize) {
        let i = self.list.partition_point(|e| e.x < x);
        (i < self.list.len() && self.list[i].x == x, i)
    }

    /// HasInDom
    pub fn has_in_dom(&self, x: i32) -> bool {
        self.search(x).0
    }

    /// Assign: inserts (x, y1, y2); nothing if present with the same
    /// values, a run-time error (coDuplicate) if present with others.
    pub fn assign(&mut self, x: i32, y1: i32, y2: i32) {
        let (found, i) = self.search(x);
        if !found {
            self.list.insert(i, Int2PairOfInt { x, y1, y2 });
        } else if self.list[i].y1 != y1 || self.list[i].y2 != y2 {
            panic!("Int2PairOfIntFunc.Assign: duplicate (RunError)");
        }
    }
}
