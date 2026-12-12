# Supported editing and interchange

This describes the development implementation, not a promise of complete TeX or
Desmos compatibility. Validation was performed on Windows x86_64 with Rust 1.93.0.
CI checks the source on Linux, Windows and macOS, including Rust 1.92.
These automated/offscreen checks do not replace the native desktop, input-method
and accessibility verification listed below.

## Mathematical structures

| Structure | Entry and editing | LaTeX interchange | Verification |
| --- | --- | --- | --- |
| Numbers, variables, operators | Direct typing; `*` becomes a centered dot; `<=`, `>=`, `!=` combine | Unicode and the supported named operators | Editing, deletion, rendering, drafts |
| Fractions | `/` captures the selection or the term immediately to the left; an empty capture enters the numerator, otherwise the denominator | `\frac`, `\dfrac`, `\tfrac` | Incomplete draft, term capture, arrows, boundary deletion, pointer |
| Roots | `sqrt`, `√`, square-root or indexed-root template | `\sqrt{x}`, `\sqrt[n]{x}` | Round trip, nested layout, draft, degree/body navigation in both directions |
| Superscripts and subscripts | `^`, `_`, templates; a preceding base is required for typing | `x^{2}`, `x_{n}`, combined scripts | Scope, negative exponents, existing scripts, keyboard/keypad agreement, undo |
| Square | `a²` keypad key or `Template::Square` wraps the preceding atom or selection and returns to its parent row | Grouped base and `^{2}` | Selection, one-step undo, mouse input, continuing on the baseline |
| Limits | Catalog templates for `lim`, `limsup`, `liminf`, `sup`, `inf`; editable condition centered below the name | Standard operator commands, `\limits`, `\nolimits`, starred `\operatorname` | Real mouse entry, condition editing, geometry, drafts and canonical round trip |
| Base logarithms | `logₐ` catalog template; editable base and paired argument parentheses | `\log_{b}\left(x\right)`; bare `\log_{b}` remains importable | Base/exponent-to-argument navigation, selection capture, pointer/keyboard input, history and drafts |
| Derivatives | Ordinary/partial, first/second order catalog templates; `Template::Derivative` accepts orders 1–16 and pre-fills x | Editable fractions and scripts | Selected-expression capture, undo and round trip; variables/orders are editable notation, without differentiation or linked-field semantics |
| Binomial coefficients | Two editable arguments; arrows traverse both | `\binom`, `\dbinom`, `\tbinom` | Navigation, selection, unwrap preservation, drafts and round trip |
| Parentheses, brackets, braces, absolute value | Automatic partner; ghost delimiter remains until completed; opening can capture the right-hand tail | `\left`/`\right`, including `.` for an unfinished side | Capturing, closing in the middle, right-first completion, draft |
| Floor, ceiling, norm, angle brackets | Scalable paired templates and explicit closing keys | Named delimiters, with or without `\left`/`\right` | Nested fractions, ghost drafts, canonical exchange and rendering |
| Functions and Greek symbols | Automatic names such as `sin`, `sinh`, `arcsin`, `log`, `pi`, `theta`; Unicode also accepted | Named functions and supported Greek/operator commands; `\operatorname{custom}` | Conversion, longest function name, round trip |
| Large operators | Sums/products, definite/indefinite/contour/multiple integrals, big unions/intersections; optional bounds | `\sum`, `\prod`, `\int`, `\oint`, `\iint`, `\iiint`, `\bigcup`, `\bigcap`, `\coprod`, `\bigoplus`, `\bigotimes` | Optional bounds, lower/upper navigation in both directions, side integral limits, centered sum limits, explicit placement, drafts and exchange |
| Lists, sets, piecewise notation | Grouped inline forms or a two-column piecewise template | Delimiters and `cases` | Branch and condition cells align on the left; row resizing, drafts and round trip |
| Rectangular matrices and aligned equations | 1–16 rows/columns; several frames, row/column vectors and resize actions | `matrix`, `pmatrix`, `bmatrix`, `Bmatrix`, `vmatrix`, `Vmatrix`, `aligned`, `gathered`; `\substack` normalizes to a plain matrix | Cell navigation, dimensions, frame preservation and round trip; shrinking nonempty cells is rejected |
| Accents and annotations | Hat, bar, underline, vector, dot, double dot, tilde, braces, annotations above/below a base | `\hat`, `\widehat`, `\bar`, `\overline`, `\underline`, `\vec`, `\overrightarrow`, `\dot`, `\ddot`, `\tilde`, `\widetilde`, `\overbrace`, `\underbrace`, `\overset`, `\underset`, `\stackrel` | Editable children, annotation content, centered brace labels, drafts and round trip |
| Mathematical alphabets | Editable bold, blackboard, calligraphic, fraktur, italic, sans and monospace regions | `\mathbf`, `\mathbb`, `\mathcal`, `\mathfrak`, `\mathit`, `\mathsf`, `\mathtt` | Latin letters and supported digits use STIX mathematical Unicode glyphs; nested styles and source are retained |
| Literal upright text | `Template::Text` or LaTeX import creates an atomic text run | `\text{...}`, `\mathrm{...}` | Literal round trip and draft; text-run interior editing is not implemented |

