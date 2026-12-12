# Embedding the input

SMI ships the mathematical input, its keyboard, and a complete default window
template. `MathEditor` combines input and keyboard for embedding in a host-owned
container. `MathInput` and `MathKeypad` are also available individually.

The editing core has no event-loop dependency. `slint-ui` adds the controller and
clipboard adapter without selecting a window backend. The default `desktop` feature
adds Winit and software rendering for the runnable template. The host owns its
window, event loop, storage policy and business submission. No template window is
compiled into the controller module.

## Core and content

```rust
use slint_math_input::{Action, Editor};

let mut editor = Editor::new();
editor.apply(Action::Insert("1/".into()))?;
let draft = editor.draft()?; // incomplete denominator is retained
assert!(editor.latex().is_err());
let mut restored = Editor::from_draft(&draft)?;
restored.apply(Action::Insert("2".into()))?;
assert_eq!(restored.latex()?, r"\frac{1}{2}");
# Ok::<(), slint_math_input::Error>(())
```

Use `import_latex` to replace a document, `paste_latex` to insert a known LaTeX
fragment at the selection, and `restore_draft` for an undoable restoration.
Display `Error` to the user; its optional
offset is a byte position in imported source. Save drafts at application-defined
times with `save_draft_to`, or store the returned JSON in your own persistence layer.

## Register the Slint library

Until a package is published, depend on a local checkout. The following desktop
host uses Winit and the software renderer. Set both path dependencies in
`Cargo.toml` to the checkout that contains the library's `Cargo.toml`.

```toml
[dependencies]
slint = { version = "=1.18.1", default-features = false, features = ["std", "compat-1-18", "backend-winit", "renderer-software", "accessibility"] }
slint-math-input = { path = "../slint_math_input", default-features = false, features = ["slint-ui"] }

[build-dependencies]
slint-build = "=1.18.1"
slint-math-input = { path = "../slint_math_input", default-features = false }
```

Register the library and compile the host window in `build.rs`.

```rust,ignore
fn main() {
    let libraries = std::collections::HashMap::from([
        ("math-input".into(), slint_math_input::slint_library_path()),
    ]);
    let config = slint_build::CompilerConfiguration::new().with_library_paths(libraries);
    slint_build::compile_with_config("ui/app.slint", config).unwrap();
}
```

Save the following window as `ui/app.slint`.

```slint
import { MathEditor, MathView } from "@math-input";

export component App inherits Window {
    in-out property <MathView> formula;
    callback committed(string);
    callback key(string, bool, bool, bool) -> bool;
    callback place(float, float, bool);
    callback keypad(string, bool);
    callback submit();
    public function focus-formula() { input.focus(); }
    input := MathEditor {
        view: root.formula;
        label: "Equation";
        edited(text) => { root.committed(text); }
        command(text, control, shift, alt) => {
            return root.key(text, control, shift, alt);
        }
        seek(x, y, extend) => { root.place(x, y, extend); }
        key(token, extend) => { root.keypad(token, extend); }
        submitted => { root.submit(); }
    }
}
```

For a `slint::slint!` host in the same checkout, a relative import is sufficient.
The independent host in `tests/embedding.rs` demonstrates this with two instances.

## Connect a controller

Keep one `Rc<RefCell<MathInputController>>` per input and capture weak component
handles in callbacks. Explicitly map the controller's `ViewData` to your
host-generated `MathView`; the mapping uses only primitives and `slint::Image`:

```rust,ignore
use slint::ComponentHandle;
use slint_math_input::{Error, gui::MathInputController};

slint::include_modules!();

fn refresh(ui: &App, controller: &MathInputController) -> Result<(), Error> {
    let data = controller.view(ui.window().scale_factor())?;
    ui.set_formula(MathView {
        image: data.image,
        content_width: data.width,
        content_height: data.height,
        caret_x: data.caret.x,
        caret_y: data.caret.y,
        caret_height: data.caret.height,
        font_size: data.font_size,
        accessible_text: data.spoken.into(),
    });
    Ok(())
}
```

For a runnable host, put the Rust block above and the following block together
in `src/main.rs`. This example prints the exported expression on submit and
reports editing or rendering errors on stderr.

```rust,ignore
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
struct Host {
    ui: slint::Weak<App>,
    controller: Rc<RefCell<MathInputController>>,
}

impl Host {
    fn update<T>(&self, edit: impl FnOnce(&mut MathInputController) -> T) -> T {
        let mut controller = self.controller.borrow_mut();
        let result = edit(&mut controller);
        if let Some(error) = &controller.error {
            eprintln!("{error}");
        }
        if let Some(ui) = self.ui.upgrade() {
            if let Err(error) = refresh(&ui, &controller) {
                eprintln!("{error}");
            }
        }
        result
    }
}

fn connect(ui: &App, controller: Rc<RefCell<MathInputController>>) {
    let host = Host { ui: ui.as_weak(), controller };
    let input = host.clone();
    ui.on_committed(move |text| input.update(|c| c.insert(&text)));
    let keyboard = host.clone();
    ui.on_key(move |text, ctrl, shift, alt| {
        keyboard.update(|c| c.key(&text, ctrl, shift, alt))
    });
    let pointer = host.clone();
    ui.on_place(move |x, y, extend| pointer.update(|c| c.pointer(x, y, extend)));
    ui.on_keypad(move |token, extend| host.update(|c| c.keypad(&token, extend)));
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ui = App::new()?;
    let controller = Rc::new(RefCell::new(MathInputController::new()));
    refresh(&ui, &controller.borrow())?;
    connect(&ui, controller.clone());
    ui.on_submit(move || match controller.borrow().editor.latex() {
        Ok(source) => println!("{source}"),
        Err(error) => eprintln!("{error}"),
    });
    ui.invoke_focus_formula();
    ui.run()?;
    Ok(())
}
```

