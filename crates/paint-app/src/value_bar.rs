//! Reusable Sadeem Value Bar (`شريط القيمة`, DESIGN.md §10).
//! - Height 28-30px, radius 10px, s2 track, accent-soft fill (from right in RTL, left in LTR,
//!   or from center for bipolar ranges `min < 0 < max`).
//! - Drag from anywhere; double-click resets to default; click numeric value to type directly.
//! - Arrow keys step 1x, Shift+Arrow 10x; scroll wheel ONLY when focused.
//! - Exposes AccessibleRole::Slider + min/max/now properties.
//! - Calls `on_drag_start` / `on_drag_end` so each drag coalesces into 1 Undo step.

use gtk4::accessible::Property as AccProp;
use gtk4::gdk;
use gtk4::prelude::*;
use gtk4::{
    AccessibleRole, Align, Box as GtkBox, DrawingArea, Entry,
    EventControllerKey, EventControllerScroll, EventControllerScrollFlags, GestureClick,
    GestureDrag, Label, Orientation, Overlay, PropagationPhase, Stack, TextDirection,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone)]
pub struct ValueBar {
    pub root: Overlay,
    fill_da: DrawingArea,
    val_lbl: Label,
    val_entry: Entry,
    val_stack: Stack,
    value: Rc<Cell<f64>>,
    min: f64,
    max: f64,
    step: f64,
    default_val: f64,
    decimals: usize,
    suffix: Rc<String>,
    on_change: Rc<RefCell<Option<Box<dyn Fn(f64)>>>>,
    on_drag_start: Rc<RefCell<Option<Box<dyn Fn()>>>>,
    on_drag_end: Rc<RefCell<Option<Box<dyn Fn()>>>>,
}

impl ValueBar {
    pub fn new(
        label: &str,
        min: f64,
        max: f64,
        step: f64,
        default_val: f64,
        decimals: usize,
        suffix: &str,
    ) -> Self {
        let value = Rc::new(Cell::new(default_val.clamp(min, max)));
        let suffix_rc = Rc::new(suffix.to_string());
        let on_change: Rc<RefCell<Option<Box<dyn Fn(f64)>>>> = Rc::new(RefCell::new(None));
        let on_drag_start: Rc<RefCell<Option<Box<dyn Fn()>>>> = Rc::new(RefCell::new(None));
        let on_drag_end: Rc<RefCell<Option<Box<dyn Fn()>>>> = Rc::new(RefCell::new(None));

        let root = Overlay::new();
        root.add_css_class("sadeem-value-bar");
        root.set_focusable(true);
        root.set_can_focus(true);
        root.set_vexpand(false);
        root.set_valign(Align::Center);
        root.set_size_request(96, 28);
        root.set_overflow(gtk4::Overflow::Hidden);
        root.set_accessible_role(AccessibleRole::Slider);
        root.update_property(&[
            AccProp::Label(label),
            AccProp::ValueMin(min),
            AccProp::ValueMax(max),
            AccProp::ValueNow(value.get()),
        ]);

        // Background fill DrawingArea reads its RGBA purely from CSS `.sadeem-value-bar-fill-color`
        let fill_da = DrawingArea::new();
        fill_da.add_css_class("sadeem-value-bar-fill-color");
        fill_da.set_hexpand(true);
        fill_da.set_vexpand(false);
        fill_da.set_content_height(28);
        {
            let val_c = value.clone();
            fill_da.set_draw_func(move |da, cr, w, h| {
                let wf = w as f64;
                let hf = h as f64;
                if wf <= 1.0 || hf <= 1.0 || (max - min).abs() < 1e-9 {
                    return;
                }
                let rgba = da.color();
                cr.set_source_rgba(
                    rgba.red() as f64,
                    rgba.green() as f64,
                    rgba.blue() as f64,
                    rgba.alpha() as f64,
                );
                let v = val_c.get().clamp(min, max);
                let is_rtl = da.direction() == TextDirection::Rtl;
                let (x, rw) = if min < 0.0 && max > 0.0 {
                    // Bipolar: fill from visual center
                    let span = max - min;
                    let center_x = wf * 0.5;
                    let frac = (v / span).clamp(-0.5, 0.5);
                    let px = frac.abs() * wf;
                    if is_rtl {
                        if v >= 0.0 {
                            (center_x - px, px)
                        } else {
                            (center_x, px)
                        }
                    } else if v >= 0.0 {
                        (center_x, px)
                    } else {
                        (center_x - px, px)
                    }
                } else {
                    let frac = ((v - min) / (max - min)).clamp(0.0, 1.0);
                    let px = frac * wf;
                    if is_rtl {
                        (wf - px, px)
                    } else {
                        (0.0, px)
                    }
                };
                if rw > 0.5 {
                    cr.rectangle(x, 0.0, rw, hf);
                    let _ = cr.fill();
                }
            });
        }
        root.set_child(Some(&fill_da));

        // Foreground labels row
        let row = GtkBox::new(Orientation::Horizontal, 6);
        row.set_margin_start(10);
        row.set_margin_end(10);
        row.set_valign(Align::Center);
        row.set_hexpand(true);

        let name_lbl = Label::new(Some(label));
        name_lbl.add_css_class("sadeem-value-bar-name");
        name_lbl.set_xalign(0.0);
        name_lbl.set_hexpand(true);
        name_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);

