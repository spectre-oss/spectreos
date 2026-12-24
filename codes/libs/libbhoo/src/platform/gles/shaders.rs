pub(super) const VERTEX: &str = r#"#version 300 es
precision highp float;
layout(location=0) in vec2 position;
layout(location=1) in vec2 local;
layout(location=2) in vec2 uv;
layout(location=3) in vec4 color;
layout(location=4) in vec2 half_size;
layout(location=5) in float radius;
layout(location=6) in float mode;
layout(location=7) in float homogeneous_w;
uniform vec2 viewport;
out vec2 v_local;
out vec2 v_uv;
out vec4 v_color;
flat out vec2 v_half;
flat out float v_radius;
flat out float v_mode;
flat out float v_gamma;
void main() {
    float vh = abs(viewport.y);
    float ny = homogeneous_w - position.y / vh * 2.0;
    gl_Position = vec4(position.x / viewport.x * 2.0 - homogeneous_w,
                       viewport.y < 0.0 ? -ny : ny, 0.0, homogeneous_w);
    v_local = local; v_uv = uv; v_color = color;
    v_half = half_size; v_radius = radius; v_mode = mode;
    float lum = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    v_gamma = mix(1.12, 0.72, lum);
}
"#;
pub(super) const FRAGMENT: &str = r#"#version 300 es
precision highp float;
uniform sampler2D atlas;
uniform sampler2D image_atlas;
uniform vec2 viewport;
uniform float inherited_clip_scale;
uniform int inherited_clip_count;
uniform highp sampler2D inherited_clip_planes;
in vec2 v_local;
in vec2 v_uv;
in vec4 v_color;
flat in vec2 v_half;
flat in float v_radius;
flat in float v_mode;
flat in float v_gamma;
out vec4 output_color;
void main() {
    if (inherited_clip_count > 0) {
        float y = gl_FragCoord.y / inherited_clip_scale;
        if (viewport.y > 0.0) y = viewport.y - y;
        vec3 point = vec3(gl_FragCoord.x / inherited_clip_scale, y, 1.0);
        for (int i = 0; i < inherited_clip_count; i++) {
            if (dot(texelFetch(inherited_clip_planes, ivec2(i, 0), 0).xyz, point) < 0.0) discard;
        }
    }
    // Hot path 1: glyph coverage from R8 font atlas with sRGB-framebuffer gamma correction
    if (v_mode > 0.85 && v_mode < 1.15) {
        float cov = texture(atlas, v_uv).r;
        if (cov > 0.0 && cov < 1.0) {
            cov = pow(cov, v_gamma);
        }
        float alpha = v_color.a * cov;
        output_color = vec4(v_color.rgb * alpha, alpha);
        return;
    }
    // Hot path 2: solid & rounded rectangles
    if (v_mode == 0.0) {
        if (v_radius <= 0.0) {
            float alpha = v_color.a;
            output_color = vec4(v_color.rgb * alpha, alpha);
            return;
        }
        vec2 q = abs(v_local) - v_half + v_radius;
        float distance = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - v_radius;
        float aa = max(fwidth(distance), 0.001);
        float alpha = v_color.a * (1.0 - smoothstep(-aa * 0.5, aa * 0.5, distance));
        output_color = vec4(v_color.rgb * alpha, alpha);
        return;
    }
    // Hot path 3: offscreen layer composite (premultiplied RGBA)
    if (v_mode > 0.05 && v_mode < 0.15) {
        float coverage = 1.0;
        if (v_radius > 0.0) {
            vec2 q = abs(v_local) - v_half + v_radius;
            float distance = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - v_radius;
            float aa = max(fwidth(distance), 0.001);
            coverage = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, distance);
        }
        output_color = texture(image_atlas, v_uv) * (v_color.a * coverage);
        return;
    }
    // Hot path 4b: MSDF (Multi-Channel Signed Distance Field) resolution-independent vector icon
    if (v_mode > -0.65 && v_mode < -0.50) {
        vec3 msd = textureLod(image_atlas, v_uv, 0.0).rgb;
        float sd = max(min(msd.r, msd.g), min(max(msd.r, msd.g), msd.b)) - 0.5;
        vec2 unit_range = vec2(v_radius) / vec2(textureSize(image_atlas, 0));
        vec2 screen_tex_size = vec2(1.0) / max(fwidth(v_uv), vec2(0.00001));
        float screen_px_range = max(0.5 * dot(unit_range, screen_tex_size), 1.0);
        float cov = clamp(screen_px_range * sd + 0.5, 0.0, 1.0);
        if (cov > 0.0 && cov < 1.0) {
            float lum = dot(v_color.rgb, vec3(0.2126, 0.7152, 0.0722));
            cov = pow(cov, mix(0.84, 1.04, lum));
        }
        float alpha = v_color.a * cov;
        output_color = vec4(v_color.rgb * alpha, alpha);
        return;
    }
    // Hot path 4: premultiplied RGBA image quad (skip SDF when unrounded)
    if (v_mode > -0.5 && v_mode < -0.1) {
        float coverage = 1.0;
        if (v_radius > 0.0) {
            vec2 q = abs(v_local) - v_half + v_radius;
            float distance = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - v_radius;
            float aa = max(fwidth(distance), 0.001);
            coverage = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, distance);
        }
        vec4 image = texture(image_atlas, v_uv);
        float tint_a = v_color.a * coverage;
        output_color = vec4(image.rgb * v_color.rgb * tint_a, image.a * tint_a);
        return;
    }
    // Hot path 6: single-pass analytical soft rounded-box shadow
    if (v_mode > -0.85 && v_mode < -0.65) {
        float blur = max(v_uv.x, 0.5);
        vec2 box_half = max(v_half - vec2(blur), vec2(0.0));
        float r = min(max(v_uv.y, 0.0), min(box_half.x, box_half.y));
        vec2 q = abs(v_local) - box_half + r;
        float d = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
        float u = 1.0 - clamp(d / blur, 0.0, 1.0);
        float coverage = u * u * (3.0 - 2.0 * u);
        float alpha = v_color.a * coverage;
        output_color = vec4(v_color.rgb * alpha, alpha);
        return;
    }
    float coverage;
    if (v_mode < -1.5) {
        bool rounded=v_mode>-10001.0;
        float radius = -v_mode - (rounded?2.0:10002.0);
        float angle = atan(v_local.y, v_local.x);
        float delta = mod(angle - v_uv.x, 6.28318530718);
        float sweep = min(v_uv.y, 6.28318530718);
        float d = abs(length(v_local)-radius);
        if (!rounded && delta>sweep) {discard;}
        if (delta > sweep) {
            vec2 a=radius*vec2(cos(v_uv.x),sin(v_uv.x));
            vec2 b=radius*vec2(cos(v_uv.x+sweep),sin(v_uv.x+sweep));
            d=min(length(v_local-a),length(v_local-b));
        }
        d-=v_radius*0.5;
        float aa=max(fwidth(d),0.001);
        coverage=1.0-smoothstep(-aa*0.5,aa*0.5,d);
    } else if (v_mode < -1.1) {
        vec2 delta=v_uv*2.0;
        float t=clamp(dot(v_local+v_uv,delta)/max(dot(delta,delta),0.000001),0.0,1.0);
        float d=length(v_local+v_uv-t*delta)-v_radius;
        float aa=max(fwidth(d),0.001);
        coverage=1.0-smoothstep(-aa*0.5,aa*0.5,d);
    } else if (v_mode < -0.9) {
        coverage = 1.0;
    } else if (v_mode > 0.2 && v_mode < 0.3) {
        float d = length(v_local / max(v_half, vec2(0.001))) - 1.0;
        float aa = max(fwidth(d), 0.001);
        coverage = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, d);
    } else if (v_mode > 0.45 && v_mode < 0.5) {
        vec2 h=max(v_half,vec2(0.001));
        vec2 normalized=v_local/h;
        float length_normalized=length(normalized);
        float gradient=length(normalized/h)/max(length_normalized,0.001);
        float outer=(length_normalized-1.0)/max(gradient,0.001);
        float width=min(max(v_uv.x,0.0),min(h.x,h.y));
        float d=max(outer,-outer-width);
        float aa=max(fwidth(d),0.001);
        coverage=1.0-smoothstep(-aa*0.5,aa*0.5,d);
    } else if (v_mode > 0.35 && v_mode < 0.45) {
        vec2 q=abs(v_local)-v_half+v_radius;
        float outer=min(max(q.x,q.y),0.0)+length(max(q,0.0))-v_radius;
        float width=min(max(v_uv.x,0.0),min(v_half.x,v_half.y));
        float d=max(outer,-outer-width);
        float aa=max(fwidth(d),0.001);
        coverage=1.0-smoothstep(-aa*0.5,aa*0.5,d);
    } else {
        vec2 q = abs(v_local) - v_half + v_radius;
        float distance = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - v_radius;
        float aa = max(fwidth(distance), 0.001);
        coverage = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, distance);
        if (v_mode > 1.5) {
            float ink_radius = max(v_mode - (v_mode>10001.0?10002.0:2.0), 0.001);
            float initial_radius = max(floor(max(v_half.x, v_half.y) * 0.4) * 0.5, 0.5);
            float solid = max(1.0 - 70.0 / initial_radius, 0.65);
            float radial = length(v_local - v_uv) / ink_radius;
            if (v_mode>10001.0) {float edge=length(v_local-v_uv)-ink_radius;float ink_aa=max(fwidth(edge),0.001);coverage*=1.0-smoothstep(-ink_aa*0.5,ink_aa*0.5,edge);}else {coverage *= clamp((1.0 - radial) / (1.0 - solid), 0.0, 1.0);}
        }
    }
    float alpha = v_color.a * coverage;
    output_color = vec4(v_color.rgb * alpha, alpha);
}
"#;

