# architect: the map of a formalization

`architect` is a Rust version of MizarArchitect from the cpl-toolkit project
(`scripts/mizar_architect/mizar_architect.py`). Mizar 8.2.1 has no such program,
so `architect` is the one program of this repository that is not a port of
Pascal code.

Use it when you formalize a paper or a book in Mizar. It answers three questions:

- **Which results of the paper are already in Mizar, and where?** For example,
  Theorem 4.3 is `Th12` in `myart.miz`, line 210.
- **Which of them are proved?** A result can be proved, can have an error, can
  have its proof skipped with `@proof`, or can be not yet checked.
- **What does each proof use?** The tool also compares the dependencies that you
  declared for a result with the ones its proof really uses.

The answer is a graph in JSON, with the schema `cpl-blueprint-graph/1`. Other
tools can read it, among them cpl-toolkit and this folder's
[viewer](viewer.html). The same graph can be drawn with graphviz. The idea comes
from the "blueprints" of Lean projects. `--mizar-macros` writes the labels for
[leanblueprint](https://github.com/PatrickMassot/leanblueprint).

![The graph of the two test articles](example.svg)

*The graph of the test articles `tests/architect/synx.miz` and `syna.miz`, drawn
from `architect --dot` with graphviz.* How to read it:

| Look | Meaning |
|---|---|
| green fill | `proved`: the verifier reports no error in the lines of the item |
| red fill | `error`: an error of the verifier in its lines |
| orange fill | `proof_skipped`: the proof is skipped with `@proof` (this wins over the other statuses) |
| gray fill | `unchecked`: not verified (`--no-verify`, or `makeenv` failed) |
| box / ellipse / diamond | theorem / definition / scheme |
| second line of a node | the number of the result in the paper, read from a comment |
| thin arrow | `proof`: the proof refers to an item of the same article |
| thick arrow | `cross`: the proof refers to an item of another given article |
| dashed arrow | `declared`: a dependency declared with `@blueprint uses:`, drawn to the node that has that number |
| frame | one article |

An arrow goes from a result to what its proof uses.

## Quick start

```sh
export MIZFILES=~/mizfiles          # the library, see the main README
architect --out graph.json --dot graph.dot  myart.miz   # or a directory
dot -Tsvg graph.dot > graph.svg                          # needs graphviz
```

Open `graph.svg` in a browser to see the graph. You can also open
[viewer.html](viewer.html) and load `graph.json` into it. When your article has
its own vocabulary, put `myart.voc` next to `myart.miz`. `architect --help` lists
all the options.

## How it works

```mermaid
flowchart LR
  miz["ART.miz<br/>(+ ART.voc)"] --> env["makeenv"]
  env --> ver["verifier<br/>(of this port)"]
  ver --> msx["syntax tree<br/>ART.msx"]
  ver --> err["errors<br/>ART.err"]
  miz --> com["comments<br/>::$N, @blueprint uses"]
  msx --> nodes["nodes and edges"]
  com --> nodes
  err --> status["status of the nodes"]
  nodes --> json["graph.json<br/>cpl-blueprint-graph/1"]
  status --> json
  json --> dot["--dot: graphviz"]
  json --> tex["--mizar-macros: leanblueprint"]
  json --> view["viewer.html"]
```

For every article, `architect` runs `makeenv` and the verifier in a temporary
work directory. Then it reads the syntax tree that the verifier writes. The
structure comes from the parser and not from regular expressions, so the numbers
are the ones Mizar gives:

- theorem numbers count the canceled theorems (`::$CT`);
- definition numbers count every definiens and the canceled ones (`::$CD`).

Python's MizarArchitect gives other numbers in such articles. The parts of the
graph:

- **Nodes** are the theorems, the definientia with a label (`:DefN:`) and the
  schemes.
- **Edges** are the references of `by` and `from`. A reference to the MML, or to
  an article that is not among the inputs, becomes an entry of the node's
  `library_refs`, not an edge.
- **Status**: a node with `@proof` is `proof_skipped`, with or without the
  verifier, although Mizar 8.2.1 itself reports error 203 for `@proof`. Any other
  node is `unchecked` when the article was not verified, `error` when an error of
  `ART.err` falls inside its lines, and `proved` otherwise.

## Marking the results of the paper

Write the numbers of the results as comments just above the item (one empty line
between the comments and the item is allowed), or after its keyword on the same
line. For a definition, they can also stand above the `definition` block, above
its `func`/`pred`/..., or at the end of a line up to its label. These forms are
recognized:

| Comment | Gives |
|---|---|
| `::$N Kowalski 2001 Wniosek 2.2` | the pragma: work `Kowalski 2001`, result `Wniosek 2.2` |
| `:: Twierdzenie 2.1`, `:: Tw. 2.10` | result `Tw. 2.1`, `Tw. 2.10` |
| `:: Lemat 2.9`, `:: Wniosek …`, `:: Właściwość …`, `:: Uwaga …` | result with that name |
| `:: (2.5)` | result `(2.5)` |
| `:: @blueprint uses: Twierdzenie 2.1, (4.11)` | declared dependencies |

The names of the results are Polish because cpl-toolkit was written for Polish
lecture notes. `Twierdzenie` is shortened to `Tw.`. An example from
`tests/architect/syna.miz`:

```
::$N Kowalski 2001 Wniosek 2.2
:: @blueprint uses: Twierdzenie 2.1
theorem Th2:
  x in X implies x in X
proof
  assume A1: x in X;
  X subs X by Th1;          :: Th1 is marked "Twierdzenie 2.1"
  hence thesis by A1;
end;
```

The proof of `Th2` uses `Th1`, the result `Tw. 2.1`. That is the dependency
declared above the theorem, so the graph gets a `declared` edge, a `proof` edge
and no review entry. A `declared` edge is drawn only when some node of the graph
has the declared number; otherwise only the review entry shows the mismatch.

## The review list

`review` in the JSON lists what a person should look at. There are two kinds of
entries. The reasons are written in Polish, as in cpl-toolkit:

- `odwolanie do brakujacego wezla SYNX:3`: the proof refers to an item of a given
  article that does not exist there. Often the numbering changed.
- `uses_declared != zaleznosci z dowodu: …`: the declared dependencies of a result
  are not the ones its proof uses. The entry shows both lists. Either the comment
  or the proof should change.

## Outputs

| Option | File |
|---|---|
| `--out FILE` (or standard output) | the graph of all inputs in JSON |
| `--json-dir DIR` | also one graph per article, `DIR/<art>.json` (references between articles go to `library_refs`) |
| `--dot FILE` | the graph for graphviz (`dot -Tsvg FILE > graph.svg`); the tooltip of a node gives `file:line` |
| `--mizar-macros FILE` | `\mizar{art:Label}` for every labelled node, for leanblueprint |

**The JSON format** is described field by field in the JSON Schema
[cpl-blueprint-graph-1.schema.json](cpl-blueprint-graph-1.schema.json). One node
of the example:

```json
{
  "id": "syna:Th2", "kind": "theorem", "file": "syna.miz", "line": 19,
  "label": "Th2", "number": 2, "work": "Kowalski 2001",
  "refs": ["Wniosek 2.2"], "ref_source": "pragma", "status": "proved",
  "uses_declared": ["Tw. 2.1"], "library_refs": []
}
```

The id of a node is `<article>:<label>`, with the article name in lower case. A
theorem without a label has the id `<article>:<number>`, a scheme without a name
`<article>:sch<number>`. `line` is the line of the keyword (`theorem`, `scheme`),
for a definition the line of its label. The graph also records `source_commit`, from
`--source-commit` or `src/COMMIT`, and the prover with the library version. So
each picture can be traced back to the text it was made from.

## The viewer

[viewer.html](viewer.html) is one HTML file. It is also online, with the example
graph: <https://kprzybys.github.io/mizar-pascal-to-rust/architect/viewer.html>. It needs no installation and loads
nothing from the network (except the file of `?src=URL`, when you give one). Open it in a browser and load a `graph.json`, by drag and drop or
with the file picker. It can also take `viewer.html?src=URL`. The viewer:

- draws the graph;
- filters it by status, article and kind of edge, and searches it;
- shows all the fields of a node when you click it, together with its review
  entries.

If you give the base URL of the repository, `file:line` becomes a link to the
source.

## Tests and this folder

- `tests/architect/check.sh` runs `architect` on the two test articles and
  compares the JSON, the DOT and the macros with `tests/architect/expected/`. When
  `uvx` is available, it validates the JSON against the schema. It also checks that
  `example.svg` is drawn from the current `expected/graph.dot`.
- [render.sh](render.sh) draws `example.svg` again (it needs graphviz). Run it after
  `check.sh --update` changes the graph.
