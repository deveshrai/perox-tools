//! The OpenGL renderer: draws a view into a texture on the window's own GL context
//! (Slint's femtovg renderer on desktops, Skia on Android), which the window then shows
//! as an image. Works with OpenGL ES 2 and 3 and desktop OpenGL (legacy or core), and
//! leaves the GL state as it found it, since Slint's renderer shares the context.
//!
//! OpenGL calls are `unsafe`: they run only in Slint's rendering notifier, with the
//! window's context current.
#![allow(unsafe_code)]

use std::collections::HashMap;
use std::num::NonZeroU32;

use glow::HasContext;

use super::frame::Frame;
use super::scene::{Item, Rgba};

struct Prog {
    p: glow::Program,
    mvp: Option<glow::UniformLocation>,
    view: Option<glow::UniformLocation>,
    nmat: Option<glow::UniformLocation>,
    size: Option<glow::UniformLocation>,
    max: Option<glow::UniformLocation>,
    flat: Option<glow::UniformLocation>,
    vp: Option<glow::UniformLocation>,
}

struct GpuItem {
    version: u64,
    vbo: glow::Buffer,
    ibo: Option<glow::Buffer>,
    /// Indices (or vertices, without an index buffer).
    count: i32,
    index_type: u32,
}

struct Target {
    fbo: glow::Framebuffer,
    tex: [glow::Texture; 2],
    depth: glow::Renderbuffer,
    w: i32,
    h: i32,
    next: usize,
}

pub(crate) struct Gl {
    gl: glow::Context,
    es: bool,
    vao: Option<glow::VertexArray>,
    u32_indices: bool,
    depth24: bool,
    mesh: Prog,
    points: Prog,
    flat: Prog,
    lines: Prog,
    max_point: f32,
    items: HashMap<u64, GpuItem>,
    targets: HashMap<u64, Target>,
    scratch: glow::Buffer,
}

const MESH_VS: &str = "
attribute vec3 a_pos; attribute vec3 a_nrm; attribute vec4 a_col;
uniform mat4 u_mvp; uniform mat4 u_view; uniform mat3 u_nmat;
varying vec3 v_n; varying vec3 v_p; varying vec4 v_col;
void main() {
    vec4 vp = u_view * vec4(a_pos, 1.0);
    v_p = vp.xyz; v_n = u_nmat * a_nrm; v_col = a_col;
    gl_Position = u_mvp * vec4(a_pos, 1.0);
}";

const MESH_FS: &str = "
varying vec3 v_n; varying vec3 v_p; varying vec4 v_col;
void main() {
    vec3 v = normalize(-v_p);
    vec3 n = normalize(v_n);
    if (dot(n, v) < 0.0) n = -n;
    vec3 key = normalize(vec3(-0.37, 0.55, 0.75));
    vec3 fill = normalize(vec3(0.6, -0.25, 0.45));
    float d = max(dot(n, key), 0.0) * 0.72 + max(dot(n, fill), 0.0) * 0.22;
    float s = pow(max(dot(n, normalize(key + v)), 0.0), 40.0) * 0.28;
    float rim = pow(1.0 - max(dot(n, v), 0.0), 3.0) * 0.08;
    gl_FragColor = vec4(min(v_col.rgb * (0.26 + d) + s + rim, vec3(1.0)), v_col.a);
}";

const POINT_VS: &str = "
attribute vec3 a_pos; attribute vec4 a_col;
uniform mat4 u_mvp; uniform float u_size; uniform float u_max;
varying vec4 v_col;
void main() {
    gl_Position = u_mvp * vec4(a_pos, 1.0);
    gl_PointSize = clamp(u_size / gl_Position.w, 1.0, u_max);
    v_col = a_col;
}";

const POINT_FS: &str = "
varying vec4 v_col; uniform float u_flat;
void main() {
    vec2 p = gl_PointCoord * 2.0 - 1.0;
    float r2 = dot(p, p);
    if (r2 > 1.0) discard;
    if (u_flat > 0.5) { gl_FragColor = v_col; return; }
    vec3 n = vec3(p.x, -p.y, sqrt(1.0 - r2));
    vec3 key = normalize(vec3(-0.37, 0.55, 0.75));
    float d = max(dot(n, key), 0.0);
    float s = pow(max(dot(n, normalize(key + vec3(0.0, 0.0, 1.0))), 0.0), 32.0) * 0.3;
    gl_FragColor = vec4(v_col.rgb * (0.35 + 0.65 * d) + s, v_col.a);
}";

