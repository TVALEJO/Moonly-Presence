//! Fondo de la ventana: una luna negra que tapa el sol, sobre una galaxia morada. La luna es
//! quien usa la app; al conectar, estalla la corona.
//! Se dibuja en pequeño, a pocos fotogramas, y se para sin foco: no puede quitarle GPU a un juego.
use eframe::egui::{Color32, Mesh, PaintCallback, Painter, Pos2, Rect, Shape, Ui};
use eframe::egui_glow::{CallbackFn, ShaderVersion};
use eframe::glow::{self, HasContext};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

const FRAME: Duration = Duration::from_millis(42);
/// La corona es suave: así cuesta menos de la mitad y los bordes siguen limpios.
const SCALE: f32 = 0.7;
const MAX_SIDE: f32 = 1280.0;

const VERTEX: &str = "
void main(){vec2 p=vec2(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.);gl_Position=vec4(p,0.,1.);}";
const HEAD: &str = "
out vec4 pixel;
uniform vec2 uRes;uniform float uTime;uniform vec3 uFocus;uniform float uMood;
const vec3 uBase=vec3(.027,.016,.059),uAcc=vec3(.482,.271,.961),uLit=vec3(1.,.812,.839),uTint=vec3(1.,.373,.659);
float hash(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float noise(vec2 p){vec2 i=floor(p),f=fract(p);vec2 u=f*f*(3.-2.*f);
  return mix(mix(hash(i),hash(i+vec2(1.,0.)),u.x),mix(hash(i+vec2(0.,1.)),hash(i+vec2(1.,1.)),u.x),u.y);}
float fbm(vec2 p){float v=0.,a=.5;for(int i=0;i<5;i++){v+=a*noise(p);p*=2.02;a*=.5;}return v;}
mat2 rot(float a){float c=cos(a),s=sin(a);return mat2(c,-s,s,c);}
";
const TAIL: &str = "
void main(){
  vec2 uv=(gl_FragCoord.xy-.5*uRes)/uRes.y;
  pixel=vec4(max(wall(uv,vec2(0.),0.,uTime),0.),1.);
}";
/// Amplía el cielo y añade un tramado mínimo contra las bandas de color.
const COPY: &str = "
out vec4 pixel;uniform sampler2D uSky;uniform vec4 uView;
void main(){
  vec2 p=gl_FragCoord.xy;
  float grain=fract(52.9829189*fract(dot(p,vec2(.06711056,.00583715))))-.5;
  pixel=vec4(texture(uSky,(p-uView.xy)/uView.zw).rgb+grain/255.,1.);
}";

struct Gpu {
    sky: glow::Program,
    copy: glow::Program,
    vertices: glow::VertexArray,
    target: glow::Framebuffer,
    texture: glow::Texture,
    size: [i32; 2],
    drawn: Option<Look>,
}

/// Lo que cambia de un fotograma a otro.
#[derive(Clone, Copy, PartialEq)]
struct Look {
    time: f32,
    mood: f32,
    /// Centro y radio de la luna, en altos de ventana.
    moon: [f32; 3],
}

pub struct Sky {
    /// `None` si aún no se ha preparado; `Some(None)` si el equipo no puede dibujarlo.
    gpu: Arc<Mutex<Option<Option<Gpu>>>>,
    look: Look,
    last: Instant,
    moves: bool,
}

impl Sky {
    pub fn new() -> Self {
        Self {
            gpu: Arc::default(),
            look: Look {
                time: 46.0,
                mood: 0.0,
                moon: [0.0, 0.0, 0.1],
            },
            last: Instant::now(),
            moves: animations(),
        }
    }

    /// Pinta todo `area`. `mood` va de 0, con el borde apenas visible, a 1, con toda la corona.
    pub fn paint(&mut self, ui: &Ui, area: Rect, (center, radius): (Pos2, f32), mood: f32) {
        let elapsed = self.last.elapsed();
        if !self.moves {
            self.look.mood = mood;
        } else if ui.input(|input| input.focused) {
            if elapsed >= FRAME {
                let step = elapsed.as_secs_f32().min(0.1);
                self.look.time += step;
                self.look.mood += (mood - self.look.mood) * (step * 1.6);
                self.last = Instant::now();
            }
            ui.ctx().request_repaint_after(FRAME);
        }
        let height = area.height().max(1.0);
        self.look.moon = [
            (center.x - area.center().x) / height,
            (area.center().y - center.y) / height,
            radius / height,
        ];
        fallback(ui.painter(), area);
        let (gpu, look) = (self.gpu.clone(), self.look);
        let callback = CallbackFn::new(move |info, painter| {
            let gl = painter.gl();
            let view = info.viewport_in_pixels();
            let view = [
                view.left_px,
                view.from_bottom_px,
                view.width_px,
                view.height_px,
            ];
            let mut gpu = gpu.lock().unwrap_or_else(PoisonError::into_inner);
            // SAFETY: egui llama aquí con su contexto activo y restaura su estado al terminar.
            unsafe {
                if let Some(gpu) = gpu.get_or_insert_with(|| Gpu::new(gl)) {
                    gpu.draw(gl, view, look, painter.intermediate_fbo());
                }
            }
        });
        ui.painter().add(PaintCallback {
            rect: area,
            callback: Arc::new(callback),
        });
    }
}

impl Gpu {
    unsafe fn new(gl: &glow::Context) -> Option<Self> {
        let version = ShaderVersion::get(gl);
        if !version.is_new_shader_interface() {
            return None;
        }
        // SAFETY: el contexto está activo; si algo falla se queda el degradado fijo.
        unsafe {
            let wall = include_str!("../assets/eclipse.frag");
            let sky = program(gl, version, &format!("{HEAD}{wall}{TAIL}"))?;
            let copy = program(gl, version, COPY)?;
            let texture = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            Some(Self {
                sky,
                copy,
                vertices: gl.create_vertex_array().ok()?,
                target: gl.create_framebuffer().ok()?,
                texture,
                size: [0; 2],
                drawn: None,
            })
        }
    }

    unsafe fn draw(
        &mut self,
        gl: &glow::Context,
        view: [i32; 4],
        look: Look,
        screen: Option<glow::Framebuffer>,
    ) {
        let [_, _, width, height] = view;
        let longest = width.max(height).max(1) as f32;
        let scale = SCALE.min(MAX_SIDE / longest);
        let size = [width, height].map(|side| ((side as f32 * scale) as i32).max(1));
        // SAFETY: los objetos son de este contexto, que está activo.
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_vertex_array(Some(self.vertices));
            gl.disable(glow::BLEND);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            if self.size != size || self.drawn != Some(look) {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.target));
                if self.size != size {
                    gl.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::RGBA8 as i32,
                        size[0],
                        size[1],
                        0,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(None),
                    );
                    gl.framebuffer_texture_2d(
                        glow::FRAMEBUFFER,
                        glow::COLOR_ATTACHMENT0,
                        glow::TEXTURE_2D,
                        Some(self.texture),
                        0,
                    );
                    self.size = size;
                }
                gl.bind_texture(glow::TEXTURE_2D, None);
                gl.disable(glow::SCISSOR_TEST);
                gl.viewport(0, 0, size[0], size[1]);
                gl.use_program(Some(self.sky));
                let place = |name| gl.get_uniform_location(self.sky, name);
                let [x, y, radius] = look.moon;
                gl.uniform_2_f32(place("uRes").as_ref(), size[0] as f32, size[1] as f32);
                gl.uniform_1_f32(place("uTime").as_ref(), look.time);
                gl.uniform_1_f32(place("uMood").as_ref(), look.mood);
                gl.uniform_3_f32(place("uFocus").as_ref(), x, y, radius);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
                self.drawn = Some(look);
                gl.bind_framebuffer(glow::FRAMEBUFFER, screen);
                gl.enable(glow::SCISSOR_TEST);
                gl.viewport(view[0], view[1], width, height);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            }
            gl.use_program(Some(self.copy));
            let place = gl.get_uniform_location(self.copy, "uView");
            let [x, y, width, height] = view.map(|value| value as f32);
            gl.uniform_4_f32(place.as_ref(), x, y, width, height);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }
}