pub(super) const FLAT_VERTEX: &str = r#"#version 300 es
precision highp float;
layout(location=0) in vec2 position;
layout(location=3) in vec4 color;
layout(location=7) in float homogeneous_w;
uniform vec2 viewport;
flat out vec4 v_color;
void main() {
    float vh = abs(viewport.y);
    float ny = homogeneous_w - position.y / vh * 2.0;
    gl_Position = vec4(position.x / viewport.x * 2.0 - homogeneous_w,
                       viewport.y < 0.0 ? -ny : ny, 0.0, homogeneous_w);
    v_color = vec4(color.rgb * color.a, color.a);
}
"#;

pub(super) const FLAT_FRAGMENT: &str = r#"#version 300 es
precision highp float;
flat in vec4 v_color;
out vec4 output_color;
void main() {
    output_color = v_color;
}
"#;

pub(super) const ROUNDED_VERTEX: &str = r#"#version 300 es
precision highp float;
layout(location=0) in vec2 position;
layout(location=1) in vec2 local;
layout(location=3) in vec4 color;
layout(location=4) in vec2 half_size;
layout(location=5) in float radius;
layout(location=7) in float homogeneous_w;
uniform vec2 viewport;
out vec2 v_local;
flat out vec4 v_color;
flat out vec2 v_half;
flat out float v_radius;
void main() {
    float vh = abs(viewport.y);
    float ny = homogeneous_w - position.y / vh * 2.0;
    gl_Position = vec4(position.x / viewport.x * 2.0 - homogeneous_w,
                       viewport.y < 0.0 ? -ny : ny, 0.0, homogeneous_w);
    v_local = local;
    v_color = color;
    v_half = half_size;
    v_radius = radius;
}
"#;