Route `committed` to `controller.insert`, `key` to `controller.key`, `place` to
`controller.pointer` and `keypad` to `controller.keypad`, then refresh the view after
each operation. `MathEditor` restores input focus after its keypad actions. Return the boolean
from `key` so the surface can route unconsumed events. Refresh after changing
font size, restoring drafts or importing content as well. On a device scale-factor
change, request a new view at the new density. The controller caches formula pixels
and layout for cursor-only changes; caret blinking stays entirely in Slint.
Use `ViewData.font_size` for the native input. It includes the same size limits
as layout. `ViewData.spoken` describes the current structure in English, including
the ends of operator bounds and annotations. Its wording may evolve.

`controller.error` contains the latest recoverable editing/clipboard error. A
rendering error is returned by `view`; keep the prior view and let the user save
the draft if rendering exceeds a resource limit. A host can compare draft/source
before and after a callback to emit its own content-changed event. Focus changes
are exposed by `MathInput.focus-changed` and `has-focus`.

Enter emits one submit **intent** per press, even with key repeat enabled.
The host decides whether incomplete or empty
content is acceptable and whether to perform a business action. Tab/Escape are
consumed only inside a structure by the standard controller. Do not put business
submission in the text-commit callback. Native IME candidate confirmation still
requires platform verification before enabling Enter-to-submit in production.

Slint maps Command on macOS to the control modifier. `MathInput` ignores
Slint Meta combinations and prevents unhandled Ctrl+Alt clipboard and history
shortcuts from acting on its native commit buffer. To reserve Meta combinations
for an application command, handle them first in an outer `FocusScope` using
`capture-key-pressed`. Printable AltGr input still passes through the text input.

## Arranging the mathematical keypad yourself

The keyboard is a standard SMI capability. `MathEditor` already includes it;
hosts choosing their own arrangement can import `MathInput` and `MathKeypad` from
`@math-input` and put them in a different layout:

```slint
// Inside a host component with the callbacks from the example above:
VerticalLayout {
    input := MathInput { /* connect view, edited, command and seek as above */ }
    MathKeypad {
        key(token, extend) => { root.keypad(token, extend); input.focus(); }
        submitted => { root.submit(); input.focus(); }
        focus-requested => { input.focus(); }
    }
}
```

Import `MathKeypad` and declare `callback keypad(string, bool)` on the host. Route
that callback to `controller.keypad(&token, extend)` and refresh the view just as
for a native key. Ordinary text uses the regular typing rules; commands prefixed
with `key:` perform navigation, deletion, templates, history or clipboard actions.
The component handles submission separately; do not pass `key:submit` to the
controller. An unknown reserved command reports an error without changing content.
Catalog buttons send `catalog:<id>` tokens to that same controller method. Core
hosts can inspect `catalog::entries()` or call `editor.insert_catalog(id)` directly;
each insertion is one undoable action. Metadata lives in `assets/math-catalog.json`
and the bundled Slint catalog uses the same stable identifiers.

`page` is 0 for numeric keys, 1 for letters and 2 for functions. `uppercase` changes
the letter page. `selecting` extends arrow/Home/End moves, and automatically resets
after an editing action. `expanded` collapses the keypad to its page bar. Switching
pages and collapsing never change the editor's document or selection. Keep the
active input focused after each callback, including page changes; otherwise native
typing would go to a keypad button. The independent host in `tests/keypad.rs`
demonstrates mouse input, continued physical typing and isolated clipboard access.
Page 2 has nine directly selectable categories and shows one category at a time.
`category` is the zero-based category index (0–8); invalid indices display the nearest
valid category. Changing it, or clicking the active category again, resets the list
to the first row. The category bar and navigation footer stay fixed while that
category's entries scroll. `catalog-scroll-position` exposes the logical offset
within the active category; restore `category` before restoring its scroll offset.
Category changes preserve the document, selection and undo history, and request
input focus just like page changes. Font formatting and redundant aliases are
excluded from the mouse menu; their core catalog identifiers remain supported.

The keypad also has its own interface. Hosts with several editors can route
its callbacks to the currently active controller. Buttons use native Slint focus
and accessibility semantics; the host still owns submit policy and application
clipboard policy. The demonstration shows the keypad by default and keeps its
LaTeX/JSON inspector behind the **LaTeX / 草稿** button.