The [input catalog](catalog.md) lists 303 mouse-menu entries in nine selectable
categories, plus the formatting and alias actions available only through the core.
The core supports 319 entries in total.
Metadata is shared with the core through `catalog::entries()` and `Editor::insert_catalog`.
The symbol and parser vocabularies are in `src/model.rs` and `src/latex.rs`.
Standard LaTeX operators use their commands; application names such as `mean`,
`nCr`, `floor` and `mod` export through `\operatorname`. The latter is a function
name, distinct from TeX's modular-congruence commands. Greek variants stay distinct.
The catalog and typed names `Re` and `Im` insert upright functions. Importing
the explicit LaTeX commands `\Re` and `\Im` inserts the symbols ℜ and ℑ.
Commands outside this subset return an error with a byte offset where available.
This includes unsupported escapes within `\text` and `\mathrm`. Use
`\textbackslash ` for a literal backslash in a text run. The separator space
is consumed and additional spaces are retained.

In math mode, an explicit control space (`\ `) survives export, including at
the end of a script or a matrix cell. Other whitespace in raw LaTeX is ignored.
Unicode spacing characters entered directly can be exported as a `\text` run
to preserve the character. When edits turn an operator with explicit placement
into a compound base, the editor uses `\mathop{…}\limits` or
`\mathop{…}\nolimits`. These two forms are the supported uses of `\mathop`.
A missing argument immediately before a closing delimiter or a matrix separator
is an import error.

Macros, arbitrary environments/packages, colors, general font selection/shaping,
multiline text paragraphs and general TeX expansion are unsupported. Display/text
style declarations are normalized to this display-oriented input surface.
The component edits notation; it does not calculate, graph, or validate mathematical
meaning. A syntactically exportable expression may still be mathematically invalid.

## Interaction rules

