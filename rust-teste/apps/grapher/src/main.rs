//! Grapher: gráficos de equações em 2D e 3D, no estilo do Grapher do macOS. À esquerda a lista das equações; em cima, a barra
//! com Action, Zoom In, Zoom Out, Center Origin, Equalize Axes e Inspector; no meio, o campo da equação e o gráfico. O
//! gráfico novo nasce de um modelo (2D: Default, Margins, Classic, Polar, Lin-Log, Log-Log, Polar Log, White; 3D: Default, Frame,
//! Gradient, White, Cylindrical System, Spherical System, Black & White, Blank). Botão direito: Copy As, Show Axes, Show Frame,
//! Change Background (Background, Lighting, Miscellaneous). A matemática está em expr.rs (as fórmulas) e graf.rs (as curvas,
//! as superfícies, a câmera, o quadro 3D com profundidade), as duas com testes.
#![windows_subsystem = "windows"]
#![allow(dead_code)]

mod expr;
mod graf;

use std::collections::HashMap;

use comum::app2d::{self, *};
use comum::windows::core::*;
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::Graphics::Direct2D::Common::*;
use comum::windows::Win32::Graphics::Direct2D::*;
use comum::windows::Win32::Graphics::DirectWrite::*;
use comum::windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use comum::windows::Win32::Graphics::Gdi::*;
use comum::windows::Win32::UI::Controls::Dialogs::*;
use comum::windows::Win32::UI::Input::KeyboardAndMouse::*;
use comum::windows::Win32::UI::WindowsAndMessaging::*;
use comum::*;

use graf::*;

const WM_FIELDLOST: u32 = WM_APP + 77;
const BARRA: f32 = 66.0;
const LATERAL: f32 = 240.0;
const ENTRADA_H: f32 = 58.0;
const INSPETOR_W: f32 = 270.0;
const CORES: [[u8; 3]; 6] = [[217, 54, 54], [51, 102, 230], [51, 178, 77], [242, 140, 26], [153, 77, 204], [26, 179, 204]];
const MODELOS_2D: [&str; 8] = ["Default", "Margins", "Classic", "Polar", "Lin-Log", "Log-Log", "Polar Log", "White"];
const MODELOS_3D: [&str; 8] = ["Default", "Frame", "Gradient", "White", "Cylindrical System", "Spherical System", "Black & White", "Blank"];
const PALETA: [(&str, &str); 30] = [
    ("π", "π"), ("e", "e"), ("√", "√("), ("|x|", "abs("), ("x²", "^2"), ("xʸ", "^"),
    ("sin", "sin("), ("cos", "cos("), ("tan", "tan("), ("asin", "asin("), ("acos", "acos("), ("atan", "atan("),
    ("sinh", "sinh("), ("cosh", "cosh("), ("tanh", "tanh("), ("ln", "ln("), ("log", "log("), ("exp", "exp("),
    ("floor", "floor("), ("ceil", "ceil("), ("round", "round("), ("min", "min("), ("max", "max("), ("atan2", "atan2("),
    ("θ", "θ"), ("ρ", "ρ"), ("φ", "φ"), ("x", "x"), ("y", "y"), ("z", "z"),
];

#[derive(Clone)]
struct Eq {
    txt: String,
    cor: usize,
    on: bool,
    larg: f32,
    tipo: Option<Tipo>,
    erro: String,
}
#[derive(Clone)]
struct Aparencia {
    grad: bool,
    c1: [u8; 3],
    c2: [u8; 3],
    luz: bool,
    az: f64,
    el: f64,
    amb: f64,
    /// 0 sólida, 1 só a malha, 2 sólida com a malha
    superficie: usize,
    detalhe: usize,
    grade: bool,
}
struct Doc {
    tres_d: bool,
    modelo: usize,
    sistema: Sistema,
    polar: bool,
    log_x: bool,
    log_y: bool,
    log_r: bool,
    margens: bool,
    classico: bool,
    eixos: bool,
    quadro: bool,
    pb: bool,
    eqs: Vec<Eq>,
    sel: usize,
    cx: f64,
    cy: f64,
    sx: f64,
    sy: f64,
    vista_ok: bool,
    yaw: f64,
    pitch: f64,
    zoom3: f64,
    r3: f64,
    igual3: bool,
    ap: Aparencia,
}
#[derive(Clone, Copy, PartialEq)]
enum Modal {
    /// (3D?, o modelo escolhido)
    Novo(bool, usize),
    /// a aba: 0 Background, 1 Lighting, 2 Miscellaneous
    Fundo(usize),
}
#[derive(Clone, Copy, PartialEq)]
enum Arrasto {
    Canvas(f32, f32),
    Slider(i32),
}
struct Hit {
    kind: i32,
    arg: i64,
    r: RectF,
}
#[derive(Default)]
struct App {
    doc: Option<Doc>,
    modal: Option<Modal>,
    backup: Option<Aparencia>,
    inspetor: bool,
    /// a ferramenta: false = Action (gira no 3D, arrasta no 2D); true = ponteiro (mostra as coordenadas)
    ponteiro_tool: bool,
    arrasto: Option<Arrasto>,
    mouse: Option<(f32, f32)>,
    hits: Vec<Hit>,
    tf: HashMap<&'static str, IDWriteTextFormat>,
    canvas: RectF,
    pronto: bool,
    rapido: bool,
}
static A: Global<Option<App>> = Global::new(None);
fn a() -> &'static mut App {
    A.get().as_mut().unwrap()
}
fn d() -> &'static mut Doc {
    a().doc.as_mut().unwrap()
}
fn tf(n: &str) -> &'static IDWriteTextFormat {
    &a().tf[n]
}
fn hit(kind: i32, arg: i64, r: RectF) {
    a().hits.push(Hit { kind, arg, r });
}
fn c8(c: [u8; 3], al: f32) -> Cor {
    rgb(c[0] as i32, c[1] as i32, c[2] as i32, al)
}

// ---------------------------------------------------------------- o documento
fn prefixo(d: &Doc) -> &'static str {
    if d.tres_d {
        match d.sistema {
            Sistema::Cartesiano => "z=",
            Sistema::Cilindrico => "r=",
            Sistema::Esferico => "ρ=",
        }
    } else if d.polar {
        "r="
    } else {
        "y="
    }
}
fn eq_nova(d: &Doc, cor: usize) -> Eq {
    Eq { txt: prefixo(d).to_string(), cor: cor % CORES.len(), on: true, larg: 2.0, tipo: None, erro: String::new() }
}
fn reclassifica(d: &mut Doc) {
    let (t3, sis, pol) = (d.tres_d, d.sistema, d.polar);
    for e in d.eqs.iter_mut() {
        let so_prefixo = matches!(e.txt.trim(), "y=" | "z=" | "r=" | "ρ=" | "x=" | "");
        if so_prefixo {
            e.tipo = None;
            e.erro.clear();
            continue;
        }
        match classifica(&e.txt, t3, sis, pol) {
            Ok(t) => {
                e.tipo = Some(t);
                e.erro.clear();
            }
            Err(m) => {
                e.tipo = None;
                e.erro = m;
            }
        }
    }
}
fn doc_novo(tres_d: bool, modelo: usize) -> Doc {
    let ap = Aparencia { grad: false, c1: [255, 255, 255], c2: [210, 225, 245], luz: true, az: 0.9, el: 0.8, amb: 0.35, superficie: 0, detalhe: 40, grade: true };
    let mut d = Doc {
        tres_d, modelo, sistema: Sistema::Cartesiano, polar: false, log_x: false, log_y: false, log_r: false, margens: false, classico: false,
        eixos: true, quadro: false, pb: false, eqs: vec![], sel: 0, cx: 0.0, cy: 0.0, sx: 40.0, sy: 40.0, vista_ok: false,
        yaw: 0.75, pitch: 0.55, zoom3: 1.0, r3: 5.0, igual3: false, ap,
    };
    if !tres_d {
        match modelo {
            1 => {
                d.margens = true;
                d.quadro = true;
            }
            2 => {
                d.classico = true;
                d.quadro = true;
                d.ap.grade = false;
            }
            3 => d.polar = true,
            4 => d.log_y = true,
            5 => {
                d.log_x = true;
                d.log_y = true;
            }
            6 => {
                d.polar = true;
                d.log_r = true;
            }
            7 => d.ap.grade = false,
            _ => {}
        }
    } else {
        d.quadro = true;
        match modelo {
            0 => d.quadro = false,
            2 => d.ap.grad = true,
            3 => {}
            4 => d.sistema = Sistema::Cilindrico,
            5 => d.sistema = Sistema::Esferico,
            6 => {
                d.pb = true;
                d.ap.c1 = [0, 0, 0];
            }
            7 => {
                d.eixos = false;
                d.quadro = false;
            }
            _ => {}
        }
        if modelo == 2 {
            d.ap.c1 = [236, 242, 252];
            d.ap.c2 = [150, 175, 215];
        }
    }
    d.eqs.push(eq_nova(&d, 0));
    d
}
/// o que o texto do campo mostra para a equação `i` quando o campo não está aberto
fn texto_eq(e: &Eq) -> String {
    e.txt.clone()
}

