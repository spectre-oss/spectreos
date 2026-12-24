use super::{ActiveBuffer, MeshVertex, QuadInstance, Renderer, Vertex};
use crate::{Color, Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PlanarTransform {
    // Homogeneous rows are [a,c,e], [b,d,f], [g,h,i].
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    f: f32,
    g: f32,
    h: f32,
    i: f32,
}

impl PlanarTransform {
    pub(super) const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
        g: 0.0,
        h: 0.0,
        i: 1.0,
    };

    #[inline]
    pub(super) fn is_identity(self) -> bool {
        self == Self::IDENTITY
    }

    #[inline]
    pub(super) fn is_axis_aligned(self) -> bool {
        self.b == 0.0 && self.c == 0.0 && self.g == 0.0 && self.h == 0.0 && self.i == 1.0
    }

    #[inline]
    pub(super) fn is_positive_axis_aligned(self) -> bool {
        self.is_axis_aligned() && self.a > 0.0 && self.d > 0.0
    }

    pub(super) fn from_parts(
        origin: [f32; 2],
        translate: [f32; 2],
        scale: [f32; 2],
        rotation_rad: f32,
    ) -> Self {
        let (sin, cos) = rotation_rad.sin_cos();
        let a = scale[0] * cos;
        let b = scale[0] * sin;
        let c = -scale[1] * sin;
        let d = scale[1] * cos;
        let e = origin[0] + translate[0] - (a * origin[0] + c * origin[1]);
        let f = origin[1] + translate[1] - (b * origin[0] + d * origin[1]);
        Self {
            a,
            b,
            c,
            d,
            e,
            f,
            g: 0.0,
            h: 0.0,
            i: 1.0,
        }
    }

    pub(super) fn scale_y(origin: f32, scale: f32) -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: scale,
            e: 0.0,
            f: origin * (1.0 - scale),
            g: 0.0,
            h: 0.0,
            i: 1.0,
        }
    }

    pub(super) fn from_matrix([[a, c, e], [b, d, f], [g, h, i]]: [[f32; 3]; 3]) -> Self {
        Self {
            a,
            b,
            c,
            d,
            e,
            f,
            g,
            h,
            i,
        }
    }

    pub(super) fn then(self, local: Self) -> Self {
        Self {
            a: self.a * local.a + self.c * local.b + self.e * local.g,
            b: self.b * local.a + self.d * local.b + self.f * local.g,
            c: self.a * local.c + self.c * local.d + self.e * local.h,
            d: self.b * local.c + self.d * local.d + self.f * local.h,
            e: self.a * local.e + self.c * local.f + self.e * local.i,
            f: self.b * local.e + self.d * local.f + self.f * local.i,
            g: self.g * local.a + self.h * local.b + self.i * local.g,
            h: self.g * local.c + self.h * local.d + self.i * local.h,
            i: self.g * local.e + self.h * local.f + self.i * local.i,
        }
    }

    #[cfg(test)]
    pub(super) fn apply(self, p: [f32; 2]) -> [f32; 2] {
        let (position, w) = self.homogeneous(p);
        [position[0] / w, position[1] / w]
    }

    #[inline]
    pub(super) fn homogeneous(self, p: [f32; 2]) -> ([f32; 2], f32) {
        let w = self.g * p[0] + self.h * p[1] + self.i;
        (
            [
                self.a * p[0] + self.c * p[1] + self.e,
                self.b * p[0] + self.d * p[1] + self.f,
            ],
            w,
        )
    }

    /// Carry a parent-space rectangle into child coordinates when the local
    /// transform preserves axis alignment. Other transforms need polygon clips.
    pub(super) fn inverse_axis_aligned_rect(self, rect: Rect) -> Option<Rect> {
        if self.g != 0.0 || self.h != 0.0 || self.i != 1.0 {
            return None;
        }
        // Quarter turns still map rectangles to rectangles. sin_cos(π/2)
        // has a tiny nonzero cosine in f32, so allow its rounding error.
        let tolerance = f32::EPSILON
            * 4.0
            * self
                .a
                .abs()
                .max(self.b.abs())
                .max(self.c.abs())
                .max(self.d.abs())
                .max(1.0);
        if self.a.abs() <= tolerance
            && self.d.abs() <= tolerance
            && self.b.abs() > tolerance
            && self.c.abs() > tolerance
        {
            let x0 = (rect.y - self.f) / self.b;
            let x1 = (rect.y + rect.height - self.f) / self.b;
            let y0 = (rect.x - self.e) / self.c;
            let y1 = (rect.x + rect.width - self.e) / self.c;
            if ![x0, x1, y0, y1].iter().all(|v| v.is_finite()) {
                return None;
            }
            return Some(Rect {
                x: x0.min(x1),
                y: y0.min(y1),
                width: (x1 - x0).abs(),
                height: (y1 - y0).abs(),
            });
        }
        if self.b != 0.0 || self.c != 0.0 {
            return None;
        }
        if self.a == 0.0 || self.d == 0.0 {
            return Some(Rect::default());
        }
        let x0 = (rect.x - self.e) / self.a;
        let x1 = (rect.x + rect.width - self.e) / self.a;
        let y0 = (rect.y - self.f) / self.d;
        let y1 = (rect.y + rect.height - self.f) / self.d;
        if ![x0, x1, y0, y1].iter().all(|v| v.is_finite()) {
            return None;
        }
        Some(Rect {
            x: x0.min(x1),
            y: y0.min(y1),
            width: (x1 - x0).abs(),
            height: (y1 - y0).abs(),
        })
    }

    /// Screen-space half planes for the visible part of a projected rectangle.
    /// The positive side of every plane is inside the clip, including when
    /// the rectangle crosses the projective horizon.
    pub(super) fn rect_clip_planes(self, rect: Rect) -> Option<[[f32; 3]; 4]> {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return None;
        }
        let matrix = crate::projective::ProjectiveTransform::new([
            [self.a as f64, self.c as f64, self.e as f64],
            [self.b as f64, self.d as f64, self.f as f64],
            [self.g as f64, self.h as f64, self.i as f64],
        ])?
        .inverse()?
        .coefficients();
        let edge = |a: usize, k: f64, sign: f64| -> [f32; 3] {
            std::array::from_fn(|i| ((matrix[a][i] - k * matrix[2][i]) * sign) as f32)
        };
        let planes = [
            edge(0, rect.x as f64, 1.0),
            edge(0, (rect.x + rect.width) as f64, -1.0),
            edge(1, rect.y as f64, 1.0),
            edge(1, (rect.y + rect.height) as f64, -1.0),
        ];
        planes.iter().flatten().all(|v| v.is_finite()).then_some(planes)
    }

    #[inline]
    pub(super) fn transform_rect_aabb(self, rect: Rect, unbounded: Rect) -> Rect {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return Rect::default();
        }
        if self.is_identity() {
            return rect;
        }
        if self.is_positive_axis_aligned() {
            let x = self.a * rect.x + self.e;
            let y = self.d * rect.y + self.f;
            let width = self.a * rect.width;
            let height = self.d * rect.height;
            if x.is_finite() && y.is_finite() && width.is_finite() && height.is_finite() {
                return Rect {
                    x,
                    y,
                    width: width.max(0.0),
                    height: height.max(0.0),
                };
            }
            return unbounded;
        }
        let corners = [
            [rect.x, rect.y],
            [rect.x + rect.width, rect.y],
            [rect.x + rect.width, rect.y + rect.height],
            [rect.x, rect.y + rect.height],
        ]
        .map(|point| self.homogeneous(point));
        if corners.iter().all(|(_, w)| *w <= 0.0) {
            return Rect::default();
        }
        // A rectangle crossing w=0 can project beyond any finite box. The GPU
        // clips it in homogeneous space; do not discard it during CPU culling.
        if corners
            .iter()
            .any(|(point, w)| *w <= 0.0 || !w.is_finite() || !point.iter().all(|x| x.is_finite()))
        {
            return unbounded;
        }
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for ([x, y], w) in corners {
            let (x, y) = (x / w, y / w);
            if !x.is_finite() || !y.is_finite() {
                return unbounded;
            }
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        if !(max_x - min_x).is_finite() || !(max_y - min_y).is_finite() {
            return unbounded;
        }
        Rect {
            x: min_x,
            y: min_y,
            width: (max_x - min_x).max(0.0),
            height: (max_y - min_y).max(0.0),
        }
    }
}

