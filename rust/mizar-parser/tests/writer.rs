// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Hand-built trees written with write_wsx, compared with the text the
//! Pascal writer (OutWSMizFileObj) emits for them, derived from the Pascal
//! code. Real articles are checked by the wsxroundtrip driver.

use mizar_parser::abstract_syntax::*;
use mizar_parser::mscanner::{CorrectnessKind, PropertyKind};
use mizar_parser::syntax::{BlockKind, ItemKind};
use mizar_parser::wsm::*;
use mizar_parser::{write_wsx, Position, ScannerNames};

fn p(line: i32, col: i32) -> Position {
    Position { line, col }
}

const DCT: &[u8] = b"G1 STR\nM2 Elem\nV3 empty\nO4 +\nK4 [:\nL4 :]\nR2 <>\nU5 carrier\nA6 TARSKI\n";
const IDX: &[u8] = b"<?xml version=\"1.0\"?>\n<Symbols aid=\"T\" mizfiles=\"/m/\">\n \
<Symbol kind=\"I\" nr=\"1\" name=\"T\"/>\n <Symbol kind=\"I\" nr=\"2\" name=\"x&#x27;\"/>\n</Symbols>\n";

#[test]
fn scanner_names() {
    let n = ScannerNames::from_files(DCT, IDX);
    assert_eq!(n.mode_name.len(), 9);
    assert_eq!(n.mode_name[1], b"set");
    assert_eq!(n.mode_name[2], b"Elem");
    assert_eq!(n.functor_name[4], b"&#x2B;");
    assert_eq!(n.predicate_name[2], b"&#x3C;&#x3E;");
    assert_eq!(n.left_bracket_name[2], b"{");
    assert_eq!(n.identifier_name.len(), 5);
    assert_eq!(n.ident_repr(0), b"");
    assert_eq!(n.ident_repr(2), b"x&#x27;");
}

fn add(
    tp: &mut WsTextProper,
    block: BlockId,
    kind: ItemKind,
    pos: Position,
    end: Position,
    content: Option<ItemContent>,
) -> ItemId {
    let id = tp.new_item(kind, p(0, 0), pos);
    let item = tp.item_mut(id);
    item.item_end_pos = end;
    item.content = content;
    tp.insert_item(block, id);
    id
}