The keypad uses opaque light button backgrounds, dark labels and a dark blue
selected/submit state. Its colors remain legible in hosts with either light or
dark standard-widget palettes, without changing the host palette. The demo sets
its own standard-widget palette to light to match its canvas. A customizable
keypad theme is not yet exposed.

The function catalog embeds STIX Two Math for its mathematical labels, including
multiple integrals, set operators and Greek variants. Hosts do not need to install
this font or register it themselves. Ordinary controls use the host UI font, and
Slint uses its system fallback for Chinese catalog captions.

The `MathInput` surface owns native composition and resets its hidden commit buffer after
each `edited` event. The Rust document receives committed text, not a copy of the
platform's preedit buffer. Do not independently feed key text to both the editor
and TextInput, or committed text will be duplicated.

## Optional continuous structure typing

Set `controller.editor.structured_typing = true` to opt into typed `log` base/argument
templates and `lim`, `limsup` and `liminf` conditions. Existing hosts retain the default behavior.
`log(x)` omits an explicit base; `log_2(x)` and grouped bases remain supported.
The logarithm catalog entries use the same construct as typing.

In this mode Tab/Shift+Tab visit editable fields, while Space exits the containing
structure. `Action::NextField(bool)` exposes field navigation to custom toolbars.
For a logarithm with scripts, Tab visits the base, exponent and adjacent
parenthesized argument in that order, skipping absent fields. Shift+Tab follows
the same fields in reverse. In `log²(x)` it moves from the argument back to the
exponent. Square brackets form a separate group. Space or Escape from a field
in the logarithm moves past the entire call, and Shift+Escape moves before it.
For ordinary scripts the fields are subscript then superscript. For an indexed
root they are degree then radicand.
Directions retain geometric navigation, and operators remain in scripts until
the user moves out. Typing `sqrt(x^2)/2` closes the radicand at `)`, so division
applies to the whole root. Imported parentheses inside a root remain editable
when navigating through them. Squaring or wrapping a logarithm's operator or its
unused argument placeholder keeps them together. Deleting the operator removes
its unused placeholder. Undo after a key expands a shortcut restores its literal
spelling when it fits the document limits, or the preceding edit state otherwise.
Redo restores the template and how the next key continues it. A batch of typed
text follows the same editing rules as individual keys and has one undo step.

Use `catalog::is_typing_command()` when handing unfinished native text to SMI.
In both modes, a completed short name expands immediately. Continued typing can
extend it into a longer name, such as `subset` followed by `eq` for `⊆`. An
explicit backslash before a command keeps a coefficient separate in `a\sinh`.
To insert literal LaTeX without shortcut expansion, use `paste_latex`.
Keep prose and application submission policy in the host. Configure the host's
typing policy after creating an editor from a draft. Shortcut matching buffers
before a delimiter is entered are session-local. See [draft versions](support.md#drafts-and-latex)
for persisting a partially entered template.

This opt-in behavior has software replay coverage; native input-method and
assistive-technology validation remains subject to the support table below.

## Clipboard, threading and presentation

`MathInputController::new` lazily opens the OS clipboard and keeps its handle
alive. Use `with_clipboard` with your own `ClipboardAccess` for embedded systems,
application clipboard policy, or isolated tests. Clipboard reads only occur on an
explicit paste shortcut. A failed cut does not delete the selected expression.

Core-only hosts can write `editor.copy_for_clipboard()` and read with `editor.paste(text)`.
For example, the text clipboard carries the literal letters `pi` as `$pi$`, while
pasting plain `pi` uses the normal typing shortcuts. Each paste is one undo step.
Use `copy_latex()` for raw LaTeX that will be embedded in another expression
or passed directly to `paste_latex`.

Use Slint component/image handles on the Slint UI thread. The pure `Editor` can be
owned separately and its JSON exchanged with other threads. Presentations use
logical pixels; raster density changes image resolution without changing hit
coordinates. Give the surface enough height for your expected structures; its
clipped viewport follows the caret. Colors and borders currently live in
`ui/math-input.slint`; a generalized theme API is not yet implemented.

## Complete window template

[templates/default-window.slint](../templates/default-window.slint) provides the
maintained default window. It embeds `MathEditor` using the same interface available
to other hosts. [examples/support/mod.rs](../examples/support/mod.rs) wires its
controller, source inspector, draft persistence and submit reporting; the small
[demo entry point](../examples/demo.rs) launches that solution.

The default adapter calls `sync-latex(source, imported)` when refreshing the view.
Pass `true` after a successful import to show the canonical source and focus the
formula. A failed import leaves the source field ready for correction. Navigation
and zoom preserve pending source edits. Changing the formula replaces those edits
with the updated LaTeX preview.

Copy and adapt this wiring to replace the container, toolbars or storage policy.
For embedding, use `MathEditor` in your own window; importing it does not create
the template window or start an event loop.

See [support and verification limits](support.md) before shipping a host application.