// ---------------------------------------------------------------- o gráfico 2D
struct V2 {
    mx: f64,
    my: f64,
    cx: f64,
    cy: f64,
    sx: f64,
    sy: f64,
    lx: bool,
    ly: bool,
}
impl V2 {
    fn px(&self, x: f64) -> f32 {
        (self.mx + (x - self.cx) * self.sx) as f32
    }
    fn py(&self, y: f64) -> f32 {
        (self.my - (y - self.cy) * self.sy) as f32
    }
    fn x_de(&self, px: f32) -> f64 {
        self.cx + (px as f64 - self.mx) / self.sx
    }
    fn y_de(&self, py: f32) -> f64 {
        self.cy - (py as f64 - self.my) / self.sy
    }
    fn xp(&self, x: f64) -> Option<f64> {
        if self.lx {
            (x > 0.0).then(|| x.log10())
        } else {
            Some(x)
        }
    }
    fn yp(&self, y: f64) -> Option<f64> {
        if self.ly {
            (y > 0.0).then(|| y.log10())
        } else {
            Some(y)
        }
    }
    /// a faixa visível em coordenadas do gráfico (x0, x1, y0, y1)
    fn faixa(&self, c: RectF) -> (f64, f64, f64, f64) {
        (self.x_de(c.left), self.x_de(c.right), self.y_de(c.bottom), self.y_de(c.top))
    }
}
fn centro(c: RectF) -> (f32, f32) {
    ((c.left + c.right) / 2.0, (c.top + c.bottom) / 2.0)
}
fn vista(d: &Doc, c: RectF) -> V2 {
    let (mx, my) = centro(c);
    V2 { mx: mx as f64, my: my as f64, cx: d.cx, cy: d.cy, sx: d.sx, sy: d.sy, lx: d.log_x, ly: d.log_y }
}
/// a primeira vez, a escala certa para o tamanho da área
fn ajusta_vista(d: &mut Doc, c: RectF) {
    if d.vista_ok || d.tres_d {
        return;
    }
    let (w, h) = ((c.right - c.left) as f64, (c.bottom - c.top) as f64);
    if w < 50.0 || h < 50.0 {
        return;
    }
    let m = w.min(h);
    d.cx = 0.0;
    d.cy = 0.0;
    d.sx = m / 12.0;
    d.sy = m / 12.0;
    if d.log_x {
        d.cx = 1.0;
        d.sx = w / 7.0;
    }
    if d.log_y {
        d.cy = 1.0;
        d.sy = h / 7.0;
    }
    if d.polar {
        d.sx = m / 10.0;
        d.sy = m / 10.0;
    }
    d.vista_ok = true;
}
fn lum(c: [u8; 3]) -> f32 {
    0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32
}
fn fundo(c: RectF, ap: &Aparencia) {
    if ap.grad {
        let n = 32;
        let alt = (c.bottom - c.top) / n as f32;
        for i in 0..n {
            let t = i as f32 / (n - 1) as f32;
            let m = |k: usize| (ap.c1[k] as f32 + (ap.c2[k] as f32 - ap.c1[k] as f32) * t) as i32;
            fill(rf(c.left, c.top + alt * i as f32, c.right, c.top + alt * (i + 1) as f32 + 1.0), rgb(m(0), m(1), m(2), 1.0), 0.0);
        }
    } else {
        fill(c, c8(ap.c1, 1.0), 0.0);
    }
}
fn rot(t: &str, r: RectF, f: &str, c: Cor) {
    text(t, tf(f), r, c);
}

/// as linhas de um desenho em pixels, quebrando onde o ponto some (log de número <= 0)
fn mapeia(v: &V2, d: &Doc, s: &Seg) -> Vec<Vec<Ponto>> {
    let mut out: Vec<Vec<Ponto>> = Vec::new();
    let mut atual: Vec<Ponto> = Vec::new();
    for &(x0, y0) in s {
        let (mut x, mut y) = (x0, y0);
        if d.log_r {
            let r = x.hypot(y);
            if r <= 0.0 {
                if atual.len() > 1 {
                    out.push(std::mem::take(&mut atual));
                }
                atual.clear();
                continue;
            }
            let k = ((r.log10() + 2.0).max(0.0)) / r;
            x *= k;
            y *= k;
        }
        match (v.xp(x), v.yp(y)) {
            (Some(xx), Some(yy)) => atual.push(pt(v.px(xx), v.py(yy))),
            _ => {
                if atual.len() > 1 {
                    out.push(std::mem::take(&mut atual));
                }
                atual.clear();
            }
        }
    }
    if atual.len() > 1 {
        out.push(atual);
    }
    out
}

fn pinta2(c: RectF, d: &Doc, cursor: Option<(f32, f32)>) {
    let ap = &d.ap;
    fundo(c, ap);
    let escuro = lum(ap.c1) < 110.0;
    let tinta: [u8; 3] = if escuro { [235, 235, 235] } else { [30, 30, 30] };
    let v = vista(d, c);
    let (w, h) = ((c.right - c.left) as f64, (c.bottom - c.top) as f64);
    let (x0, x1, y0, y1) = v.faixa(c);
    push_clip(c);
    let grade_cor = c8(tinta, 0.10);
    let fraco = c8(tinta, 0.05);
    let eixo = c8(tinta, 0.75);
    let rotulo = c8(tinta, 0.65);
    let (ox, oy) = (v.px(if d.log_x { x0 } else { 0.0 }), v.py(if d.log_y { y0 } else { 0.0 }));
    if d.polar {
        // círculos, raios a cada 30° e os ângulos (0, 0.5π, π, 1.5π)
        let (ccx, ccy) = (v.px(0.0), v.py(0.0));
        let rmax = ((x0.abs().max(x1.abs())).hypot(y0.abs().max(y1.abs()))) * 1.0;
        let passo = if d.log_r { 1.0 } else { passo_bom(rmax, 5.0) };
        if ap.grade {
            for k in 1..=((rmax / passo).ceil() as i32).min(60) {
                circle(pt(ccx, ccy), (k as f64 * passo * v.sx) as f32, if d.log_r { grade_cor } else { grade_cor }, false, 1.0);
                let rot_r = if d.log_r { format!("{}", fmt_num(10f64.powi(k - 2), 10f64.powi(k - 2).min(1.0))) } else { fmt_num(k as f64 * passo, passo) };
                let px = ccx + (k as f64 * passo * v.sx) as f32;
                if px < c.right {
                    rot(&rot_r, rf(px + 2.0, ccy + 1.0, px + 60.0, ccy + 14.0), "t9", rotulo);
                }
            }
            for k in 0..12 {
                let ang = k as f64 * PI_F / 6.0;
                let far = (rmax * v.sx) as f32;
                line(pt(ccx, ccy), pt(ccx + far * ang.cos() as f32, ccy - far * ang.sin() as f32), grade_cor, 1.0);
            }
        }
        if d.eixos {
            line(pt(c.left, ccy), pt(c.right, ccy), eixo, 1.2);
            line(pt(ccx, c.top), pt(ccx, c.bottom), eixo, 1.2);
            let (cxm, cym) = centro(c);
            rot("0", rf(c.right - 26.0, cym - 16.0, c.right - 4.0, cym), "t11", rotulo);
            rot("0.5π", rf(cxm + 4.0, c.top + 3.0, cxm + 50.0, c.top + 17.0), "t11", rotulo);
            rot("π", rf(c.left + 4.0, cym - 16.0, c.left + 40.0, cym), "t11", rotulo);
            rot("1.5π", rf(cxm + 4.0, c.bottom - 18.0, cxm + 50.0, c.bottom - 3.0), "t11", rotulo);
        }
    } else {
        // linhas da grade e marcas
        let (px_step, py_step) = (passo_bom(x1 - x0, w / 80.0), passo_bom(y1 - y0, h / 60.0));
        let mut marcas_x: Vec<(f64, String)> = Vec::new();
        let mut marcas_y: Vec<(f64, String)> = Vec::new();
        if d.log_x {
            for k in (x0.floor() as i64)..=(x1.ceil() as i64) {
                marcas_x.push((k as f64, fmt_num(10f64.powi(k as i32), 10f64.powi(k as i32).min(1.0))));
                if w / (x1 - x0) > 70.0 {
                    for m in 2..=9 {
                        let xx = k as f64 + (m as f64).log10();
                        if ap.grade {
                            line(pt(v.px(xx), c.top), pt(v.px(xx), c.bottom), fraco, 1.0);
                        }
                    }
                }
            }
        } else {
            for m in marcas(x0, x1, px_step) {
                marcas_x.push((m, fmt_num(m, px_step)));
            }
        }
        if d.log_y {
            for k in (y0.floor() as i64)..=(y1.ceil() as i64) {
                marcas_y.push((k as f64, fmt_num(10f64.powi(k as i32), 10f64.powi(k as i32).min(1.0))));
                if h / (y1 - y0) > 70.0 {
                    for m in 2..=9 {
                        let yy = k as f64 + (m as f64).log10();
                        if ap.grade {
                            line(pt(c.left, v.py(yy)), pt(c.right, v.py(yy)), fraco, 1.0);
                        }
                    }
                }
            }
        } else {
            for m in marcas(y0, y1, py_step) {
                marcas_y.push((m, fmt_num(m, py_step)));
            }
        }
        if ap.grade {
            for (m, _) in &marcas_x {
                let xx = v.px(*m);
                line(pt(xx, c.top), pt(xx, c.bottom), grade_cor, 1.0);
            }
            for (m, _) in &marcas_y {
                let yy = v.py(*m);
                line(pt(c.left, yy), pt(c.right, yy), grade_cor, 1.0);
            }
        }
        // os eixos: pela origem, ou nas margens (Margins, e os gráficos com escala log)
        let nas_margens = d.margens || d.log_x || d.log_y;
        if d.eixos {
            let ey = if nas_margens { c.bottom - 0.5 } else { oy.clamp(c.top + 1.0, c.bottom - 1.0) };
            let ex = if nas_margens { c.left + 0.5 } else { ox.clamp(c.left + 1.0, c.right - 1.0) };
            line(pt(c.left, ey), pt(c.right, ey), eixo, 1.2);
            line(pt(ex, c.top), pt(ex, c.bottom), eixo, 1.2);
            if !nas_margens {
                // pontas das setas
                line(pt(c.right - 7.0, ey - 4.0), pt(c.right - 1.0, ey), eixo, 1.2);
                line(pt(c.right - 7.0, ey + 4.0), pt(c.right - 1.0, ey), eixo, 1.2);
                line(pt(ex - 4.0, c.top + 7.0), pt(ex, c.top + 1.0), eixo, 1.2);
                line(pt(ex + 4.0, c.top + 7.0), pt(ex, c.top + 1.0), eixo, 1.2);
            }
            for (m, t) in &marcas_x {
                let xx = v.px(*m);
                if !nas_margens && m.abs() < 1e-9 * (1.0 + px_step) {
                    continue;
                }
                line(pt(xx, ey - 3.0), pt(xx, ey + 3.0), eixo, 1.0);
                let ly = if nas_margens { ey - 17.0 } else if ey > c.bottom - 18.0 { ey - 17.0 } else { ey + 4.0 };
                rot(t, rf(xx - 30.0, ly, xx + 30.0, ly + 14.0), "t10c", rotulo);
            }
            for (m, t) in &marcas_y {
                let yy = v.py(*m);
                if !nas_margens && m.abs() < 1e-9 * (1.0 + py_step) {
                    continue;
                }
                line(pt(ex - 3.0, yy), pt(ex + 3.0, yy), eixo, 1.0);
                if nas_margens || ex < c.left + 40.0 {
                    rot(t, rf(ex + 4.0, yy - 7.0, ex + 64.0, yy + 7.0), "t10", rotulo);
                } else {
                    rot(t, rf(ex - 64.0, yy - 7.0, ex - 5.0, yy + 7.0), "t10r", rotulo);
                }
            }
            if !nas_margens && ox > c.left && ox < c.right && oy > c.top && oy < c.bottom {
                rot("0", rf(ox - 16.0, oy + 2.0, ox - 3.0, oy + 15.0), "t10r", rotulo);
            }
        }
    }
    // as curvas
    let n = ((w * 1.5) as usize).clamp(200, 3000);
    let (wx0, wx1) = if d.log_x { (10f64.powf(x0), 10f64.powf(x1)) } else { (x0, x1) };
    let (wy0, wy1) = if d.log_y { (10f64.powf(y0), 10f64.powf(y1)) } else { (y0, y1) };
    let mut aviso = String::new();
    for e in &d.eqs {
        if !e.on {
            continue;
        }
        let Some(t) = &e.tipo else { continue };
        let cor = c8(CORES[e.cor % CORES.len()], 1.0);
        let segs: Vec<Seg> = match t {
            Tipo::Y(f) => amostra_y(f, wx0, wx1, n, wy0, wy1, d.log_x),
            Tipo::X(g) => amostra_x(g, wy0, wy1, n, wx0, wx1),
            Tipo::Polar(r) => amostra_polar(r, 0.0, 4.0 * PI_F, 2400),
            Tipo::Param(fx, fy) => amostra_param(fx, fy, 0.0, 2.0 * PI_F, 2000),
            Tipo::Implicita(f) => {
                if d.log_x || d.log_y {
                    aviso = "Implicit equations need linear axes".into();
                    vec![]
                } else {
                    let (nx, ny) = (((w / 3.0) as usize).clamp(60, 420), ((h / 3.0) as usize).clamp(60, 420));
                    let ss = implicita(f, x0, x1, y0, y1, nx, ny);
                    let pts: Vec<(Ponto, Ponto)> = ss.iter().map(|&((ax, ay), (bx, by))| (pt(v.px(ax), v.py(ay)), pt(v.px(bx), v.py(by)))).collect();
                    strokes(&pts, cor, e.larg);
                    vec![]
                }
            }
            _ => vec![],
        };
        for s in &segs {
            for p in mapeia(&v, d, s) {
                polyline(&p, cor, e.larg, false);
            }
        }
    }
    if !aviso.is_empty() {
        rot(&aviso, rf(c.left + 10.0, c.top + 8.0, c.right - 10.0, c.top + 24.0), "t11", c8([200, 60, 60], 1.0));
    }
    // o cursor (ferramenta ponteiro): as coordenadas, e o ponto da curva se for y = f(x)
    if let Some((mx, my)) = cursor {
        if mx >= c.left && mx <= c.right && my >= c.top && my <= c.bottom {
            let (xp, yp) = (v.x_de(mx), v.y_de(my));
            let (xw, yw) = (if d.log_x { 10f64.powf(xp) } else { xp }, if d.log_y { 10f64.powf(yp) } else { yp });
            let mut txt = format!("({}, {})", fmt_num(xw, passo_bom(x1 - x0, 400.0)), fmt_num(yw, passo_bom(y1 - y0, 400.0)));
            if let Some(Tipo::Y(f)) = d.eqs.get(d.sel).and_then(|e| e.tipo.clone()) {
                let yv = f.eval(&[xw, 0.0, 0.0, 0.0, 0.0, 0.0]);
                if yv.is_finite() {
                    if let Some(yy) = v.yp(yv) {
                        let (px_, py_) = (mx, v.py(yy));
                        circle(pt(px_, py_), 4.0, c8(CORES[d.eqs[d.sel].cor % CORES.len()], 1.0), true, 0.0);
                        txt = format!("x = {}   y = {}", fmt_num(xw, passo_bom(x1 - x0, 400.0)), fmt_num(yv, passo_bom(y1 - y0, 4000.0)));
                    }
                }
            }
            let tw = text_w(tf("t11"), &txt) + 16.0;
            let r = rf((mx + 14.0).min(c.right - tw - 4.0), (my - 30.0).max(c.top + 4.0), (mx + 14.0).min(c.right - tw - 4.0) + tw, (my - 30.0).max(c.top + 4.0) + 20.0);
            fill(r, c8(if escuro { [60, 60, 62] } else { [250, 250, 250] }, 0.95), 6.0);
            stroke_rect(r, c8(tinta, 0.2), 6.0, 0.5);
            rot(&txt, rf(r.left + 8.0, r.top + 2.0, r.right, r.bottom), "t11", c8(tinta, 0.9));
            line(pt(mx, c.top), pt(mx, c.bottom), c8(tinta, 0.18), 1.0);
            line(pt(c.left, my), pt(c.right, my), c8(tinta, 0.18), 1.0);
        }
    }
    pop_clip();
    if d.quadro {
        stroke_rect(rf(c.left + 0.5, c.top + 0.5, c.right - 0.5, c.bottom - 0.5), c8(tinta, 0.85), 0.0, 1.0);
    }
}
const PI_F: f64 = std::f64::consts::PI;