pub(super) const ROUNDED_FRAGMENT: &str = r#"#version 300 es
precision highp float;
in vec2 v_local;
flat in vec4 v_color;
flat in vec2 v_half;
flat in float v_radius;
out vec4 output_color;
void main() {
    vec2 q = abs(v_local) - v_half + v_radius;
    float distance = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - v_radius;
    float aa = max(fwidth(distance), 0.001);
    float alpha = v_color.a * (1.0 - smoothstep(-aa * 0.5, aa * 0.5, distance));
    output_color = vec4(v_color.rgb * alpha, alpha);
}
"#;

pub(super) const GLYPH_VERTEX: &str = r#"#version 300 es
precision highp float;
layout(location=0) in vec2 position;
layout(location=2) in vec2 uv;
layout(location=3) in vec4 color;
layout(location=7) in float homogeneous_w;
uniform vec2 viewport;
out vec2 v_uv;
flat out vec4 v_color;
flat out float v_gamma;
void main() {
    float vh = abs(viewport.y);
    float ny = homogeneous_w - position.y / vh * 2.0;
    gl_Position = vec4(position.x / viewport.x * 2.0 - homogeneous_w,
                       viewport.y < 0.0 ? -ny : ny, 0.0, homogeneous_w);
    v_uv = uv;
    v_color = color;
    float lum = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    v_gamma = mix(1.12, 0.72, lum);
}
"#;