#[cfg(test)]
mod projective_tests {
    use super::PlanarTransform;
    use crate::Rect;

    #[test]
    fn axis_aligned_child_inverse_maps_parent_clip() {
        let clip = Rect {
            x: 10.0,
            y: 20.0,
            width: 40.0,
            height: 30.0,
        };
        let transform = PlanarTransform::from_parts([0.0; 2], [5.0, 10.0], [-2.0, 0.5], 0.0);
        assert_eq!(
            transform.inverse_axis_aligned_rect(clip),
            Some(Rect {
                x: -22.5,
                y: 20.0,
                width: 20.0,
                height: 60.0
            })
        );
        let rotate = PlanarTransform::from_parts([0.0; 2], [0.0; 2], [1.0; 2], 0.2);
        assert_eq!(rotate.inverse_axis_aligned_rect(clip), None);
        let quarter =
            PlanarTransform::from_parts([0.0; 2], [0.0; 2], [1.0; 2], std::f32::consts::FRAC_PI_2);
        let mapped = quarter.inverse_axis_aligned_rect(clip).unwrap();
        assert!((mapped.x - 20.0).abs() < 0.0001 && (mapped.y + 50.0).abs() < 0.0001);
        assert!((mapped.width - 30.0).abs() < 0.0001 && (mapped.height - 40.0).abs() < 0.0001);
    }

    #[test]
    fn projected_clip_planes_contain_quad_for_both_windings() {
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        };
        for reflection in [1.0, -1.0] {
            let t = PlanarTransform::from_matrix([
                [reflection, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.005, 0.0, 1.0],
            ]);
            let planes = t.rect_clip_planes(rect).unwrap();
            let point = t.apply([50.0, 50.0]);
            assert!(
                planes
                    .iter()
                    .all(|p| p[0] * point[0] + p[1] * point[1] + p[2] >= 0.0)
            );
            let outside = t.apply([50.0, 120.0]);
            assert!(
                planes
                    .iter()
                    .any(|p| p[0] * outside[0] + p[1] * outside[1] + p[2] < 0.0)
            );
        }
        let horizon =
            PlanarTransform::from_matrix([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-0.02, 0.0, 1.0]]);
        let planes = horizon.rect_clip_planes(rect).unwrap();
        let inside = horizon.apply([25.0, 50.0]);
        let outside = horizon.apply([25.0, 120.0]);
        assert!(
            planes
                .iter()
                .all(|p| p[0] * inside[0] + p[1] * inside[1] + p[2] >= 0.0)
        );
        assert!(
            planes
                .iter()
                .any(|p| p[0] * outside[0] + p[1] * outside[1] + p[2] < 0.0)
        );
    }

    #[test]
    fn perspective_coordinates_and_w_survive_composition() {
        let perspective = PlanarTransform {
            g: 0.01,
            ..PlanarTransform::IDENTITY
        };
        let parent = PlanarTransform::from_parts([0.0, 0.0], [5.0, -3.0], [1.0, 1.0], 0.0);
        let combined = parent.then(perspective);
        let (point, w) = combined.homogeneous([100.0, 20.0]);
        assert!((point[0] / w - 55.0).abs() < 0.0001 && (point[1] / w - 7.0).abs() < 0.0001);
        assert!((w - 2.0).abs() < 0.0001);
        let (horizon, w) = perspective.homogeneous([-100.0, 20.0]);
        assert_eq!(w, 0.0);
        assert_eq!(horizon, [-100.0, 20.0]);
    }

    #[test]
    fn perspective_bounds_conservatively_handle_the_camera_plane() {
        let transform = PlanarTransform {
            g: 0.01,
            ..PlanarTransform::IDENTITY
        };
        let screen = Rect {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 300.0,
        };
        let crossing = Rect {
            x: -110.0,
            y: 0.0,
            width: 20.0,
            height: 10.0,
        };
        assert_eq!(transform.transform_rect_aabb(crossing, screen), screen);
        let behind = Rect {
            x: -150.0,
            y: 0.0,
            width: 20.0,
            height: 10.0,
        };
        assert_eq!(transform.transform_rect_aabb(behind, screen), Rect::default());
        let visible = Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 20.0,
        };
        let mapped = transform.transform_rect_aabb(visible, screen);
        assert!((mapped.width - 50.0).abs() < 0.0001 && (mapped.height - 20.0).abs() < 0.0001);
    }
}

