//! Independent host with two instances of the reusable Slint component.
#![cfg(feature = "desktop")]
use slint::{
    ComponentHandle, SharedString,
    platform::{
        Key, Platform, PointerEventButton, WindowAdapter, WindowEvent,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
};
use slint_math_input::{
    Action, Direction, Editor, Position,
    gui::{MathInputController, ViewData},
};
use std::{cell::RefCell, rc::Rc};
#[allow(missing_docs)]
mod host {
    slint::slint! {
        import {MathInput,MathView} from "../ui/math-input.slint";
        export component Host inherits Window{
            width:800px;height:200px;
            in-out property<MathView> first-view;
            in-out property<MathView> second-view;
            in-out property<length> second-width:400px;
            callback first-text(string);callback second-text(string);
            callback first-key(string,bool,bool,bool)->bool;callback second-key(string,bool,bool,bool)->bool;
            callback second-seek(float,float,bool);
            public function focus-first(){first.focus();}public function focus-second(){second.focus();}
            first:=MathInput{x:0px;y:0px;width:400px;height:200px;view:root.first-view;edited(t)=>{root.first-text(t);}command(t,c,s,a)=>{return root.first-key(t,c,s,a);}}
            second:=MathInput{x:400px;y:0px;width:root.second-width;height:200px;view:root.second-view;edited(t)=>{root.second-text(t);}command(t,c,s,a)=>{return root.second-key(t,c,s,a);}seek(x,y,e)=>{root.second-seek(x,y,e);}}
        }
    }
}
fn view(data: ViewData) -> host::MathView {
    host::MathView {
        image: data.image,
        content_width: data.width,
        content_height: data.height,
        caret_x: data.caret.x,
        caret_y: data.caret.y,
        caret_height: data.caret.height,
        font_size: data.font_size,
        accessible_text: data.spoken.into(),
    }
}
struct TestPlatform(Rc<MinimalSoftwareWindow>);
impl Platform for TestPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn key(ui: &host::Host, text: impl Into<SharedString>) {
    let text = text.into();
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text });
}

fn refresh_second(ui: &host::Host, state: &MathInputController) {
    ui.set_second_view(view(state.view(ui.window().scale_factor()).unwrap()));
}

fn check_scrolled_input(
    ui: &host::Host,
    state: &RefCell<MathInputController>,
    adapter: &MinimalSoftwareWindow,
) {
    let window = ui.window();
    let show = |source: &str| {
        state.borrow_mut().editor.import_latex(source).unwrap();
        refresh_second(ui, &state.borrow());
        slint::platform::update_timers_and_animations();
    };
    let press = |position| {
        window.dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        });
        slint::platform::update_timers_and_animations();
    };
    let release = |position| {
        window.dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        });
    };

    show(&"1".repeat(60));
    // Drag one digit in both directions, then return to the starting boundary.
    let origin = slint::LogicalPosition::new(602.0, 100.0);
    press(origin);
    assert_eq!(state.borrow().editor.cursor().offset, 50);
    for (dx, offset) in [(16.8, 51), (-16.8, 49), (0.0, 50)] {
        window.dispatch_event(WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(origin.x + dx, origin.y),
        });
        slint::platform::update_timers_and_animations();
        let controller = state.borrow();
        assert_eq!(controller.editor.cursor().offset, offset);
        if offset == 50 {
            assert!(!controller.editor.has_selection());
        } else {
            assert_eq!(controller.editor.copy_latex(), "1");
        }
    }
    release(origin);
    // The left edge is visible even though it is inside the usual caret margin.
    let edge = slint::LogicalPosition::new(408.0, 100.0);
    press(edge);
    let start = state.borrow().editor.cursor();
    let end = slint::LogicalPosition::new(edge.x + 16.8, edge.y);
    window.dispatch_event(WindowEvent::PointerMoved { position: end });
    release(end);
    assert_eq!(state.borrow().editor.cursor().offset, start.offset + 1);

    // Keyboard moves, resizing and replacing the formula must still adjust the viewport.
    let second_digit = slint::LogicalPosition::new(457.6, 100.0);
    key(ui, Key::Home);
    press(second_digit);
    release(second_digit);
    assert_eq!(state.borrow().editor.cursor().offset, 2);
    key(ui, Key::End);
    ui.set_second_width(240.0);
    let near_end = slint::LogicalPosition::new(610.0, 100.0);
    press(near_end);
    release(near_end);
    assert_eq!(state.borrow().editor.cursor().offset, 60);
    show("1234");
    press(second_digit);
    release(second_digit);
    assert_eq!(state.borrow().editor.cursor().offset, 2);
    ui.set_second_width(400.0);

    // Repeated clicks on the same visible matrix cell must not scroll it away.
    show(r"\begin{matrix}1\\2\\3\\4\\5\\6\\7\\8\\9\\0\end{matrix}");
    key(ui, Key::LeftArrow);
    let point = slint::LogicalPosition::new(412.0 + ui.get_second_view().caret_x, 100.0);
    press(point);
    release(point);
    let cell = state.borrow().editor.cursor();
    assert!(!state.borrow().editor.at_root());
    press(point);
    release(point);
    assert_eq!(state.borrow().editor.cursor(), cell);

    if window.scale_factor() == 1.0 {
        // A fractional height rounds up in the raster. Verify the last digit
        // still reaches the caret, without counting the blinking caret as ink.
        show(&format!("x^2+{}", "1".repeat(180)));
        ui.invoke_focus_first();
        let mut pixels = vec![slint::Rgb8Pixel::default(); 800 * 200];
        window.request_redraw();
        assert!(adapter.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, 800);
        }));
        assert!((763..770).any(|x| (75..125).any(|y| pixels[y * 800 + x].r < 128)));
        ui.invoke_focus_second();
    }
}