pub(super) const GLYPH_FRAGMENT: &str = r#"#version 300 es
precision highp float;
uniform sampler2D atlas;
in vec2 v_uv;
flat in vec4 v_color;
flat in float v_gamma;
out vec4 output_color;
void main() {
    float cov = texture(atlas, v_uv).r;
    if (cov > 0.0 && cov < 1.0) {
        cov = pow(cov, v_gamma);
    }
    float alpha = v_color.a * cov;
    output_color = vec4(v_color.rgb * alpha, alpha);
}
"#;

pub(super) const IMAGE_VERTEX: &str = r#"#version 300 es
precision highp float;
layout(location=0) in vec2 position;
layout(location=2) in vec2 uv;
layout(location=3) in vec4 color;
layout(location=7) in float homogeneous_w;
uniform vec2 viewport;
out vec2 v_uv;
flat out vec4 v_tint;
void main() {
    float vh = abs(viewport.y);
    float ny = homogeneous_w - position.y / vh * 2.0;
    gl_Position = vec4(position.x / viewport.x * 2.0 - homogeneous_w,
                       viewport.y < 0.0 ? -ny : ny, 0.0, homogeneous_w);
    v_uv = uv;
    v_tint = vec4(color.rgb * color.a, color.a);
}
"#;

pub(super) const IMAGE_FRAGMENT: &str = r#"#version 300 es
precision highp float;
uniform sampler2D image_atlas;
in vec2 v_uv;
flat in vec4 v_tint;
out vec4 output_color;
void main() {
    output_color = texture(image_atlas, v_uv) * v_tint;
}
"#;

pub(super) const BLIT_VERTEX: &str = r#"#version 300 es
precision highp float;
layout(location=0) in vec2 position;
layout(location=2) in vec2 uv;
layout(location=7) in float homogeneous_w;
uniform vec2 viewport;
out vec2 v_uv;
void main() {
    float vh = abs(viewport.y);
    float ny = homogeneous_w - position.y / vh * 2.0;
    gl_Position = vec4(position.x / viewport.x * 2.0 - homogeneous_w,
                       viewport.y < 0.0 ? -ny : ny, 0.0, homogeneous_w);
    v_uv = uv;
}
"#;

pub(super) const BLIT_FRAGMENT: &str = r#"#version 300 es
precision highp float;
uniform sampler2D image_atlas;
in vec2 v_uv;
out vec4 output_color;
void main() {
    output_color = texture(image_atlas, v_uv);
}
"#;

pub(super) const ROUNDED_IMAGE_VERTEX: &str = r#"#version 300 es
precision highp float;
layout(location=0) in vec2 position;
layout(location=1) in vec2 local;
layout(location=2) in vec2 uv;
layout(location=3) in vec4 color;
layout(location=4) in vec2 half_size;
layout(location=5) in float radius;
layout(location=7) in float homogeneous_w;
uniform vec2 viewport;
out vec2 v_local;
out vec2 v_uv;
flat out vec4 v_tint;
flat out vec2 v_half;
flat out float v_radius;
void main() {
    float vh = abs(viewport.y);
    float ny = homogeneous_w - position.y / vh * 2.0;
    gl_Position = vec4(position.x / viewport.x * 2.0 - homogeneous_w,
                       viewport.y < 0.0 ? -ny : ny, 0.0, homogeneous_w);
    v_local = local;
    v_uv = uv;
    v_tint = vec4(color.rgb * color.a, color.a);
    v_half = half_size;
    v_radius = radius;
}
"#;