        let val_stack = Stack::new();
        val_stack.set_valign(Align::Center);

        let val_lbl = Label::new(Some(&format_val(value.get(), min, decimals, &suffix_rc)));
        val_lbl.add_css_class("sadeem-value-bar-num");
        val_lbl.set_direction(TextDirection::Ltr);

        let val_entry = Entry::new();
        val_entry.add_css_class("sadeem-zoom-entry");
        val_entry.set_width_chars(5);
        val_entry.set_max_width_chars(7);
        val_entry.set_direction(TextDirection::Ltr);
        gtk4::prelude::EditableExt::set_alignment(&val_entry, 0.5);

        val_stack.add_named(&val_lbl, Some("lbl"));
        val_stack.add_named(&val_entry, Some("edit"));
        val_stack.set_visible_child_name("lbl");

        row.append(&name_lbl);
        row.append(&val_stack);
        root.add_overlay(&row);

        let bar = Self {
            root: root.clone(),
            fill_da: fill_da.clone(),
            val_lbl: val_lbl.clone(),
            val_entry: val_entry.clone(),
            val_stack: val_stack.clone(),
            value: value.clone(),
            min,
            max,
            step: step.max(1e-6),
            default_val: default_val.clamp(min, max),
            decimals,
            suffix: suffix_rc.clone(),
            on_change: on_change.clone(),
            on_drag_start: on_drag_start.clone(),
            on_drag_end: on_drag_end.clone(),
        };

        // Helper closure to set + emit
        let apply_val = {
            let b = bar.clone();
            Rc::new(move |raw: f64, emit: bool| {
                let snapped = ((raw / b.step).round() * b.step).clamp(b.min, b.max);
                let clean = if snapped.abs() < 1e-6 { 0.0 } else { snapped };
                if (clean - b.value.get()).abs() < 1e-6 && emit {
                    return;
                }
                b.value.set(clean);
                b.val_lbl
                    .set_text(&format_val(clean, b.min, b.decimals, &b.suffix));
                b.root.update_property(&[AccProp::ValueNow(clean)]);
                b.fill_da.queue_draw();
                if emit {
                    if let Some(ref f) = *b.on_change.borrow() {
                        f(clean);
                    }
                }
            })
        };

        // Click on numeric value opens inline edit; double-click anywhere resets to default
        {
            let click_num = GestureClick::new();
            let b = bar.clone();
            click_num.connect_released(move |_, n_press, _, _| {
                if n_press == 1 {
                    let v = b.value.get();
                    if b.decimals == 0 {
                        b.val_entry.set_text(&format!("{}", v.round() as i64));
                    } else {
                        b.val_entry.set_text(&format!("{:.*}", b.decimals, v));
                    }
                    b.val_stack.set_visible_child_name("edit");
                    b.val_entry.grab_focus();
                    b.val_entry.select_region(0, -1);
                }
            });
            val_lbl.add_controller(click_num);
        }

