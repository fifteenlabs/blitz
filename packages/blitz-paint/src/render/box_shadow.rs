use super::ElementCx;
use super::background::get_cyclic;
use crate::color::{Color, ToColorColor as _};
use anyrender::{BoxShadowKind, NonUniformRoundedRect, PaintScene};
use blitz_dom::CopyStyleGetters;
use kurbo::Vec2;
use style::properties::generated::longhands::background_clip::single_value::computed_value::T as StyloBackgroundClip;
use style::values::computed::BoxShadow;

impl ElementCx<'_, '_> {
    pub(super) fn draw_outset_box_shadow(&self, scene: &mut impl PaintScene) {
        let box_shadow = &self.style.get_effects().box_shadow.0;
        if !box_shadow.iter().any(|s| !s.inset) {
            return;
        }

        let current_color = self.style.clone_color();
        let opacity = self.style.get_effects().opacity;
        let bg_styles = self.style.get_background();
        let bg_color = bg_styles
            .background_color
            .resolve_to_absolute(&current_color)
            .as_srgb_color();
        // The background color is clipped by the clip of the last background layer
        let layer_count = bg_styles.background_image.0.len();
        let bg_clip = *get_cyclic(&bg_styles.background_clip.0, layer_count - 1);
        let bg_covers_border_box = bg_clip == StyloBackgroundClip::BorderBox;
        // Only paint the shadow outside of the border box if it could otherwise be seen
        // through the element
        let bg_is_opaque = bg_color.components[3] >= 1.0;
        let clip_to_box = opacity < 1.0
            || !bg_is_opaque
            || !bg_covers_border_box
            || self.context.canvas_background_node_id == Some(self.node.id);

        let border_box = self.frame.border_box_shape();
        for shadow in box_shadow.iter().filter(|s| !s.inset).rev() {
            self.draw_box_shadow(
                scene,
                shadow,
                &border_box,
                if clip_to_box {
                    BoxShadowKind::Outset
                } else {
                    BoxShadowKind::OutsetUnclipped
                },
            );
        }
    }

    pub(super) fn draw_inset_box_shadow(&self, scene: &mut impl PaintScene) {
        let box_shadow = &self.style.get_effects().box_shadow.0;
        if !box_shadow.iter().any(|s| s.inset) {
            return;
        }

        let padding_box = self.frame.padding_box_shape();
        for shadow in box_shadow.iter().filter(|s| s.inset).rev() {
            self.draw_box_shadow(scene, shadow, &padding_box, BoxShadowKind::Inset);
        }
    }

    fn draw_box_shadow(
        &self,
        scene: &mut impl PaintScene,
        shadow: &BoxShadow,
        box_shape: &NonUniformRoundedRect,
        kind: BoxShadowKind,
    ) {
        let shadow_color = shadow
            .base
            .color
            .resolve_to_absolute(&self.style.clone_color())
            .as_srgb_color();
        if shadow_color.components[3] == 0.0 {
            return;
        }
        let shadow_color: Color = shadow_color;

        let offset = shadow_offset(shadow, self.scale);
        let spread = shadow.spread.px() as f64 * self.scale;
        let std_dev = std_dev(shadow.base.blur.px(), self.scale);

        scene.draw_box_shadow(
            self.transform,
            box_shape,
            offset,
            spread,
            std_dev,
            shadow_color,
            kind,
        );
    }
}

/// The standard deviation of the gaussian a `box-shadow` blur radius asks for, in the
/// device pixels the rest of the painted geometry is written in.
///
/// CSS defines the blur as a gaussian whose standard deviation is *half* the blur radius
/// (CSS Backgrounds 3 § 5.4), and `PaintScene::draw_box_shadow` takes a standard
/// deviation in the coordinate space of the `rect` it is handed — a backend applies the
/// one `transform` to the rect, the corner radius and the deviation alike. Every other
/// length that reaches `draw_box_shadow` from here has already been multiplied by
/// `self.scale`, so this one has to be too.
pub(super) fn std_dev(blur: f32, scale: f64) -> f64 {
    blur as f64 * 0.5 * scale
}

/// How far past the border box an outset shadow's blurred edge can still ink, before its
/// offset, in device pixels: its spread plus five standard deviations, beyond which a
/// gaussian is indistinguishable from zero. The painter's cull sizes its ink margin by this.
pub(super) fn shadow_reach(shadow: &BoxShadow, scale: f64) -> f64 {
    shadow.spread.px() as f64 * scale + std_dev(shadow.base.blur.px(), scale) * 5.0
}

/// A shadow's `<offset-x> <offset-y>`, in those same device pixels.
pub(super) fn shadow_offset(shadow: &BoxShadow, scale: f64) -> Vec2 {
    Vec2::new(
        shadow.base.horizontal.px() as f64 * scale,
        shadow.base.vertical.px() as f64 * scale,
    )
}