/// Lines as strips of two triangles, a set width in pixels on any GPU (core OpenGL
/// draws only 1-pixel lines). Each corner knows its own end, the other end and its side.
const LINE_VS: &str = "
attribute vec3 a_pos; attribute vec4 a_col; attribute vec3 a_nrm; attribute float a_side;
uniform mat4 u_mvp; uniform float u_size; uniform vec2 u_vp;
varying vec4 v_col;
void main() {
    vec4 a = u_mvp * vec4(a_pos, 1.0);
    vec4 b = u_mvp * vec4(a_nrm, 1.0);
    float e = 1e-4;
    if (a.w < e) a = mix(b, a, (b.w - e) / (b.w - a.w));
    if (b.w < e) b = mix(a, b, (a.w - e) / (a.w - b.w));
    vec2 sa = a.xy / a.w * u_vp * 0.5;
    vec2 sb = b.xy / b.w * u_vp * 0.5;
    vec2 d = sb - sa;
    float l = length(d);
    d = l > 1e-6 ? d / l : vec2(1.0, 0.0);
    vec2 n = vec2(-d.y, d.x);
    a.xy += n * a_side * u_size / (u_vp * 0.5) * a.w;
    gl_Position = a;
    v_col = a_col;
}";

const FLAT_VS: &str = "
attribute vec3 a_pos; attribute vec4 a_col;
uniform mat4 u_mvp;
varying vec4 v_col;
void main() { gl_Position = u_mvp * vec4(a_pos, 1.0); v_col = a_col; }";

const FLAT_FS: &str = "
varying vec4 v_col;
void main() { gl_FragColor = v_col; }";

/// What Slint's renderer had set, put back afterwards.
struct Saved {
    fbo: Option<glow::Framebuffer>,
    rbo: Option<glow::Renderbuffer>,
    viewport: [i32; 4],
    enabled: Vec<(u32, bool)>,
    blend: [i32; 6],
    depth_func: i32,
    depth_mask: bool,
    color_mask: [bool; 4],
    clear_color: [f32; 4],
    clear_depth: f32,
    program: Option<glow::Program>,
    array_buffer: Option<glow::Buffer>,
    element_buffer: Option<glow::Buffer>,
    vao: Option<glow::VertexArray>,
    active_texture: i32,
    texture: Option<glow::Texture>,
    attribs: [bool; 4],
    line_width: f32,
}

const POINT_SPRITE: u32 = 0x8861;
const PROGRAM_POINT_SIZE: u32 = 0x8642;

