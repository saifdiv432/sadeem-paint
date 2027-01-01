//! اختبارات الاستخدام الحقيقي لمحرك محرر صور سديم.
//! ضعها في crates/paint-core/tests/real_use.rs ثم: cargo test -p sadeem-paint-core --test real_use
//! المطلوب أن تنجح كلها دون إضعاف أي تأكيد (assert). يجوز تغيير استدعاءات الدوال إن تغيّرت واجهتها.

use sadeem_paint_core::{color::Rgba, layer::*, Document};

const W: u32 = 96;

fn doc() -> Document {
    let mut d = Document::new(W, W, Rgba::new(40, 90, 120, 255), "bg");
    d.add_layer("obj", Rgba::new(0, 0, 0, 0));
    let i = d.active_layer;
    for y in 30..60 {
        for x in 30..60 {
            d.layers[i].buffer.set_pixel(x, y, Rgba::new(200, 120, 60, 255));
        }
    }
    d.history.clear();
    d
}

fn warm() -> AdjustmentLayerParams {
    AdjustmentLayerParams { warmth: 0.8, exposure: 0.5, ..Default::default() }
}

/// كل منزلق ومفتاح في الواجهة يجب أن يغيّر الصورة.
#[test]
fn every_control_changes_pixels() {
    let base = doc().composite();

    let adjustments = [
        AdjustmentLayerParams { exposure: 0.6, ..Default::default() },
        AdjustmentLayerParams { brightness: 0.2, ..Default::default() },
        AdjustmentLayerParams { contrast: 0.3, ..Default::default() },
        AdjustmentLayerParams { saturation: 0.4, ..Default::default() },
        AdjustmentLayerParams { warmth: 0.5, ..Default::default() },
        AdjustmentLayerParams { shadows: 0.5, ..Default::default() },
        AdjustmentLayerParams { highlights: -0.5, ..Default::default() },
        AdjustmentLayerParams { vignette: 0.8, ..Default::default() },
    ];
    for p in adjustments {
        let mut d = doc();
        d.add_adjustment_layer("adj", p);
        assert!(d.composite().data != base.data, "no visible effect: {p:?}");
    }

    let effects = [
        LayerEffects { drop_shadow: true, ..Default::default() },
        LayerEffects { outer_glow: true, ..Default::default() },
        LayerEffects { stroke: true, ..Default::default() },
    ];
    for fx in effects {
        let mut d = doc();
        d.update_active_effects(fx);
        assert!(d.composite().data != base.data, "no visible effect: {fx:?}");
    }

    let mut d = doc();
    let i = d.active_layer;
    d.set_layer_opacity(i, 0.5);
    assert!(d.composite().data != base.data, "opacity has no effect");

    for mode in BlendMode::ALL.iter().skip(1) {
        let mut d = doc();
        let i = d.active_layer;
        d.set_layer_blend_mode(i, *mode);
        assert!(d.composite().data != base.data, "no visible effect: {mode:?}");
    }
}

#[test]
fn project_save_and_reopen_keeps_everything() {
    let mut d = doc();
    d.update_active_effects(LayerEffects { drop_shadow: true, stroke: true, ..Default::default() });
    d.add_mask_to_active(true);
    let i = d.active_layer;
    for y in 30..45 {
        for x in 30..60 {
            d.layers[i].mask.as_mut().unwrap().set_pixel(x, y, Rgba::BLACK);
        }
    }
    d.add_adjustment_layer("adj", warm());
    let path = std::env::temp_dir().join(format!("sd_roundtrip_{}.ora", std::process::id()));
    d.save_file(&path).unwrap();
    let r = Document::open_file(&path, "bg").unwrap();
    let _ = std::fs::remove_file(&path);

    assert_eq!(d.layers.len(), r.layers.len());
    for (a, b) in d.layers.iter().zip(r.layers.iter()) {
        assert_eq!(a.kind, b.kind, "layer kind / adjustment values lost: {}", a.name);
        assert_eq!(a.effects, b.effects, "layer effects lost: {}", a.name);
        assert_eq!(
            a.mask.as_ref().map(|m| &m.data),
            b.mask.as_ref().map(|m| &m.data),
            "mask lost: {}",
            a.name
        );
        assert_eq!(a.mask_enabled, b.mask_enabled, "mask state lost: {}", a.name);
        assert_eq!(a.locked, b.locked, "lock lost: {}", a.name);
        assert_eq!(a.is_original, b.is_original, "original-photo protection lost: {}", a.name);
    }
    assert!(d.composite().data == r.composite().data, "reopened image looks different");
}

#[test]
fn undo_then_redo_keeps_adjustment_values() {
    let mut d = doc();
    d.add_adjustment_layer("adj", AdjustmentLayerParams::default()); // ما تفعله الواجهة عند الإضافة
    d.update_active_adjustment(warm()); // ما يفعله كل تحريك للمنزلق
    let edited = d.composite();
    d.undo();
    d.redo();
    assert!(d.composite().data == edited.data, "redo lost the adjustment values");
}

#[test]
fn undo_of_adjustment_edit_does_not_delete_the_layer() {
    let mut d = doc();
    d.add_adjustment_layer("adj", warm());
    let before = d.composite();
    let count = d.layers.len();
    d.update_active_adjustment(AdjustmentLayerParams { brightness: -0.5, ..Default::default() });
    d.undo();
    assert_eq!(d.layers.len(), count, "undo removed the whole adjustment layer");
    assert!(d.composite().data == before.data, "undo did not restore the previous values");
}

#[test]
fn one_slider_drag_is_one_undo_step() {
    let mut d = doc();
    let i = d.active_layer;
    for v in (50..100).rev() {
        d.set_layer_opacity(i, v as f32 / 100.0); // سحبة واحدة من 100% إلى 50%
    }
    d.undo();
    assert!((d.layers[i].opacity - 1.0).abs() < 0.001, "one undo left opacity at {}", d.layers[i].opacity);
}

#[test]
fn slider_dragging_does_not_erase_older_history() {
    let mut d = doc();
    let i = d.active_layer;
    d.rename_layer(i, "important edit");
    for v in (30..100).rev() {
        d.set_layer_opacity(i, v as f32 / 100.0);
    }
    for v in 31..=100 {
        d.set_layer_opacity(i, v as f32 / 100.0);
    }
    while d.undo() {}
    assert_ne!(d.layers[i].name, "important edit", "older history was pushed out by slider ticks");
}
