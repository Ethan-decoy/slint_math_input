# Changelog

All notable user-facing changes are recorded here, following
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0-preview.8] - 2026-12-12

### Fixed

- Backspace and Delete keep a retracted selection collapsed, including when
  entering a fraction. Retyping a missing left bar repairs absolute values and norms.
- Longer shortcuts such as `epsilon`, `subseteq` and `binomialdist` can replace
  earlier expansions. Explicit command boundaries survive extension and undo.
- Re-entering scripts and inserting unbounded operators no longer spend unused
  draft row identifiers. All bounded integral templates start with blank bounds.
- LaTeX export separates limit modifiers from following variables. Unsupported
  escapes in text and names return an error and leave the selection untouched.
- Dragging in a scrolled formula keeps the pointer aligned with the content.
  Root degrees and missing glyphs now have room for their actual widths.
- The demo keeps failed LaTeX imports editable in the source field.
- Shrinking a matrix keeps the caret in the nearest surviving cell. Pasting
  only ASCII whitespace preserves unfinished groups and selections.
- Tall side scripts and integral bounds stay separate and fit inside the image.
- Edited operator bases with explicit limit placement, spacing characters and
  expressions at the node limit survive LaTeX exchange. Missing arguments
  can no longer consume matrix separators or closing delimiters.
- Batch typing checks intermediate nesting and rolls back on failure.
  Valid long draft filenames no longer make the temporary filename too long.
- Holding Cut or Return no longer overwrites the clipboard or submits twice.
  Keyboard focus stays visible in the catalog. The native input now follows
  the formula's effective font size.

### Changed

- Keypad buttons activate on Space release and cancel on losing focus.
  Hosts with custom Meta shortcuts can capture them outside the editor.
- Spoken summaries distinguish operator bounds and annotations from the
  expression following them. Cursor movement, nested paste, draft serialization
  and symbol lookup do less work on long formulas.

The Rust API and draft formats are unchanged. When exchanging LaTeX between
versions, upgrade readers before sending edited operator bases that use
`\mathop{…}\limits` or `\mathop{…}\nolimits`. Hosts using the default window
template can call its `sync-latex` function after a successful import to update
the canonical source and return focus to the formula.

## [0.1.0-preview.7] - 2026-11-30

### Added

- Core-only hosts can use `Editor::copy_for_clipboard()` to transfer formulas
  through a text clipboard and `Editor::paste_latex()` to insert a known LaTeX
  fragment. The Slint controller handles the clipboard format automatically.

### Fixed

- Undo restores selected content after an equivalent replacement. Empty input
  and empty LaTeX pastes preserve the selection and pointer drag.
- LaTeX paste uses row identifiers only for structures inserted into a draft.
- Preserve literal letters and inline slashes when copying formulas between
  editors. Pasting the last letter of a shortcut can be undone in one step.
- Recognize fresh shortcuts after a right delimiter wraps preceding input.
  Undoing a shortcut at the document limit restores a valid draft.
- Keep a logarithm and its unused argument together when a template wraps either
  one. Deleting the operator removes its unused argument. Preserve explicitly
  entered delimiters and imported root grouping during navigation.
- Restore shortcut continuation through undo and redo. A batch of typed text
  follows individual key semantics and has one undo step.
- Preserve the start of a pointer drag across nested fields. Delimiter keys
  wrap a selection and can close a matching group from a filled nested field.
- Undo draft restores that change the caret, selection or shortcut continuation.

Existing version 1 drafts load directly. A pending delimiter for a logarithm
argument or a typed root call uses draft version 2. Other drafts continue to use
version 1. Hosts that share drafts should upgrade their readers before exchanging
version 2 drafts.

## [0.1.0-preview.6] - 2026-11-18

### Fixed

- Make field navigation reversible between a logarithm's base, exponent and
  parenthesized argument, including `log²(x)`. In continuous typing mode an
  explicit exit leaves the whole call. Adjacent square brackets keep their own
  fields and delimiters.

Hosts can upgrade with their existing Rust integration and version-1 drafts.
Default typing keeps its existing key bindings.

## [0.1.0-preview.5] - 2026-11-10

### Added

- Opt-in `Editor::structured_typing` for editable typed logarithm/limit templates,
  reversible shortcut expansion and natural root-call parentheses. Existing
  hosts retain their default typing behavior and the draft schema is unchanged.
- `Action::NextField` and `catalog::is_typing_command` for host integrations;
  the Slint controller uses Tab/Shift+Tab for fields and Space to exit a scope
  when the new typing policy is enabled.

### Fixed