pub(super) const ROUNDED_IMAGE_FRAGMENT: &str = r#"#version 300 es
precision highp float;
uniform sampler2D image_atlas;
in vec2 v_local;
in vec2 v_uv;
flat in vec4 v_tint;
flat in vec2 v_half;
flat in float v_radius;
out vec4 output_color;
void main() {
    vec2 q = abs(v_local) - v_half + v_radius;
    float distance = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - v_radius;
    float aa = max(fwidth(distance), 0.001);
    float coverage = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, distance);
    output_color = texture(image_atlas, v_uv) * (v_tint * coverage);
}
"#;

// ---------------------------------------------------------------------------
// Instanced 64-byte QuadInstance shaders (3x less CPU/GPU memory bandwidth,
// zero EBO fetches, SIMD32-friendly specialized fast paths for Iris Xe)
// ---------------------------------------------------------------------------

pub(super) const INST_GLYPH_VERTEX: &str = r#"#version 300 es
precision highp float;
layout(location=0) in vec4 i_pos_rect;
layout(location=1) in vec4 i_shape_rect;
layout(location=2) in vec4 i_uv;
layout(location=3) in vec4 i_color;
uniform vec2 viewport;
out vec2 v_uv;
flat out vec4 v_color;
flat out float v_gamma;
void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float((gl_VertexID >> 1) & 1));
    vec2 pos = mix(i_pos_rect.xy, i_pos_rect.zw, corner);
    pos.x += mix(i_shape_rect.x, i_shape_rect.y, corner.y);
    float vh = abs(viewport.y);
    float ny = 1.0 - pos.y / vh * 2.0;
    gl_Position = vec4(pos.x / viewport.x * 2.0 - 1.0,
                       viewport.y < 0.0 ? -ny : ny, 0.0, 1.0);
    v_uv = mix(i_uv.xy, i_uv.zw, corner);
    v_color = i_color;
    float lum = dot(i_color.rgb, vec3(0.2126, 0.7152, 0.0722));
    v_gamma = mix(1.12, 0.72, lum);
}
"#;

pub(super) const INST_GLYPH_FRAGMENT: &str = r#"#version 300 es
precision highp float;
uniform sampler2D atlas;
in vec2 v_uv;
flat in vec4 v_color;
flat in float v_gamma;
out vec4 output_color;
void main() {
    float cov = texture(atlas, v_uv).r;
    if (cov > 0.0 && cov < 1.0) {
        cov = pow(cov, v_gamma);
    }
    float alpha = v_color.a * cov;
    output_color = vec4(v_color.rgb * alpha, alpha);
}
"#;

pub(super) const INST_FAST2D_VERTEX: &str = r#"#version 300 es
precision highp float;
layout(location=0) in vec4 i_pos_rect;
layout(location=1) in vec4 i_shape_rect;
layout(location=2) in vec4 i_uv;
layout(location=3) in vec4 i_color;
layout(location=4) in float i_radius;
layout(location=5) in float i_mode;
uniform vec2 viewport;
out vec2 v_local;
out vec2 v_uv;
flat out vec4 v_color;
flat out vec2 v_half;
flat out float v_radius;
flat out float v_mode;
flat out float v_gamma;
void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float((gl_VertexID >> 1) & 1));
    vec2 pos = mix(i_pos_rect.xy, i_pos_rect.zw, corner);
    if (i_mode > 0.85 && i_mode < 1.15) {
        pos.x += mix(i_shape_rect.x, i_shape_rect.y, corner.y);
    }
    float vh = abs(viewport.y);
    float ny = 1.0 - pos.y / vh * 2.0;
    gl_Position = vec4(pos.x / viewport.x * 2.0 - 1.0,
                       viewport.y < 0.0 ? -ny : ny, 0.0, 1.0);
    vec2 center = (i_shape_rect.xy + i_shape_rect.zw) * 0.5;
    v_half = (i_shape_rect.zw - i_shape_rect.xy) * 0.5;
    v_local = pos - center;
    v_uv = mix(i_uv.xy, i_uv.zw, corner);
    v_color = i_color;
    v_radius = i_radius;
    v_mode = i_mode;
    float lum = dot(i_color.rgb, vec3(0.2126, 0.7152, 0.0722));
    v_gamma = mix(1.12, 0.72, lum);
}
"#;

