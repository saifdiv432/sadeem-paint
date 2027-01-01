//! Sadeem Tongue (`اللسان`, DESIGN.md §5 & §11).
//! A single morphing s1 surface attached seamlessly to the bottom of the 48px HeaderBar
//! with concave 16px shoulders drawn via vector path and 18px bottom corners.
//! Morphs smoothly in 360ms (ease-out-quint) using `adw::TimedAnimation`, respecting
//! `gtk-enable-animations = false`, with zero idle timers.

use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, DrawingArea, Orientation, Overlay, Stack, StackTransitionType, Widget};
use libadwaita as adw;
use libadwaita::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const SHOULDER_R: f64 = 16.0;
const BOTTOM_R: f64 = 18.0;
const TONGUE_H: i32 = 48;

#[derive(Clone)]
pub struct Tongue {
    pub root: Overlay,
    bg_da: DrawingArea,
    pub mode_stack: Stack,
    pub tools_stack: Stack,
    pub ai_box: GtkBox,
    pub done_box: GtkBox,
    anim_width: Rc<Cell<f64>>,
    active_anim: Rc<RefCell<Option<adw::TimedAnimation>>>,
}

impl Tongue {
    pub fn new() -> Self {
        let root = Overlay::new();
        root.set_halign(Align::Center);
        root.set_valign(Align::Start);
        root.add_css_class("sadeem-tongue-shell");

        let bg_da = DrawingArea::new();
        bg_da.add_css_class("sadeem-tongue-bg");
        bg_da.set_hexpand(true);
        bg_da.set_vexpand(true);
        bg_da.set_content_height(TONGUE_H);

        bg_da.set_draw_func(|da, cr, w, h| {
            let wf = w as f64;
            let hf = h as f64;
            if wf <= SHOULDER_R * 2.0 + 4.0 || hf <= 4.0 {
                return;
            }
            let r_top = SHOULDER_R.min((wf - 4.0) * 0.25).min(hf * 0.45);
            let r_bot = BOTTOM_R.min((wf - r_top * 2.0) * 0.45).min(hf - r_top);

            // Continuous closed path: top flat join -> right concave shoulder -> bottom-right -> bottom-left -> left concave shoulder
            cr.new_path();
            cr.move_to(0.0, 0.0);
            cr.line_to(wf, 0.0);
            // Right concave shoulder: center at (wf, r_top), arc from -PI/2 counter-clockwise to PI
            cr.arc_negative(wf, r_top, r_top, -std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
            // Right side down to bottom-right corner
            cr.line_to(wf - r_top, hf - r_bot);
            // Bottom-right convex corner
            cr.arc(
                wf - r_top - r_bot,
                hf - r_bot,
                r_bot,
                0.0,
                std::f64::consts::FRAC_PI_2,
            );
            // Bottom edge
            cr.line_to(r_top + r_bot, hf);
            // Bottom-left convex corner
            cr.arc(
                r_top + r_bot,
                hf - r_bot,
                r_bot,
                std::f64::consts::FRAC_PI_2,
                std::f64::consts::PI,
            );
            // Left side up to left concave shoulder
            cr.line_to(r_top, r_top);
            // Left concave shoulder: center at (0, r_top), arc from 0 counter-clockwise to -PI/2
            cr.arc_negative(0.0, r_top, r_top, 0.0, -std::f64::consts::FRAC_PI_2);
            cr.close_path();

            // Fill purely from CSS color (`var(--sadeem-s1)`)
            let fill_col = da.color();
            cr.set_source_rgba(
                fill_col.red() as f64,
                fill_col.green() as f64,
                fill_col.blue() as f64,
                fill_col.alpha() as f64,
            );
            let _ = cr.fill();
        });

        root.set_child(Some(&bg_da));

        let mode_stack = Stack::new();
        mode_stack.set_hhomogeneous(false);
        mode_stack.set_vhomogeneous(true);
        mode_stack.set_transition_type(StackTransitionType::Crossfade);
        mode_stack.set_transition_duration(180);
        mode_stack.set_valign(Align::Center);
        mode_stack.set_halign(Align::Center);
        mode_stack.set_margin_start(SHOULDER_R as i32 + 12);
        mode_stack.set_margin_end(SHOULDER_R as i32 + 12);
        mode_stack.set_margin_top(2);
        mode_stack.set_margin_bottom(6);

        let tools_stack = Stack::new();
        tools_stack.set_hhomogeneous(false);
        tools_stack.set_vhomogeneous(true);
        tools_stack.set_transition_type(StackTransitionType::Crossfade);
        tools_stack.set_transition_duration(160);

        let ai_box = GtkBox::new(Orientation::Horizontal, 10);
        ai_box.set_valign(Align::Center);
        ai_box.set_halign(Align::Center);

        let done_box = GtkBox::new(Orientation::Horizontal, 10);
        done_box.set_valign(Align::Center);
        done_box.set_halign(Align::Center);

        mode_stack.add_named(&tools_stack, Some("tools"));
        mode_stack.add_named(&ai_box, Some("ai"));
        mode_stack.add_named(&done_box, Some("done"));
        mode_stack.set_visible_child_name("tools");

        root.add_overlay(&mode_stack);

        let this = Self {
            root,
            bg_da,
            mode_stack,
            tools_stack,
            ai_box,
            done_box,
            anim_width: Rc::new(Cell::new(360.0)),
            active_anim: Rc::new(RefCell::new(None)),
        };

        // Size the Tongue accurately on initial map so the first tool's shoulders fit immediately
        {
            let t_map = this.clone();
            this.root.connect_map(move |_| {
                t_map.sync_width_immediate();
            });
        }

        this
    }

    /// Snap Tongue background width immediately to match current content (used on initial map).
    pub fn sync_width_immediate(&self) {
        let (_, nat_w, _, _) = self.mode_stack.measure(Orientation::Horizontal, -1);
        let max_avail = self
            .root
            .parent()
            .and_then(|p| {
                let pw = p.width();
                if pw > 240 {
                    Some((pw as f64 - 116.0).max(200.0))
                } else {
                    None
                }
            })
            .unwrap_or(860.0);
        let target_w = ((nat_w as f64) + SHOULDER_R * 2.0 + 36.0).clamp(180.0, max_avail.min(860.0));
        self.anim_width.set(target_w);
        self.bg_da.set_content_width(target_w.round() as i32);
        self.bg_da.queue_draw();
    }

    pub fn add_tool_page(&self, name: &str, widget: &impl IsA<Widget>) {
        self.tools_stack.add_named(widget, Some(name));
    }

    pub fn show_tool_page(&self, name: &str) {
        if self.mode_stack.visible_child_name().as_deref() != Some("tools") {
            self.mode_stack.set_visible_child_name("tools");
        }
        if self.tools_stack.visible_child_name().as_deref() != Some(name) {
            self.tools_stack.set_visible_child_name(name);
            self.animate_morph();
        }
    }

    pub fn show_mode(&self, mode: &str) {
        if self.mode_stack.visible_child_name().as_deref() != Some(mode) {
            self.mode_stack.set_visible_child_name(mode);
            self.animate_morph();
        }
    }

    /// Animate Tongue width smoothly over 360ms with ease-out-quint (respecting reduced motion).
    pub fn animate_morph(&self) {
        let animations_enabled = gtk4::Settings::default()
            .map(|s| s.is_gtk_enable_animations())
            .unwrap_or(true);
        self.mode_stack
            .set_transition_duration(if animations_enabled { 180 } else { 0 });
        self.tools_stack
            .set_transition_duration(if animations_enabled { 160 } else { 0 });

        let (_, nat_w, _, _) = self.mode_stack.measure(Orientation::Horizontal, -1);
        let max_avail = self
            .root
            .parent()
            .and_then(|p| {
                let pw = p.width();
                if pw > 240 {
                    Some((pw as f64 - 116.0).max(200.0))
                } else {
                    None
                }
            })
            .unwrap_or(860.0);
        let target_w = ((nat_w as f64) + SHOULDER_R * 2.0 + 36.0).clamp(180.0, max_avail.min(860.0));

        if let Some(prev) = self.active_anim.borrow_mut().take() {
            prev.skip();
        }

        if !animations_enabled {
            self.anim_width.set(target_w);
            self.bg_da.set_content_width(target_w.round() as i32);
            self.bg_da.queue_draw();
            return;
        }

        let start_w = if self.bg_da.width() > 60 {
            self.bg_da.width() as f64
        } else {
            self.anim_width.get()
        };
        if (target_w - start_w).abs() < 2.0 {
            self.bg_da.set_content_width(target_w.round() as i32);
            self.bg_da.queue_draw();
            return;
        }

        let da_c = self.bg_da.clone();
        let aw_c = self.anim_width.clone();
        let target = adw::CallbackAnimationTarget::new(move |t| {
            // ease-out-quint: 1 - (1 - t)^5 (matches cubic-bezier(.22, 1, .36, 1))
            let inv = (1.0 - t.clamp(0.0, 1.0)).powi(5);
            let eased = 1.0 - inv;
            let cur = start_w + (target_w - start_w) * eased;
            aw_c.set(cur);
            da_c.set_content_width(cur.round() as i32);
            da_c.queue_draw();
        });
        let anim = adw::TimedAnimation::builder()
            .widget(&self.root)
            .value_from(0.0)
            .value_to(1.0)
            .duration(360)
            .easing(adw::Easing::Linear)
            .target(&target)
            .build();
        anim.play();
        *self.active_anim.borrow_mut() = Some(anim);
    }
}