// ---------------------------------------------------------------- o gráfico 3D
fn desenha_bitmap(r: &Raster, dest: RectF) {
    let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
    unsafe {
        if let Ok(b) = rt().CreateBitmap(D2D_SIZE_U { width: r.w as u32, height: r.h as u32 }, Some(r.cor.as_ptr() as *const _), (r.w * 4) as u32, &props) {
            rt().DrawBitmap(&b, Some(&dest), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
        }
    }
}
fn mistura(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [0, 1, 2].map(|k| (a[k] as f32 + (b[k] as f32 - a[k] as f32) * t).clamp(0.0, 255.0) as u8)
}
/// a cor de uma face: a cor da equação pelo brilho da luz, com um brilho a mais nos reflexos
fn sombreia(base: [u8; 3], br: f64) -> [u8; 3] {
    let f = 0.30 + 0.70 * br as f32;
    let espelho = ((br as f32 - 0.88).max(0.0)) * 1.2;
    [0, 1, 2].map(|k| (base[k] as f32 * f + 255.0 * espelho).clamp(0.0, 255.0) as u8)
}

fn pinta3(c: RectF, d: &Doc, rapido: bool) {
    let s = sc() as f64;
    let (w, h) = (((c.right - c.left) as f64 * s) as usize, ((c.bottom - c.top) as f64 * s) as usize);
    if w < 16 || h < 16 {
        fill(c, c8(d.ap.c1, 1.0), 0.0);
        return;
    }
    let ss = if rapido || w * h > 900_000 { 1 } else { 2 };
    let (rw, rh) = (w * ss, h * ss);
    let mut r = Raster::novo(rw, rh);
    if d.ap.grad {
        r.fundo_degrade(d.ap.c1, d.ap.c2);
    } else {
        r.fundo_uniforme(d.ap.c1);
    }
    let fundo_med = if d.ap.grad { mistura(d.ap.c1, d.ap.c2, 0.5) } else { d.ap.c1 };
    let escuro = lum(fundo_med) < 110.0;
    let tinta: [u8; 3] = if escuro { [225, 225, 225] } else { [40, 40, 40] };
    let big = d.r3.max(1e-6);
    let n = (if rapido { d.ap.detalhe.min(28) } else { d.ap.detalhe }).max(8);
    // as grades de cada equação visível
    let mut grades: Vec<(Grade, usize)> = Vec::new();
    let mut zs: Vec<f64> = Vec::new();
    let mut cart = false;
    for e in &d.eqs {
        if !e.on {
            continue;
        }
        match &e.tipo {
            Some(Tipo::Superficie(f)) => {
                let g = grade_z(f, -big, big, -big, big, n);
                zs.extend(g.iter().flatten().flatten().map(|p| p[2]));
                grades.push((g, e.cor));
                cart = true;
            }
            Some(Tipo::Cilindrica(f)) => grades.push((grade_cil(f, -big, big, n), e.cor)),
            Some(Tipo::Esferica(f)) => grades.push((grade_esf(f, n), e.cor)),
            _ => {}
        }
    }
    // a escala de z (só na cartesiana): os picos não esticam o gráfico, usa-se de 2% a 98% dos valores
    let (zc, kz) = if cart && !d.igual3 && zs.len() > 4 {
        zs.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
        let (lo, hi) = (zs[zs.len() * 2 / 100], zs[(zs.len() * 98 / 100).min(zs.len() - 1)]);
        ((lo + hi) / 2.0, 1.6 * big / (hi - lo).max(1e-9))
    } else {
        (0.0, 1.0)
    };
    let cam = Cam { yaw: d.yaw, pitch: d.pitch, zoom: rw.min(rh) as f64 * 0.30 / big * d.zoom3, cx: rw as f64 / 2.0, cy: rh as f64 / 2.0 };
    let (luz, amb) = if d.ap.luz { (luz_dir(d.ap.az, d.ap.el), d.ap.amb) } else { ([0.0, 0.0, 1.0], 1.0) };
    let modo = if d.pb { 1 } else { d.ap.superficie };
    let folga = (big * 0.03) as f32;
    for (g, cor) in &grades {
        let base = if d.pb { [255, 255, 255] } else { CORES[*cor % CORES.len()] };
        // os pontos já no espaço do desenho; os que fogem muito da caixa (picos) viram buracos
        let t: Vec<Vec<Option<[f64; 3]>>> = g
            .iter()
            .map(|lin| lin.iter().map(|p| p.map(|p| [p[0], p[1], (p[2] - zc) * kz]).filter(|p| p[2].abs() <= 1.7 * big)).collect())
            .collect();
        let pr: Vec<Vec<Option<(f64, f64, f64)>>> = t.iter().map(|lin| lin.iter().map(|p| p.map(|p| cam.proj(p))).collect()).collect();
        for j in 0..t.len().saturating_sub(1) {
            for i in 0..t[j].len().saturating_sub(1) {
                let (Some(a), Some(b), Some(cc), Some(dd)) = (t[j][i], t[j][i + 1], t[j + 1][i + 1], t[j + 1][i]) else { continue };
                let (Some(pa), Some(pb_), Some(pc), Some(pd)) = (pr[j][i], pr[j][i + 1], pr[j + 1][i + 1], pr[j + 1][i]) else { continue };
                let nv = normal(a, b, cc, dd);
                let dif = (nv[0] * luz[0] + nv[1] * luz[1] + nv[2] * luz[2]).abs();
                let br = (amb + (1.0 - amb) * dif).clamp(0.0, 1.0);
                let cor_face = if modo == 1 { fundo_med } else { sombreia(base, br) };
                r.triangulo(pa, pb_, pc, cor_face);
                r.triangulo(pa, pc, pd, cor_face);
            }
        }
        if modo >= 1 {
            let fio = if d.pb { [255, 255, 255] } else if modo == 1 { base } else { mistura(base, [0, 0, 0], 0.55) };
            let passo = (n / 32).max(1);
            for j in 0..pr.len() {
                for i in 0..pr[j].len() {
                    if j % passo == 0 && i + 1 < pr[j].len() {
                        if let (Some(p), Some(q)) = (pr[j][i], pr[j][i + 1]) {
                            r.linha(p, q, fio, folga);
                        }
                    }
                    if i % passo == 0 && j + 1 < pr.len() {
                        if let (Some(p), Some(q)) = (pr[j][i], pr[j + 1][i]) {
                            r.linha(p, q, fio, folga);
                        }
                    }
                }
            }
        }
    }
    // a caixa e os eixos
    let oz = ((0.0 - zc) * kz).clamp(-big, big);
    let mut rotulos: Vec<(String, (f64, f64), bool)> = Vec::new();
    let fraco = mistura(fundo_med, tinta, 0.32);
    let forte = mistura(fundo_med, tinta, 0.85);
    let pj = |p: [f64; 3]| cam.proj(p);
    if d.quadro {
        let cs: Vec<[f64; 3]> = (0..8).map(|k| [if k & 1 == 0 { -big } else { big }, if k & 2 == 0 { -big } else { big }, if k & 4 == 0 { -big } else { big }]).collect();
        for (p, q) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
            r.linha(pj(cs[p]), pj(cs[q]), fraco, folga * 3.0);
        }
    }
    if d.eixos {
        for (p, q) in [([-big, 0.0, oz], [big, 0.0, oz]), ([0.0, -big, oz], [0.0, big, oz]), ([0.0, 0.0, -big], [0.0, 0.0, big])] {
            r.linha(pj(p), pj(q), forte, folga);
        }
        let nomes = if d.sistema == Sistema::Cartesiano { ["x", "y", "z"] } else { ["x", "y", "z"] };
        rotulos.push((nomes[0].into(), { let p = pj([big * 1.10, 0.0, oz]); (p.0, p.1) }, true));
        rotulos.push((nomes[1].into(), { let p = pj([0.0, big * 1.10, oz]); (p.0, p.1) }, true));
        rotulos.push((nomes[2].into(), { let p = pj([0.0, 0.0, big * 1.10]); (p.0, p.1) }, true));
        let passo = passo_bom(2.0 * big, 5.0);
        for m in marcas(-big, big, passo) {
            if m.abs() < passo * 1e-6 {
                continue;
            }
            let tx = fmt_num(m, passo);
            let (px_, py_, _) = pj([m, 0.0, oz]);
            rotulos.push((tx.clone(), (px_, py_ + 11.0 * s * ss as f64), false));
            let (qx, qy, _) = pj([0.0, m, oz]);
            rotulos.push((tx, (qx + 12.0 * s * ss as f64, qy), false));
        }
        let (zlo, zhi) = (zc - big / kz, zc + big / kz);
        let pz = passo_bom(zhi - zlo, 5.0);
        for m in marcas(zlo, zhi, pz) {
            let (px_, py_, _) = pj([0.0, 0.0, (m - zc) * kz]);
            rotulos.push((fmt_num(m, pz), (px_ + 14.0 * s * ss as f64, py_), false));
        }
    }
    let out = if ss > 1 { r.reduz(ss) } else { r };
    desenha_bitmap(&out, c);
    push_clip(c);
    for (t, (x, y), letra) in rotulos {
        let (xd, yd) = (c.left + (x / (ss as f64 * s)) as f32, c.top + (y / (ss as f64 * s)) as f32);
        if letra {
            rot(&t, rf(xd - 12.0, yd - 9.0, xd + 12.0, yd + 9.0), "t13ci", c8(tinta, 0.95));
        } else {
            rot(&t, rf(xd - 24.0, yd - 7.0, xd + 24.0, yd + 7.0), "t9c", c8(tinta, 0.75));
        }
    }
    pop_clip();
}