/// Compact shader covering Flat, RoundedRect, Glyph, Image/Blit/Layer, and MSDF icons with
/// zero `discard` (preserves Gen12 Xe-LP early-pixel optimizations) and zero transcendental `atan`.
pub(super) const INST_FAST2D_FRAGMENT: &str = r#"#version 300 es
precision highp float;
uniform sampler2D atlas;
uniform sampler2D image_atlas;
in vec2 v_local;
in vec2 v_uv;
flat in vec4 v_color;
flat in vec2 v_half;
flat in float v_radius;
flat in float v_mode;
flat in float v_gamma;
out vec4 output_color;
void main() {
    if (v_mode > 0.85) {
        float cov = texture(atlas, v_uv).r;
        if (cov > 0.0 && cov < 1.0) {
            cov = pow(cov, v_gamma);
        }
        float alpha = v_color.a * cov;
        output_color = vec4(v_color.rgb * alpha, alpha);
        return;
    }
    if (v_mode == 0.0) {
        if (v_radius <= 0.0) {
            float alpha = v_color.a;
            output_color = vec4(v_color.rgb * alpha, alpha);
            return;
        }
        vec2 q = abs(v_local) - v_half + v_radius;
        float distance = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - v_radius;
        float aa = max(fwidth(distance), 0.001);
        float alpha = v_color.a * (1.0 - smoothstep(-aa * 0.5, aa * 0.5, distance));
        output_color = vec4(v_color.rgb * alpha, alpha);
        return;
    }
    if (v_mode > 0.05) {
        float cov = 1.0;
        if (v_radius > 0.0) {
            vec2 q = abs(v_local) - v_half + v_radius;
            float distance = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - v_radius;
            float aa = max(fwidth(distance), 0.001);
            cov = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, distance);
        }
        output_color = texture(image_atlas, v_uv) * (v_color.a * cov);
        return;
    }
    if (v_mode < -0.50) {
        vec3 msd = textureLod(image_atlas, v_uv, 0.0).rgb;
        float sd = max(min(msd.r, msd.g), min(max(msd.r, msd.g), msd.b)) - 0.5;
        vec2 unit_range = vec2(v_radius) / vec2(textureSize(image_atlas, 0));
        vec2 screen_tex_size = vec2(1.0) / max(fwidth(v_uv), vec2(0.00001));
        float screen_px_range = max(0.5 * dot(unit_range, screen_tex_size), 1.0);
        float cov = clamp(screen_px_range * sd + 0.5, 0.0, 1.0);
        if (cov > 0.0 && cov < 1.0) {
            float lum = dot(v_color.rgb, vec3(0.2126, 0.7152, 0.0722));
            cov = pow(cov, mix(0.84, 1.04, lum));
        }
        float alpha = v_color.a * cov;
        output_color = vec4(v_color.rgb * alpha, alpha);
        return;
    }
    float cov = 1.0;
    if (v_radius > 0.0) {
        vec2 q = abs(v_local) - v_half + v_radius;
        float distance = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - v_radius;
        float aa = max(fwidth(distance), 0.001);
        cov = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, distance);
    }
    vec4 image = texture(image_atlas, v_uv);
    float tint_a = v_color.a * cov;
    output_color = vec4(image.rgb * v_color.rgb * tint_a, image.a * tint_a);
}
"#;