#[test]
fn separate_host_instances_keep_focus_history_and_pointer_coordinates_independent() {
    let adapter = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(TestPlatform(adapter.clone()))).unwrap();
    let ui = host::Host::new().unwrap();
    let first = Rc::new(RefCell::new(MathInputController::new()));
    let second = Rc::new(RefCell::new(MathInputController::new()));
    ui.set_first_view(view(first.borrow().view(1.0).unwrap()));
    refresh_second(&ui, &second.borrow());
    {
        let state = first.clone();
        let weak = ui.as_weak();
        ui.on_first_text(move |text| {
            let mut state = state.borrow_mut();
            state.insert(&text);
            weak.unwrap().set_first_view(view(state.view(1.0).unwrap()));
        });
    }
    {
        let state = second.clone();
        let weak = ui.as_weak();
        ui.on_second_text(move |text| {
            let mut state = state.borrow_mut();
            state.insert(&text);
            refresh_second(&weak.unwrap(), &state);
        });
    }
    {
        let state = first.clone();
        let weak = ui.as_weak();
        ui.on_first_key(move |t, c, s, a| {
            let mut state = state.borrow_mut();
            let result = state.key(&t, c, s, a);
            weak.unwrap().set_first_view(view(state.view(1.0).unwrap()));
            result
        });
    }
    {
        let state = second.clone();
        let weak = ui.as_weak();
        ui.on_second_key(move |t, c, s, a| {
            let mut state = state.borrow_mut();
            let result = state.key(&t, c, s, a);
            refresh_second(&weak.unwrap(), &state);
            result
        });
    }
    {
        let state = second.clone();
        let weak = ui.as_weak();
        ui.on_second_seek(move |x, y, e| {
            let mut state = state.borrow_mut();
            state.pointer(x, y, e);
            refresh_second(&weak.unwrap(), &state);
        });
    }
    ui.window().set_size(slint::PhysicalSize::new(800, 200));
    ui.show().unwrap();
    let mut pixels = vec![slint::Rgb8Pixel::default(); 800 * 200];
    adapter.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, 800);
    });
    ui.invoke_focus_first();
    for text in ["x", "^", "2"] {
        key(&ui, text);
    }
    assert_eq!(first.borrow().editor.latex().unwrap(), "x^{2}");
    ui.invoke_focus_second();
    for text in ["1", "/", "2"] {
        key(&ui, text);
    }
    assert_eq!(second.borrow().editor.latex().unwrap(), r"\frac{1}{2}");
    assert_eq!(first.borrow().editor.latex().unwrap(), "x^{2}");
    adapter.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, 800);
    });
    let reference = second.borrow().editor.layout();
    let target = reference
        .caret(second.borrow().editor.cursor())
        .unwrap()
        .rect;
    let point = slint::LogicalPosition::new(
        400.0 + 12.0 + target.x,
        (200.0 - reference.height) / 2.0 + target.y + target.height / 2.0,
    );
    ui.window().dispatch_event(WindowEvent::PointerPressed {
        position: point,
        button: PointerEventButton::Left,
    });
    ui.window().dispatch_event(WindowEvent::PointerReleased {
        position: point,
        button: PointerEventButton::Left,
    });
    key(&ui, "3");
    assert_eq!(second.borrow().editor.latex().unwrap(), r"\frac{1}{23}");
    assert_eq!(first.borrow().editor.latex().unwrap(), "x^{2}");
    // Root-level Tab is delegated to the host's native focus traversal.
    first
        .borrow_mut()
        .editor
        .apply(Action::RootEnd(false))
        .unwrap();
    ui.set_first_view(view(first.borrow().view(1.0).unwrap()));
    ui.invoke_focus_first();
    key(&ui, slint::platform::Key::Tab);
    key(&ui, "4");
    assert_eq!(second.borrow().editor.latex().unwrap(), r"\frac{1}{234}");
    assert_eq!(first.borrow().editor.latex().unwrap(), "x^{2}");
    for scale in [1.5, 2.0, 3.0] {
        ui.window().dispatch_event(WindowEvent::ScaleFactorChanged {
            scale_factor: scale,
        });
        ui.window().dispatch_event(WindowEvent::Resized {
            size: slint::LogicalSize::new(800.0, 200.0),
        });
        ui.set_first_view(view(first.borrow().view(scale).unwrap()));
        ui.set_second_view(view(second.borrow().view(scale).unwrap()));
        let width = (800.0 * scale) as usize;
        let mut scaled_pixels = vec![slint::Rgb8Pixel::default(); width * (200.0 * scale) as usize];
        ui.window().request_redraw();
        assert!(adapter.draw_if_needed(|renderer| {
            renderer.render(&mut scaled_pixels, width);
        }));
        let geometry = second.borrow().editor.layout();
        let target = geometry
            .caret(second.borrow().editor.cursor())
            .unwrap()
            .rect;
        let point = slint::LogicalPosition::new(
            412.0 + target.x,
            (200.0 - geometry.height) / 2.0 + target.y + target.height / 2.0,
        );
        ui.window().dispatch_event(WindowEvent::PointerPressed {
            position: point,
            button: PointerEventButton::Left,
        });
        ui.window().dispatch_event(WindowEvent::PointerReleased {
            position: point,
            button: PointerEventButton::Left,
        });
        key(&ui, "5");
        assert!(second.borrow().editor.latex().unwrap().ends_with("5}"));
        assert_eq!(first.borrow().editor.latex().unwrap(), "x^{2}");
    }
    // Exercise the reported edit through a host-owned MathInput, its viewport
    // coordinate conversion and the controller, at two device pixel densities.
    for scale in [1.0, 2.0] {
        ui.window().dispatch_event(WindowEvent::ScaleFactorChanged {
            scale_factor: scale,
        });
        ui.window().dispatch_event(WindowEvent::Resized {
            size: slint::LogicalSize::new(800.0, 200.0),
        });
        check_scrolled_input(&ui, &second, &adapter);
        // Follow the log-base insertion with actual keyboard/pointer dispatch.
        for (base_text, expected) in [
            ("b", r"\log_{b}\left(x\right)"),
            ("b^2", r"\log_{b}^{2}\left(x\right)"),
        ] {
            for navigation in ["right", "tab", "pointer"] {
                let (base, target) = {
                    let mut state = second.borrow_mut();
                    state.editor.apply(Action::Clear).unwrap();
                    state.keypad("catalog:log-base", false);
                    state.insert(base_text);
                    let base = state.editor.cursor();
                    state.keypad("key:next", false);
                    let target = state.editor.cursor();
                    state.editor.set_position(base, false).unwrap();
                    (base, target)
                };
                ui.set_second_view(view(second.borrow().view(scale).unwrap()));
                ui.invoke_focus_second();
                if navigation == "pointer" {
                    let geometry = second.borrow().editor.layout();
                    let caret = geometry.caret(target).unwrap().rect;
                    let point = slint::LogicalPosition::new(
                        412.0 + caret.x,
                        (200.0 - geometry.height) / 2.0 + caret.y + caret.height * 0.5,
                    );
                    ui.window().dispatch_event(WindowEvent::PointerPressed {
                        position: point,
                        button: PointerEventButton::Left,
                    });
                    ui.window().dispatch_event(WindowEvent::PointerReleased {
                        position: point,
                        button: PointerEventButton::Left,
                    });
                } else {
                    key(
                        &ui,
                        if navigation == "right" {
                            SharedString::from(slint::platform::Key::RightArrow)
                        } else {
                            SharedString::from(slint::platform::Key::Tab)
                        },
                    );
                }
                assert_ne!(second.borrow().editor.cursor().row, base.row);
                key(&ui, "x");
                assert_eq!(
                    second.borrow().editor.latex().unwrap(),
                    expected,
                    "{base_text}, {navigation}, scale {scale}"
                );
                assert_eq!(first.borrow().editor.latex().unwrap(), "x^{2}");
            }
        }
        // Mix native text/arrow events with host-dispatched keypad templates.
        for (token, slots, expected) in [
            ("key:indexed-root", &["3", "x"][..], r"\sqrt[3]{x}"),
            ("key:sum", &["1", "10", "x"][..], r"\sum_{n=1}^{10} x"),
            ("key:integral", &["0", "1", "x"][..], r"\int_{0}^{1} x"),
            (
                "key:matrix",
                &["1", "2", "3", "4"][..],
                r"\begin{bmatrix}1&2\\3&4\end{bmatrix}",
            ),
        ] {
            {
                let mut state = second.borrow_mut();
                state.editor.apply(Action::Clear).unwrap();
                state.keypad(token, false);
            }
            ui.set_second_view(view(second.borrow().view(scale).unwrap()));
            ui.invoke_focus_second();
            for slot in slots {
                for ch in slot.chars() {
                    key(&ui, ch.to_string());
                }
                key(&ui, slint::platform::Key::RightArrow);
            }
            for ch in "+z".chars() {
                key(&ui, ch.to_string());
            }
            assert_eq!(
                second.borrow().editor.latex().unwrap(),
                format!("{expected}+z"),
                "{token}, scale {scale}"
            );
            assert_eq!(first.borrow().editor.latex().unwrap(), "x^{2}");
        }
        for (prefix, token, suffix) in [("x_1", "key:power", "2"), ("x^2", "key:subscript", "1")] {
            second.borrow_mut().editor.apply(Action::Clear).unwrap();
            ui.set_second_view(view(second.borrow().view(scale).unwrap()));
            ui.invoke_focus_second();
            for ch in prefix.chars() {
                key(&ui, ch.to_string());
            }
            second.borrow_mut().keypad(token, false);
            ui.set_second_view(view(second.borrow().view(scale).unwrap()));
            ui.invoke_focus_second();
            key(&ui, suffix);
            key(&ui, slint::platform::Key::RightArrow);
            for ch in "+z".chars() {
                key(&ui, ch.to_string());
            }
            assert_eq!(
                second.borrow().editor.latex().unwrap(),
                "x_{1}^{2}+z",
                "{prefix}, {token}, scale {scale}"
            );
            assert_eq!(first.borrow().editor.latex().unwrap(), "x^{2}");
        }
        for (source, dx, expected) in [
            (r"\log_{b}\left(x\right)", 1.0, r"y\log_{b}\left(x\right)"),
            (r"\mathbf{x}_{n}", 1.0, r"y\mathbf{x}_{n}"),
            (r"\overline{x}_{n}", 1.0, r"y\overline{x}_{n}"),
            (r"\sqrt[n]{x}", -1.0, r"y\sqrt[n]{x}"),
        ] {
            second.borrow_mut().editor.import_latex(source).unwrap();
            ui.set_second_view(view(second.borrow().view(scale).unwrap()));
            let width = (800.0 * scale) as usize;
            let mut scaled_pixels =
                vec![slint::Rgb8Pixel::default(); width * (200.0 * scale) as usize];
            ui.window().request_redraw();
            adapter.draw_if_needed(|renderer| {
                renderer.render(&mut scaled_pixels, width);
            });
            let geometry = second.borrow().editor.layout();
            let start = Position {
                row: second.borrow().editor.cursor().row,
                offset: 0,
            };
            let target = geometry.caret(start).unwrap().rect;
            let point = slint::LogicalPosition::new(
                412.0 + target.x + dx,
                (200.0 - geometry.height) / 2.0 + target.y + target.height * 0.25,
            );
            ui.window().dispatch_event(WindowEvent::PointerPressed {
                position: point,
                button: PointerEventButton::Left,
            });
            ui.window().dispatch_event(WindowEvent::PointerReleased {
                position: point,
                button: PointerEventButton::Left,
            });
            key(&ui, "y");
            assert_eq!(
                second.borrow().editor.latex().unwrap(),
                expected,
                "{source}, scale {scale}"
            );
            assert_eq!(first.borrow().editor.latex().unwrap(), "x^{2}");
        }

        let (origin, outside, anchor) = {
            let mut state = second.borrow_mut();
            let editor = &mut state.editor;
            editor.import_latex(r"\frac{abc}{de}+z").unwrap();
            let layout = editor.layout();
            let far = layout.caret(editor.cursor()).unwrap().rect;
            editor.apply(Action::RootHome(false)).unwrap();
            editor.apply(Action::Move(Direction::Right, false)).unwrap();
            let anchor = Position {
                offset: 1,
                ..editor.cursor()
            };
            let near = layout.caret(anchor).unwrap().rect;
            let top = (200.0 - layout.height) / 2.0;
            (
                slint::LogicalPosition::new(412.0 + near.x, top + near.y + near.height * 0.5),
                slint::LogicalPosition::new(442.0 + far.x, top + far.y + far.height * 0.5),
                anchor,
            )
        };
        ui.set_second_view(view(second.borrow().view(scale).unwrap()));
        ui.window().dispatch_event(WindowEvent::PointerPressed {
            position: origin,
            button: PointerEventButton::Left,
        });
        assert_eq!(second.borrow().editor.cursor(), anchor, "scale {scale}");
        ui.window()
            .dispatch_event(WindowEvent::PointerMoved { position: outside });
        assert!(second.borrow().editor.has_selection(), "scale {scale}");
        ui.window()
            .dispatch_event(WindowEvent::PointerMoved { position: origin });
        ui.window().dispatch_event(WindowEvent::PointerReleased {
            position: origin,
            button: PointerEventButton::Left,
        });
        assert!(!second.borrow().editor.has_selection(), "scale {scale}");
        key(&ui, "y");
        assert_eq!(
            second.borrow().editor.latex().unwrap(),
            r"\frac{aybc}{de}+z",
            "scale {scale}"
        );
        assert_eq!(first.borrow().editor.latex().unwrap(), "x^{2}");
    }
    // A real Shift+Tab returns to the exponent, then Tab re-enters the argument.
    {
        let mut state = second.borrow_mut();
        state.editor.structured_typing = true;
        state
            .editor
            .import_latex(r"\log^{2}\left(x\right)")
            .unwrap();
    }
    refresh_second(&ui, &second.borrow());
    ui.invoke_focus_second();
    key(&ui, Key::LeftArrow);
    ui.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Shift.into(),
    });
    key(&ui, Key::Tab);
    ui.window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Shift.into(),
    });
    key(&ui, "q");
    key(&ui, Key::Tab);
    key(&ui, "z");
    assert_eq!(
        second.borrow().editor.latex().unwrap(),
        r"\log^{2q}\left(zx\right)"
    );
    assert_eq!(first.borrow().editor.latex().unwrap(), "x^{2}");

    let mut check = Editor::new();
    check
        .import_latex(&second.borrow().editor.latex().unwrap())
        .unwrap();
    check.validate().unwrap();
    ui.hide().unwrap();
}