// ---------------------------------------------------------------- peças da janela
struct Lay {
    entrada: RectF,
    canvas: RectF,
    insp: Option<RectF>,
}
fn lay() -> Lay {
    let sz = size();
    let iw = if a().inspetor { INSPETOR_W } else { 0.0 };
    Lay {
        entrada: rf(LATERAL, BARRA, sz.width - iw, BARRA + ENTRADA_H),
        canvas: rf(LATERAL, BARRA + ENTRADA_H, sz.width - iw, sz.height),
        insp: if a().inspetor { Some(rf(sz.width - iw, BARRA, sz.width, sz.height)) } else { None },
    }
}
fn elipse(c: Ponto, rx: f32, ry: f32, n: usize) -> Vec<Ponto> {
    (0..=n).map(|i| {
        let t = i as f32 / n as f32 * std::f32::consts::TAU;
        pt(c.x + rx * t.cos(), c.y + ry * t.sin())
    }).collect()
}
/// os ícones da barra, desenhados com linhas
fn icone(id: u8, c: Ponto, cor: Cor) {
    let p = |dx: f32, dy: f32| pt(c.x + dx, c.y + dy);
    match id {
        0 => {
            // globo (a ferramenta Action)
            circle(c, 8.5, cor, false, 1.3);
            polyline(&elipse(c, 3.6, 8.5, 20), cor, 1.1, false);
            line(p(-8.5, 0.0), p(8.5, 0.0), cor, 1.1);
        }
        10 => {
            // ponteiro
            let v = [p(-4.0, -8.0), p(-4.0, 6.0), p(-1.0, 3.0), p(2.0, 9.0), p(4.0, 8.0), p(1.0, 2.0), p(5.0, 2.0), p(-4.0, -8.0)];
            polyline(&v, cor, 1.4, false);
        }
        1 | 2 => {
            let lupa = p(-2.0, -2.0);
            circle(lupa, 6.5, cor, false, 1.4);
            line(p(2.8, 2.8), p(8.0, 8.0), cor, 1.6);
            line(p(-5.0, -2.0), p(1.0, -2.0), cor, 1.3);
            if id == 1 {
                line(p(-2.0, -5.0), p(-2.0, 1.0), cor, 1.3);
            }
        }
        3 => {
            stroke_rect(rf(c.x - 9.0, c.y - 9.0, c.x + 9.0, c.y + 9.0), cor, 2.0, 1.3);
            line(p(-9.0, 0.0), p(9.0, 0.0), cor, 1.1);
            line(p(0.0, -9.0), p(0.0, 9.0), cor, 1.1);
            circle(c, 2.0, cor, true, 0.0);
        }
        4 => {
            stroke_rect(rf(c.x - 9.0, c.y - 9.0, c.x + 9.0, c.y + 9.0), cor, 2.0, 1.3);
            line(p(-9.0, 0.0), p(9.0, 0.0), cor, 1.1);
            line(p(0.0, -9.0), p(0.0, 9.0), cor, 1.1);
        }
        _ => {
            circle(c, 9.0, cor, false, 1.3);
            circle(p(0.0, -4.0), 1.1, cor, true, 0.0);
            line(p(0.0, -1.0), p(0.0, 5.0), cor, 1.6);
        }
    }
}
fn botao_barra(r: RectF, kind: i32, rotulo: &str, ic: u8, quente: bool) {
    let dark = dark();
    let cinza = if dark { rgb(200, 200, 205, 1.0) } else { rgb(70, 70, 75, 1.0) };
    let (mx, _) = centro(r);
    let cir = rf(mx - 17.0, 7.0, mx + 17.0, 41.0);
    glass_button(cir, dark, quente);
    icone(ic, pt(mx, 24.0), cinza);
    rot(rotulo, rf(r.left, 44.0, r.right, 60.0), "t10c", if dark { rgb(150, 150, 155, 1.0) } else { rgb(110, 110, 115, 1.0) });
    bar_button(r);
    hit(kind, 0, r);
}
fn barra_ferramentas(sz: D2D_SIZE_F, txt: Cor) {
    rot("Untitled", rf(96.0, 15.0, 300.0, 36.0), "t13b", txt);
    let mut x = sz.width - 10.0;
    let itens: [(i32, &str, u8); 5] = [(16, "Inspector", 5), (15, "Equalize Axes", 4), (14, "Center Origin", 3), (13, "Zoom Out", 2), (12, "Zoom In", 1)];
    for (k, rotulo, ic) in itens {
        x -= 76.0;
        botao_barra(rf(x, 4.0, x + 76.0, 64.0), k, rotulo, ic, k == 16 && a().inspetor);
    }
    // Action: o globo (gira / arrasta) e o ponteiro (coordenadas), numa pílula
    x -= 92.0;
    let r = rf(x, 4.0, x + 92.0, 64.0);
    let dark = dark();
    let cinza = if dark { rgb(200, 200, 205, 1.0) } else { rgb(70, 70, 75, 1.0) };
    let pil = rf(x + 4.0, 7.0, x + 88.0, 41.0);
    glass_button(pil, dark, false);
    let ativo = if a().ponteiro_tool { x + 66.0 } else { x + 26.0 };
    circle(pt(ativo, 24.0), 15.0, if dark { rgb(255, 255, 255, 0.18) } else { rgb(0, 0, 0, 0.12) }, true, 0.0);
    icone(0, pt(x + 26.0, 24.0), cinza);
    icone(10, pt(x + 66.0, 24.0), cinza);
    rot("Action", rf(r.left, 44.0, r.right, 60.0), "t10c", if dark { rgb(150, 150, 155, 1.0) } else { rgb(110, 110, 115, 1.0) });
    bar_button(r);
    hit(10, 0, rf(x, 4.0, x + 46.0, 64.0));
    hit(11, 0, rf(x + 46.0, 4.0, x + 92.0, 64.0));
}
fn lista_equacoes(sz: D2D_SIZE_F, txt: Cor, cinza: Cor) {
    let dark = dark();
    fill(rf(0.0, 0.0, LATERAL, sz.height), sidebar_color(), 0.0);
    fill(rf(LATERAL - 1.0, BARRA, LATERAL, sz.height), if dark { rgb(0, 0, 0, 0.5) } else { rgb(0, 0, 0, 0.08) }, 0.0);
    let mut y = BARRA + 8.0;
    for (i, e) in d().eqs.iter().enumerate() {
        let r = rf(10.0, y, LATERAL - 10.0, y + 34.0);
        y += 38.0;
        if i == d().sel {
            fill(r, if dark { rgb(255, 255, 255, 0.13) } else { rgb(0, 0, 0, 0.09) }, 8.0);
        }
        let bola = pt(r.left + 18.0, (r.top + r.bottom) / 2.0);
        circle(bola, 6.0, c8(CORES[e.cor % CORES.len()], 1.0), e.on, 1.4);
        hit(2, i as i64, rf(r.left, r.top, r.left + 34.0, r.bottom));
        push_clip(rf(r.left + 34.0, r.top, r.right - 6.0, r.bottom));
        let t = texto_eq(e);
        rot(&t, rf(r.left + 34.0, r.top + 7.0, r.right - 6.0, r.bottom), "t15", if e.erro.is_empty() { txt } else { rgb(230, 90, 80, 1.0) });
        pop_clip();
        hit(1, i as i64, r);
    }
    let mais = rf(12.0, sz.height - 40.0, 52.0, sz.height - 12.0);
    glass_button(mais, dark, false);
    icon_plus(pt(32.0, sz.height - 26.0), cinza, 6.0);
    hit(3, 0, mais);
}
fn barra_entrada(l: &Lay, txt: Cor, cinza: Cor) {
    let dark = dark();
    let e = l.entrada;
    fill(e, if dark { rgb(30, 30, 30, 1.0) } else { rgb(255, 255, 255, 1.0) }, 0.0);
    fill(rf(e.left, e.bottom - 1.0, e.right, e.bottom), if dark { rgb(255, 255, 255, 0.10) } else { rgb(0, 0, 0, 0.10) }, 0.0);
    let eq = &d().eqs[d().sel.min(d().eqs.len() - 1)];
    if app2d::s().field.h.0.is_null() {
        rot(&texto_eq(eq), rf(e.left + 14.0, e.top + 9.0, e.right - 60.0, e.top + 36.0), "t17", txt);
    }
    if !eq.erro.is_empty() {
        rot(&eq.erro, rf(e.left + 14.0, e.top + 38.0, e.right - 60.0, e.bottom - 2.0), "t11", rgb(230, 90, 80, 1.0));
    }
    let sig = rf(e.right - 50.0, e.top + 9.0, e.right - 8.0, e.top + 37.0);
    rot("Σ ⌄", sig, "t13c", cinza);
    hit(5, 0, sig);
    hit(4, 0, rf(e.left, e.top, e.right - 52.0, e.bottom));
}
fn caixa(r: RectF, marcada: bool, rotulo: &str, kind: i32, txt: Cor) {
    let b = rf(r.left, r.top + 2.0, r.left + 16.0, r.top + 18.0);
    if marcada {
        fill(b, rgb(10, 132, 255, 1.0), 4.0);
        line(pt(b.left + 4.0, b.top + 8.5), pt(b.left + 7.0, b.top + 12.0), rgb(255, 255, 255, 1.0), 1.8);
        line(pt(b.left + 7.0, b.top + 12.0), pt(b.left + 12.5, b.top + 4.5), rgb(255, 255, 255, 1.0), 1.8);
    } else {
        stroke_rect(b, if dark() { rgb(255, 255, 255, 0.4) } else { rgb(0, 0, 0, 0.35) }, 4.0, 1.0);
    }
    rot(rotulo, rf(r.left + 24.0, r.top, r.right, r.top + 20.0), "t13", txt);
    hit(kind, 0, r);
}
fn botao_txt(r: RectF, rotulo: &str, primario: bool, kind: i32) {
    let dark = dark();
    fill(r, if primario { rgb(10, 132, 255, 1.0) } else if dark { rgb(255, 255, 255, 0.14) } else { rgb(0, 0, 0, 0.07) }, 7.0);
    rot(rotulo, rf(r.left, r.top + 3.0, r.right, r.bottom), "t13c", if primario { rgb(255, 255, 255, 1.0) } else if dark { rgb(235, 235, 240, 1.0) } else { rgb(30, 30, 35, 1.0) });
    hit(kind, 0, r);
}
fn segmentado(r: RectF, itens: &[&str], sel: usize, kind0: i32) {
    let dark = dark();
    fill(r, if dark { rgb(255, 255, 255, 0.10) } else { rgb(0, 0, 0, 0.07) }, 7.0);
    let n = itens.len() as f32;
    let w = (r.right - r.left) / n;
    for (i, t) in itens.iter().enumerate() {
        let s = rf(r.left + w * i as f32, r.top, r.left + w * (i + 1) as f32, r.bottom);
        if i == sel {
            fill(rf(s.left + 1.0, s.top + 1.0, s.right - 1.0, s.bottom - 1.0), rgb(10, 132, 255, 1.0), 6.0);
        }
        rot(t, rf(s.left, s.top + 3.0, s.right, s.bottom), "t13c", if i == sel { rgb(255, 255, 255, 1.0) } else if dark { rgb(235, 235, 240, 1.0) } else { rgb(30, 30, 35, 1.0) });
        hit(kind0 + i as i32, 0, s);
    }
}
fn deslizante(r: RectF, t: f64, kind: i32) {
    let y = (r.top + r.bottom) / 2.0;
    line(pt(r.left, y), pt(r.right, y), if dark() { rgb(255, 255, 255, 0.25) } else { rgb(0, 0, 0, 0.2) }, 3.0);
    let x = r.left + (r.right - r.left) * t.clamp(0.0, 1.0) as f32;
    line(pt(r.left, y), pt(x, y), rgb(10, 132, 255, 1.0), 3.0);
    circle(pt(x, y), 8.0, rgb(255, 255, 255, 1.0), true, 0.0);
    circle(pt(x, y), 8.0, rgb(0, 0, 0, 0.25), false, 0.8);
    hit(kind, 0, rf(r.left - 8.0, r.top, r.right + 8.0, r.bottom));
}
fn inspetor(r: RectF, txt: Cor, cinza: Cor) {
    let dark = dark();
    fill(r, sidebar_color(), 0.0);
    fill(rf(r.left, r.top, r.left + 1.0, r.bottom), if dark { rgb(0, 0, 0, 0.5) } else { rgb(0, 0, 0, 0.08) }, 0.0);
    let x = r.left + 18.0;
    let mut y = r.top + 14.0;
    rot("Inspector", rf(x, y, r.right - 10.0, y + 20.0), "t13b", txt);
    y += 34.0;
    rot("Graph", rf(x, y, r.right - 10.0, y + 16.0), "t11", cinza);
    y += 22.0;
    let doc = d();
    caixa(rf(x, y, r.right - 14.0, y + 20.0), doc.eixos, "Show Axes", 21, txt);
    y += 26.0;
    caixa(rf(x, y, r.right - 14.0, y + 20.0), doc.quadro, "Show Frame", 22, txt);
    y += 26.0;
    if doc.tres_d {
        caixa(rf(x, y, r.right - 14.0, y + 20.0), doc.igual3, "Equal Scaling", 23, txt);
    } else {
        caixa(rf(x, y, r.right - 14.0, y + 20.0), doc.ap.grade, "Show Grid", 23, txt);
    }
    y += 40.0;
    rot("Range", rf(x, y, r.right - 10.0, y + 16.0), "t11", cinza);
    y += 22.0;
    let (l, c) = (lay(), d());
    let valores: Vec<(&str, String)> = if c.tres_d {
        vec![("Range ±", fmt_num(c.r3, passo_bom(c.r3, 50.0)))]
    } else {
        let v = vista(c, l.canvas);
        let (x0, x1, y0, y1) = v.faixa(l.canvas);
        let (px, py) = (passo_bom(x1 - x0, 300.0), passo_bom(y1 - y0, 300.0));
        vec![("x min", fmt_num(x0, px)), ("x max", fmt_num(x1, px)), ("y min", fmt_num(y0, py)), ("y max", fmt_num(y1, py))]
    };
    for (i, (nome, val)) in valores.iter().enumerate() {
        rot(nome, rf(x, y + 3.0, x + 70.0, y + 22.0), "t13", txt);
        let vr = rf(x + 80.0, y, r.right - 16.0, y + 26.0);
        fill(vr, if dark { rgb(255, 255, 255, 0.08) } else { rgb(255, 255, 255, 0.9) }, 6.0);
        stroke_rect(vr, if dark { rgb(255, 255, 255, 0.12) } else { rgb(0, 0, 0, 0.12) }, 6.0, 0.5);
        if app2d::s().field.h.0.is_null() || a().modal.is_some() {
            rot(val, rf(vr.left + 8.0, vr.top + 4.0, vr.right - 4.0, vr.bottom), "t13", txt);
        }
        hit(30 + i as i32, 0, vr);
        y += 32.0;
    }
    y += 10.0;
    rot("Equation", rf(x, y, r.right - 10.0, y + 16.0), "t11", cinza);
    y += 24.0;
    let sel = doc.sel.min(doc.eqs.len() - 1);
    for (i, cor) in CORES.iter().enumerate() {
        let cc = pt(x + 12.0 + i as f32 * 34.0, y + 12.0);
        circle(cc, 11.0, c8(*cor, 1.0), true, 0.0);
        if doc.eqs[sel].cor == i {
            circle(cc, 14.5, if dark { rgb(255, 255, 255, 0.8) } else { rgb(0, 0, 0, 0.6) }, false, 1.6);
        }
        hit(40, i as i64, rf(cc.x - 15.0, cc.y - 15.0, cc.x + 15.0, cc.y + 15.0));
    }
    y += 38.0;
    rot("Line Width", rf(x, y + 3.0, x + 90.0, y + 22.0), "t13", txt);
    let lw = doc.eqs[sel].larg;
    let menos = rf(r.right - 120.0, y, r.right - 92.0, y + 26.0);
    let mais = rf(r.right - 44.0, y, r.right - 16.0, y + 26.0);
    botao_txt(menos, "−", false, 41);
    botao_txt(mais, "+", false, 42);
    rot(&format!("{:.1}", lw), rf(r.right - 92.0, y + 3.0, r.right - 44.0, y + 24.0), "t13c", txt);
    y += 38.0;
    caixa(rf(x, y, r.right - 14.0, y + 20.0), doc.eqs[sel].on, "Visible", 43, txt);
}