#[test]
fn small_article() {
    let mut tp = WsTextProper::new(b"TEST", b".miz", p(1, 1));
    let main = WsTextProper::MAIN;
    add(
        &mut tp,
        main,
        ItemKind::ItPragma,
        p(2, 1),
        p(2, 5),
        Some(ItemContent::Pragma(Pragma::new(b"$N x"))),
    );
    let ty = Type::clustered_type(
        p(3, 12),
        vec![Adjective::negated_adjective(
            p(3, 12),
            Adjective::new(p(3, 16), 3, vec![]),
        )],
        Type::standard_type(p(3, 18), 2, vec![Term::placeholder_term(p(3, 19), 1)]),
    );
    let res = ReservationSegment::new(vec![Variable::new(p(3, 9), 2)], ty);
    add(
        &mut tp,
        main,
        ItemKind::ItReservation,
        p(3, 1),
        p(3, 20),
        Some(ItemContent::ReservationSegment(Box::new(res))),
    );
    let cd = ConstantDefinition::new(
        Variable::new(p(4, 5), 1),
        Term::exactly_term(p(4, 7), Term::internal_forgetful_functor_term(p(4, 8), 1)),
    );
    add(
        &mut tp,
        main,
        ItemKind::ItConstantDefinition,
        p(4, 1),
        p(4, 9),
        Some(ItemContent::ConstantDefinition(Box::new(cd))),
    );
    let red = ReduceRegistration::new(
        p(0, 0),
        Term::incorrect_term(p(5, 2)),
        Term::it_term(p(5, 3)),
    );
    add(
        &mut tp,
        main,
        ItemKind::ItReduction,
        p(5, 1),
        p(5, 9),
        Some(ItemContent::ReduceRegistration(Box::new(red))),
    );
    let prop = Proposition::new(
        None,
        Formula::predicative_formula(p(5, 10), 2, vec![Term::simple_term(p(5, 9), 2)], vec![]),
        p(5, 9),
    );
    let st = RegularStatement::Compact(CompactStatement::new(
        prop,
        Justification::scheme(p(5, 12), 0, 1),
    ));
    add(
        &mut tp,
        main,
        ItemKind::ItRegularStatement,
        p(5, 8),
        p(5, 14),
        Some(ItemContent::RegularStatement(Box::new(st))),
    );
    let pr = PropertyRegistration::new(p(6, 1), PropertyKind::SySymmetry);
    add(
        &mut tp,
        main,
        ItemKind::ItPropertyRegistration,
        p(6, 1),
        p(6, 2),
        Some(ItemContent::PropertyRegistration(Box::new(pr))),
    );
    let pc = Justification::new(InferenceKind::InfSkippedProof, p(6, 3));
    add(
        &mut tp,
        main,
        ItemKind::ItPerCases,
        p(6, 3),
        p(6, 4),
        Some(ItemContent::Justification(Box::new(pc))),
    );
    let mut conds = CorrectnessConditionsSet::new();
    conds.include(CorrectnessKind::SyExistence);
    conds.include(CorrectnessKind::SyCoherence);
    let mut j = Justification::straightforward(p(7, 20), true, p(7, 15));
    j.references_mut().extend([
        Reference::theorem_reference(6, 3, p(7, 22)),
        Reference::definition_reference(6, 2, p(7, 25)),
        Reference::local_reference(2, p(7, 28)),
    ]);
    let cc = CorrectnessConditions::new(p(7, 1), conds, j);
    add(
        &mut tp,
        main,
        ItemKind::ItCorrectness,
        p(7, 1),
        p(7, 30),
        Some(ItemContent::CorrectnessConditions(Box::new(cc))),
    );
    let nd = NotationDeclaration::new(
        p(8, 1),
        ItemKind::ItFuncNotation,
        Pattern::infix_functor_pattern(p(8, 20), vec![], 4, vec![Locus::new(p(8, 22), 1)]),
        Pattern::circumfix_functor_pattern(p(8, 3), 4, 4, vec![Locus::new(p(8, 5), 2)]),
    );
    add(
        &mut tp,
        main,
        ItemKind::ItFuncNotation,
        p(8, 1),
        p(8, 40),
        Some(ItemContent::NotationDeclaration(Box::new(nd))),
    );
    let def = add(
        &mut tp,
        main,
        ItemKind::ItDefinition,
        p(9, 1),
        p(12, 4),
        None,
    );
    let blk = tp.new_block(BlockKind::BlDefinition, p(0, 0), p(9, 1));
    tp.block_mut(blk).block_end_pos = p(12, 1);
    tp.item_mut(def).block = Some(blk);
    let fd = FunctorDefinition::new(
        p(10, 5),
        true,
        Pattern::infix_functor_pattern(p(10, 5), vec![], 4, vec![]),
        Some(Type::standard_type(p(10, 15), 1, vec![])),
        HowToDefine::DfMeans,
        Some(Definiens::conditional_definiens(
            p(10, 20),
            Some(Label::new(0, p(10, 21))),
            vec![],
            None,
        )),
    );
    add(
        &mut tp,
        blk,
        ItemKind::ItDefFunc,
        p(10, 1),
        p(11, 10),
        Some(ItemContent::FunctorDefinition(Box::new(fd))),
    );

    let names = ScannerNames::from_files(DCT, IDX);
    let mut out = Vec::new();
    let cur_pos = write_wsx(&tp, &names, &mut out).unwrap();
    assert_eq!(cur_pos, Some(p(10, 1)));
    let expected = r#"<?xml version="1.0"?>
<Text-Proper articleid="TEST" articleext=".miz" line="1" col="1">
 <Item kind="Pragma" spelling="&#x24;N x" line="2" col="1" posline="2" poscol="5">
 </Item>
 <Item kind="Reservation" line="3" col="1" posline="3" poscol="20">
  <Variables>
   <Variable idnr="2" spelling="x&#x27;" line="3" col="9"/>
  </Variables>
  <Clustered-Type line="3" col="12">
   <Adjective-Cluster>
    <NegatedAdjective line="3" col="12">
     <Adjective nr="3" spelling="empty" line="3" col="16"/>
    </NegatedAdjective>
   </Adjective-Cluster>
   <Standard-Type nr="2" spelling="Elem" line="3" col="18">
    <Placeholder-Term nr="1" spelling="&#x24;1" line="3" col="19"/>
   </Standard-Type>
  </Clustered-Type>
 </Item>
 <Item kind="Constant-Definition" line="4" col="1" posline="4" poscol="9">
  <Variable idnr="1" spelling="T" line="4" col="5"/>
  <Qualification-Term line="4" col="7">
   <Internal-Forgetful-Functor-Term nr="1" line="4" col="8"/>
  </Qualification-Term>
 </Item>
 <Item kind="Reduction" line="5" col="1" posline="5" poscol="9">
  <Term-Error/>
  <it-Term line="5" col="3"/>
 </Item>
 <Item kind="Regular-Statement" shape="Compact-Statement" line="5" col="8" posline="5" poscol="14">
  <Proposition>
   <Predicative-Formula nr="2" spelling="&#x3C;&#x3E;" line="5" col="10">
    <Arguments>
     <Simple-Term idnr="2" spelling="x&#x27;" line="5" col="9"/>
    </Arguments>
    <Arguments/>
   </Predicative-Formula>
  </Proposition>
  <Scheme-Justification nr="0" idnr="1" spelling="T" line="5" col="12" posline="5" poscol="12">
  </Scheme-Justification>
 </Item>
 <Item kind="Property-Registration" property="symmetry" line="6" col="1" posline="6" poscol="2">
 </Item>
 <Item kind="Per-Cases" line="6" col="3" posline="6" poscol="4">
  <SkippedProof line="6" col="3"/>
 </Item>
 <Item kind="Correctness" condition="correctness" line="7" col="1" posline="7" poscol="30">
  <CorrectnessConditions>
   <Correctness condition="coherence"/>
   <Correctness condition="existence"/>
  </CorrectnessConditions>
  <Straightforward-Justification line="7" col="20">
   <Link line="7" col="15"/>
   <Theorem-Reference line="7" col="22" nr="6" spelling="TARSKI" number="3"/>
   <Definition-Reference line="7" col="25" nr="6" spelling="TARSKI" number="2"/>
   <Local-Reference line="7" col="28" idnr="2" spelling="x&#x27;"/>
  </Straightforward-Justification>
 </Item>
 <Item kind="Func-Synonym" line="8" col="1" posline="8" poscol="40">
  <Bracket-Functor-Pattern nr="4" spelling="[:" line="8" col="3">
   <Right-Circumflex-Symbol nr="4" spelling=":]">
   </Right-Circumflex-Symbol>
   <Loci>
    <Locus idnr="2" spelling="x&#x27;" line="8" col="5"/>
   </Loci>
  </Bracket-Functor-Pattern>
  <Operation-Functor-Pattern nr="4" spelling="&#x2B;" line="8" col="20">
   <Loci/>
   <Loci>
    <Locus idnr="1" spelling="T" line="8" col="22"/>
   </Loci>
  </Operation-Functor-Pattern>
 </Item>
 <Item kind="Definition-Item" line="9" col="1" posline="12" poscol="4">
  <Block kind="Definitional-Block" line="9" col="1" posline="12" poscol="1">
   <Item kind="Functor-Definition" shape="Means" line="10" col="1" posline="11" poscol="10">
    <Redefine/>
    <Operation-Functor-Pattern nr="4" spelling="&#x2B;" line="10" col="5">
     <Loci/>
     <Loci/>
    </Operation-Functor-Pattern>
    <Type-Specification>
     <Standard-Type nr="1" spelling="set" line="10" col="15"/>
    </Type-Specification>
    <Definiens line="10" col="20" kind="Conditional-Definiens" shape="Formula-Expression">
     <Label idnr="0" spelling="" line="10" col="21"/>
    </Definiens>
   </Item>
  </Block>
 </Item>
</Text-Proper>
"#;
    assert_eq!(String::from_utf8(out).unwrap(), expected);
}