pub(super) const INST_UBER_FRAGMENT: &str = r#"#version 300 es
precision highp float;
uniform sampler2D atlas;
uniform sampler2D image_atlas;
in vec2 v_local;
in vec2 v_uv;
flat in vec4 v_color;
flat in vec2 v_half;
flat in float v_radius;
flat in float v_mode;
flat in float v_gamma;
out vec4 output_color;
void main() {
    // Hot path 1: glyph coverage
    if (v_mode > 0.85 && v_mode < 1.15) {
        float cov = texture(atlas, v_uv).r;
        if (cov > 0.0 && cov < 1.0) {
            cov = pow(cov, v_gamma);
        }
        float alpha = v_color.a * cov;
        output_color = vec4(v_color.rgb * alpha, alpha);
        return;
    }
    // Hot path 2: solid & rounded rectangle
    if (v_mode == 0.0) {
        if (v_radius <= 0.0) {
            float alpha = v_color.a;
            output_color = vec4(v_color.rgb * alpha, alpha);
            return;
        }
        vec2 q = abs(v_local) - v_half + v_radius;
        float distance = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - v_radius;
        float aa = max(fwidth(distance), 0.001);
        float alpha = v_color.a * (1.0 - smoothstep(-aa * 0.5, aa * 0.5, distance));
        output_color = vec4(v_color.rgb * alpha, alpha);
        return;
    }
    // Hot path 3: offscreen layer composite
    if (v_mode > 0.05 && v_mode < 0.15) {
        float coverage = 1.0;
        if (v_radius > 0.0) {
            vec2 q = abs(v_local) - v_half + v_radius;
            float distance = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - v_radius;
            float aa = max(fwidth(distance), 0.001);
            coverage = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, distance);
        }
        output_color = texture(image_atlas, v_uv) * (v_color.a * coverage);
        return;
    }
    // Hot path 4b: MSDF vector icon
    if (v_mode > -0.65 && v_mode < -0.50) {
        vec3 msd = textureLod(image_atlas, v_uv, 0.0).rgb;
        float sd = max(min(msd.r, msd.g), min(max(msd.r, msd.g), msd.b)) - 0.5;
        vec2 unit_range = vec2(v_radius) / vec2(textureSize(image_atlas, 0));
        vec2 screen_tex_size = vec2(1.0) / max(fwidth(v_uv), vec2(0.00001));
        float screen_px_range = max(0.5 * dot(unit_range, screen_tex_size), 1.0);
        float cov = clamp(screen_px_range * sd + 0.5, 0.0, 1.0);
        if (cov > 0.0 && cov < 1.0) {
            float lum = dot(v_color.rgb, vec3(0.2126, 0.7152, 0.0722));
            cov = pow(cov, mix(0.84, 1.04, lum));
        }
        float alpha = v_color.a * cov;
        output_color = vec4(v_color.rgb * alpha, alpha);
        return;
    }
    // Hot path 4: premultiplied RGBA image
    if (v_mode > -0.5 && v_mode < -0.1) {
        float coverage = 1.0;
        if (v_radius > 0.0) {
            vec2 q = abs(v_local) - v_half + v_radius;
            float distance = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - v_radius;
            float aa = max(fwidth(distance), 0.001);
            coverage = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, distance);
        }
        vec4 image = texture(image_atlas, v_uv);
        float tint_a = v_color.a * coverage;
        output_color = vec4(image.rgb * v_color.rgb * tint_a, image.a * tint_a);
        return;
    }
    // Hot path 6: analytical soft rounded-box shadow
    if (v_mode > -0.85 && v_mode < -0.65) {
        float blur = max(v_uv.x, 0.5);
        vec2 box_half = max(v_half - vec2(blur), vec2(0.0));
        float r = min(max(v_uv.y, 0.0), min(box_half.x, box_half.y));
        vec2 q = abs(v_local) - box_half + r;
        float d = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
        float u = 1.0 - clamp(d / blur, 0.0, 1.0);
        float coverage = u * u * (3.0 - 2.0 * u);
        float alpha = v_color.a * coverage;
        output_color = vec4(v_color.rgb * alpha, alpha);
        return;
    }
    float coverage;
    if (v_mode < -1.5) {
        bool rounded = v_mode > -10001.0;
        float radius = -v_mode - (rounded ? 2.0 : 10002.0);
        float angle = atan(v_local.y, v_local.x);
        float delta = mod(angle - v_uv.x, 6.28318530718);
        float sweep = min(v_uv.y, 6.28318530718);
        if (!rounded && delta > sweep) {
            coverage = 0.0;
        } else {
            float d = abs(length(v_local) - radius);
            if (delta > sweep) {
                vec2 a = radius * vec2(cos(v_uv.x), sin(v_uv.x));
                vec2 b = radius * vec2(cos(v_uv.x + sweep), sin(v_uv.x + sweep));
                d = min(length(v_local - a), length(v_local - b));
            }
            d -= v_radius * 0.5;
            float aa = max(fwidth(d), 0.001);
            coverage = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, d);
        }
    } else if (v_mode < -1.1) {
        vec2 delta = v_uv * 2.0;
        float t = clamp(dot(v_local + v_uv, delta) / max(dot(delta, delta), 0.000001), 0.0, 1.0);
        float d = length(v_local + v_uv - t * delta) - v_radius;
        float aa = max(fwidth(d), 0.001);
        coverage = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, d);
    } else if (v_mode < -0.9) {
        coverage = 1.0;
    } else if (v_mode > 0.2 && v_mode < 0.3) {
        float d = length(v_local / max(v_half, vec2(0.001))) - 1.0;
        float aa = max(fwidth(d), 0.001);
        coverage = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, d);
    } else if (v_mode > 0.45 && v_mode < 0.5) {
        vec2 h = max(v_half, vec2(0.001));
        vec2 normalized = v_local / h;
        float length_normalized = length(normalized);
        float gradient = length(normalized / h) / max(length_normalized, 0.001);
        float outer = (length_normalized - 1.0) / max(gradient, 0.001);
        float width = min(max(v_uv.x, 0.0), min(h.x, h.y));
        float d = max(outer, -outer - width);
        float aa = max(fwidth(d), 0.001);
        coverage = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, d);
    } else if (v_mode > 0.35 && v_mode < 0.45) {
        vec2 q = abs(v_local) - v_half + v_radius;
        float outer = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - v_radius;
        float width = min(max(v_uv.x, 0.0), min(v_half.x, v_half.y));
        float d = max(outer, -outer - width);
        float aa = max(fwidth(d), 0.001);
        coverage = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, d);
    } else {
        vec2 q = abs(v_local) - v_half + v_radius;
        float distance = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - v_radius;
        float aa = max(fwidth(distance), 0.001);
        coverage = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, distance);
        if (v_mode > 1.5) {
            float ink_radius = max(v_mode - (v_mode > 10001.0 ? 10002.0 : 2.0), 0.001);
            float initial_radius = max(floor(max(v_half.x, v_half.y) * 0.4) * 0.5, 0.5);
            float solid = max(1.0 - 70.0 / initial_radius, 0.65);
            float radial = length(v_local - v_uv) / ink_radius;
            if (v_mode > 10001.0) {
                float edge = length(v_local - v_uv) - ink_radius;
                float ink_aa = max(fwidth(edge), 0.001);
                coverage *= 1.0 - smoothstep(-ink_aa * 0.5, ink_aa * 0.5, edge);
            } else {
                coverage *= clamp((1.0 - radial) / (1.0 - solid), 0.0, 1.0);
            }
        }
    }
    float alpha = v_color.a * coverage;
    output_color = vec4(v_color.rgb * alpha, alpha);
}
"#;

// ---------------------------------------------------------------------------
// Ultra-compact 16-byte MeshVertex shader for tessellated Shape / Loading / Polyline
// ---------------------------------------------------------------------------

pub(super) const MESH_VERTEX: &str = r#"#version 300 es
precision highp float;
layout(location=0) in vec2 position;
layout(location=1) in vec4 color;
layout(location=2) in float homogeneous_w;
uniform vec2 viewport;
out vec4 v_color;
void main() {
    float vh = abs(viewport.y);
    float ny = homogeneous_w - position.y / vh * 2.0;
    gl_Position = vec4(position.x / viewport.x * 2.0 - homogeneous_w,
                       viewport.y < 0.0 ? -ny : ny, 0.0, homogeneous_w);
    v_color = color;
}
"#;

pub(super) const MESH_FRAGMENT: &str = r#"#version 300 es
precision highp float;
in vec4 v_color;
out vec4 output_color;
void main() {
    float alpha = v_color.a;
    output_color = vec4(v_color.rgb * alpha, alpha);
}
"#;