// ---------------------------------------------------------------- os diálogos
fn painel_modal(sz: D2D_SIZE_F, larg: f32, alt: f32) -> RectF {
    let dark = dark();
    fill(rf(0.0, 0.0, sz.width, sz.height), rgb(0, 0, 0, 0.30), 0.0);
    let (mx, my) = (sz.width / 2.0, sz.height / 2.0);
    let p = rf(mx - larg / 2.0, my - alt / 2.0, mx + larg / 2.0, my + alt / 2.0);
    fill(p, if dark { rgb(44, 44, 46, 1.0) } else { rgb(246, 246, 247, 1.0) }, 16.0);
    stroke_rect(p, if dark { rgb(255, 255, 255, 0.14) } else { rgb(0, 0, 0, 0.14) }, 16.0, 0.8);
    p
}
fn modal_novo(sz: D2D_SIZE_F, d3: bool, sel: usize, txt: Cor) {
    let dark = dark();
    a().hits.clear();
    let p = painel_modal(sz, 480.0, 340.0);
    rot("New Graph", rf(p.left + 20.0, p.top + 16.0, p.right - 20.0, p.top + 36.0), "t13b", txt);
    let mx = (p.left + p.right) / 2.0;
    segmentado(rf(mx - 80.0, p.top + 44.0, mx + 80.0, p.top + 72.0), &["2D Graph", "3D Graph"], d3 as usize, 100);
    let lista = rf(p.left + 20.0, p.top + 88.0, p.left + 190.0, p.top + 268.0);
    fill(lista, if dark { rgb(30, 30, 30, 1.0) } else { rgb(255, 255, 255, 1.0) }, 6.0);
    stroke_rect(lista, if dark { rgb(255, 255, 255, 0.14) } else { rgb(0, 0, 0, 0.15) }, 6.0, 0.8);
    let nomes: &[&str; 8] = if d3 { &MODELOS_3D } else { &MODELOS_2D };
    for (i, n) in nomes.iter().enumerate() {
        let r = rf(lista.left + 3.0, lista.top + 3.0 + i as f32 * 22.0, lista.right - 3.0, lista.top + 23.0 + i as f32 * 22.0);
        if i == sel {
            fill(r, rgb(10, 132, 255, 1.0), 4.0);
        }
        rot(n, rf(r.left + 8.0, r.top + 2.0, r.right, r.bottom), "t13", if i == sel { rgb(255, 255, 255, 1.0) } else { txt });
        hit(110 + i as i32, 0, r);
    }
    let pv = rf(p.left + 205.0, p.top + 88.0, p.right - 20.0, p.top + 268.0);
    let mut pd = doc_novo(d3, sel);
    if d3 {
        pinta3(pv, &pd, true);
    } else {
        ajusta_vista(&mut pd, pv);
        pinta2(pv, &pd, None);
    }
    stroke_rect(pv, if dark { rgb(255, 255, 255, 0.2) } else { rgb(0, 0, 0, 0.2) }, 0.0, 0.8);
    botao_txt(rf(p.right - 190.0, p.bottom - 46.0, p.right - 106.0, p.bottom - 18.0), "Cancel", false, 120);
    botao_txt(rf(p.right - 98.0, p.bottom - 46.0, p.right - 20.0, p.bottom - 18.0), "Choose", true, 121);
}
fn rotulo_direita(r: RectF, t: &str, txt: Cor) {
    rot(t, rf(r.left, r.top + 3.0, r.right, r.bottom), "t13r", txt);
}
fn amostra_cor(r: RectF, c: [u8; 3], kind: i32) {
    fill(r, c8(c, 1.0), 13.0);
    stroke_rect(r, rgb(0, 0, 0, 0.3), 13.0, 0.8);
    hit(kind, 0, r);
}
fn modal_fundo(sz: D2D_SIZE_F, aba: usize, txt: Cor) {
    let dark = dark();
    a().hits.clear();
    let tres = d().tres_d;
    let p = painel_modal(sz, 460.0, 320.0);
    let mx = (p.left + p.right) / 2.0;
    let abas: Vec<&str> = if tres { vec!["Background", "Lighting", "Miscellaneous"] } else { vec!["Background", "Miscellaneous"] };
    let idx = if tres { aba } else if aba == 2 { 1 } else { 0 };
    let lw = 100.0 * abas.len() as f32 + 40.0;
    segmentado(rf(mx - lw / 2.0, p.top + 18.0, mx + lw / 2.0, p.top + 46.0), &abas, idx, 130);
    let miolo = rf(p.left + 20.0, p.top + 60.0, p.right - 20.0, p.bottom - 62.0);
    fill(miolo, if dark { rgb(255, 255, 255, 0.05) } else { rgb(255, 255, 255, 0.55) }, 8.0);
    stroke_rect(miolo, if dark { rgb(255, 255, 255, 0.10) } else { rgb(0, 0, 0, 0.10) }, 8.0, 0.8);
    let (rx, cx0) = (miolo.left + 130.0, miolo.left + 142.0);
    let mut y = miolo.top + 22.0;
    let ap = d().ap.clone();
    match aba {
        0 => {
            rotulo_direita(rf(miolo.left, y, rx, y + 24.0), "Coloring:", txt);
            let pop = rf(cx0, y, cx0 + 130.0, y + 26.0);
            fill(pop, if dark { rgb(255, 255, 255, 0.14) } else { rgb(0, 0, 0, 0.07) }, 7.0);
            rot(if ap.grad { "Gradient" } else { "Uniform" }, rf(pop.left + 10.0, pop.top + 4.0, pop.right - 20.0, pop.bottom), "t13", txt);
            rot("⌃⌄", rf(pop.right - 22.0, pop.top + 4.0, pop.right - 4.0, pop.bottom), "t11", txt);
            hit(140, 0, pop);
            y += 42.0;
            rotulo_direita(rf(miolo.left, y, rx, y + 26.0), "Color:", txt);
            amostra_cor(rf(cx0, y, cx0 + 54.0, y + 26.0), ap.c1, 141);
            if ap.grad {
                y += 42.0;
                rotulo_direita(rf(miolo.left, y, rx, y + 26.0), "Color 2:", txt);
                amostra_cor(rf(cx0, y, cx0 + 54.0, y + 26.0), ap.c2, 142);
            }
        }
        1 => {
            caixa(rf(cx0, y, miolo.right - 14.0, y + 20.0), ap.luz, "Light the surface", 150, txt);
            y += 40.0;
            for (i, (nome, t)) in [("Azimuth:", ap.az / std::f64::consts::TAU), ("Elevation:", ap.el / std::f64::consts::FRAC_PI_2), ("Ambient:", ap.amb)].iter().enumerate() {
                rotulo_direita(rf(miolo.left, y - 3.0, rx, y + 24.0), nome, txt);
                deslizante(rf(cx0 + 4.0, y, miolo.right - 30.0, y + 18.0), *t, 151 + i as i32);
                y += 36.0;
            }
        }
        _ => {
            if tres {
                rotulo_direita(rf(miolo.left, y, rx, y + 24.0), "Surface:", txt);
                let pop = rf(cx0, y, cx0 + 170.0, y + 26.0);
                fill(pop, if dark { rgb(255, 255, 255, 0.14) } else { rgb(0, 0, 0, 0.07) }, 7.0);
                rot(["Solid", "Wireframe", "Solid + Wireframe"][ap.superficie.min(2)], rf(pop.left + 10.0, pop.top + 4.0, pop.right - 20.0, pop.bottom), "t13", txt);
                rot("⌃⌄", rf(pop.right - 22.0, pop.top + 4.0, pop.right - 4.0, pop.bottom), "t11", txt);
                hit(160, 0, pop);
                y += 40.0;
                rotulo_direita(rf(miolo.left, y - 3.0, rx, y + 24.0), "Detail:", txt);
                deslizante(rf(cx0 + 4.0, y, miolo.right - 30.0, y + 18.0), (ap.detalhe as f64 - 16.0) / 64.0, 161);
                y += 38.0;
                caixa(rf(cx0, y, miolo.right - 14.0, y + 20.0), d().igual3, "Equal scaling", 162, txt);
                y += 28.0;
            } else {
                caixa(rf(cx0, y, miolo.right - 14.0, y + 20.0), ap.grade, "Show grid", 163, txt);
                y += 28.0;
            }
            caixa(rf(cx0, y, miolo.right - 14.0, y + 20.0), d().eixos, "Show axes", 164, txt);
            y += 28.0;
            caixa(rf(cx0, y, miolo.right - 14.0, y + 20.0), d().quadro, "Show frame", 165, txt);
        }
    }
    botao_txt(rf(p.right - 190.0, p.bottom - 46.0, p.right - 106.0, p.bottom - 18.0), "Cancel", false, 170);
    botao_txt(rf(p.right - 98.0, p.bottom - 46.0, p.right - 20.0, p.bottom - 18.0), "OK", true, 171);
}