- Give base-logarithm templates a separate parenthesized argument, capture
  selected expressions inside it, and advance from the base into the argument
  with Right, Tab, Escape or the keypad's exit command.
- Make keypad power/subscript buttons switch to the same base's opposite script
  at the end of a script, matching typed `^` and `_` shortcuts.
- Keep logarithm argument navigation working when an exponent is present.
- Traverse indexed-root degree/body slots and operator lower/upper bounds in
  both directions with Left/Right.

## [0.1.0-preview.4] - 2026-11-06

### Fixed

- Keep a coefficient typed before `\log_b(x)` or `x^2` outside the scripted
  base when the caret is placed with the mouse, including styled/decorated bases.
- Keep clicks beyond a formula's horizontal edges at the document boundaries
  instead of entering nested slots, such as a root's degree.

The public Rust interfaces and version-1 draft format remain compatible.

## [0.1.0-preview.2] - 2026-10-21

### Added

- Conventional Commit and pull request title checks, with contributor guidance.
- Bug report, feature request, and integration question forms with triage rules.
- Pull request and release templates, categorized generated notes, and release policy.

### Fixed

- Keep typed operators in the active superscript or subscript instead of
  silently moving the caret to the parent row; keyboard and keypad agree.
- Exclude generated Python bytecode from source packages after repository checks.
- Reset the remembered vertical-navigation column after imports, pastes, edits,
  and explicit cursor changes; preserve it when an edit is rejected.

## [0.1.0-preview.1] - 2026-10-16

### Added

- Structured mathematical editing, shared layout, rendering and pointer geometry;
  structural selection, replacement, deletion, clipboard exchange, and undo/redo.
- Fractions, roots, scripts, scalable and ghost delimiters, centered limits,
  derivatives, binomials, accents, annotations, operators, and mathematical alphabets.
- Matrix styles and safe resizing, aligned equations, and piecewise expressions.
- A 319-entry core notation catalog and a mouse keypad with numeric, alphabetic,
  and function pages; nine directly selectable categories expose 303 menu entries.
- Versioned JSON drafts, validated restoration, file persistence, and scoped
  LaTeX import/export that identifies unfinished expressions.
- Independent `MathInput` and `MathKeypad` components, combined `MathEditor`,
  host-independent Rust controller, and `ui/smi.slint` entry point.
- A maintained default window template, Rust wiring example, integration guide,
  behavior regression tests, and offscreen Slint integration checks.
- STIX Two Math with its license, MIT OR Apache-2.0 project licensing,
  deterministic CJK test-font fixtures, and desktop build prerequisites.

### Changed

- Keep window creation and application wiring in `templates/` and `examples/support/`.
- Allow hosts to select a Slint backend with `slint-ui`; retain a default
  desktop solution through `desktop`. Require Rust 1.92 and Slint 1.18.1.
- Show one function category at a time, reset its scroll on selection, and
  preserve document state and input focus during keypad navigation.
- Hide font-formatting, underline, and duplicate-alias buttons from the mouse
  menu while preserving the corresponding core notation actions.

### Fixed

- Keep keypad labels legible in light/dark hosts and across button states.
- Render mathematical operators missing from system UI fonts using the bundled font.
- Preserve standard LaTeX commands, distinct Greek variants, and optional operator bounds.

This is a GitHub source preview, not a crates.io publication. See the
[support table](docs/support.md) for verified behavior and remaining native checks.

[Unreleased]: https://github.com/Ethan-decoy/slint_math_input/compare/v0.1.0-preview.8...HEAD
[0.1.0-preview.8]: https://github.com/Ethan-decoy/slint_math_input/compare/v0.1.0-preview.7...v0.1.0-preview.8
[0.1.0-preview.7]: https://github.com/Ethan-decoy/slint_math_input/compare/v0.1.0-preview.6...v0.1.0-preview.7
[0.1.0-preview.6]: https://github.com/Ethan-decoy/slint_math_input/compare/v0.1.0-preview.5...v0.1.0-preview.6
[0.1.0-preview.5]: https://github.com/Ethan-decoy/slint_math_input/compare/v0.1.0-preview.4...v0.1.0-preview.5
[0.1.0-preview.4]: https://github.com/Ethan-decoy/slint_math_input/compare/v0.1.0-preview.2...v0.1.0-preview.4
[0.1.0-preview.2]: https://github.com/Ethan-decoy/slint_math_input/compare/v0.1.0-preview.1...v0.1.0-preview.2
[0.1.0-preview.1]: https://github.com/Ethan-decoy/slint_math_input/releases/tag/v0.1.0-preview.1