impl Gl {
    /// # Safety
    /// The window's GL context must be current (it is, in Slint's rendering notifier).
    pub unsafe fn new(gl: glow::Context) -> Result<Gl, String> {
        unsafe {
            let v = gl.version().clone();
            let es = v.is_embedded;
            let modern = v.major >= 3;
            let core = !es && (v.major > 3 || (v.major == 3 && v.minor >= 2)) && {
                // CONTEXT_PROFILE_MASK: bit 1 is core.
                gl.get_parameter_i32(0x9126) & 1 != 0
            };
            let ext = gl.supported_extensions();
            let has = |e: &str| ext.contains(e);
            let vao =
                if modern || has("GL_ARB_vertex_array_object") || has("GL_OES_vertex_array_object")
                {
                    gl.create_vertex_array().ok()
                } else {
                    None
                };
            let u32_indices = !es || modern || has("GL_OES_element_index_uint");
            let depth24 = !es || modern || has("GL_OES_depth24");
            let (vs_head, fs_head) = if es {
                (
                    "#version 100\n".to_owned(),
                    "#version 100\n#ifdef GL_FRAGMENT_PRECISION_HIGH\nprecision highp float;\n#else\nprecision mediump float;\n#endif\n".to_owned(),
                )
            } else if core {
                (
                    "#version 150\n#define attribute in\n#define varying out\n".to_owned(),
                    "#version 150\n#define varying in\nout vec4 frag_color;\n#define gl_FragColor frag_color\n".to_owned(),
                )
            } else {
                ("#version 120\n".to_owned(), "#version 120\n".to_owned())
            };
            let build = |vs: &str, fs: &str| -> Result<Prog, String> {
                let p = gl.create_program()?;
                let mut shaders = Vec::new();
                for (kind, src) in [
                    (glow::VERTEX_SHADER, format!("{vs_head}{vs}")),
                    (glow::FRAGMENT_SHADER, format!("{fs_head}{fs}")),
                ] {
                    let s = gl.create_shader(kind)?;
                    gl.shader_source(s, &src);
                    gl.compile_shader(s);
                    if !gl.get_shader_compile_status(s) {
                        return Err(gl.get_shader_info_log(s));
                    }
                    gl.attach_shader(p, s);
                    shaders.push(s);
                }
                gl.bind_attrib_location(p, 0, "a_pos");
                gl.bind_attrib_location(p, 1, "a_col");
                gl.bind_attrib_location(p, 2, "a_nrm");
                gl.bind_attrib_location(p, 3, "a_side");
                gl.link_program(p);
                for s in shaders {
                    gl.detach_shader(p, s);
                    gl.delete_shader(s);
                }
                if !gl.get_program_link_status(p) {
                    return Err(gl.get_program_info_log(p));
                }
                let u = |n: &str| gl.get_uniform_location(p, n);
                Ok(Prog {
                    p,
                    mvp: u("u_mvp"),
                    view: u("u_view"),
                    nmat: u("u_nmat"),
                    size: u("u_size"),
                    max: u("u_max"),
                    flat: u("u_flat"),
                    vp: u("u_vp"),
                })
            };
            let mesh = build(MESH_VS, MESH_FS)?;
            let points = build(POINT_VS, POINT_FS)?;
            let flat = build(FLAT_VS, FLAT_FS)?;
            let lines = build(LINE_VS, FLAT_FS)?;
            let scratch = gl.create_buffer()?;
            let mut pr = [1.0f32, 64.0];
            gl.get_parameter_f32_slice(glow::ALIASED_POINT_SIZE_RANGE, &mut pr);
            Ok(Gl {
                gl,
                es,
                vao,
                u32_indices,
                depth24,
                mesh,
                points,
                flat,
                lines,
                max_point: pr[1].max(1.0),
                items: HashMap::new(),
                targets: HashMap::new(),
                scratch,
            })
        }
    }

    pub fn describe(&self) -> String {
        let v = self.gl.version();
        format!(
            "OpenGL{} {}.{}",
            if v.is_embedded { " ES" } else { "" },
            v.major,
            v.minor
        )
    }