fn paint() {
    if !begin_paint() {
        return;
    }
    a().hits.clear();
    let dark = dark();
    let sz = size();
    let txt = if dark { rgb(245, 245, 247, 1.0) } else { rgb(29, 29, 31, 1.0) };
    let cinza = if dark { rgb(152, 152, 157, 1.0) } else { rgb(110, 110, 115, 1.0) };
    clear(if dark { rgb(30, 30, 30, 1.0) } else { rgb(255, 255, 255, 1.0) });
    let l = lay();
    a().canvas = l.canvas;
    ajusta_vista(d(), l.canvas);
    let rapido = matches!(a().arrasto, Some(Arrasto::Canvas(..)));
    if d().tres_d {
        pinta3(l.canvas, d(), rapido);
    } else {
        pinta2(l.canvas, d(), if a().ponteiro_tool { a().mouse } else { None });
    }
    hit(99, 0, l.canvas);
    barra_entrada(&l, txt, cinza);
    lista_equacoes(sz, txt, cinza);
    if let Some(r) = l.insp {
        inspetor(r, txt, cinza);
    }
    barra_ferramentas(sz, txt);
    match a().modal {
        Some(Modal::Novo(t3, sel)) => modal_novo(sz, t3, sel, txt),
        Some(Modal::Fundo(aba)) => modal_fundo(sz, aba, txt),
        None => {}
    }
    if !a().pronto {
        a().pronto = true;
        post(wnd(), WM_APP + 30, 0, 0);
    }
    end_paint();
}