        // Inline entry commit / cancel
        {
            let b = bar.clone();
            let apply_c = apply_val.clone();
            val_entry.connect_activate(move |e| {
                let txt = e.text();
                let cleaned = txt.trim().trim_end_matches('%').trim_end_matches("px").trim();
                if let Ok(parsed) = cleaned.parse::<f64>() {
                    if let Some(ref ds) = *b.on_drag_start.borrow() {
                        ds();
                    }
                    apply_c(parsed, true);
                    if let Some(ref de) = *b.on_drag_end.borrow() {
                        de();
                    }
                }
                b.val_stack.set_visible_child_name("lbl");
                b.root.grab_focus();
            });
        }
        {
            let ek = EventControllerKey::new();
            let st_c = val_stack.clone();
            let r_c = root.clone();
            ek.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::Escape {
                    st_c.set_visible_child_name("lbl");
                    r_c.grab_focus();
                    return gtk4::glib::Propagation::Stop;
                }
                gtk4::glib::Propagation::Proceed
            });
            val_entry.add_controller(ek);
        }

        // Drag from anywhere on the bar
        let drag_start_x = Rc::new(Cell::new(0.0f64));
        let dragging = Rc::new(Cell::new(false));
        {
            let drag = GestureDrag::new();
            let b_b = bar.clone();
            let sx_b = drag_start_x.clone();
            let dg_b = dragging.clone();
            let apply_b = apply_val.clone();
            drag.connect_drag_begin(move |_, x, _| {
                if b_b.val_stack.visible_child_name().as_deref() == Some("edit") {
                    return;
                }
                b_b.root.grab_focus();
                sx_b.set(x);
                dg_b.set(true);
                if let Some(ref f) = *b_b.on_drag_start.borrow() {
                    f();
                }
                let w = b_b.root.width().max(1) as f64;
                let frac = pos_to_frac(x, w, b_b.root.direction() == TextDirection::Rtl);
                apply_b(b_b.min + frac * (b_b.max - b_b.min), true);
            });

            let b_u = bar.clone();
            let sx_u = drag_start_x.clone();
            let dg_u = dragging.clone();
            let apply_u = apply_val.clone();
            drag.connect_drag_update(move |_, ox, _| {
                if !dg_u.get() {
                    return;
                }
                let w = b_u.root.width().max(1) as f64;
                let x = sx_u.get() + ox;
                let frac = pos_to_frac(x, w, b_u.root.direction() == TextDirection::Rtl);
                apply_u(b_u.min + frac * (b_u.max - b_u.min), true);
            });

            let b_e = bar.clone();
            let dg_e = dragging.clone();
            drag.connect_drag_end(move |_, _, _| {
                if dg_e.replace(false) {
                    if let Some(ref f) = *b_e.on_drag_end.borrow() {
                        f();
                    }
                }
            });
            root.add_controller(drag);
        }

        // Double-click resets to default
        {
            let dbl = GestureClick::new();
            let b = bar.clone();
            let apply_d = apply_val.clone();
            dbl.connect_pressed(move |_, n_press, _, _| {
                if n_press == 2 {
                    if let Some(ref ds) = *b.on_drag_start.borrow() {
                        ds();
                    }
                    apply_d(b.default_val, true);
                    if let Some(ref de) = *b.on_drag_end.borrow() {
                        de();
                    }
                }
            });
            root.add_controller(dbl);
        }

        // Keyboard arrows (1x step, Shift = 10x step)
        {
            let kc = EventControllerKey::new();
            kc.set_propagation_phase(PropagationPhase::Bubble);
            let b = bar.clone();
            let apply_k = apply_val.clone();
            kc.connect_key_pressed(move |_, key, _, mods| {
                if b.val_stack.visible_child_name().as_deref() == Some("edit") {
                    return gtk4::glib::Propagation::Proceed;
                }
                let mult = if mods.contains(gdk::ModifierType::SHIFT_MASK) {
                    10.0
                } else {
                    1.0
                };
                let is_rtl = b.root.direction() == TextDirection::Rtl;
                let delta = match key {
                    gdk::Key::Right => Some(if is_rtl { -b.step * mult } else { b.step * mult }),
                    gdk::Key::Left => Some(if is_rtl { b.step * mult } else { -b.step * mult }),
                    gdk::Key::Up => Some(b.step * mult),
                    gdk::Key::Down => Some(-b.step * mult),
                    _ => None,
                };
                if let Some(d) = delta {
                    apply_k(b.value.get() + d, true);
                    return gtk4::glib::Propagation::Stop;
                }
                gtk4::glib::Propagation::Proceed
            });
            root.add_controller(kc);
        }

        // Scroll wheel ONLY when focused (never hijacks inspector scrolling!)
        {
            let sc = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
            let b = bar.clone();
            let apply_s = apply_val.clone();
            sc.connect_scroll(move |_, _, dy| {
                if !b.root.has_focus() {
                    return gtk4::glib::Propagation::Proceed;
                }
                let dir = if dy < 0.0 { 1.0 } else { -1.0 };
                apply_s(b.value.get() + dir * b.step, true);
                gtk4::glib::Propagation::Stop
            });
            root.add_controller(sc);
        }

        bar
    }

    pub fn value(&self) -> f64 {
        self.value.get()
    }

    /// Update displayed value without firing `on_change` (for syncing UI from state).
    pub fn set_value_silent(&self, val: f64) {
        let clamped = val.clamp(self.min, self.max);
        let clean = if clamped.abs() < 1e-6 { 0.0 } else { clamped };
        if (clean - self.value.get()).abs() < 1e-6 {
            return;
        }
        self.value.set(clean);
        self.val_lbl
            .set_text(&format_val(clean, self.min, self.decimals, &self.suffix));
        self.root.update_property(&[AccProp::ValueNow(clean)]);
        self.fill_da.queue_draw();
    }

    pub fn set_width(&self, px: i32) {
        self.root.set_size_request(px, 28);
    }

    pub fn on_change<F: Fn(f64) + 'static>(&self, f: F) {
        *self.on_change.borrow_mut() = Some(Box::new(f));
    }

    pub fn on_drag_hooks<S: Fn() + 'static, E: Fn() + 'static>(&self, start: S, end: E) {
        *self.on_drag_start.borrow_mut() = Some(Box::new(start));
        *self.on_drag_end.borrow_mut() = Some(Box::new(end));
    }
}

fn pos_to_frac(x: f64, width: f64, is_rtl: bool) -> f64 {
    let raw = (x / width.max(1.0)).clamp(0.0, 1.0);
    if is_rtl {
        1.0 - raw
    } else {
        raw
    }
}

fn format_val(v: f64, min: f64, decimals: usize, suffix: &str) -> String {
    let sign = if min < 0.0 && v > 0.0001 { "+" } else { "" };
    if decimals == 0 {
        format!("{sign}{}{suffix}", v.round() as i64)
    } else {
        format!("{sign}{:.*}{suffix}", decimals, v)
    }
}
