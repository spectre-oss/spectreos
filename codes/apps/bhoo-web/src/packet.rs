use bhoo::*;

fn u32v(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn f32v(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn rect(out: &mut Vec<u8>, b: Rect) {
    for v in [b.x, b.y, b.width, b.height] {
        f32v(out, v);
    }
}
fn color(out: &mut Vec<u8>, c: Color) {
    out.extend_from_slice(&[c.0, c.1, c.2, c.3]);
}
fn string(out: &mut Vec<u8>, s: &str) {
    u32v(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}
pub(super) fn encode(ui: &Ui, commands: &[DrawCommand], packet: &mut Vec<u8>, scene: u32) {
    packet.clear();
    u32v(packet, 0x42484f4f);
    u32v(packet, 1);
    u32v(packet, commands.len() as u32);
    u32v(packet, u32::from(ui.needs_redraw()));
    packet.extend_from_slice(&ui.next_wakeup().unwrap_or(-1.0).to_le_bytes());
    u32v(packet, ui.semantics().len() as u32);
    u32v(packet, scene);
    for command in commands {
        #[allow(unreachable_patterns)]
        match command {
            DrawCommand::Clear(c) => {
                u32v(packet, 0);
                color(packet, *c);
            }
            DrawCommand::Outline { bounds,radius,width,color:c } => {
                u32v(packet,19);rect(packet,*bounds);f32v(packet,*radius);f32v(packet,*width);color(packet,*c);
            }
            DrawCommand::Ellipse { bounds, color: c } => {
                u32v(packet,18);
                rect(packet,*bounds);
                color(packet,*c);
            }
            DrawCommand::RoundedRect {
                bounds,
                radius,
                color: c,
            } => {
                u32v(packet, 1);
                rect(packet, *bounds);
                f32v(packet, *radius);
                color(packet, *c);
            }
            DrawCommand::Text {
                bounds,
                text,
                color: c,
                style,
            } => {
                u32v(packet, 9);
                rect(packet, *bounds);
                color(packet, *c);
                f32v(packet, style.size);
                let family_bits = match style.family {
                    FontFamily::System | FontFamily::Sans => 0_u32,
                    FontFamily::Serif => 1_u32,
                    FontFamily::Monospace => 2_u32,
                };
                u32v(
                    packet,
                    u32::from(style.weight)
                        | (u32::from(style.align) << 16)
                        | (u32::from(style.italic) << 24)
                        | (family_bits << 25),
                );
                f32v(packet, style.padding);
                f32v(packet, style.letter_spacing);
                string(packet, text);
            }
            DrawCommand::Shadow {
                bounds,
                radius,
                offset,
                blur,
                spread,
                color: c,
            } => {
                u32v(packet, 10);
                rect(packet, *bounds);
                f32v(packet, *radius);
                f32v(packet, offset[0]);
                f32v(packet, offset[1]);
                f32v(packet, *blur);
                f32v(packet, *spread);
                color(packet, *c);
            }
            DrawCommand::Ripple {
                bounds,
                corner_radius,
                center,
                radius,
                color: c,
                soft,
            } => {
                u32v(packet, if *soft { 5 } else { 11 });
                rect(packet, *bounds);
                f32v(packet, *corner_radius);
                f32v(packet, center[0]);
                f32v(packet, center[1]);
                f32v(packet, *radius);
                color(packet, *c);
            }
            DrawCommand::Line {
                from,
                to,
                width,
                color: c,
            } => {
                u32v(packet, 8);
                for v in [from[0], from[1], to[0], to[1], *width] {
                    f32v(packet, v);
                }
                color(packet, *c);
            }
            DrawCommand::Polyline {
                points,
                count,
                width,
                color: c,
            } => {
                u32v(packet, 17);
                for p in points {
                    f32v(packet, p[0]);
                    f32v(packet, p[1]);
                }
                u32v(packet, u32::from(*count));
                f32v(packet, *width);
                color(packet, *c);
            }
            DrawCommand::Arc {
                bounds,
                start,
                sweep,
                stroke,
                color: c,
                rounded,
            } => {
                u32v(packet, if *rounded { 7 } else { 12 });
                rect(packet, *bounds);
                f32v(packet, *start);
                f32v(packet, *sweep);
                f32v(packet, *stroke);
                color(packet, *c);
            }
            DrawCommand::Loading {
                bounds,
                sample,
                color: c,
            } => {
                u32v(packet, 6);
                color(packet, *c);
                u32v(
                    packet,
                    bhoo::loading::loading_curve_count(sample.shape) as u32,
                );
                bhoo::loading::loading_cubics(*bounds, *sample, |curve| {
                    for p in curve {
                        f32v(packet, p);
                    }
                });
            }
            DrawCommand::Image {
                bounds,
                uv,
                radius,
                color: c,
                image,
            } => {
                u32v(packet, 16);
                rect(packet, *bounds);
                for p in uv {
                    f32v(packet, *p);
                }
                f32v(packet, *radius);
                color(packet, *c);
                u32v(packet, image.id());
                u32v(packet, image.width());
                u32v(packet, image.height());
                u32v(packet, image.pixels().as_ptr() as usize as u32);
            }
            DrawCommand::Shape {
                bounds,
                index,
                color: c,
                rotation,
            } => {
                let Some(shape) = bhoo::shape_data(*index as usize) else {
                    continue;
                };
                u32v(packet, 15);
                color(packet, *c);
                rect(packet, bhoo::shape_clip_bounds(*bounds, *rotation));
                u32v(packet, shape.contours.len().saturating_sub(1) as u32);
                let size = bounds.width.min(bounds.height);
                let x = bounds.x + (bounds.width - size) / 2.0;
                let y = bounds.y + (bounds.height - size) / 2.0;
                let (sin, cos) = rotation.sin_cos();
                for contour in shape.contours.windows(2) {
                    let points = &shape.points[contour[0] as usize..contour[1] as usize];
                    u32v(packet, points.len() as u32);
                    for p in points {
                        let px = p[0] - 0.5;
                        let py = p[1] - 0.5;
                        f32v(packet, x + (0.5 + px * cos - py * sin) * size);
                        f32v(packet, y + (0.5 + px * sin + py * cos) * size);
                    }
                }
            }
            DrawCommand::PushClip(b) => {
                u32v(packet, 3);
                rect(packet, *b);
            }
            DrawCommand::PopClip => u32v(packet, 4),
            DrawCommand::PushScaleY { origin, scale } => {
                u32v(packet, 13);
                f32v(packet, *origin);
                f32v(packet, *scale);
            }
            DrawCommand::PopScaleY => u32v(packet, 14),
            DrawCommand::PushTransform {
                origin,
                translate,
                scale,
                rotation_rad,
            } => {
                u32v(packet, 20);
                for v in [
                    origin[0],
                    origin[1],
                    translate[0],
                    translate[1],
                    scale[0],
                    scale[1],
                    *rotation_rad,
                ] {
                    f32v(packet, v);
                }
            }
            DrawCommand::PushProjective { matrix } => {
                u32v(packet, 25);
                for row in matrix { for value in row { f32v(packet, *value); } }
            }
            DrawCommand::PopTransform => u32v(packet, 21),
            DrawCommand::PushLayer { bounds, alpha } => {
                u32v(packet, 22);
                rect(packet, *bounds);
                f32v(packet, *alpha);
            }
            DrawCommand::PushRoundedLayer { bounds, radius } => {
                u32v(packet, 24);
                rect(packet, *bounds);
                f32v(packet, *radius);
            }
            DrawCommand::PopLayer => u32v(packet, 23),
            DrawCommand::GlassLens(lens) => {
                u32v(packet, 26);
                rect(packet, lens.bounds);
                for v in lens.corners { f32v(packet, v); }
                let has_blob_mat = lens.blob_material.is_some();
                let has_extras = (lens.frost_edge - 1.0).abs() > 1e-4
                    || lens.glow_halo[0] > 0.5
                    || (lens.glow_blob - 1.0).abs() > 1e-4;
                u32v(
                    packet,
                    u32::from(lens.textured)
                        | (u32::from(lens.shadow_flush) << 1)
                        | (u32::from(lens.droplet_count.min(4)) << 2)
                        | (u32::from(has_blob_mat) << 5)
                        | (u32::from(lens.radial_bend) << 6)
                        | (u32::from(has_extras) << 7),
                );
                color(packet, lens.color);
                color(packet, lens.surface);
                color(packet, lens.border);
                for v in [
                    lens.border_width,
                    lens.border_alpha,
                    lens.edge_clear,
                    lens.strength,
                    lens.refract,
                    lens.magnify,
                    lens.dispersion,
                    lens.blur_center,
                    lens.blur_edge,
                    lens.frost,
                    lens.frost_blur,
                    lens.frost_mix,
                    lens.bevel,
                    lens.band,
                    lens.shadow,
                    lens.shadow_softness,
                    lens.shadow_offset,
                    lens.rim,
                    lens.caustic,
                    lens.inner,
                    lens.reflection,
                    lens.fresnel,
                    lens.saturation,
                    lens.bend_curve,
                    lens.bend_depth,
                    lens.body_x,
                    lens.droplet[0],
                    lens.droplet[1],
                    lens.droplet[2],
                    lens.blob[0],
                    lens.blob[1],
                    lens.blob[2],
                    lens.blob[3],
                    lens.blob[4],
                    lens.blob[5],
                    lens.blob_neck[0],
                    lens.blob_neck[1],
                    lens.light_dir[0],
                    lens.light_dir[1],
                    lens.light_mix,
                    lens.glow[0],
                    lens.glow[1],
                    lens.glow[2],
                    lens.glow[3],
                    lens.pointer_light[0],
                    lens.pointer_light[1],
                    lens.pointer_light[2],
                    lens.pointer_light[3],
                ] {
                    f32v(packet, v);
                }
                for d in &lens.droplets[..usize::from(lens.droplet_count.min(4))] {
                    for v in *d {
                        f32v(packet, v);
                    }
                }
                if let Some(bm) = lens.blob_material {
                    color(packet, bm.color);
                    for v in [
                        bm.frost,
                        bm.blur,
                        bm.bend_curve,
                        bm.bend_depth,
                        bm.border_width,
                        bm.border_alpha,
                        bm.border_shade,
                        bm.saturation,
                        bm.fade_amount,
                        bm.fade_reach,
                    ] {
                        f32v(packet, v);
                    }
                }
                if has_extras {
                    for v in [
                        lens.frost_edge,
                        lens.glow_halo[0],
                        lens.glow_halo[1],
                        lens.glow_blob,
                    ] {
                        f32v(packet, v);
                    }
                }
            }
            DrawCommand::WaveSweep(wave) => {
                u32v(packet, 27);
                rect(packet, wave.bounds);
                rect(packet, wave.source);
                u32v(packet, u32::from(wave.from));
                f32v(packet, wave.progress);
                for c in wave.palette {
                    color(packet, c);
                }
            }
            _ => panic!("Bhoo web packet does not support this native drawing command"),
        }
    }
    for node in ui.semantics() {
        packet.extend_from_slice(&node.id.to_le_bytes());
        u32v(packet, node.part);
        u32v(packet, node.role as u32);
        rect(packet, node.bounds);
        u32v(
            packet,
            u32::from(node.enabled)
                | (u32::from(node.focused) << 1)
                | (u32::from(node.selected) << 2)
                | (u32::from(node.invalid) << 3)
                | (u32::from(node.filled) << 4)
                | (u32::from(node.required) << 5),
        );
        u32v(
            packet,
            match node.checked {
                None => 0,
                Some(CheckState::Unchecked) => 1,
                Some(CheckState::Checked) => 2,
                Some(CheckState::Mixed) => 3,
            },
        );
        f32v(packet, node.value.unwrap_or(f32::NAN));
        let range = node.range.unwrap_or([f32::NAN; 2]);
        f32v(packet, range[0]);
        f32v(packet, range[1]);
        string(packet, &node.label);
    }
}