// ---------------------------------------------------------------- ações
fn abrir_campo() {
    if a().modal.is_some() {
        return;
    }
    let l = lay();
    let e = l.entrada;
    let r = rf(e.left + 14.0, e.top + 8.0, e.right - 60.0, e.top + 38.0);
    let txt = d().eqs[d().sel.min(d().eqs.len() - 1)].txt.clone();
    field_open(r, &txt, 17.0, false, |t, key| {
        let i = d().sel.min(d().eqs.len() - 1);
        if key != 27 {
            d().eqs[i].txt = t;
            reclassifica(d());
        }
        invalidate();
        if key == 13 {
            abrir_campo();
        }
    });
}
fn nova_equacao() {
    let n = d().eqs.len();
    let e = eq_nova(d(), n);
    d().eqs.push(e);
    d().sel = n;
    invalidate();
    abrir_campo();
}
fn novo_grafico(tres_d: bool, modelo: usize) {
    a().doc = Some(doc_novo(tres_d, modelo));
    invalidate();
}
fn popup(itens: &[(String, bool)], x: f32, y: f32) -> i32 {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        for (i, (t, marca)) in itens.iter().enumerate() {
            let f = if *marca { MF_STRING | MF_CHECKED } else { MF_STRING };
            let _ = AppendMenuW(m, f, i + 1, pc(&wz(t)));
        }
        let p = to_screen(wnd(), (x * sc()) as i32, (y * sc()) as i32);
        let c = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, wnd(), None).0;
        let _ = DestroyMenu(m);
        c
    }
}
fn escolhe_cor(atual: [u8; 3]) -> Option<[u8; 3]> {
    unsafe {
        let mut cust = [COLORREF(0x00FF_FFFF); 16];
        let mut cc = CHOOSECOLORW {
            lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: wnd(),
            rgbResult: COLORREF(atual[0] as u32 | (atual[1] as u32) << 8 | (atual[2] as u32) << 16),
            lpCustColors: cust.as_mut_ptr(),
            Flags: CC_RGBINIT | CC_FULLOPEN,
            ..Default::default()
        };
        if ChooseColorW(&mut cc).as_bool() {
            let v = cc.rgbResult.0;
            Some([(v & 255) as u8, ((v >> 8) & 255) as u8, ((v >> 16) & 255) as u8])
        } else {
            None
        }
    }
}
fn zoom(f: f64, ancora: Option<(f32, f32)>) {
    let l = lay();
    if d().tres_d {
        d().zoom3 = (d().zoom3 * f).clamp(0.2, 8.0);
    } else {
        let v = vista(d(), l.canvas);
        let (mx, my) = ancora.unwrap_or(centro(l.canvas));
        let (xw, yw) = (v.x_de(mx), v.y_de(my));
        d().sx = (d().sx * f).clamp(1e-6, 1e9);
        d().sy = (d().sy * f).clamp(1e-6, 1e9);
        let (mid_x, mid_y) = centro(l.canvas);
        d().cx = xw - (mx - mid_x) as f64 / d().sx;
        d().cy = yw + (my - mid_y) as f64 / d().sy;
    }
    invalidate();
}
fn centro_origem() {
    let doc = d();
    if doc.tres_d {
        doc.yaw = 0.75;
        doc.pitch = 0.55;
        doc.zoom3 = 1.0;
    } else {
        doc.cx = if doc.log_x { 1.0 } else { 0.0 };
        doc.cy = if doc.log_y { 1.0 } else { 0.0 };
    }
    invalidate();
}
fn iguala_eixos() {
    let doc = d();
    if doc.tres_d {
        doc.igual3 = !doc.igual3;
    } else {
        doc.sy = doc.sx;
    }
    invalidate();
}
fn edita_faixa(i: usize, r: RectF) {
    let l = lay();
    let (atual, txt0) = if d().tres_d {
        (vec![d().r3], fmt_num(d().r3, passo_bom(d().r3, 50.0)))
    } else {
        let v = vista(d(), l.canvas);
        let (x0, x1, y0, y1) = v.faixa(l.canvas);
        let vs = vec![x0, x1, y0, y1];
        let p = if i < 2 { passo_bom(x1 - x0, 300.0) } else { passo_bom(y1 - y0, 300.0) };
        let t = fmt_num(vs[i], p);
        (vs, t)
    };
    let alvo = r;
    field_open(rf(alvo.left + 4.0, alvo.top + 3.0, alvo.right - 4.0, alvo.bottom - 3.0), &txt0, 13.0, false, move |t, key| {
        if key == 27 {
            return;
        }
        let Ok(v) = t.trim().replace(',', ".").parse::<f64>() else { return };
        if !v.is_finite() {
            return;
        }
        let c = a().canvas;
        let (w, h) = ((c.right - c.left) as f64, (c.bottom - c.top) as f64);
        if d().tres_d {
            d().r3 = v.abs().max(0.01);
        } else {
            let mut f = atual.clone();
            f[i] = v;
            if f[1] > f[0] && f[3] > f[2] {
                d().sx = w / (f[1] - f[0]);
                d().cx = (f[0] + f[1]) / 2.0;
                d().sy = h / (f[3] - f[2]);
                d().cy = (f[2] + f[3]) / 2.0;
            }
        }
        invalidate();
    });
}
fn copiar_equacoes() {
    let s: Vec<String> = d().eqs.iter().filter(|e| e.on && !matches!(e.txt.trim(), "y=" | "z=" | "r=" | "ρ=" | "")).map(|e| e.txt.clone()).collect();
    clipboard_set_text(wnd(), &s.join("\r\n"));
}
/// o gráfico como imagem na área de transferência (a captura da área do gráfico na janela)
fn copiar_imagem() {
    unsafe {
        use comum::windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
        use comum::windows::Win32::System::DataExchange::*;
        let h = wnd();
        let mut rc = RECT::default();
        let _ = GetClientRect(h, &mut rc);
        let (cw, ch) = (rc.right - rc.left, rc.bottom - rc.top);
        let hdc = GetDC(h);
        let mem = CreateCompatibleDC(hdc);
        let cheio = CreateCompatibleBitmap(hdc, cw, ch);
        let velho = SelectObject(mem, cheio);
        let _ = PrintWindow(h, mem, PRINT_WINDOW_FLAGS(3));
        let (s, c) = (sc(), a().canvas);
        let (x, y, w, hh) = ((c.left * s) as i32, (c.top * s) as i32, ((c.right - c.left) * s) as i32, ((c.bottom - c.top) * s) as i32);
        let mem2 = CreateCompatibleDC(hdc);
        let corte = CreateCompatibleBitmap(hdc, w.max(1), hh.max(1));
        let velho2 = SelectObject(mem2, corte);
        let _ = BitBlt(mem2, 0, 0, w, hh, mem, x, y, SRCCOPY);
        SelectObject(mem2, velho2);
        SelectObject(mem, velho);
        if OpenClipboard(h).is_ok() {
            let _ = EmptyClipboard();
            if SetClipboardData(2 /* CF_BITMAP */, HANDLE(corte.0)).is_err() {
                let _ = DeleteObject(corte);
            }
            let _ = CloseClipboard();
        } else {
            let _ = DeleteObject(corte);
        }
        let _ = DeleteDC(mem2);
        let _ = DeleteObject(cheio);
        let _ = DeleteDC(mem);
        ReleaseDC(h, hdc);
    }
}
fn menu_canvas(x: f32, y: f32) {
    unsafe {
        let (Ok(m), Ok(sub)) = (CreatePopupMenu(), CreatePopupMenu()) else { return };
        let _ = AppendMenuW(sub, MF_STRING, 11, pc(&wz("Image")));
        let _ = AppendMenuW(sub, MF_STRING, 12, pc(&wz("Equation")));
        let _ = AppendMenuW(m, MF_POPUP, sub.0 as usize, pc(&wz("Copy As")));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
        let marca = |b: bool| if b { MF_STRING | MF_CHECKED } else { MF_STRING };
        let _ = AppendMenuW(m, marca(d().eixos), 1, pc(&wz("Show Axes")));
        let _ = AppendMenuW(m, marca(d().quadro), 2, pc(&wz("Show Frame")));
        let _ = AppendMenuW(m, MF_STRING, 3, pc(&wz("Change Background…")));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(m, MF_STRING, 4, pc(&wz("New Graph…")));
        let p = to_screen(wnd(), (x * sc()) as i32, (y * sc()) as i32);
        let c = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, wnd(), None).0;
        let _ = DestroyMenu(m);
        match c {
            11 => copiar_imagem(),
            12 => copiar_equacoes(),
            1 => d().eixos = !d().eixos,
            2 => d().quadro = !d().quadro,
            3 => abre_fundo(),
            4 => abre_novo(),
            _ => {}
        }
        invalidate();
    }
}
fn abre_fundo() {
    a().backup = Some(d().ap.clone());
    a().modal = Some(Modal::Fundo(0));
}
fn abre_novo() {
    a().modal = Some(Modal::Novo(d().tres_d, d().modelo.min(7)));
}
fn fecha_modal(aceita: bool) {
    if !aceita {
        if let (Some(Modal::Fundo(_)), Some(b)) = (a().modal, a().backup.take()) {
            d().ap = b;
        }
    }
    a().modal = None;
    invalidate();
}
fn slider_valor(kind: i32, x: f32) {
    let Some(r) = a().hits.iter().find(|h| h.kind == kind).map(|h| h.r) else { return };
    let t = (((x - (r.left + 8.0)) / ((r.right - 8.0) - (r.left + 8.0))) as f64).clamp(0.0, 1.0);
    let ap = &mut d().ap;
    match kind {
        151 => ap.az = t * std::f64::consts::TAU,
        152 => ap.el = t * std::f64::consts::FRAC_PI_2,
        153 => ap.amb = t,
        161 => ap.detalhe = (16.0 + t * 64.0).round() as usize,
        _ => {}
    }
}
fn clique_modal(kind: i32, x: f32, y: f32) {
    match (a().modal, kind) {
        (Some(Modal::Novo(_, _)), 100 | 101) => a().modal = Some(Modal::Novo(kind == 101, 0)),
        (Some(Modal::Novo(t3, _)), 110..=117) => a().modal = Some(Modal::Novo(t3, (kind - 110) as usize)),
        (Some(Modal::Novo(..)), 120) => fecha_modal(true),
        (Some(Modal::Novo(t3, sel)), 121) => {
            novo_grafico(t3, sel);
            fecha_modal(true);
            abrir_campo();
        }
        (Some(Modal::Fundo(_)), 130..=132) => {
            let logica = if d().tres_d { (kind - 130) as usize } else if kind == 131 { 2 } else { 0 };
            a().modal = Some(Modal::Fundo(logica));
        }
        (Some(Modal::Fundo(_)), 140) => {
            let c = popup(&[("Uniform".into(), !d().ap.grad), ("Gradient".into(), d().ap.grad)], x, y);
            if c > 0 {
                d().ap.grad = c == 2;
            }
        }
        (Some(Modal::Fundo(_)), 141) => {
            if let Some(c) = escolhe_cor(d().ap.c1) {
                d().ap.c1 = c;
            }
        }
        (Some(Modal::Fundo(_)), 142) => {
            if let Some(c) = escolhe_cor(d().ap.c2) {
                d().ap.c2 = c;
            }
        }
        (Some(Modal::Fundo(_)), 150) => d().ap.luz = !d().ap.luz,
        (Some(Modal::Fundo(_)), 151..=153 | 161) => {
            a().arrasto = Some(Arrasto::Slider(kind));
            slider_valor(kind, x);
        }
        (Some(Modal::Fundo(_)), 160) => {
            let s = d().ap.superficie;
            let c = popup(&[("Solid".into(), s == 0), ("Wireframe".into(), s == 1), ("Solid + Wireframe".into(), s == 2)], x, y);
            if c > 0 {
                d().ap.superficie = (c - 1) as usize;
            }
        }
        (Some(Modal::Fundo(_)), 162) => d().igual3 = !d().igual3,
        (Some(Modal::Fundo(_)), 163) => d().ap.grade = !d().ap.grade,
        (Some(Modal::Fundo(_)), 164) => d().eixos = !d().eixos,
        (Some(Modal::Fundo(_)), 165) => d().quadro = !d().quadro,
        (Some(Modal::Fundo(_)), 170) => fecha_modal(false),
        (Some(Modal::Fundo(_)), 171) => fecha_modal(true),
        _ => {}
    }
    invalidate();
}
fn clique(x: f32, y: f32) {
    let hs: Vec<(i32, i64, RectF)> = a().hits.iter().map(|h| (h.kind, h.arg, h.r)).collect();
    for (kind, arg, r) in hs {
        if !in_rect(&r, x, y) {
            continue;
        }
        match kind {
            1 => {
                d().sel = arg as usize;
                invalidate();
                abrir_campo();
            }
            2 => {
                let i = arg as usize;
                d().eqs[i].on = !d().eqs[i].on;
            }
            3 => nova_equacao(),
            4 => abrir_campo(),
            5 => {
                let itens: Vec<(String, bool)> = PALETA.iter().map(|(rot, _)| (rot.to_string(), false)).collect();
                let c = popup(&itens, x, y);
                if c > 0 {
                    let i = d().sel.min(d().eqs.len() - 1);
                    d().eqs[i].txt.push_str(PALETA[(c - 1) as usize].1);
                    reclassifica(d());
                    invalidate();
                    abrir_campo();
                }
            }
            10 => a().ponteiro_tool = false,
            11 => a().ponteiro_tool = true,
            12 => zoom(1.25, None),
            13 => zoom(0.8, None),
            14 => centro_origem(),
            15 => iguala_eixos(),
            16 => a().inspetor = !a().inspetor,
            21 => d().eixos = !d().eixos,
            22 => d().quadro = !d().quadro,
            23 => {
                if d().tres_d {
                    d().igual3 = !d().igual3;
                } else {
                    d().ap.grade = !d().ap.grade;
                }
            }
            30..=33 => edita_faixa((kind - 30) as usize, r),
            40 => {
                let i = d().sel.min(d().eqs.len() - 1);
                d().eqs[i].cor = arg as usize;
            }
            41 | 42 => {
                let i = d().sel.min(d().eqs.len() - 1);
                let l = d().eqs[i].larg + if kind == 42 { 0.5 } else { -0.5 };
                d().eqs[i].larg = l.clamp(0.5, 8.0);
            }
            43 => {
                let i = d().sel.min(d().eqs.len() - 1);
                d().eqs[i].on = !d().eqs[i].on;
            }
            99 => a().arrasto = Some(Arrasto::Canvas(x, y)),
            _ => {}
        }
        break;
    }
    invalidate();
}
fn menu_equacao(i: usize, x: f32, y: f32) {
    let c = popup(&[("Delete".into(), false)], x, y);
    if c == 1 && d().eqs.len() > 1 {
        d().eqs.remove(i);
        d().sel = d().sel.min(d().eqs.len() - 1);
    } else if c == 1 {
        d().eqs[0].txt = prefixo(d()).to_string();
        reclassifica(d());
    }
    invalidate();
}