#[inline]
fn rect_contains_rect(outer: Rect, inner: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

impl Renderer {
    #[inline]
    pub(super) fn is_rect_visible(&self, rect: Rect) -> bool {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return false;
        }
        let clipped = match self.active_local_clip() {
            Some(clip) => rect.intersect(clip),
            None => rect,
        };
        if clipped.width <= 0.0 || clipped.height <= 0.0 {
            return false;
        }
        if !self.transform.is_identity() {
            let screen = self
                .transform
                .transform_rect_aabb(clipped, self.screen_clip)
                .intersect(self.screen_clip);
            if screen.width <= 0.0 || screen.height <= 0.0 {
                return false;
            }
        }
        true
    }

    #[inline]
    pub(super) fn glyph_quad(
        &mut self,
        rect: Rect,
        uv: [f32; 4],
        color: Color,
        baseline: f32,
        shear: f32,
    ) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let c = [color.0, color.1, color.2, color.3];
        let x0 = rect.x;
        let y0 = rect.y;
        let x1 = x0 + rect.width;
        let y1 = y0 + rect.height;

        if self.transform.is_identity() {
            if !self.active_layers.is_empty() {
                if shear == 0.0 {
                    self.note_drawn_rect(rect);
                } else {
                    let s0 = (baseline - y0) * shear;
                    let s1 = (baseline - y1) * shear;
                    let min_x = (x0 + s0).min(x0 + s1);
                    let max_x = (x1 + s0).max(x1 + s1);
                    self.note_drawn_rect(Rect {
                        x: min_x,
                        y: y0,
                        width: (max_x - min_x).max(0.0),
                        height: rect.height,
                    });
                }
            }
            let (s_top, s_bot) = if shear == 0.0 {
                (0.0, 0.0)
            } else {
                ((baseline - y0) * shear, (baseline - y1) * shear)
            };
            if self.active_buffer == ActiveBuffer::Instanced {
                self.instances.push(QuadInstance {
                    pos_rect: [x0, y0, x1, y1],
                    shape_rect: [s_top, s_bot, 0.0, 0.0],
                    uv,
                    color: c,
                    radius: 0.0,
                    mode: 1.0,
                    _pad: 0.0,
                });
                return;
            }
            let hx = rect.width * 0.5;
            let hy = rect.height * 0.5;
            self.vertices.extend_from_slice(&[
                Vertex {
                    position: [x0 + s_top, y0],
                    local: [-hx, -hy],
                    uv: [uv[0], uv[1]],
                    color: c,
                    half_size: [hx, hy],
                    radius: 0.0,
                    mode: 1.0,
                    homogeneous_w: 1.0,
                },
                Vertex {
                    position: [x1 + s_top, y0],
                    local: [hx, -hy],
                    uv: [uv[2], uv[1]],
                    color: c,
                    half_size: [hx, hy],
                    radius: 0.0,
                    mode: 1.0,
                    homogeneous_w: 1.0,
                },
                Vertex {
                    position: [x1 + s_bot, y1],
                    local: [hx, hy],
                    uv: [uv[2], uv[3]],
                    color: c,
                    half_size: [hx, hy],
                    radius: 0.0,
                    mode: 1.0,
                    homogeneous_w: 1.0,
                },
                Vertex {
                    position: [x0 + s_bot, y1],
                    local: [-hx, hy],
                    uv: [uv[0], uv[3]],
                    color: c,
                    half_size: [hx, hy],
                    radius: 0.0,
                    mode: 1.0,
                    homogeneous_w: 1.0,
                },
            ]);
            return;
        }

        let hx = rect.width * 0.5;
        let hy = rect.height * 0.5;
        let s_top = (baseline - y0) * shear;
        let s_bot = (baseline - y1) * shear;
        let (p0, w0) = self.transform.homogeneous([x0 + s_top, y0]);
        let (p1, w1) = self.transform.homogeneous([x1 + s_top, y0]);
        let (p2, w2) = self.transform.homogeneous([x1 + s_bot, y1]);
        let (p3, w3) = self.transform.homogeneous([x0 + s_bot, y1]);

        self.vertices.extend_from_slice(&[
            Vertex {
                position: p0,
                local: [-hx, -hy],
                uv: [uv[0], uv[1]],
                color: c,
                half_size: [hx, hy],
                radius: 0.0,
                mode: 1.0,
                homogeneous_w: w0,
            },
            Vertex {
                position: p1,
                local: [hx, -hy],
                uv: [uv[2], uv[1]],
                color: c,
                half_size: [hx, hy],
                radius: 0.0,
                mode: 1.0,
                homogeneous_w: w1,
            },
            Vertex {
                position: p2,
                local: [hx, hy],
                uv: [uv[2], uv[3]],
                color: c,
                half_size: [hx, hy],
                radius: 0.0,
                mode: 1.0,
                homogeneous_w: w2,
            },
            Vertex {
                position: p3,
                local: [-hx, hy],
                uv: [uv[0], uv[3]],
                color: c,
                half_size: [hx, hy],
                radius: 0.0,
                mode: 1.0,
                homogeneous_w: w3,
            },
        ]);

        if !self.active_layers.is_empty() {
            let mut min_x = f32::INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            let mut finite = true;
            for (pos, w) in [(p0, w0), (p1, w1), (p2, w2), (p3, w3)] {
                if w > 0.0 && w.is_finite() {
                    let sx = pos[0] / w;
                    let sy = pos[1] / w;
                    min_x = min_x.min(sx);
                    min_y = min_y.min(sy);
                    max_x = max_x.max(sx);
                    max_y = max_y.max(sy);
                } else {
                    finite = false;
                }
            }
            if finite && min_x.is_finite() && max_x.is_finite() {
                self.note_drawn_rect(Rect {
                    x: min_x,
                    y: min_y,
                    width: (max_x - min_x).max(0.0),
                    height: (max_y - min_y).max(0.0),
                });
            } else {
                self.note_drawn_rect(self.screen_clip);
            }
        }
    }

    #[inline]
    pub(super) fn quad(&mut self, rect: Rect, uv: [f32; 4], color: Color, radius: f32, mode: f32) {
        self.quad_sub(rect, rect, uv, color, radius, mode);
    }

    /// Emit a quad for the sub-region `sub` of `rect`, keeping `rect`'s local coordinate space,
    /// `half_size`, and UV mapping exact (used for 9-slice interior/corner splitting).
    #[inline]
    pub(super) fn quad_sub(
        &mut self,
        rect: Rect,
        sub: Rect,
        uv: [f32; 4],
        color: Color,
        radius: f32,
        mode: f32,
    ) {
        if rect.width <= 0.0 || rect.height <= 0.0 || sub.width <= 0.0 || sub.height <= 0.0 {
            return;
        }
        let sub_clipped = rect.intersect(sub);
        if sub_clipped.width <= 0.0 || sub_clipped.height <= 0.0 {
            return;
        }
        let clipped = match self.active_local_clip() {
            Some(clip) => sub_clipped.intersect(clip),
            None => sub_clipped,
        };
        if clipped.width <= 0.0 || clipped.height <= 0.0 {
            return;
        }
        let is_id = self.transform.is_identity();
        let screen_aabb = if !is_id {
            let screen = self
                .transform
                .transform_rect_aabb(clipped, self.screen_clip)
                .intersect(self.screen_clip);
            if screen.width <= 0.0 || screen.height <= 0.0 {
                return;
            }
            screen
        } else {
            clipped
        };
        if !self.active_layers.is_empty() {
            self.note_drawn_rect(screen_aabb);
        }

        let hx = rect.width * 0.5;
        let hy = rect.height * 0.5;
        let r = radius.min(hx).min(hy).max(0.0);
        let c = [color.0, color.1, color.2, color.3];

        let (u0, u1, v0, v1) = if clipped == rect {
            (0.0, 1.0, 0.0, 1.0)
        } else {
            let inv_w = 1.0 / rect.width;
            let inv_h = 1.0 / rect.height;
            (
                (clipped.x - rect.x) * inv_w,
                (clipped.x + clipped.width - rect.x) * inv_w,
                (clipped.y - rect.y) * inv_h,
                (clipped.y + clipped.height - rect.y) * inv_h,
            )
        };
        let lx0 = (u0 * 2.0 - 1.0) * hx;
        let lx1 = (u1 * 2.0 - 1.0) * hx;
        let ly0 = (v0 * 2.0 - 1.0) * hy;
        let ly1 = (v1 * 2.0 - 1.0) * hy;
        let du = uv[2] - uv[0];
        let dv = uv[3] - uv[1];
        let tu0 = uv[0] + u0 * du;
        let tu1 = uv[0] + u1 * du;
        let tv0 = uv[1] + v0 * dv;
        let tv1 = uv[1] + v1 * dv;
        let px0 = clipped.x;
        let py0 = clipped.y;
        let px1 = clipped.x + clipped.width;
        let py1 = clipped.y + clipped.height;

        if is_id {
            if self.active_buffer == ActiveBuffer::Instanced {
                self.instances.push(QuadInstance {
                    pos_rect: [px0, py0, px1, py1],
                    shape_rect: [rect.x, rect.y, rect.x + rect.width, rect.y + rect.height],
                    uv: [tu0, tv0, tu1, tv1],
                    color: c,
                    radius: r,
                    mode,
                    _pad: 0.0,
                });
                return;
            }
            self.vertices.extend_from_slice(&[
                Vertex {
                    position: [px0, py0],
                    local: [lx0, ly0],
                    uv: [tu0, tv0],
                    color: c,
                    half_size: [hx, hy],
                    radius: r,
                    mode,
                    homogeneous_w: 1.0,
                },
                Vertex {
                    position: [px1, py0],
                    local: [lx1, ly0],
                    uv: [tu1, tv0],
                    color: c,
                    half_size: [hx, hy],
                    radius: r,
                    mode,
                    homogeneous_w: 1.0,
                },
                Vertex {
                    position: [px1, py1],
                    local: [lx1, ly1],
                    uv: [tu1, tv1],
                    color: c,
                    half_size: [hx, hy],
                    radius: r,
                    mode,
                    homogeneous_w: 1.0,
                },
                Vertex {
                    position: [px0, py1],
                    local: [lx0, ly1],
                    uv: [tu0, tv1],
                    color: c,
                    half_size: [hx, hy],
                    radius: r,
                    mode,
                    homogeneous_w: 1.0,
                },
            ]);
        } else {
            let (p0, w0) = self.transform.homogeneous([px0, py0]);
            let (p1, w1) = self.transform.homogeneous([px1, py0]);
            let (p2, w2) = self.transform.homogeneous([px1, py1]);
            let (p3, w3) = self.transform.homogeneous([px0, py1]);
            self.vertices.extend_from_slice(&[
                Vertex {
                    position: p0,
                    local: [lx0, ly0],
                    uv: [tu0, tv0],
                    color: c,
                    half_size: [hx, hy],
                    radius: r,
                    mode,
                    homogeneous_w: w0,
                },
                Vertex {
                    position: p1,
                    local: [lx1, ly0],
                    uv: [tu1, tv0],
                    color: c,
                    half_size: [hx, hy],
                    radius: r,
                    mode,
                    homogeneous_w: w1,
                },
                Vertex {
                    position: p2,
                    local: [lx1, ly1],
                    uv: [tu1, tv1],
                    color: c,
                    half_size: [hx, hy],
                    radius: r,
                    mode,
                    homogeneous_w: w2,
                },
                Vertex {
                    position: p3,
                    local: [lx0, ly1],
                    uv: [tu0, tv1],
                    color: c,
                    half_size: [hx, hy],
                    radius: r,
                    mode,
                    homogeneous_w: w3,
                },
            ]);
        }
    }

    pub(super) fn static_shape(&mut self, bounds: Rect, index: usize, color: Color, rotation: f32) {
        let Some(shape) = crate::shape_data(index) else {
            return;
        };
        let rotated_clip = crate::shape_clip_bounds(bounds, rotation);
        let screen = self
            .transform
            .transform_rect_aabb(rotated_clip, self.screen_clip)
            .intersect(self.screen_clip);
        if screen.width <= 0.0 || screen.height <= 0.0 {
            return;
        }
        let previous_screen_clip = self.screen_clip;
        let previous_local_clip = self.local_clip;
        if self.transform.is_identity() {
            self.screen_clip = self.screen_clip.intersect(rotated_clip);
        } else {
            self.local_clip = Some(
                self.local_clip
                    .map_or(rotated_clip, |c| c.intersect(rotated_clip)),
            );
        }
        let size = bounds.width.min(bounds.height);
        let x = bounds.x + (bounds.width - size) * 0.5;
        let y = bounds.y + (bounds.height - size) * 0.5;
        let (sin, cos) = rotation.sin_cos();

        // Pre-transform every vertex once into reusable scratch buffer instead of per-triangle.
        let mut transformed = std::mem::take(&mut self.path_points);
        transformed.clear();
        transformed.reserve(shape.points.len());
        let inv_scale = 1.0 / self.scale.max(0.0001);
        if rotation == 0.0 {
            for &p in shape.points {
                transformed.push([x + p[0] * size, y + p[1] * size]);
            }
        } else {
            for &p in shape.points {
                let px = p[0] - 0.5;
                let py = p[1] - 0.5;
                transformed.push([
                    x + (0.5 + px * cos - py * sin) * size,
                    y + (0.5 + px * sin + py * cos) * size,
                ]);
            }
        }

        // Fast check: when the shape's rotated box is fully inside the active clip, interior
        // triangles never need per-vertex clipping (contours still check fringe against clip).
        let clip_opt = self.active_local_clip();
        let interior_unclipped = clip_opt.is_none_or(|c| {
            transformed
                .iter()
                .all(|&p| p[0] >= c.x && p[0] <= c.x + c.width && p[1] >= c.y && p[1] <= c.y + c.height)
        });

        let tri_count = shape.triangles.len() / 3;
        if self.active_buffer == ActiveBuffer::Mesh {
            self.mesh_verts.reserve(tri_count * 3 + shape.points.len() * 6);
        } else {
            self.vertices.reserve((tri_count + shape.points.len()) * 4);
        }

        if interior_unclipped {
            for tri in shape.triangles.as_chunks::<3>().0 {
                let a = transformed[tri[0] as usize];
                let b = transformed[tri[1] as usize];
                let c = transformed[tri[2] as usize];
                self.emit_triangle([[a[0], a[1], 1.0], [b[0], b[1], 1.0], [c[0], c[1], 1.0]], color);
            }
        } else {
            for tri in shape.triangles.as_chunks::<3>().0 {
                let a = transformed[tri[0] as usize];
                let b = transformed[tri[1] as usize];
                let c = transformed[tri[2] as usize];
                self.triangle(
                    [[a[0], a[1], 1.0], [b[0], b[1], 1.0], [c[0], c[1], 1.0]],
                    color,
                );
            }
        }

        for contour in shape.contours.windows(2) {
            let start = contour[0] as usize;
            let end = contour[1] as usize;
            let orig = &shape.points[start..end];
            let pts = &transformed[start..end];
            let len = pts.len();
            if len < 2 {
                continue;
            }
            let mut area = 0.0f32;
            for i in 0..len {
                let a = orig[i];
                let b = orig[(i + 1) % len];
                area += a[0] * b[1] - a[1] * b[0];
            }
            let winding = if area >= 0.0 { inv_scale } else { -inv_scale };
            for i in 0..len {
                let a = pts[i];
                let b = pts[(i + 1) % len];
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                let len_sq = dx * dx + dy * dy;
                if len_sq > 1e-10 {
                    let inv_len = winding / len_sq.sqrt();
                    let nx = dy * inv_len;
                    let ny = -dx * inv_len;
                    self.mesh_quad(
                        [
                            [a[0], a[1], 1.0],
                            [b[0], b[1], 1.0],
                            [b[0] + nx, b[1] + ny, 0.0],
                            [a[0] + nx, a[1] + ny, 0.0],
                        ],
                        color,
                    );
                }
            }
        }
        self.path_points = transformed;
        self.screen_clip = previous_screen_clip;
        self.local_clip = previous_local_clip;
    }

    pub(super) fn loading(
        &mut self,
        bounds: Rect,
        sample: crate::loading::LoadingSample,
        color: Color,
    ) {
        let screen = self
            .transform
            .transform_rect_aabb(bounds, self.screen_clip)
            .intersect(self.screen_clip);
        if screen.width <= 0.0 || screen.height <= 0.0 {
            return;
        }
        let mut points = std::mem::take(&mut self.path_points);
        points.clear();
        crate::loading::loading_cubics(bounds, sample, |c| {
            if points.is_empty() {
                points.push([c[0], c[1]]);
            }
            for step in 1..=12 {
                let t = step as f32 / 12.0;
                let u = 1.0 - t;
                let u2 = u * u;
                let t2 = t * t;
                let b0 = u2 * u;
                let b1 = 3.0 * u2 * t;
                let b2 = 3.0 * u * t2;
                let b3 = t2 * t;
                points.push([
                    b0 * c[0] + b1 * c[2] + b2 * c[4] + b3 * c[6],
                    b0 * c[1] + b1 * c[3] + b2 * c[5] + b3 * c[7],
                ]);
            }
        });
        let center = [
            bounds.x + bounds.width * 0.5,
            bounds.y + bounds.height * 0.5,
            1.0,
        ];
        let inv_scale = 1.0 / self.scale.max(0.0001);
        let pad = inv_scale + 1.0;
        let padded = Rect {
            x: bounds.x - pad,
            y: bounds.y - pad,
            width: bounds.width + 2.0 * pad,
            height: bounds.height + 2.0 * pad,
        };
        let unclipped = self
            .active_local_clip()
            .is_none_or(|clip| rect_contains_rect(clip, padded));

        if self.active_buffer == ActiveBuffer::Mesh {
            self.mesh_verts.reserve(points.len() * 9);
        } else {
            self.vertices.reserve(points.len() * 6);
        }
        // Pair adjacent fan triangles into quads; no degenerate fill geometry on
        // the common unclipped path, and half the previous upload size.
        for i in (1..points.len()).step_by(2) {
            let a = points[i - 1];
            let b = points[i];
            let c = points[(i + 1).min(points.len() - 1)];
            let q = [
                center,
                [a[0], a[1], 1.0],
                [b[0], b[1], 1.0],
                [c[0], c[1], 1.0],
            ];
            if unclipped {
                self.emit_quad(q, color);
            } else {
                self.mesh_quad(q, color);
            }
        }
        for edge in points.windows(2) {
            let (a, b) = (edge[0], edge[1]);
            // One physical pixel of exterior coverage, with reused mesh buffers.
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let len_sq = dx * dx + dy * dy;
            if len_sq > 1e-10 {
                let inv_len = inv_scale / len_sq.sqrt();
                let nx = dy * inv_len;
                let ny = -dx * inv_len;
                let q = [
                    [a[0], a[1], 1.0],
                    [b[0], b[1], 1.0],
                    [b[0] + nx, b[1] + ny, 0.0],
                    [a[0] + nx, a[1] + ny, 0.0],
                ];
                if unclipped {
                    self.emit_quad(q, color);
                } else {
                    self.mesh_quad(q, color);
                }
            }
        }
        self.path_points = points;
    }

    #[inline]
    pub(super) fn emit_triangle(&mut self, points: [[f32; 3]; 3], color: Color) {
        if self.active_buffer != ActiveBuffer::Mesh {
            self.emit_quad([points[0], points[1], points[2], points[0]], color);
            return;
        }
        let track = !self.active_layers.is_empty();
        let a_base = color.3 as f32;
        let alpha_u8 = |cov: f32| -> u8 {
            if cov >= 1.0 {
                color.3
            } else if cov <= 0.0 {
                0
            } else {
                (a_base * cov + 0.5) as u8
            }
        };
        let [p0, p1, p2] = points;
        if self.transform.is_identity() {
            if track {
                let min_x = p0[0].min(p1[0]).min(p2[0]);
                let min_y = p0[1].min(p1[1]).min(p2[1]);
                let max_x = p0[0].max(p1[0]).max(p2[0]);
                let max_y = p0[1].max(p1[1]).max(p2[1]);
                self.note_drawn_rect(Rect {
                    x: min_x,
                    y: min_y,
                    width: (max_x - min_x).max(0.0),
                    height: (max_y - min_y).max(0.0),
                });
            }
            self.mesh_verts.extend_from_slice(&[
                MeshVertex {
                    position: [p0[0], p0[1]],
                    color: [color.0, color.1, color.2, alpha_u8(p0[2])],
                    homogeneous_w: 1.0,
                },
                MeshVertex {
                    position: [p1[0], p1[1]],
                    color: [color.0, color.1, color.2, alpha_u8(p1[2])],
                    homogeneous_w: 1.0,
                },
                MeshVertex {
                    position: [p2[0], p2[1]],
                    color: [color.0, color.1, color.2, alpha_u8(p2[2])],
                    homogeneous_w: 1.0,
                },
            ]);
            return;
        }
        let (t0, w0) = self.transform.homogeneous([p0[0], p0[1]]);
        let (t1, w1) = self.transform.homogeneous([p1[0], p1[1]]);
        let (t2, w2) = self.transform.homogeneous([p2[0], p2[1]]);
        self.mesh_verts.extend_from_slice(&[
            MeshVertex {
                position: t0,
                color: [color.0, color.1, color.2, alpha_u8(p0[2])],
                homogeneous_w: w0,
            },
            MeshVertex {
                position: t1,
                color: [color.0, color.1, color.2, alpha_u8(p1[2])],
                homogeneous_w: w1,
            },
            MeshVertex {
                position: t2,
                color: [color.0, color.1, color.2, alpha_u8(p2[2])],
                homogeneous_w: w2,
            },
        ]);
        if track {
            if w0 > 0.0 && w1 > 0.0 && w2 > 0.0 && w0.is_finite() && w1.is_finite() && w2.is_finite() {
                let x0 = t0[0] / w0;
                let y0 = t0[1] / w0;
                let x1 = t1[0] / w1;
                let y1 = t1[1] / w1;
                let x2 = t2[0] / w2;
                let y2 = t2[1] / w2;
                let min_x = x0.min(x1).min(x2);
                let min_y = y0.min(y1).min(y2);
                let max_x = x0.max(x1).max(x2);
                let max_y = y0.max(y1).max(y2);
                if min_x.is_finite() && max_x.is_finite() {
                    self.note_drawn_rect(Rect {
                        x: min_x,
                        y: min_y,
                        width: (max_x - min_x).max(0.0),
                        height: (max_y - min_y).max(0.0),
                    });
                } else {
                    self.note_drawn_rect(self.screen_clip);
                }
            } else {
                self.note_drawn_rect(self.screen_clip);
            }
        }
    }

    #[inline]
    pub(super) fn emit_quad(&mut self, points: [[f32; 3]; 4], color: Color) {
        if self.active_buffer == ActiveBuffer::Mesh {
            let [p0, p1, p2, p3] = points;
            let track = !self.active_layers.is_empty();
            let a_base = color.3 as f32;
            let alpha_u8 = |cov: f32| -> u8 {
                if cov >= 1.0 {
                    color.3
                } else if cov <= 0.0 {
                    0
                } else {
                    (a_base * cov + 0.5) as u8
                }
            };
            if self.transform.is_identity() {
                if track {
                    let min_x = p0[0].min(p1[0]).min(p2[0]).min(p3[0]);
                    let min_y = p0[1].min(p1[1]).min(p2[1]).min(p3[1]);
                    let max_x = p0[0].max(p1[0]).max(p2[0]).max(p3[0]);
                    let max_y = p0[1].max(p1[1]).max(p2[1]).max(p3[1]);
                    self.note_drawn_rect(Rect {
                        x: min_x,
                        y: min_y,
                        width: (max_x - min_x).max(0.0),
                        height: (max_y - min_y).max(0.0),
                    });
                }
                let v0 = MeshVertex {
                    position: [p0[0], p0[1]],
                    color: [color.0, color.1, color.2, alpha_u8(p0[2])],
                    homogeneous_w: 1.0,
                };
                let v1 = MeshVertex {
                    position: [p1[0], p1[1]],
                    color: [color.0, color.1, color.2, alpha_u8(p1[2])],
                    homogeneous_w: 1.0,
                };
                let v2 = MeshVertex {
                    position: [p2[0], p2[1]],
                    color: [color.0, color.1, color.2, alpha_u8(p2[2])],
                    homogeneous_w: 1.0,
                };
                let v3 = MeshVertex {
                    position: [p3[0], p3[1]],
                    color: [color.0, color.1, color.2, alpha_u8(p3[2])],
                    homogeneous_w: 1.0,
                };
                self.mesh_verts.extend_from_slice(&[v0, v1, v2, v0, v2, v3]);
                return;
            }
            self.emit_triangle([p0, p1, p2], color);
            self.emit_triangle([p0, p2, p3], color);
            return;
        }
        let track = !self.active_layers.is_empty();
        let a_base = color.3 as f32;
        let alpha_u8 = |cov: f32| -> u8 {
            if cov >= 1.0 {
                color.3
            } else if cov <= 0.0 {
                0
            } else {
                (a_base * cov + 0.5) as u8
            }
        };
        if self.transform.is_identity() {
            let [p0, p1, p2, p3] = points;
            if track {
                let min_x = p0[0].min(p1[0]).min(p2[0]).min(p3[0]);
                let min_y = p0[1].min(p1[1]).min(p2[1]).min(p3[1]);
                let max_x = p0[0].max(p1[0]).max(p2[0]).max(p3[0]);
                let max_y = p0[1].max(p1[1]).max(p2[1]).max(p3[1]);
                self.note_drawn_rect(Rect {
                    x: min_x,
                    y: min_y,
                    width: (max_x - min_x).max(0.0),
                    height: (max_y - min_y).max(0.0),
                });
            }
            self.vertices.extend_from_slice(&[
                Vertex {
                    position: [p0[0], p0[1]],
                    local: [0.0, 0.0],
                    uv: [0.0, 0.0],
                    color: [color.0, color.1, color.2, alpha_u8(p0[2])],
                    half_size: [1.0, 1.0],
                    radius: 0.0,
                    mode: -1.0,
                    homogeneous_w: 1.0,
                },
                Vertex {
                    position: [p1[0], p1[1]],
                    local: [0.0, 0.0],
                    uv: [0.0, 0.0],
                    color: [color.0, color.1, color.2, alpha_u8(p1[2])],
                    half_size: [1.0, 1.0],
                    radius: 0.0,
                    mode: -1.0,
                    homogeneous_w: 1.0,
                },
                Vertex {
                    position: [p2[0], p2[1]],
                    local: [0.0, 0.0],
                    uv: [0.0, 0.0],
                    color: [color.0, color.1, color.2, alpha_u8(p2[2])],
                    half_size: [1.0, 1.0],
                    radius: 0.0,
                    mode: -1.0,
                    homogeneous_w: 1.0,
                },
                Vertex {
                    position: [p3[0], p3[1]],
                    local: [0.0, 0.0],
                    uv: [0.0, 0.0],
                    color: [color.0, color.1, color.2, alpha_u8(p3[2])],
                    half_size: [1.0, 1.0],
                    radius: 0.0,
                    mode: -1.0,
                    homogeneous_w: 1.0,
                },
            ]);
            return;
        }

        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut finite = true;
        let mut verts = [Vertex::ZERO; 4];
        for (dst, p) in verts.iter_mut().zip(points) {
            let (pos, w) = self.transform.homogeneous([p[0], p[1]]);
            if track {
                if w > 0.0 && w.is_finite() {
                    let sx = pos[0] / w;
                    let sy = pos[1] / w;
                    min_x = min_x.min(sx);
                    min_y = min_y.min(sy);
                    max_x = max_x.max(sx);
                    max_y = max_y.max(sy);
                } else {
                    finite = false;
                }
            }
            *dst = Vertex {
                position: pos,
                local: [0.0, 0.0],
                uv: [0.0, 0.0],
                color: [color.0, color.1, color.2, alpha_u8(p[2])],
                half_size: [1.0, 1.0],
                radius: 0.0,
                mode: -1.0,
                homogeneous_w: w,
            };
        }
        self.vertices.extend_from_slice(&verts);
        if track {
            if finite && min_x.is_finite() && max_x.is_finite() {
                self.note_drawn_rect(Rect {
                    x: min_x,
                    y: min_y,
                    width: (max_x - min_x).max(0.0),
                    height: (max_y - min_y).max(0.0),
                });
            } else {
                self.note_drawn_rect(self.screen_clip);
            }
        }
    }

    #[inline]
    pub(super) fn mesh_quad(&mut self, points: [[f32; 3]; 4], color: Color) {
        match self.active_local_clip() {
            None => self.emit_quad(points, color),
            Some(clip) => {
                if points.iter().all(|p| clip.contains([p[0], p[1]])) {
                    self.emit_quad(points, color);
                } else {
                    self.triangle([points[0], points[1], points[2]], color);
                    self.triangle([points[0], points[2], points[3]], color);
                }
            }
        }
    }

    pub(super) fn polyline(&mut self, points: [[f32; 2]; 3], count: u8, width: f32, color: Color) {
        let n = usize::from(count).clamp(2, 3);
        let normal = |a: [f32; 2], b: [f32; 2]| {
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let len = (dx * dx + dy * dy).sqrt().max(0.00001);
            [-dy / len, dx / len]
        };
        let first = normal(points[0], points[1]);
        let last = if n == 3 {
            normal(points[1], points[2])
        } else {
            first
        };
        let half = width * 0.5;
        let middle = if n == 3 {
            let sum = [first[0] + last[0], first[1] + last[1]];
            let dot = (sum[0] * last[0] + sum[1] * last[1]).max(0.01);
            [sum[0] * half / dot, sum[1] * half / dot]
        } else {
            [first[0] * half, first[1] * half]
        };
        let offsets = [
            [first[0] * half, first[1] * half],
            middle,
            [last[0] * half, last[1] * half],
        ];
        for i in 0..n - 1 {
            let p = points[i];
            let q = points[i + 1];
            let a = offsets[i];
            let b = offsets[i + 1];
            self.mesh_quad(
                [
                    [p[0] + a[0], p[1] + a[1], 1.0],
                    [q[0] + b[0], q[1] + b[1], 1.0],
                    [q[0] - b[0], q[1] - b[1], 1.0],
                    [p[0] - a[0], p[1] - a[1], 1.0],
                ],
                color,
            );
        }
        // Fade a one-physical-pixel fringe along the outer perimeter. This is
        // clipped by mesh_quad just like the filled stroke, including at joins.
        let mut perimeter = [[0.0; 2]; 6];
        for i in 0..n {
            perimeter[i] = [points[i][0] + offsets[i][0], points[i][1] + offsets[i][1]];
            perimeter[2 * n - 1 - i] = [points[i][0] - offsets[i][0], points[i][1] - offsets[i][1]];
        }
        let perimeter = &perimeter[..2 * n];
        let mut area = 0.0f32;
        for i in 0..perimeter.len() {
            let a = perimeter[i];
            let b = perimeter[(i + 1) % perimeter.len()];
            area += a[0] * b[1] - a[1] * b[0];
        }
        let inv_scale = 1.0 / self.scale.max(0.0001);
        let winding = if area >= 0.0 { inv_scale } else { -inv_scale };
        for i in 0..perimeter.len() {
            let a = perimeter[i];
            let b = perimeter[(i + 1) % perimeter.len()];
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let len_sq = dx * dx + dy * dy;
            if len_sq > 1e-10 {
                let inv_len = winding / len_sq.sqrt();
                let ox = dy * inv_len;
                let oy = -dx * inv_len;
                self.mesh_quad(
                    [
                        [a[0], a[1], 1.0],
                        [b[0], b[1], 1.0],
                        [b[0] + ox, b[1] + oy, 0.0],
                        [a[0] + ox, a[1] + oy, 0.0],
                    ],
                    color,
                );
            }
        }
    }

    #[inline]
    pub(super) fn triangle(&mut self, triangle: [[f32; 3]; 3], color: Color) {
        let Some(clip) = self.active_local_clip() else {
            self.emit_triangle(triangle, color);
            return;
        };
        // Fast path: skip 4-plane Sutherland-Hodgman when all 3 vertices lie inside clip.
        let x1 = clip.x + clip.width;
        let y1 = clip.y + clip.height;
        if triangle.iter().all(|p| {
            p[0] >= clip.x && p[0] <= x1 && p[1] >= clip.y && p[1] <= y1
        }) {
            self.emit_triangle(triangle, color);
            return;
        }
        // Fast reject: all 3 vertices outside the same half-plane.
        if (triangle[0][0] < clip.x && triangle[1][0] < clip.x && triangle[2][0] < clip.x)
            || (triangle[0][0] > x1 && triangle[1][0] > x1 && triangle[2][0] > x1)
            || (triangle[0][1] < clip.y && triangle[1][1] < clip.y && triangle[2][1] < clip.y)
            || (triangle[0][1] > y1 && triangle[1][1] > y1 && triangle[2][1] > y1)
        {
            return;
        }
        // Convex triangle/rect clipping, including fringe coverage, on the stack.
        let mut a = [[0.0; 3]; 12];
        let mut b = [[0.0; 3]; 12];
        a[..3].copy_from_slice(&triangle);
        let mut count = 3;
        for (axis, edge, greater) in [
            (0, clip.x, true),
            (0, x1, false),
            (1, clip.y, true),
            (1, y1, false),
        ] {
            if count == 0 {
                return;
            }
            let mut next = 0;
            for i in 0..count {
                let p = a[i];
                let q = a[(i + 1) % count];
                let inside = |v: [f32; 3]| {
                    if greater {
                        v[axis] >= edge
                    } else {
                        v[axis] <= edge
                    }
                };
                let pi = inside(p);
                let qi = inside(q);
                if pi {
                    b[next] = p;
                    next += 1;
                }
                if pi != qi {
                    let t = (edge - p[axis]) / (q[axis] - p[axis]);
                    b[next] = [
                        p[0] + t * (q[0] - p[0]),
                        p[1] + t * (q[1] - p[1]),
                        p[2] + t * (q[2] - p[2]),
                    ];
                    next += 1;
                }
            }
            count = next;
            std::mem::swap(&mut a, &mut b);
        }
        if count < 3 {
            return;
        }
        for i in 1..count - 1 {
            self.emit_triangle([a[0], a[i], a[i + 1]], color);
        }
    }
}