These rules describe the default typing mode. Hosts can opt into
[continuous structure typing](embedding.md#optional-continuous-structure-typing)
for field-by-field Tab navigation and explicit scope exit.

- Left/right arrows traverse a fraction's numerator and denominator in document
  order. Entering from the right reaches the denominator; entering from the left
  reaches the numerator. Up/down moves directly between rows, retaining the
  preferred horizontal coordinate. This replaces an earlier assumption based on
  the old MathQuill `leftRightIntoCmdGoes = 'up'` example.
- Left/right also traverse an indexed root's degree and body, or a bounded
  operator's lower and upper bounds, in that order. Right at the first slot's end
  enters the second; Left at the second slot's beginning returns to the first.
  Entering the structure from outside reaches the first slot from the left and
  the second slot from the right. Tab, Escape and the keypad's exit command leave
  the containing structure directly.
- Shift extends selection. A selection crossing structural boundaries expands to
  whole atoms in the nearest shared row. Rendering, replacement and clipboard
  export use that same normalized selection. A pointer drag keeps its starting
  position as it crosses rows, so returning to that point collapses the selection.
  With a selection, delimiter keys wrap the selected expression. After the
  selection collapses, Backspace and Delete act at the caret alone.
- Typing a matching bar restores a deleted left absolute-value or norm delimiter.
  Bounded integral templates open with both limits blank, including contour and
  multiple integrals. Summation and product templates retain their `n=` prefix.
- Backspace after a fraction enters its denominator. Backspace at a fraction
  child's left boundary removes the fraction bar and preserves both rows. Delete
  at the corresponding right boundary follows the same preservation principle.
- Operators stay in the caret's current row, including at the end of a
  superscript or subscript: typing `P^n+m` produces `P^{n+m}`. To continue in the
  parent row, explicitly leave the script with the right arrow at its end, Tab,
  or the keypad's exit command before typing the operator. An initial minus,
  limit conditions and brace annotations also retain their scope. At the end of a
  subscript, `^` enters the same base's superscript, and conversely `_` after a
  superscript enters its subscript; `x_1^2` and `x^2_1` produce the same structure.
  The keypad's power and subscript buttons follow the same rule. Within a row or
  with a selection, those actions continue editing inside the active script.
- From the end of a filled nested field, a closing delimiter can complete its
  enclosing group. It can cross structures with filled fields and stops at a
  group with a different delimiter.
- The `logₐ` template starts in its base and includes a separate parenthesized
  argument. At the base's end, Right enters that argument; Tab, Escape and the
  keypad's exit command also advance from the base to the argument. Leaving the
  argument returns to the parent row, where an operator starts the next term.
  When the logarithm also has an exponent, advancing from either its base or
  exponent enters the argument in the same way.
  A selected expression becomes the argument when the template is inserted.
  Both the base and the argument must be filled for strict LaTeX export.
- Tab or Escape exits the current structure. Holding Shift exits to its left.
  At the root these keys are returned to the host. Home/End move within the current row.
  Ctrl/Cmd+Home/End move to document boundaries. Ctrl/Cmd+Backspace/Delete delete
  to the current row boundary. There is no word-level Ctrl+arrow navigation yet.
- Shrinking a matrix preserves the active cell when it survives. If an empty
  active cell is removed, the caret moves to the nearest remaining row or
  column, keeping the other coordinate whenever possible.
- Pointer placement and dragging use the same logical geometry as rendering.
  Clicking before a single-atom scripted base, such as `\log_b` or `x^2`, inserts
  in its parent row, including through single-atom styles and decorations; a
  coefficient typed there stays outside the base. Grouped bases, empty base
  placeholders and the script rows remain directly editable. Clicks beyond the
  formula's horizontal edges stay in the root row rather than entering a nearby
  nested slot, such as a root's degree.
  The viewport follows the active caret while keeping visible content stationary
  during pointer drags within the surface. Formula-surface wheel scrolling,
  touch handles, double-click word selection and mobile keyboards are not provided.
- The standard mathematical keypad has numeric, alphabetic (including case switching) and
  a function/structure catalog with a fixed category bar. Selecting a category shows
  only its entries and resets its scroll position; selecting it again returns to its
  first row. The category bar and navigation footer stay visible during mouse-wheel
  scrolling. Font-formatting controls and redundant aliases are omitted from the
  menu. Its keys reuse the same core actions; changing pages or collapsing
  it preserves the document and selection. The selection latch extends subsequent
  arrow/Home/End moves and resets after an edit. Functions insert their names;
  parentheses are available separately. The host restores focus to its active input
  after keypad actions. Tab scrolls the focused catalog button into view.
  Space activates a button on release while it still has focus. Return
  activates it on the first press. Submit remains a separate host intent.
- Ctrl/Cmd+A/C/X/V/Z, Shift+Z and Y implement selection, LaTeX clipboard exchange,
  undo and redo. Without a selection, Copy exports the whole formula and Cut
  leaves it in place. Holding Cut keeps the original fragment on the clipboard.
  Empty mathematical fragments, ASCII whitespace alone and unsupported LaTeX
  leave the document and selection intact. A typed Space still navigates.
- Pasting content or inserting several characters together takes one undo step.
  A single typed key that expands a shortcut in structured mode also retains the
  literal spelling for undo when it fits the document limits. History stores at
  most 128 entries. Intermediate structures in a batch must fit the same
  nesting limit as individual keystrokes. Failure rolls back the entire batch.
  Undo restores the selection even when a replacement contains the same formula.
  Cursor movements alone leave history intact. Importing LaTeX or restoring a
  draft records changes to the document, caret, selection or shortcut continuation.
- Consecutive Up/Down moves retain a preferred horizontal column. Successful edits,
  import/paste, Home/End, and structure exits reset it to the new caret position.
  Rejected edits preserve both the document and the previous navigation target.

## Editing workflow verification

[The fixed workflow suite](../tests/workflows.rs) checks 18 editing tasks:
fractions, nested roots/scripts, logarithms, functions, limits, bounded operators,
binomials, matrices, piecewise expressions, selection wrapping and derivatives.
Each task has an explicit expected formula. The suite compares core actions with
controller text/keypad input at each step, resumes from every draft checkpoint,
and checks editing history, nested scope and clipboard insertion.

Additional checks cover boundary deletion in six structure families and pointer
re-entry between unambiguous atoms in 14 formulas at font sizes 18, 32 and 60.
Shared visual boundaries are covered by the separate ownership regressions in
[script input](../tests/script_input.rs). The seeded operation replay in
[editing](../tests/editing.rs) checks 6,000 actions per typing mode, including
rejected edits and matrix resizing, for document validity, atomic failure and
restorable drafts.

The [field navigation tests](../tests/field_navigation.rs) insert a marker to
check the actual caret destination against an independent LaTeX expectation.
They enumerate sequences of up to four field moves, insertions, undos and redos
on logarithms, combined scripts and indexed roots in both modes. A failure
reports the input sequence, expected formula and observed formula.

These tests run automatically with the normal `cargo test --locked --all-features`
and `cargo test --locked --no-default-features` checks. To run only the fixed suite:

```sh
cargo test --locked --test workflows
cargo test --locked --no-default-features --test workflows
```

[The independent host test](../tests/embedding.rs) also dispatches actual Slint
keyboard and pointer events through an offscreen window at scale factors 1 and 2.
It covers logarithm arguments, mixed script input, indexed roots, bounded operators
and matrix cell navigation while keeping a second input instance isolated. This is
a defined automated acceptance set; the native desktop checks below remain separate.

## Drafts and LaTeX

`Editor::latex()` rejects unfilled structural slots and ghost delimiters.
`latex_preview()` and clipboard copy retain empty arguments for inspection and
interchange, but cannot preserve all editing state. `draft()` is the lossless,
versioned JSON format: content, incomplete structures, row identifiers, caret and
selection are retained. Undo history and host presentation settings are not saved.
`from_draft` validates before accepting data; `restore_draft` preserves the current
editor on failure. Unknown versions/fields, invalid positions, duplicate row IDs,
oversized documents and excessive nesting are rejected.

Draft version 2 records the owner of a pending logarithm argument or typed
root delimiter. The editor reads versions 1 and 2 and writes version 1 when
there is no pending template delimiter. A delimiter in a version 1 draft is
kept as ordinary grouping. Hosts that persist drafts should load them through
`Editor::from_draft` to accept both versions.

`save_draft_to` writes and synchronizes a temporary sibling before renaming it over
the target. A failed save reports an error and does not intentionally delete the
previous target. File permissions, filesystem rename semantics and power-loss
durability remain the host/filesystem's responsibility. The demo saves only when
**Save draft** is clicked and restores that file on the next launch.

Limits: 10,000 nodes, nesting depth 64, 2 MiB document text, 16 MiB draft input,
16×16 matrix cells, and 33,554,432 raster pixels (32,768 pixels per side at most).
Raster density must be within 0.5–4. Both layout and the native input clamp
font sizes to 12–144 logical pixels and use 32 for non-finite values. A limit
error retains the previous valid editor state. A host should display rendering errors and keep
the draft available rather than treating a failed image as lost content.

## Native integration and remaining verification

| Area | Implemented | Verified | Remaining |
| --- | --- | --- | --- |
| Slint embedding | Independent controller, input and keypad, ready-to-embed `MathEditor`, and complete window template | Separate host with two input instances, a host-owned page embedding the combined editor, default window template, native key dispatch and pointer routing in offscreen software windows | Application-specific event-loop and platform integration |
| Mouse keypad | Reusable `MathKeypad`, three pages, nine directly selectable categories, selection, navigation, clipboard, history and submit; embedded math font for catalog labels | Real pointer dispatch in an independent host; category selection/reselection, scroll reset, fraction/square entry, physical typing and keyboard button activation, page/case changes, hide/show and isolated clipboard; rendered label contrast in light/dark host palettes and hover/pressed/checked states; all 303 visible catalog labels and their characters, with formerly blank operators also checked at 1.5/2 scale factors | Touch devices, long-press repeat and screen-reader interaction |
| Focus and submission | Native TextInput focus; Tab delegates at root; Return emits intent | Focus switches between instances, root Tab advances to the second input; Return callback; structure exit | Real desktop focus traversal with surrounding controls |
| Input methods | Slint native TextInput owns preedit; committed text reaches the model | Ordinary committed text through actual TextInput callbacks | Windows Chinese/Japanese composition, candidate confirmation, cancel and cursor relocation; Linux/macOS IME |
| Clipboard | Persistent native clipboard handle; injectable host adapter | Copy/cut/paste, failure preservation and undo using an isolated adapter | Real OS clipboard interoperability, Wayland ownership |
| Accessibility | Native editable item, configurable label, English structural spoken summary with blank slots | Bounds and annotation endings, distinct empty and omitted fields, visible focus on active catalog keys | NVDA/VoiceOver/Orca navigation, math-tree semantics and selection announcements |
| Layout and scale | Shared caret/selection/hit geometry; software-rendered STIX math | Pointer at 18/32/60 px; offscreen 1.5/2/3 scale-factor events and pointer dispatch; formula corpus and native window screenshot | Real device scaling, font fallback, high contrast and theme integration |
| Persistence | Validated JSON, undoable restore, atomic file replacement | Save/load an incomplete fraction, 64-level nesting, replace an existing file, failure preservation | Application recovery policy and long-lived schema migrations |

Rendering caches glyph bitmaps within an 8 MiB budget and quantizes their placement
to one eighth of a device pixel; logical caret/hit geometry remains unquantized.
The bundled STIX Two Math font covers common Latin, Greek and mathematical glyphs.
There is no font fallback or general Unicode shaping. Other text is preserved in
drafts but may display a missing-glyph box. Native input acceptance therefore does
not imply complete CJK text rendering support.

Desmos comparison is deliberately scoped. Page keypad clicks on the Chinese
[graphing calculator](https://www.desmos.com/calculator?lang=zh-CN) confirmed slash
capture, an editable blank denominator, fraction completion and horizontal
fraction traversal. Physical keyboard injection was unavailable in that browser
session. Other rules were informed by the official
[DesQuill source](https://github.com/desmosinc/desquill), and remain comparisons
to a configurable editor rather than proof of the website's deployed settings.
The STIX font, visible empty-slot boxes, mathematical spacing, selection policy and
limited command vocabulary differ from Desmos. This is not a pixel-identical clone.

## Reproducing checks

Run the checks in [CONTRIBUTING](../CONTRIBUTING.md). The core tests also run with
`--no-default-features`. Offscreen Slint tests exercise the separately embedded
input and keyboard, the combined editor in a host-owned page, and the complete
default window. They save `local_artifacts/rendered/demo-window.png` and
`embedded-editor.png` for visual inspection. Run `tools/generate_catalog.py --check`
to check that the generated interface and catalog documentation match the metadata.