extern "system" fn proc_(h: HWND, m: u32, w_: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_PAINT => return wm_paint(h, paint),
            WM_ERASEBKGND => return LRESULT(1),
            WM_SIZE => {
                on_size(l);
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                on_dpi(w_, l);
                return LRESULT(0);
            }
            WM_SETTINGCHANGE => {
                invalidate();
                return LRESULT(0);
            }
            WM_CTLCOLOREDIT => {
                return field_colors(HDC(w_.0 as *mut _), if dark() { colorref(30, 30, 30) } else { colorref(255, 255, 255) });
            }
            WM_FIELDLOST => {
                let fh = app2d::s().field.h;
                if !fh.0.is_null() && GetFocus() != fh {
                    field_close();
                }
                return LRESULT(0);
            }
            x if x == WM_APP + 30 => {
                if app2d::s().field.h.0.is_null() && a().modal.is_none() {
                    abrir_campo();
                }
                return LRESULT(0);
            }
            WM_MOUSEWHEEL => {
                let p = screen_to_client(h, l);
                let (x, y) = (p.x as f32 / sc(), p.y as f32 / sc());
                if a().modal.is_none() && in_rect(&a().canvas, x, y) {
                    zoom(1.1f64.powf(wheel_delta(w_) as f64 / 120.0), Some((x, y)));
                }
                return LRESULT(0);
            }
            WM_LBUTTONDOWN => {
                let (x, y) = (get_x_lparam(l) as f32 / sc(), get_y_lparam(l) as f32 / sc());
                let _ = SetCapture(h);
                if a().modal.is_some() {
                    let hs: Vec<(i32, RectF)> = a().hits.iter().map(|k| (k.kind, k.r)).collect();
                    if let Some((k, _)) = hs.into_iter().find(|(_, r)| in_rect(r, x, y)) {
                        clique_modal(k, x, y);
                    }
                    return LRESULT(0);
                }
                if !app2d::s().field.h.0.is_null() {
                    field_close();
                }
                clique(x, y);
                return LRESULT(0);
            }
            WM_MOUSEMOVE => {
                let (x, y) = (get_x_lparam(l) as f32 / sc(), get_y_lparam(l) as f32 / sc());
                a().mouse = Some((x, y));
                match a().arrasto {
                    Some(Arrasto::Slider(k)) => {
                        slider_valor(k, x);
                        invalidate();
                    }
                    Some(Arrasto::Canvas(ux, uy)) => {
                        let (dx, dy) = ((x - ux) as f64, (y - uy) as f64);
                        a().arrasto = Some(Arrasto::Canvas(x, y));
                        if !a().ponteiro_tool {
                            if d().tres_d {
                                d().yaw += dx * 0.01;
                                d().pitch = (d().pitch + dy * 0.01).clamp(-1.55, 1.55);
                            } else {
                                d().cx -= dx / d().sx;
                                d().cy += dy / d().sy;
                            }
                        }
                        invalidate();
                    }
                    None => {
                        if a().ponteiro_tool && a().modal.is_none() && in_rect(&a().canvas, x, y) {
                            invalidate();
                        }
                    }
                }
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                if a().arrasto.take().is_some() {
                    invalidate();
                }
                return LRESULT(0);
            }
            WM_RBUTTONUP => {
                let (x, y) = (get_x_lparam(l) as f32 / sc(), get_y_lparam(l) as f32 / sc());
                if a().modal.is_some() {
                    return LRESULT(0);
                }
                if !app2d::s().field.h.0.is_null() {
                    field_close();
                }
                let hs: Vec<(i32, i64, RectF)> = a().hits.iter().map(|k| (k.kind, k.arg, k.r)).collect();
                if let Some((k, arg, _)) = hs.into_iter().find(|(_, _, r)| in_rect(r, x, y)) {
                    match k {
                        99 => menu_canvas(x, y),
                        1 => menu_equacao(arg as usize, x, y),
                        _ => {}
                    }
                }
                return LRESULT(0);
            }
            WM_KEYDOWN => {
                if w_.0 == VK_ESCAPE.0 as usize && a().modal.is_some() {
                    fecha_modal(false);
                } else if key_down(VK_CONTROL.0) && w_.0 == 'N' as usize {
                    abre_novo();
                    invalidate();
                } else if key_down(VK_CONTROL.0) && w_.0 == 'W' as usize {
                    let _ = DestroyWindow(h);
                }
                return LRESULT(0);
            }
            WM_ACTIVATE => {
                if loword(w_.0) != WA_INACTIVE as u32 && a().pronto && a().modal.is_none() && app2d::s().field.h.0.is_null() {
                    abrir_campo();
                }
                return LRESULT(0);
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(h, m, w_, l)
    }
}

fn main() {
    if !app2d::init() {
        std::process::exit(1);
    }
    use DWRITE_TEXT_ALIGNMENT_CENTER as C;
    use DWRITE_TEXT_ALIGNMENT_LEADING as L;
    use DWRITE_TEXT_ALIGNMENT_TRAILING as T;
    let n = DWRITE_FONT_WEIGHT_NORMAL;
    let sb = DWRITE_FONT_WEIGHT_SEMI_BOLD;
    let mut app = App { inspetor: false, ..Default::default() };
    for (k, v) in [
        ("t9", fmt_full(9.0, n, L, false, None)),
        ("t9c", fmt_full(9.0, n, C, false, None)),
        ("t10", fmt_full(10.0, n, L, false, None)),
        ("t10c", fmt_full(10.0, n, C, false, None)),
        ("t10r", fmt_full(10.0, n, T, false, None)),
        ("t11", fmt_full(11.0, n, L, false, None)),
        ("t13", fmt_full(13.0, n, L, false, None)),
        ("t13b", fmt_full(13.0, sb, L, false, None)),
        ("t13c", fmt_full(13.0, n, C, false, None)),
        ("t13ci", fmt_full(14.0, sb, C, false, None)),
        ("t13r", fmt_full(13.0, n, T, false, None)),
        ("t15", fmt_full(15.0, n, L, false, None)),
        ("t17", fmt_full(17.0, n, L, false, None)),
    ] {
        app.tf.insert(k, v);
    }
    app.doc = Some(doc_novo(false, 0));
    app.modal = Some(Modal::Novo(false, 0));
    *A.get() = Some(app);
    set_bar_wanted(BARRA);
    set_bar_sempre();
    let Some(h) = create_main("GrapherJanela", &tr("Grapher"), proc_, 1100, 720) else { std::process::exit(1) };
    show(h, SW_SHOWNORMAL);
    std::process::exit(run());
}