    unsafe fn save(&self) -> Saved {
        unsafe {
            let gl = &self.gl;
            let mut viewport = [0; 4];
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
            let mut caps = vec![
                glow::DEPTH_TEST,
                glow::BLEND,
                glow::CULL_FACE,
                glow::SCISSOR_TEST,
                glow::STENCIL_TEST,
            ];
            if !self.es {
                caps.extend([PROGRAM_POINT_SIZE, POINT_SPRITE]);
            }
            let enabled = caps.into_iter().map(|c| (c, gl.is_enabled(c))).collect();
            let blend = [
                glow::BLEND_SRC_RGB,
                glow::BLEND_DST_RGB,
                glow::BLEND_SRC_ALPHA,
                glow::BLEND_DST_ALPHA,
                glow::BLEND_EQUATION_RGB,
                glow::BLEND_EQUATION_ALPHA,
            ]
            .map(|p| gl.get_parameter_i32(p));
            let mut cc = [0.0; 4];
            gl.get_parameter_f32_slice(glow::COLOR_CLEAR_VALUE, &mut cc);
            let vao = if self.vao.is_some() {
                gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING)
            } else {
                None
            };
            let attribs = [0, 1, 2, 3].map(|i| {
                let mut v = [0.0f32; 4];
                gl.get_vertex_attrib_parameter_f32_slice(
                    i,
                    glow::VERTEX_ATTRIB_ARRAY_ENABLED,
                    &mut v,
                );
                v[0] != 0.0
            });
            let active_texture = gl.get_parameter_i32(glow::ACTIVE_TEXTURE);
            gl.active_texture(glow::TEXTURE0);
            Saved {
                fbo: gl.get_parameter_framebuffer(glow::FRAMEBUFFER_BINDING),
                rbo: gl.get_parameter_renderbuffer(glow::RENDERBUFFER_BINDING),
                viewport,
                enabled,
                blend,
                depth_func: gl.get_parameter_i32(glow::DEPTH_FUNC),
                depth_mask: gl.get_parameter_bool(glow::DEPTH_WRITEMASK),
                color_mask: gl.get_parameter_bool_array::<4>(glow::COLOR_WRITEMASK),
                clear_color: cc,
                clear_depth: gl.get_parameter_f32(glow::DEPTH_CLEAR_VALUE),
                program: gl.get_parameter_program(glow::CURRENT_PROGRAM),
                array_buffer: gl.get_parameter_buffer(glow::ARRAY_BUFFER_BINDING),
                element_buffer: gl.get_parameter_buffer(glow::ELEMENT_ARRAY_BUFFER_BINDING),
                vao,
                active_texture,
                texture: gl.get_parameter_texture(glow::TEXTURE_BINDING_2D),
                attribs,
                line_width: gl.get_parameter_f32(glow::LINE_WIDTH),
            }
        }
    }

    unsafe fn restore(&self, s: Saved) {
        unsafe {
            let gl = &self.gl;
            if self.vao.is_none() {
                for (i, on) in s.attribs.iter().enumerate() {
                    if *on {
                        gl.enable_vertex_attrib_array(i as u32);
                    } else {
                        gl.disable_vertex_attrib_array(i as u32);
                    }
                }
                gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, s.element_buffer);
            } else {
                gl.bind_vertex_array(s.vao);
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, s.array_buffer);
            gl.bind_framebuffer(glow::FRAMEBUFFER, s.fbo);
            gl.bind_renderbuffer(glow::RENDERBUFFER, s.rbo);
            gl.viewport(s.viewport[0], s.viewport[1], s.viewport[2], s.viewport[3]);
            for (cap, on) in s.enabled {
                if on {
                    gl.enable(cap);
                } else {
                    gl.disable(cap);
                }
            }
            let b = s.blend.map(|v| v as u32);
            gl.blend_func_separate(b[0], b[1], b[2], b[3]);
            gl.blend_equation_separate(b[4], b[5]);
            gl.depth_func(s.depth_func as u32);
            gl.depth_mask(s.depth_mask);
            gl.color_mask(
                s.color_mask[0],
                s.color_mask[1],
                s.color_mask[2],
                s.color_mask[3],
            );
            gl.clear_color(
                s.clear_color[0],
                s.clear_color[1],
                s.clear_color[2],
                s.clear_color[3],
            );
            gl.clear_depth_f32(s.clear_depth);
            gl.use_program(s.program);
            gl.bind_texture(glow::TEXTURE_2D, s.texture);
            gl.active_texture(s.active_texture as u32);
            gl.line_width(s.line_width);
        }
    }

    fn target(&mut self, key: u64, w: i32, h: i32) -> Result<(), String> {
        let gl = &self.gl;
        if let Some(t) = self.targets.get(&key)
            && t.w == w
            && t.h == h
        {
            return Ok(());
        }
        unsafe {
            if let Some(old) = self.targets.remove(&key) {
                gl.delete_framebuffer(old.fbo);
                gl.delete_texture(old.tex[0]);
                gl.delete_texture(old.tex[1]);
                gl.delete_renderbuffer(old.depth);
            }
            let make_tex = || -> Result<glow::Texture, String> {
                let t = gl.create_texture()?;
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA as i32,
                    w,
                    h,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MIN_FILTER,
                    glow::LINEAR as i32,
                );
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MAG_FILTER,
                    glow::LINEAR as i32,
                );
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_WRAP_S,
                    glow::CLAMP_TO_EDGE as i32,
                );
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_WRAP_T,
                    glow::CLAMP_TO_EDGE as i32,
                );
                Ok(t)
            };
            let tex = [make_tex()?, make_tex()?];
            let depth = gl.create_renderbuffer()?;
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(depth));
            let fmt = if self.depth24 {
                glow::DEPTH_COMPONENT24
            } else {
                glow::DEPTH_COMPONENT16
            };
            gl.renderbuffer_storage(glow::RENDERBUFFER, fmt, w, h);
            let fbo = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_renderbuffer(
                glow::FRAMEBUFFER,
                glow::DEPTH_ATTACHMENT,
                glow::RENDERBUFFER,
                Some(depth),
            );
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(tex[0]),
                0,
            );
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("framebuffer incomplete ({status:#x})"));
            }
            self.targets.insert(
                key,
                Target {
                    fbo,
                    tex,
                    depth,
                    w,
                    h,
                    next: 0,
                },
            );
        }
        Ok(())
    }

    /// Uploads an item's vertices if they're new or changed.
    fn upload(&mut self, id: u64, version: u64, item: &Item) -> Result<(), String> {
        if self.items.get(&id).is_some_and(|g| g.version == version) {
            return Ok(());
        }
        let gl = &self.gl;
        unsafe {
            if let Some(old) = self.items.remove(&id) {
                gl.delete_buffer(old.vbo);
                if let Some(i) = old.ibo {
                    gl.delete_buffer(i);
                }
            }
            let mut bytes: Vec<u8> = Vec::new();
            let push_v = |b: &mut Vec<u8>, p: [f32; 3]| {
                for x in p {
                    b.extend(x.to_le_bytes());
                }
            };
            let (count, ibo, index_type) = match item {
                Item::Mesh(m) => {
                    // pos (12) col (4) nrm (12): 28 bytes.
                    let n = m.positions.len();
                    let vert = |b: &mut Vec<u8>, i: usize| {
                        push_v(b, m.positions[i]);
                        b.extend(m.colors.get(i).unwrap_or(&m.color));
                        push_v(b, *m.normals.get(i).unwrap_or(&[0.0, 0.0, 1.0]));
                    };
                    let idx: Vec<u32> = m
                        .indices
                        .iter()
                        .copied()
                        .filter(|i| (*i as usize) < n)
                        .collect();
                    let idx = &idx[..idx.len() / 3 * 3];
                    if n <= 65_536 || self.u32_indices {
                        bytes.reserve(n * 28);
                        for i in 0..n {
                            vert(&mut bytes, i);
                        }
                        let ibo = gl.create_buffer()?;
                        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ibo));
                        let (ib, ty): (Vec<u8>, u32) = if n <= 65_536 {
                            (
                                idx.iter().flat_map(|i| (*i as u16).to_le_bytes()).collect(),
                                glow::UNSIGNED_SHORT,
                            )
                        } else {
                            (
                                idx.iter().flat_map(|i| i.to_le_bytes()).collect(),
                                glow::UNSIGNED_INT,
                            )
                        };
                        gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &ib, glow::STATIC_DRAW);
                        (idx.len() as i32, Some(ibo), ty)
                    } else {
                        // No 32-bit indices: every corner its own vertex.
                        bytes.reserve(idx.len() * 28);
                        for i in idx {
                            vert(&mut bytes, *i as usize);
                        }
                        (idx.len() as i32, None, 0)
                    }
                }
                Item::Points(p) => {
                    for (i, q) in p.positions.iter().enumerate() {
                        push_v(&mut bytes, *q);
                        bytes.extend(p.colors.get(i).unwrap_or(&p.color));
                    }
                    (p.positions.len() as i32, None, 0)
                }
                Item::Lines(l) => {
                    // pos (12) col (4) other end (12) side (4): 32 bytes, six a segment.
                    // At the far end the direction is reversed, and so is the side.
                    let mut n = 0;
                    for (k, s) in l.positions.as_chunks::<2>().0.iter().enumerate() {
                        let ca = *l.colors.get(2 * k).unwrap_or(&l.color);
                        let cb = *l.colors.get(2 * k + 1).unwrap_or(&l.color);
                        let a_up = (s[0], ca, s[1], 1.0f32);
                        let a_dn = (s[0], ca, s[1], -1.0f32);
                        let b_up = (s[1], cb, s[0], -1.0f32);
                        let b_dn = (s[1], cb, s[0], 1.0f32);
                        for (p, c, o, side) in [a_up, a_dn, b_dn, a_up, b_dn, b_up] {
                            push_v(&mut bytes, p);
                            bytes.extend(c);
                            push_v(&mut bytes, o);
                            bytes.extend(side.to_le_bytes());
                        }
                        n += 6;
                    }
                    (n, None, 0)
                }
            };
            let vbo = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
            self.items.insert(
                id,
                GpuItem {
                    version,
                    vbo,
                    ibo,
                    count,
                    index_type,
                },
            );
        }
        Ok(())
    }

    /// Forgets items no longer shown.
    pub fn retain(&mut self, live: &dyn Fn(u64) -> bool) {
        let gone: Vec<u64> = self.items.keys().copied().filter(|k| !live(*k)).collect();
        for k in gone {
            if let Some(g) = self.items.remove(&k) {
                unsafe {
                    self.gl.delete_buffer(g.vbo);
                    if let Some(i) = g.ibo {
                        self.gl.delete_buffer(i);
                    }
                }
            }
        }
    }

    /// The attributes of a line strip buffer (see `upload`).
    unsafe fn line_attribs(&self, vbo: glow::Buffer) {
        unsafe {
            let gl = &self.gl;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            for (i, size, ty, norm, off) in [
                (0, 3, glow::FLOAT, false, 0),
                (1, 4, glow::UNSIGNED_BYTE, true, 12),
                (2, 3, glow::FLOAT, false, 16),
                (3, 1, glow::FLOAT, false, 28),
            ] {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_pointer_f32(i, size, ty, norm, 32, off);
            }
        }
    }

    /// Points to the attributes of a buffer laid out as pos, colour (and normal).
    unsafe fn attribs(&self, vbo: glow::Buffer, normals: bool) {
        unsafe {
            let gl = &self.gl;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let stride = if normals { 28 } else { 16 };
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 4, glow::UNSIGNED_BYTE, true, stride, 12);
            gl.disable_vertex_attrib_array(3);
            if normals {
                gl.enable_vertex_attrib_array(2);
                gl.vertex_attrib_pointer_f32(2, 3, glow::FLOAT, false, stride, 16);
            } else {
                gl.disable_vertex_attrib_array(2);
                gl.vertex_attrib_3_f32(2, 0.0, 0.0, 1.0);
            }
        }
    }

    /// Draws `frame` for view `key`; the texture to show, its size, and whether its
    /// origin is at the bottom.
    pub fn render(&mut self, key: u64, f: &Frame) -> Result<(NonZeroU32, u32, u32), String> {
        let (w, h) = (f.width.max(1) as i32, f.height.max(1) as i32);
        unsafe {
            let saved = self.save();
            let r = self.render_inner(key, f, w, h);
            self.restore(saved);
            r
        }
    }

    unsafe fn render_inner(
        &mut self,
        key: u64,
        f: &Frame,
        w: i32,
        h: i32,
    ) -> Result<(NonZeroU32, u32, u32), String> {
        for (id, version, item) in &f.items {
            self.upload(*id, *version, item)?;
        }
        let grid_key = u64::MAX - key;
        if let Some(g) = &f.grid {
            // The grid changes with the scene's size: upload it each frame (it's small).
            if let Some(old) = self.items.remove(&grid_key) {
                unsafe { self.gl.delete_buffer(old.vbo) };
            }
            self.upload(grid_key, 0, &Item::Lines(g.clone()))?;
        }
        self.target(key, w, h)?;
        let t = self.targets.get_mut(&key).ok_or("no target")?;
        let tex = t.tex[t.next];
        t.next = 1 - t.next;
        let fbo = t.fbo;
        unsafe {
            let gl = &self.gl;
            if let Some(v) = self.vao {
                gl.bind_vertex_array(Some(v));
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(tex),
                0,
            );
            gl.viewport(0, 0, w, h);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::STENCIL_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::BLEND);
            gl.color_mask(true, true, true, true);
            gl.depth_mask(true);
            gl.clear_depth_f32(1.0);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            if !self.es {
                gl.enable(PROGRAM_POINT_SIZE);
                gl.enable(POINT_SPRITE);
            }
            // The background: a gradient, behind everything.
            gl.disable(glow::DEPTH_TEST);
            let (top, bot) = f.background;
            self.flat_2d(
                &[
                    ([-1.0, 1.0], top),
                    ([-1.0, -1.0], bot),
                    ([1.0, 1.0], top),
                    ([1.0, -1.0], bot),
                ],
                glow::TRIANGLE_STRIP,
            )?;
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            let mvp = f.mvp();
            // Grid and lines.
            gl.use_program(Some(self.lines.p));
            gl.uniform_matrix_4_f32_slice(self.lines.mvp.as_ref(), false, &mvp);
            gl.uniform_2_f32(self.lines.vp.as_ref(), w as f32, h as f32);
            let mut lines: Vec<(u64, f32)> = f
                .items
                .iter()
                .filter_map(|(id, _, i)| match i {
                    Item::Lines(l) => Some((*id, l.width)),
                    _ => None,
                })
                .collect();
            if f.grid.is_some() {
                lines.insert(0, (grid_key, 1.0));
            }
            for (id, width) in lines {
                let Some(g) = self.items.get(&id) else {
                    continue;
                };
                gl.uniform_1_f32(
                    self.lines.size.as_ref(),
                    (width * f.px_per_pt / 2.0).max(0.5),
                );
                self.line_attribs(g.vbo);
                gl.draw_arrays(glow::TRIANGLES, 0, g.count);
            }
            // Meshes: opaque first, then see-through ones.
            gl.use_program(Some(self.mesh.p));
            gl.uniform_matrix_4_f32_slice(self.mesh.mvp.as_ref(), false, &mvp);
            gl.uniform_matrix_4_f32_slice(self.mesh.view.as_ref(), false, &f.view);
            let v = &f.view;
            gl.uniform_matrix_3_f32_slice(
                self.mesh.nmat.as_ref(),
                false,
                &[v[0], v[1], v[2], v[4], v[5], v[6], v[8], v[9], v[10]],
            );
            for pass in [false, true] {
                for (id, _, item) in &f.items {
                    let Item::Mesh(m) = item else { continue };
                    let see_through = m.color[3] < 255 && m.colors.is_empty();
                    if see_through != pass {
                        continue;
                    }
                    if pass {
                        gl.enable(glow::BLEND);
                        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                        gl.depth_mask(false);
                    }
                    let Some(g) = self.items.get(id) else {
                        continue;
                    };
                    self.attribs(g.vbo, true);
                    match g.ibo {
                        Some(ibo) => {
                            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ibo));
                            gl.draw_elements(glow::TRIANGLES, g.count, g.index_type, 0);
                        }
                        None => gl.draw_arrays(glow::TRIANGLES, 0, g.count),
                    }
                }
            }
            gl.disable(glow::BLEND);
            gl.depth_mask(true);
            // Points.
            gl.use_program(Some(self.points.p));
            gl.uniform_matrix_4_f32_slice(self.points.mvp.as_ref(), false, &mvp);
            gl.uniform_1_f32(self.points.max.as_ref(), self.max_point);
            for (id, _, item) in &f.items {
                let Item::Points(p) = item else { continue };
                let Some(g) = self.items.get(id) else {
                    continue;
                };
                gl.uniform_1_f32(self.points.size.as_ref(), p.diameter() * f.point_scale());
                gl.uniform_1_f32(self.points.flat.as_ref(), if p.flat { 1.0 } else { 0.0 });
                self.attribs(g.vbo, false);
                gl.draw_arrays(glow::POINTS, 0, g.count);
            }
            // The axes marker, on top.
            gl.disable(glow::DEPTH_TEST);
            let ndc = |p: [f32; 2]| [p[0] / w as f32 * 2.0 - 1.0, 1.0 - p[1] / h as f32 * 2.0];
            let half = f.px_per_pt.max(1.0);
            let mut tri = Vec::new();
            for (a, b, c) in &f.overlay {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let l = (dx * dx + dy * dy).sqrt().max(1e-6);
                let (nx, ny) = (-dy / l * half, dx / l * half);
                let q = [
                    [a[0] + nx, a[1] + ny],
                    [a[0] - nx, a[1] - ny],
                    [b[0] - nx, b[1] - ny],
                    [b[0] + nx, b[1] + ny],
                ];
                for k in [0, 1, 2, 0, 2, 3] {
                    tri.push((ndc(q[k]), *c));
                }
            }
            if !tri.is_empty() {
                self.flat_2d(&tri, glow::TRIANGLES)?;
            }
            if self.vao.is_none() {
                gl.disable_vertex_attrib_array(2);
                gl.disable_vertex_attrib_array(3);
            }
        }
        let id = tex.0;
        Ok((id, w as u32, h as u32))
    }

    /// Unprojected 2D shapes in clip coordinates.
    unsafe fn flat_2d(&self, v: &[([f32; 2], Rgba)], mode: u32) -> Result<(), String> {
        unsafe {
            let gl = &self.gl;
            let buf = self.scratch;
            let mut bytes = Vec::with_capacity(v.len() * 16);
            for (p, c) in v {
                for x in [p[0], p[1], 0.0] {
                    bytes.extend(x.to_le_bytes());
                }
                bytes.extend(c);
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buf));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STREAM_DRAW);
            gl.use_program(Some(self.flat.p));
            gl.uniform_matrix_4_f32_slice(self.flat.mvp.as_ref(), false, &super::math::identity());
            self.attribs(buf, false);
            gl.draw_arrays(mode, 0, v.len() as i32);
        }
        Ok(())
    }
}