unsafe fn program(
    gl: &glow::Context,
    version: ShaderVersion,
    fragment: &str,
) -> Option<glow::Program> {
    let head = version.version_declaration();
    let precision = if version.is_embedded() {
        "precision highp float;\n"
    } else {
        ""
    };
    // SAFETY: el contexto está activo.
    unsafe {
        let program = gl.create_program().ok()?;
        for (kind, source) in [
            (glow::VERTEX_SHADER, VERTEX),
            (glow::FRAGMENT_SHADER, fragment),
        ] {
            let shader = gl.create_shader(kind).ok()?;
            gl.shader_source(shader, &format!("{head}{precision}{source}"));
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                #[cfg(debug_assertions)]
                eprintln!("cielo: {}", gl.get_shader_info_log(shader));
                return None;
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        gl.get_program_link_status(program).then_some(program)
    }
}

/// Degradado fijo: es lo que queda si la tarjeta gráfica no puede con el cielo.
fn fallback(painter: &Painter, area: Rect) {
    let (top, bottom) = (Color32::from_rgb(14, 8, 32), Color32::from_rgb(36, 16, 68));
    let mut mesh = Mesh::default();
    mesh.colored_vertex(area.left_top(), top);
    mesh.colored_vertex(area.right_top(), top);
    mesh.colored_vertex(area.right_bottom(), bottom);
    mesh.colored_vertex(area.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// Respeta «Efectos de animación» de Windows.
fn animations() -> bool {
    let mut on = windows::core::BOOL(1);
    // SAFETY: Windows escribe un BOOL en `on`, que vive durante la llamada.
    let result = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut on).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    result.is_err() || on.as_bool()
}
