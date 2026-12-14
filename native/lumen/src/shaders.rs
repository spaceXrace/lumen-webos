pub const VERTEX: &str = r#"attribute vec2 a_pos;
uniform vec4 u_quad;
uniform float u_flip;
varying vec2 v_px;
varying vec2 v_uv;
void main() {
  v_px = u_quad.xy + a_pos * u_quad.zw;
  v_uv = v_px / vec2(1920.0, 1080.0);
  vec2 c = v_uv * 2.0 - 1.0;
  gl_Position = vec4(c.x, c.y * u_flip, 0.0, 1.0);
}
"#;

pub const FRAGMENT_HEAD: &str = r#"#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
varying vec2 v_px;
varying vec2 v_uv;
float rr(vec2 p, vec2 half_size, float r) {
  vec2 q = abs(p) - half_size + r;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
vec2 rr_normal(vec2 p, vec2 half_size, float r) {
  vec2 q = abs(p) - half_size + r;
  vec2 n = (q.x > 0.0 && q.y > 0.0) ? normalize(q) : (q.x > q.y ? vec2(1.0, 0.0) : vec2(0.0, 1.0));
  return n * vec2(p.x < 0.0 ? -1.0 : 1.0, p.y < 0.0 ? -1.0 : 1.0);
}
"#;

pub const COPY_FRAGMENT: &str = r#"uniform sampler2D u_tex;
uniform vec4 u_uvx;
uniform float u_mul;
uniform float u_print;
void main() {
  vec3 c = texture2D(u_tex, v_uv * u_uvx.xy + u_uvx.zw).rgb;
  if (u_print > 0.5) {
    float t = length((v_px - vec2(460.8, 64.8)) / vec2(1632.0, 1026.0));
    vec4 light = t < 0.38 ? mix(vec4(vec3(1.0, 0.957, 0.871) * 0.07, 0.07), vec4(0.0), t / 0.38) : vec4(0.0, 0.0, 0.0, 0.36 * min((t - 0.38) / 0.62, 1.0));
    c = light.rgb + c * (1.0 - light.a);
    c = mix(c, vec3(0.925, 0.894, 0.831), 0.09);
    c *= 0.86;
  }
  gl_FragColor = vec4(c * u_mul, 1.0);
}
"#;

pub const BLUR_FRAGMENT: &str = r#"uniform sampler2D u_tex;
uniform vec2 u_step;
uniform float u_mul;
void main() {
  vec3 c = texture2D(u_tex, v_uv).rgb * 0.2042;
  c += (texture2D(u_tex, v_uv + u_step * 1.4073).rgb + texture2D(u_tex, v_uv - u_step * 1.4073).rgb) * 0.3040;
  c += (texture2D(u_tex, v_uv + u_step * 3.2940).rgb + texture2D(u_tex, v_uv - u_step * 3.2940).rgb) * 0.0939;
  gl_FragColor = vec4(c * u_mul, 1.0);
}
"#;

pub const BACKDROP_FRAGMENT: &str = r#"uniform sampler2D u_wall;
uniform sampler2D u_veil;
uniform float u_t;
void main() { gl_FragColor = vec4(mix(texture2D(u_wall, v_uv).rgb, texture2D(u_veil, v_uv).rgb, u_t), 1.0); }
"#;

pub const LENS_FRAGMENT: &str = r#"uniform vec4 u_bar;
uniform float u_radius;
uniform float u_bezel;
uniform float u_edge_shape;
uniform vec2 u_side;
void main() {
  vec2 hs = u_bar.zw * 0.5;
  vec2 p = v_px - (u_bar.xy + hs);
  float d = rr(p, hs, u_radius);
  float shadow = 0.28 * (1.0 - smoothstep(-26.0, 44.0, rr(p - vec2(0.0, 20.0), hs, u_radius)));
  vec2 n = rr_normal(p, hs, u_radius);
  float side = abs(n.x);
  float e = clamp(1.0 + d / (u_bezel * mix(1.0, u_side.x, side)), 0.0, 1.0);
  vec2 off = -n * mix(1.0, u_side.y, side) * (1.0 - pow(max(1.0 - pow(e, u_edge_shape), 0.0), 1.0 / u_edge_shape));
  gl_FragColor = vec4((off * 127.0 + 128.0) / 255.0, clamp(0.5 - d, 0.0, 1.0), shadow);
}
"#;

pub const GLOSS_FRAGMENT: &str = r#"uniform vec4 u_bar;
uniform float u_radius;
uniform vec4 u_light;
uniform vec3 u_finish;
uniform float u_glow_reach;
vec4 over(vec4 under, vec3 c, float a) { return vec4(under.rgb * (1.0 - a) + c * a, under.a * (1.0 - a) + a); }
void main() {
  vec2 hs = u_bar.zw * 0.5;
  vec2 p = v_px - (u_bar.xy + hs);
  float d = rr(p, hs, u_radius);
  vec2 n = rr_normal(p, hs, u_radius);
  float s = dot(p + hs, vec2(0.7071));
  float span = (u_bar.z + u_bar.w) * 0.7071;
  float sheen = u_finish.y * (mix(0.13, 0.03, clamp(s / 200.0, 0.0, 1.0)) + 0.05 * clamp((s - span + 200.0) / 200.0, 0.0, 1.0));
  float facing = dot(n, u_light.xy);
  float tl = smoothstep(0.0, 0.5, facing);
  float br = smoothstep(0.0, 0.5, -facing);
  float line = smoothstep(-2.5, -0.5, d);
  float band = smoothstep(-5.0, -2.0, d) * (1.0 - line);
  vec4 g = vec4(1.0, 1.0, 1.0, 1.0) * clamp(sheen, 0.0, 1.0);
  g = over(g, vec3(0.43, 0.78, 1.0), clamp(band * 0.5 * tl * u_light.w, 0.0, 1.0));
  g = over(g, vec3(1.0, 0.47, 0.75), clamp(band * 0.28 * br * u_light.w, 0.0, 1.0));
  g = over(g, vec3(1.0), clamp(line * (0.55 * tl + 0.2 * br) * u_finish.x, 0.0, 1.0));
  g = over(g, vec3(1.0), clamp(0.05 * u_finish.z * smoothstep(-u_glow_reach, 0.0, d), 0.0, 1.0));
  float spark = pow(max(facing, 0.0), 6.0) * (smoothstep(-4.0, -0.5, d) + 0.35 * smoothstep(-16.0, 0.0, d)) + 0.5 * pow(max(-facing, 0.0), 6.0) * smoothstep(-4.0, -0.5, d);
  g = over(g, vec3(1.0), clamp(u_light.z * spark, 0.0, 1.0));
  gl_FragColor = g;
}
"#;

pub const BAR_MIDDLE_FRAGMENT: &str = r#"uniform sampler2D u_glass;
uniform sampler2D u_veil;
uniform sampler2D u_gloss;
uniform float u_t;
uniform vec4 u_plate;
uniform vec3 u_tone;
vec3 behind(vec2 uv) {
  if (u_t <= 0.0) return texture2D(u_glass, uv).rgb;
  if (u_t >= 1.0) return texture2D(u_veil, uv).rgb;
  return mix(texture2D(u_glass, uv).rgb, texture2D(u_veil, uv).rgb, u_t);
}
uniform float u_frost;
uniform vec3 u_mag;
uniform float u_clear;
vec4 glazed(vec3 col, vec2 q) {
  col = clamp(mix(vec3(dot(col, vec3(0.2126, 0.7152, 0.0722))), col, u_tone.x) * u_tone.y, 0.0, 1.0) * (1.0 - u_tone.z);
  float a = 1.0;
  if (u_clear > 0.0) { col = vec3(0.0); a = u_tone.z; }
  col = col * (1.0 - u_frost) + u_frost;
  a = a + (1.0 - a) * u_frost;
  vec4 g = texture2D(u_gloss, q);
  return vec4(col * (1.0 - g.a) + g.rgb, a * (1.0 - g.a) + g.a);
}
void main() { gl_FragColor = glazed(behind(v_uv + (u_mag.xy - v_px) * u_mag.z / vec2(1920.0, 1080.0)), (v_px - u_plate.xy) / u_plate.zw); }
"#;

pub const BAR_RIM_FRAGMENT: &str = r#"uniform sampler2D u_glass;
uniform sampler2D u_veil;
uniform sampler2D u_gloss;
uniform float u_t;
uniform vec4 u_plate;
uniform vec3 u_tone;
vec3 behind(vec2 uv) {
  if (u_t <= 0.0) return texture2D(u_glass, uv).rgb;
  if (u_t >= 1.0) return texture2D(u_veil, uv).rgb;
  return mix(texture2D(u_glass, uv).rgb, texture2D(u_veil, uv).rgb, u_t);
}
uniform float u_frost;
uniform vec3 u_mag;
uniform float u_clear;
vec4 glazed(vec3 col, vec2 q) {
  col = clamp(mix(vec3(dot(col, vec3(0.2126, 0.7152, 0.0722))), col, u_tone.x) * u_tone.y, 0.0, 1.0) * (1.0 - u_tone.z);
  float a = 1.0;
  if (u_clear > 0.0) { col = vec3(0.0); a = u_tone.z; }
  col = col * (1.0 - u_frost) + u_frost;
  a = a + (1.0 - a) * u_frost;
  vec4 g = texture2D(u_gloss, q);
  return vec4(col * (1.0 - g.a) + g.rgb, a * (1.0 - g.a) + g.a);
}
uniform sampler2D u_lens;
uniform vec2 u_bend;
void main() {
  vec2 q = (v_px - u_plate.xy) / u_plate.zw;
  vec4 lens = texture2D(u_lens, q);
  if (lens.b <= 0.0) { gl_FragColor = vec4(0.0, 0.0, 0.0, lens.a); return; }
  vec2 off = (lens.rg * 255.0 - 128.0) / 127.0 * u_bend.x / vec2(1920.0, 1080.0);
  vec2 uv = v_uv + (u_mag.xy - v_px) * u_mag.z / vec2(1920.0, 1080.0);
  vec3 col;
  if (u_bend.x == 0.0) col = behind(uv);
  else if (u_bend.y > 0.0) col = vec3(behind(uv + off * (1.0 + u_bend.y)).r, behind(uv + off).g, behind(uv + off * (1.0 - u_bend.y)).b);
  else col = behind(uv + off);
  vec4 c = glazed(col, q);
  gl_FragColor = vec4(c.rgb * lens.b, c.a * lens.b + (1.0 - lens.b) * lens.a);
}
"#;

pub const SHINE_FRAGMENT: &str = r#"uniform vec4 u_box;
uniform float u_alpha;
void main() {
  vec2 r = v_px - u_box.xy;
  float fall = 1.0 - abs(r.x / u_box.z * 2.0 - 1.0);
  gl_FragColor = vec4(u_alpha * fall * (0.9 * (1.0 - smoothstep(0.5, 2.0, r.y)) + 0.2 * fall * max(0.0, 1.0 - r.y / u_box.w)));
}
"#;

pub const TILE_FRAGMENT: &str = r#"uniform sampler2D u_icon;
uniform vec4 u_box;
uniform float u_radius;
uniform vec3 u_bg;
uniform vec3 u_shadow;
uniform float u_focus;
uniform float u_wide;
uniform float u_turn;
uniform vec3 u_cursor;
void main() {
  vec2 hs = u_box.zw * 0.5;
  vec2 center = u_box.xy + hs;
  vec2 p = v_px - center;
  float cs = cos(u_turn), sn = sin(u_turn);
  p = vec2(cs * p.x + sn * p.y, -sn * p.x + cs * p.y);
  float d = rr(p, hs, u_radius);
  float a = clamp(0.5 - d, 0.0, 1.0);
  float shadow = u_shadow.z * (1.0 - smoothstep(-0.6 * u_shadow.y, u_shadow.y, rr(p - vec2(0.0, u_shadow.x), hs, u_radius)));
  if (a <= 0.0) { gl_FragColor = vec4(0.0, 0.0, 0.0, shadow); return; }
  vec2 c_shift = vec2(0.0);
  float hover_here = 0.0;
  float c_spot = 0.0;
  float c_rim = 0.0;
  if (u_cursor.z > 0.5) {
    vec2 c_rel = u_cursor.xy - center;
    float c_in = rr(c_rel, hs, u_radius);
    hover_here = (1.0 - smoothstep(-8.0, 44.0, c_in)) * u_focus;
    vec2 norm_c = clamp(c_rel / max(hs, vec2(1.0)), vec2(-1.0), vec2(1.0));
    c_shift = norm_c * vec2(6.0, 4.0) * hover_here;
    float cdist = length(v_px - u_cursor.xy);
    float spot_r = max(min(u_box.z, u_box.w) * 0.95, 110.0);
    float spot = exp(-(cdist * cdist) / (spot_r * spot_r));
    float core = exp(-(cdist * cdist) / (46.0 * 46.0));
    c_spot = clamp((spot * 0.22 + core * 0.14) * hover_here, 0.0, 0.42);
    c_rim = exp(-(cdist * cdist) / (125.0 * 125.0)) * hover_here;
  }
  vec2 ip = p - c_shift;
  vec3 col = u_bg;
  if (u_wide > 0.5) {
    vec4 icon = texture2D(u_icon, clamp(ip / u_box.zw + 0.5, vec2(0.002), vec2(0.998)));
    col = icon.rgb;
  } else if (abs(ip.x) < hs.y) {
    vec4 icon = texture2D(u_icon, ip / u_box.w + 0.5);
    col = mix(col, icon.rgb, icon.a);
  }
  float g = dot(p, vec2(0.342, 0.940)) / (u_box.z * 0.342 + u_box.w * 0.940) + 0.5;
  float light = g < 0.3 ? mix(0.20, 0.06, g / 0.3) : mix(0.06, 0.0, clamp((g - 0.3) / 0.25, 0.0, 1.0));
  col = mix(col, vec3(1.0), light);
  col *= 1.0 - 0.08 * clamp((g - 0.55) / 0.45, 0.0, 1.0);
  float f = dot(p, vec2(0.906, 0.423)) / (u_box.z * 0.906 + u_box.w * 0.423) + 0.5;
  float lift = f < 0.28 ? mix(0.36, 0.10, f / 0.28) : mix(0.10, 0.0, clamp((f - 0.28) / 0.18, 0.0, 1.0));
  col = mix(col, vec3(1.0), lift * u_focus * (1.0 - 0.5 * hover_here));
  if (c_spot > 0.001) {
    vec3 spot_col = mix(vec3(0.80, 0.92, 1.0), vec3(1.0, 0.99, 0.97), clamp(c_spot * 2.4, 0.0, 1.0));
    col = mix(col, spot_col, c_spot);
  }
  vec2 n = rr_normal(p, hs, u_radius);
  float edge = 1.0 - smoothstep(0.5, 2.2, -d);
  float glow = 1.0 - smoothstep(0.0, 14.0, -d);
  col = mix(col, vec3(1.0), edge * (0.55 * max(-n.y, 0.0) + 0.28 * max(-n.x, 0.0)));
  if (c_rim > 0.001) {
    vec3 rim_col = mix(vec3(0.76, 0.92, 1.0), vec3(1.0), clamp(c_rim * 0.7, 0.0, 1.0));
    col = mix(col, rim_col, clamp(c_rim * (0.72 * edge + 0.16 * glow), 0.0, 0.85));
  }
  col *= 1.0 - 0.18 * edge * max(n.y, 0.0);
  gl_FragColor = vec4(col * a, a + (1.0 - a) * shadow);
}
"#;

pub const PICTURE_FRAGMENT: &str = r#"uniform sampler2D u_tex;
uniform vec4 u_box;
uniform float u_alpha;
void main() { gl_FragColor = texture2D(u_tex, (v_px - u_box.xy) / u_box.zw) * u_alpha; }
"#;

pub const INK_FRAGMENT: &str = r#"uniform sampler2D u_tex;
uniform vec4 u_box;
uniform vec4 u_ink;
void main() { gl_FragColor = vec4(u_ink.rgb, 1.0) * texture2D(u_tex, (v_px - u_box.xy) / u_box.zw).a * u_ink.a; }
"#;

pub const GLASS_FRAGMENT: &str = r#"uniform sampler2D u_glass;
uniform float u_shadow_strength;
uniform vec4 u_box;
uniform vec4 u_look;
uniform vec3 u_tone;
uniform float u_alpha;
uniform vec3 u_bend;
uniform vec4 u_shape;
uniform vec4 u_light;
uniform vec2 u_side;
uniform vec2 u_depth;
uniform vec3 u_cursor;
void main() {
  vec2 hs = u_box.zw * 0.5;
  vec2 center = u_box.xy + hs;
  vec2 p = v_px - center;
  float r = min(u_look.x, min(hs.x, hs.y));
  float d = rr(p, hs, r);
  float a = clamp(0.5 - d, 0.0, 1.0);
  float shadow = u_shadow_strength * (1.0 - smoothstep(-10.0, 18.0, rr(p - vec2(0.0, 8.0), hs, r)));
  if (a <= 0.0) { gl_FragColor = vec4(0.0, 0.0, 0.0, shadow * u_alpha); return; }
  vec2 n = rr_normal(p, hs, r);
  vec3 seen;
  if (u_bend.x == 0.0 && u_shape.y == 0.0) seen = texture2D(u_glass, v_uv).rgb;
  else {
    float bezel = min(u_bend.z, u_depth.x * min(hs.x, hs.y));
    float side = abs(n.x);
    float e = clamp(1.0 + d / (bezel * mix(1.0, u_side.x, side)), 0.0, 1.0);
    float lift = 1.0 - pow(max(1.0 - pow(e, u_shape.x), 0.0), 1.0 / u_shape.x);
    vec2 off = (-n * lift * mix(1.0, u_side.y, side) * u_bend.x * u_depth.y * bezel / u_bend.z - p * u_shape.y) / vec2(1920.0, 1080.0);
    seen = vec3(texture2D(u_glass, v_uv + off * (1.0 + u_bend.y)).r, texture2D(u_glass, v_uv + off).g, texture2D(u_glass, v_uv + off * (1.0 - u_bend.y)).b);
  }
  float grey = dot(seen, vec3(0.299, 0.587, 0.114));
  seen = clamp(mix(vec3(grey), seen, u_tone.x) * u_tone.y, 0.0, 1.0);
  float blur = u_look.y;
  vec3 col = seen * (1.0 - u_tone.z) * blur;
  float alpha = mix(u_tone.z, 1.0, blur);
  float g = dot(p / max(hs, vec2(1.0)), vec2(0.574, 0.819)) * 0.5 + 0.5;
  float sheen = u_look.z * (g < 0.42 ? mix(0.13, 0.03, g / 0.42) : mix(0.03, 0.08, (g - 0.42) / 0.58));
  col = col * (1.0 - sheen) + sheen;
  alpha = alpha + (1.0 - alpha) * sheen;
  col = col * (1.0 - u_shape.z) + u_shape.z;
  alpha = alpha + (1.0 - alpha) * u_shape.z;
  vec2 light_dir = u_light.xy;
  float hover_here = 0.0;
  float c_spot = 0.0;
  float c_rim = 0.0;
  if (u_cursor.z > 0.5) {
    vec2 c_rel = u_cursor.xy - center;
    float c_in = rr(c_rel, hs, r);
    hover_here = 1.0 - smoothstep(-8.0, 56.0, c_in);
    float c_len = length(c_rel);
    if (c_len > 1.0) {
      light_dir = normalize(mix(light_dir, c_rel / c_len, hover_here * 0.62));
    }
    float cdist = length(v_px - u_cursor.xy);
    float spot_r = max(min(u_box.z, u_box.w) * 1.15, 105.0);
    float spot = exp(-(cdist * cdist) / (spot_r * spot_r));
    float core = exp(-(cdist * cdist) / (44.0 * 44.0));
    float prox = 1.0 - smoothstep(0.0, 270.0, cdist);
    c_spot = clamp((spot * 0.24 + core * 0.14) * hover_here + spot * 0.07 * prox, 0.0, 0.45);
    c_rim = exp(-(cdist * cdist) / (135.0 * 135.0)) * (0.35 * prox + 0.65 * hover_here);
  }
  float facing = dot(n, light_dir);
  float band = smoothstep(-5.0, -2.0, d) * (1.0 - smoothstep(-2.5, -0.5, d));
  float prism = u_light.w + 0.55 * c_rim;
  float blue = clamp(band * 0.5 * smoothstep(0.0, 0.5, facing) * prism, 0.0, 1.0);
  float pink = clamp(band * 0.28 * smoothstep(0.0, 0.5, -facing) * prism, 0.0, 1.0);
  col = col * (1.0 - blue) + vec3(0.43, 0.78, 1.0) * blue;
  alpha = alpha + (1.0 - alpha) * blue;
  col = col * (1.0 - pink) + vec3(1.0, 0.47, 0.75) * pink;
  alpha = alpha + (1.0 - alpha) * pink;
  float edge = 1.0 - smoothstep(0.0, 2.2, -d);
  float glow = 1.0 - smoothstep(0.0, 16.0, -d);
  float rim = clamp(u_look.w * (edge * (0.55 * max(facing, 0.0) + 0.25 * max(-facing, 0.0)) + 0.05 * u_shape.w * glow) + c_rim * (0.58 * edge + 0.16 * glow), 0.0, 1.0);
  vec3 rim_col = mix(vec3(1.0), vec3(0.84, 0.94, 1.0), clamp(c_rim * 0.6, 0.0, 1.0));
  col = col * (1.0 - rim) + rim_col * rim;
  alpha = alpha + (1.0 - alpha) * rim;
  float spark = clamp((u_light.z + 0.35 * hover_here) * (pow(max(facing, 0.0), 6.0) * (smoothstep(-4.0, -0.5, d) + 0.35 * glow) + 0.5 * pow(max(-facing, 0.0), 6.0) * smoothstep(-4.0, -0.5, d)), 0.0, 1.0);
  col = col * (1.0 - spark) + spark;
  alpha = alpha + (1.0 - alpha) * spark;
  if (c_spot > 0.001) {
    vec3 spot_col = mix(vec3(0.76, 0.90, 1.0), vec3(1.0, 0.99, 0.97), clamp(c_spot * 2.2, 0.0, 1.0));
    col = col * (1.0 - c_spot) + spot_col * c_spot;
    alpha = alpha + (1.0 - alpha) * c_spot;
  }
  gl_FragColor = vec4(col * a, alpha * a + (1.0 - alpha * a) * shadow) * u_alpha;
}
"#;

pub const DIM_FRAGMENT: &str = r#"uniform float u_alpha;
void main() { gl_FragColor = vec4(0.0, 0.0, 0.0, u_alpha); }
"#;

pub const APERTURE_FRAGMENT: &str = r#"uniform float u_alpha;
uniform float u_open;
uniform float u_soft;
void main() {
  float open = clamp(u_open, 0.0, 1.0);
  if (open <= 0.001) {
    gl_FragColor = vec4(0.0, 0.0, 0.0, u_alpha);
    return;
  }
  if (open >= 0.999) {
    gl_FragColor = vec4(0.0);
    return;
  }
  vec2 p = v_uv - vec2(0.5);
  float d = rr(p, vec2(0.5) * open, 0.14 * open);
  float soft = max(u_soft, 0.001);
  float inside = smoothstep(0.0, soft, d);
  float fade = 1.0 - smoothstep(0.78, 1.0, open);
  gl_FragColor = vec4(0.0, 0.0, 0.0, clamp(u_alpha * inside * fade, 0.0, 1.0));
}
"#;

pub const FILL_FRAGMENT: &str = r#"uniform vec4 u_box;
uniform float u_radius;
uniform vec4 u_ink;
void main() {
  vec2 hs = u_box.zw * 0.5;
  float a = clamp(0.5 - rr(v_px - (u_box.xy + hs), hs, min(u_radius, min(hs.x, hs.y))), 0.0, 1.0);
  gl_FragColor = vec4(u_ink.rgb, 1.0) * u_ink.a * a;
}
"#;

pub const HOVER_GLOW_FRAGMENT: &str = r#"uniform vec4 u_box;
uniform float u_radius;
uniform vec3 u_cursor;
uniform vec2 u_state;
void main() {
  vec2 hs = u_box.zw * 0.5;
  vec2 center = u_box.xy + hs;
  vec2 p = v_px - center;
  float r = min(u_radius, min(hs.x, hs.y));
  float d = rr(p, hs, r);
  float a = clamp(0.5 - d, 0.0, 1.0);
  if (a <= 0.0) { discard; }
  float focused = u_state.x;
  float alpha = u_state.y;
  float edge = 1.0 - smoothstep(0.0, 2.2, -d);
  float inner = 1.0 - smoothstep(0.0, 14.0, -d);
  vec2 n = rr_normal(p, hs, r);
  if (focused > 0.5) {
    // Focused pill: crisp pearl-glass specular sheen tracking cursor
    float top_gloss = smoothstep(hs.y, -hs.y, p.y);
    vec2 spot_center = u_cursor.z > 0.5 ? u_cursor.xy : (center + vec2(-hs.x * 0.35, -hs.y * 0.6));
    float cdist = length(v_px - spot_center);
    float wide = max(u_box.z * 0.28, 150.0);
    float spot = exp(-(cdist * cdist) / (wide * wide));
    float core = exp(-(cdist * cdist) / (68.0 * 68.0));
    float rim_spot = exp(-(cdist * cdist) / (155.0 * 155.0));
    vec2 to_c = spot_center - center;
    float c_len = length(to_c);
    vec2 ldir = c_len > 1.0 ? (to_c / c_len) : vec2(-0.5, -0.86);
    float facing = max(dot(n, ldir), 0.0);
    vec3 tint = mix(vec3(0.80, 0.92, 1.0), vec3(1.0, 1.0, 1.0), clamp(core * 1.4 + 0.4, 0.0, 1.0));
    float sheen = clamp(top_gloss * 0.12 + spot * 0.42 + core * 0.36 + edge * (0.24 + 0.55 * rim_spot + 0.18 * facing) + inner * rim_spot * 0.16, 0.0, 0.92);
    gl_FragColor = vec4(tint * sheen, sheen) * a * alpha;
  } else {
    // Unfocused pill: tight vertically (~1 neighbor), vivid luminous border shimmer
    if (u_cursor.z < 0.5) { discard; }
    vec2 d_ell = vec2((v_px.x - u_cursor.x) * 0.72, (v_px.y - u_cursor.y) * 2.05);
    float edist = length(d_ell);
    float prox = 1.0 - smoothstep(0.0, 185.0, edist);
    if (prox <= 0.001) { discard; }
    float rim_spot = exp(-(edist * edist) / (105.0 * 105.0));
    float body_spot = exp(-(edist * edist) / (130.0 * 130.0));
    float strength = clamp(edge * rim_spot * 0.68 + inner * rim_spot * 0.14 + body_spot * 0.12 * prox, 0.0, 0.72);
    vec3 tint = mix(vec3(0.74, 0.90, 1.0), vec3(1.0, 1.0, 1.0), clamp(rim_spot * 0.75, 0.0, 1.0));
    gl_FragColor = vec4(tint * strength, strength) * a * alpha;
  }
}
"#;

pub const SLIDER_FRAGMENT: &str = r#"uniform vec4 u_box;
uniform vec4 u_slider;
uniform vec3 u_cursor;
void main() {
  vec2 hs = u_box.zw * 0.5;
  vec2 center = u_box.xy + hs;
  vec2 p = v_px - center;
  float r = min(hs.x, hs.y);
  float d = rr(p, hs, r);
  float inside = clamp(0.5 - d, 0.0, 1.0);
  if (inside <= 0.0) { discard; }
  float fill = clamp(u_slider.x, 0.0, 1.0);
  float focus = clamp(u_slider.y, 0.0, 1.0);
  float pulse = clamp(u_slider.z, 0.0, 1.0);
  float alpha = u_slider.w;
  float lx = v_px.x - u_box.x;
  float ly = (v_px.y - u_box.y) / max(u_box.w, 1.0);
  float fx = fill * u_box.z;
  float in_fill = smoothstep(fx + 1.2, fx - 1.2, lx);
  float t = clamp(lx / max(fx, 1.0), 0.0, 1.0);
  // Warm sunlit champagne-white -> brilliant pure white glass energy fill
  vec3 warm = mix(vec3(1.0, 0.92, 0.78), vec3(1.0, 0.99, 0.96), smoothstep(0.0, 1.0, t * 0.65 + fill * 0.35));
  float top_sheen = pow(clamp(1.0 - ly, 0.0, 1.0), 2.2) * 0.24;
  float bot_depth = smoothstep(0.55, 1.0, ly) * 0.08;
  float body_a = mix(0.24, 0.42, t) + top_sheen - bot_depth;
  // Inner rim along filled portion
  float rim = (1.0 - smoothstep(0.0, 2.2, -d)) * (0.45 + 0.25 * (1.0 - ly));
  float inner_glow = (1.0 - smoothstep(0.0, 16.0, -d)) * 0.11;
  // Radiant liquid meniscus at the moving tip
  float dist_tip = abs(lx - fx);
  float tip_core = exp(-(dist_tip * dist_tip) / (5.0 * 5.0)) * step(0.015, fill) * (0.48 + 0.42 * pulse);
  float tip_bloom = exp(-(dist_tip * dist_tip) / (30.0 * 30.0)) * step(0.015, fill) * (0.18 + 0.28 * pulse);
  // Energy wave on scroll pulse
  float wave = pulse * 0.18 * (0.4 + 0.6 * t);
  // Cursor glint along the slider
  float c_glint = 0.0;
  if (u_cursor.z > 0.5) {
    float cdist = length(v_px - u_cursor.xy);
    c_glint = exp(-(cdist * cdist) / (75.0 * 75.0)) * 0.16 * focus;
  }
  float fill_strength = clamp((body_a + rim + inner_glow + wave) * in_fill + tip_core * in_fill + tip_bloom * (0.75 * in_fill + 0.25) + c_glint, 0.0, 0.95);
  // Subtle cast shadow right past the fill meniscus
  float past = lx - fx;
  float shadow = (1.0 - in_fill) * step(0.02, fill) * exp(-max(past, 0.0) / 10.0) * 0.22;
  vec3 col = mix(warm, vec3(1.0, 0.98, 0.92), clamp(tip_core + rim + pulse * 0.5, 0.0, 1.0));
  float out_a = (fill_strength + shadow * (1.0 - fill_strength)) * inside * alpha;
  vec3 out_rgb = col * fill_strength * inside * alpha;
  gl_FragColor = vec4(out_rgb, out_a);
}
"#;

pub const SPIN_FRAGMENT: &str = r#"uniform vec4 u_box;
uniform float u_width;
uniform float u_turn;
void main() {
  vec2 p = v_px - (u_box.xy + u_box.zw * 0.5);
  float mid = u_box.z * 0.5 - u_width * 0.5;
  float a = clamp(u_width * 0.5 + 0.5 - abs(length(p) - mid), 0.0, 1.0);
  float angle = atan(p.y, p.x) + 1.5708 - u_turn;
  angle = mod(angle + 3.14159, 6.28318) - 3.14159;
  float lit = mix(0.25, 1.0, clamp((0.7854 - abs(angle)) * mid + 0.5, 0.0, 1.0));
  gl_FragColor = vec4(a * lit);
}
"#;

pub const LIQUID_SHAPES: usize = 8;

pub const LIQUID_FRAGMENT: &str = r#"#define N 8
uniform sampler2D u_glass;
uniform float u_shadow_strength;
uniform vec4 u_box[N];
uniform vec4 u_drop[N];
uniform vec4 u_kind[N];
uniform vec4 u_blob[2];
uniform float u_count;
uniform vec4 u_join;
uniform vec4 u_look;
uniform vec3 u_tone;
uniform vec3 u_bend;
uniform vec4 u_shape;
uniform vec4 u_light;
uniform vec2 u_side;
uniform vec3 u_cursor;
float uneven(vec2 p, float r1, float r2, float h) {
  if (h <= abs(r1 - r2) + 0.01) return min(length(p) - r1, length(p - vec2(0.0, h)) - r2);
  p.x = abs(p.x);
  float b = (r1 - r2) / h;
  float a = sqrt(1.0 - b * b);
  float k = dot(p, vec2(-b, a));
  if (k < 0.0) return length(p) - r1;
  if (k > a * h) return length(p - vec2(0.0, h)) - r2;
  return dot(p, vec2(a, b)) - r1;
}
float smin(float a, float b, float k) {
  float h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
  return mix(b, a, h) - k * h * (1.0 - h);
}
float lump(vec2 q, vec2 hb, float r, float ang, float tl, float pointy) {
  vec2 e = vec2(cos(ang), sin(ang));
  float ext = abs(e.x) * hb.x + abs(e.y) * hb.y;
  vec2 qq = q - e * max(ext - r, 0.0);
  vec2 qt = vec2(dot(qq, vec2(e.y, -e.x)), dot(qq, e));
  if (pointy > 0.5) {
    float r1 = r * (1.0 - 0.1 * clamp(tl / r, 0.0, 1.0));
    float r2 = max(r * (1.0 - u_join.z * clamp(tl / (0.6 * r), 0.0, 1.0)), 2.5);
    return uneven(qt, r1, r2, tl * 1.8);
  }
  return uneven(qt, r * (1.0 - 0.05 * clamp(tl / r, 0.0, 1.0)), r * (1.0 + 0.14 * clamp(tl / r, 0.0, 1.5)), tl);
}
float one(vec2 p, int i) {
  vec4 b = u_box[i];
  vec4 dr = u_drop[i];
  vec2 q = p - b.xy;
  float rr0 = min(b.z, b.w);
  float d = rr(q, b.zw, u_kind[i].w > 0.0 ? min(u_kind[i].w, rr0) : rr0);
  if (dr.y > 0.05) d = smin(d, lump(q, b.zw, rr0, dr.x, dr.y, 1.0), 5.0);
  if (dr.w > 0.05) d = smin(d, lump(q, b.zw, rr0, dr.z, dr.w, 0.0), 5.0);
  return d;
}
float field(vec2 p) {
  float other = 1e5;
  float list = 1e5;
  for (int i = 0; i < N; i++) {
    if (float(i) >= u_count) break;
    float d = one(p, i);
    if (u_kind[i].z > 0.5) list = smin(list, d, u_join.y); else other = min(other, d);
  }
  float d = min(other, list);
  if (u_blob[0].z > 0.05) d = smin(d, length(p - u_blob[0].xy) - u_blob[0].z, u_join.x);
  if (u_blob[1].z > 0.05) d = smin(d, length(p - u_blob[1].xy) - u_blob[1].z, u_join.x);
  return d;
}
void main() {
  float d = field(v_px);
  float ws = 1e-4;
  float fs = 0.0;
  float as = 0.0;
  vec2 centre = u_box[0].xy;
  vec2 hs = u_box[0].zw;
  float best = 1e5;
  for (int i = 0; i < N; i++) {
    if (float(i) >= u_count) break;
    vec4 b = u_box[i];
    float di = rr(v_px - b.xy, b.zw, min(b.z, b.w));
    float w = exp(-max(di, 0.0) / 6.0);
    ws += w; fs += w * u_kind[i].x; as += w * u_kind[i].y;
    if (di < best) { best = di; centre = b.xy; hs = b.zw; }
  }
  float f = fs / ws;
  float fade = as / ws;
  float a = clamp(0.5 - d, 0.0, 1.0);
  float shadow = u_shadow_strength * (1.0 - smoothstep(-10.0, 18.0, field(v_px - vec2(0.0, 8.0))));
  if (a <= 0.0) { gl_FragColor = vec4(0.0, 0.0, 0.0, shadow * fade); return; }
  float e = 0.75;
  vec2 n = normalize(vec2(field(v_px + vec2(e, 0.0)) - field(v_px - vec2(e, 0.0)), field(v_px + vec2(0.0, e)) - field(v_px - vec2(0.0, e))) + 1e-5);
  vec2 p = v_px - centre;
  vec3 seen;
  if (u_bend.x == 0.0 && u_shape.y == 0.0) seen = texture2D(u_glass, v_uv).rgb;
  else {
    float bezel = min(u_bend.z, 0.5 * min(hs.x, hs.y));
    float side = abs(n.x);
    float edge_in = clamp(1.0 + d / (bezel * mix(1.0, u_side.x, side)), 0.0, 1.0);
    float lift = 1.0 - pow(max(1.0 - pow(edge_in, u_shape.x), 0.0), 1.0 / u_shape.x);
    vec2 off = (-n * lift * mix(1.0, u_side.y, side) * u_bend.x * bezel / u_bend.z - p * u_shape.y) / vec2(1920.0, 1080.0);
    seen = vec3(texture2D(u_glass, v_uv + off * (1.0 + u_bend.y)).r, texture2D(u_glass, v_uv + off).g, texture2D(u_glass, v_uv + off * (1.0 - u_bend.y)).b);
  }
  float grey = dot(seen, vec3(0.299, 0.587, 0.114));
  seen = clamp(mix(vec3(grey), seen, u_tone.x) * u_tone.y, 0.0, 1.0);
  float blur = u_look.y > 0.5 ? 1.0 : (u_look.y < -0.5 ? 0.0 : f);
  vec3 col = seen * (1.0 - u_tone.z) * blur;
  float alpha = mix(u_tone.z, 1.0, blur);
  float g = dot(p / max(hs, vec2(1.0)), vec2(0.574, 0.819)) * 0.5 + 0.5;
  float sheen = u_look.z * (1.0 + 1.6 * f) * (g < 0.42 ? mix(0.13, 0.03, g / 0.42) : mix(0.03, 0.08, (g - 0.42) / 0.58));
  col = col * (1.0 - sheen) + sheen;
  alpha = alpha + (1.0 - alpha) * sheen;
  col = col * (1.0 - u_shape.z) + u_shape.z;
  alpha = alpha + (1.0 - alpha) * u_shape.z;
  vec2 light_dir = u_light.xy;
  float c_spot = 0.0;
  float c_rim = 0.0;
  if (u_cursor.z > 0.5) {
    vec2 c_rel = u_cursor.xy - centre;
    float c_len = length(c_rel);
    float hover_here = 1.0 - smoothstep(-8.0, 48.0, rr(c_rel, hs, min(hs.x, hs.y)));
    if (c_len > 1.0) {
      light_dir = normalize(mix(light_dir, c_rel / c_len, hover_here * 0.6));
    }
    float cdist = length(v_px - u_cursor.xy);
    float spot_r = max(min(hs.x, hs.y) * 2.1, 80.0);
    float spot = exp(-(cdist * cdist) / (spot_r * spot_r));
    float prox = 1.0 - smoothstep(0.0, 200.0, cdist);
    c_spot = clamp(spot * 0.28 * hover_here + spot * 0.06 * prox, 0.0, 0.38);
    c_rim = exp(-(cdist * cdist) / (110.0 * 110.0)) * (0.35 * prox + 0.65 * hover_here);
  }
  float facing = dot(n, light_dir);
  float band = smoothstep(-5.0, -2.0, d) * (1.0 - smoothstep(-2.5, -0.5, d));
  float prism = u_light.w + 0.5 * c_rim;
  float blue = clamp(band * 0.5 * smoothstep(0.0, 0.5, facing) * prism, 0.0, 1.0);
  float pink = clamp(band * 0.28 * smoothstep(0.0, 0.5, -facing) * prism, 0.0, 1.0);
  col = col * (1.0 - blue) + vec3(0.43, 0.78, 1.0) * blue;
  alpha = alpha + (1.0 - alpha) * blue;
  col = col * (1.0 - pink) + vec3(1.0, 0.47, 0.75) * pink;
  alpha = alpha + (1.0 - alpha) * pink;
  float edge = 1.0 - smoothstep(0.0, 2.0, -d);
  float glow = 1.0 - smoothstep(0.0, 14.0, -d);
  float rim = clamp(u_look.w * (1.0 + 0.6 * f) * (edge * (0.55 * max(facing, 0.0) + 0.25 * max(-facing, 0.0)) + 0.05 * u_shape.w * glow) + c_rim * (0.55 * edge + 0.14 * glow), 0.0, 1.0);
  col = col * (1.0 - rim) + rim;
  alpha = alpha + (1.0 - alpha) * rim;
  float spark = clamp(u_light.z * (pow(max(facing, 0.0), 6.0) * (smoothstep(-4.0, -0.5, d) + 0.35 * glow) + 0.5 * pow(max(-facing, 0.0), 6.0) * smoothstep(-4.0, -0.5, d)), 0.0, 1.0);
  col = col * (1.0 - spark) + spark;
  alpha = alpha + (1.0 - alpha) * spark;
  if (c_spot > 0.001) {
    vec3 spot_col = mix(vec3(0.76, 0.90, 1.0), vec3(1.0, 0.99, 0.97), clamp(c_spot * 2.4, 0.0, 1.0));
    col = col * (1.0 - c_spot) + spot_col * c_spot;
    alpha = alpha + (1.0 - alpha) * c_spot;
  }
  gl_FragColor = vec4(col * a, alpha * a + (1.0 - alpha * a) * shadow) * fade;
}
"#;
