// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The containers of base/mobjects.pas that the MSM stage uses, with the
//! Pascal semantics of the operations it calls:
//!
//! - `NatSet`: a sorted set of integers (the X of its IntPair items; the
//!   MSM stage only inserts elements with Y = 0)
//! - `IntSet`: a sorted set of integers (IntSequence descendant)
//! - `NatSeq`: a sequence of integers (pairs (index, value) in Pascal)
//! - `Int2PairOfIntFunc`: a function X -> (Y1, Y2), sorted by X
//! - `NatFunc`: a function X -> Y, sorted by X (the pragma intervals)
//! - `BinIntFunc`: a function (X1, X2) -> Y, sorted by (X1, X2) (the
//!   reference counters of the transfer stage)
//!
//! Run-time errors of these objects (RunError) are panics.

/// NatSet (Duplicates false): the elements in ascending order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NatSet {
    /// Items^\[i].X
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

    /// DeleteInt: nothing if absent.
    pub fn delete_int(&mut self, x: i32) {
        if let Ok(i) = self.list.binary_search(&x) {
            self.list.remove(i);
        }
    }

    /// fCount := 0
    pub fn clear(&mut self) {
        self.list.clear();
    }
}

/// NatSeq: InsertElem appends, IndexOf searches from the end.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NatSeq {
    /// Items^\[i].Y (Items^\[i].X = i)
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

/// NatFunc (InitNatFunc): pairs (X, Y) sorted by X, X unique.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NatFunc {
    /// Items^\[i] (X, Y)
    pub items: Vec<(i32, i32)>,
    /// nConsistent
    pub consistent: bool,
}

impl Default for NatFunc {
    fn default() -> NatFunc {
        NatFunc {
            items: Vec::new(),
            consistent: true,
        }
    }
}

impl NatFunc {
    /// Count
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Assign: inserts (x, y); if x is present with another value the
    /// function is Refuted (emptied, nConsistent false); nothing once it
    /// is not consistent.
    pub fn assign(&mut self, x: i32, y: i32) {
        if self.consistent {
            let i = self.items.partition_point(|&(e, _)| e < x);
            if i < self.items.len() && self.items[i].0 == x {
                if self.items[i].1 != y {
                    // Refuted
                    self.items.clear();
                    self.consistent = false;
                }
                return;
            }
            self.items.insert(i, (x, y));
        }
    }
}

/// IntTriplet
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IntTriplet {
    pub x1: i32,
    pub x2: i32,
    pub y: i32,
}

/// BinIntFunc: sorted by (X1, X2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BinIntFunc {
    /// fList^[0..fCount-1]
    pub list: Vec<IntTriplet>,
}

impl BinIntFunc {
    /// Search: (found, index of the first pair not less than (x1, x2)).
    fn search(&self, x1: i32, x2: i32) -> (bool, usize) {
        let i = self.list.partition_point(|e| (e.x1, e.x2) < (x1, x2));
        (
            i < self.list.len() && (self.list[i].x1, self.list[i].x2) == (x1, x2),
            i,
        )
    }

    /// Assign: inserts (x1, x2, y); nothing if present with the same
    /// value, a run-time error (coDuplicate) if present with another.
    pub fn assign(&mut self, x1: i32, x2: i32, y: i32) {
        let (found, i) = self.search(x1, x2);
        if !found {
            self.list.insert(i, IntTriplet { x1, x2, y });
        } else if self.list[i].y != y {
            panic!("BinIntFunc.Assign: duplicate (RunError)");
        }
    }

    /// Insert: nothing if (x1, x2) is present.
    pub fn insert(&mut self, t: IntTriplet) {
        let (found, i) = self.search(t.x1, t.x2);
        if !found {
            self.list.insert(i, t);
        }
    }

    /// HasInDom
    pub fn has_in_dom(&self, x1: i32, x2: i32) -> bool {
        self.search(x1, x2).0
    }

    /// Value: a run-time error (coDuplicate) if (x1, x2) is absent.
    pub fn value(&self, x1: i32, x2: i32) -> i32 {
        let (found, i) = self.search(x1, x2);
        if !found {
            panic!("BinIntFunc.Value: absent (RunError)");
        }
        self.list[i].y
    }

    /// Up: increments the value of (x1, x2), inserting it with 1.
    pub fn up(&mut self, x1: i32, x2: i32) {
        let (found, i) = self.search(x1, x2);
        if found {
            self.list[i].y += 1;
        } else {
            self.list.insert(i, IntTriplet { x1, x2, y: 1 });
        }
    }

    /// Down: decrements the value of (x1, x2), deleting it at 0; a
    /// run-time error (coConsistentError: RunError(215)) if absent.
    pub fn down(&mut self, x1: i32, x2: i32) {
        let (found, i) = self.search(x1, x2);
        if !found {
            panic!("BinIntFunc.Down: absent (RunError 215)");
        }
        self.list[i].y -= 1;
        if self.list[i].y == 0 {
            self.list.remove(i);
        }
    }
}
