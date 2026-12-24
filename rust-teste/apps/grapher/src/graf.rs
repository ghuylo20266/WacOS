//! A matemática dos gráficos do Grapher: que tipo de equação é, as amostras das curvas (explícita, polar, paramétrica,
//! implícita por "marching squares"), as grades das superfícies 3D (cartesiana, cilíndrica, esférica), a câmera 3D e as
//! marcas dos eixos. Só `std`: roda e é testada fora do Windows (`cargo test`).

use crate::expr::*;
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sistema {
    Cartesiano,
    Cilindrico,
    Esferico,
}

#[derive(Clone, Debug)]
pub enum Tipo {
    /// y = f(x)
    Y(Expr),
    /// x = g(y)
    X(Expr),
    /// r = h(θ)
    Polar(Expr),
    /// (f(t), g(t))
    Param(Expr, Expr),
    /// F(x, y) = 0, com F = lado esquerdo - lado direito
    Implicita(Expr),
    /// z = f(x, y)
    Superficie(Expr),
    /// r = f(θ, z)
    Cilindrica(Expr),
    /// ρ = f(θ, φ)
    Esferica(Expr),
}

/// divide em `=` fora de parênteses (só o primeiro)
fn divide_igual(s: &str) -> Option<(&str, &str)> {
    let mut nivel = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => nivel += 1,
            ')' => nivel -= 1,
            '=' if nivel == 0 => return Some((&s[..i], &s[i + 1..])),
            _ => {}
        }
    }
    None
}

/// "(cos(t), sin(t))" -> as duas fórmulas
fn tupla(s: &str) -> Option<(String, String)> {
    let s = s.trim();
    if !(s.starts_with('(') && s.ends_with(')')) {
        return None;
    }
    let miolo = &s[1..s.len() - 1];
    let mut nivel = 0;
    let mut corte = None;
    for (i, c) in miolo.char_indices() {
        match c {
            '(' => nivel += 1,
            ')' => nivel -= 1,
            ',' if nivel == 0 => {
                if corte.is_some() {
                    return None;
                }
                corte = Some(i);
            }
            _ => {}
        }
    }
    let i = corte?;
    Some((miolo[..i].to_string(), miolo[i + 1..].to_string()))
}

pub fn classifica(txt: &str, tres_d: bool, sis: Sistema, polar: bool) -> Result<Tipo, String> {
    let txt = txt.trim();
    if txt.is_empty() {
        return Err("vazia".into());
    }
    if !tres_d {
        if let Some((a, b)) = tupla(txt) {
            return Ok(Tipo::Param(Expr::parse(&a)?, Expr::parse(&b)?));
        }
    }
    let (lhs, rhs) = match divide_igual(txt) {
        Some((l, r)) => (l.trim().to_lowercase(), r.trim()),
        None => (
            if tres_d {
                match sis {
                    Sistema::Cartesiano => "z",
                    Sistema::Cilindrico => "r",
                    Sistema::Esferico => "ρ",
                }
            } else if polar {
                "r"
            } else {
                "y"
            }
            .to_string(),
            txt,
        ),
    };
    let e = Expr::parse(rhs)?;
    if tres_d {
        return match (sis, lhs.as_str()) {
            (Sistema::Cartesiano, "z") => Ok(Tipo::Superficie(e)),
            (Sistema::Cilindrico, "r") => Ok(Tipo::Cilindrica(e)),
            (Sistema::Esferico, "ρ" | "rho" | "r") => Ok(Tipo::Esferica(e)),
            _ => Err(match sis {
                Sistema::Cartesiano => "use z = f(x, y)".into(),
                Sistema::Cilindrico => "use r = f(θ, z)".into(),
                Sistema::Esferico => "use ρ = f(θ, φ)".into(),
            }),
        };
    }
    let usa = |v: u8| e.usa[v as usize];
    match lhs.as_str() {
        "y" if !usa(VY) => Ok(Tipo::Y(e)),
        "x" if !usa(VX) => Ok(Tipo::X(e)),
        "r" | "ρ" | "rho" if !usa(VX) && !usa(VY) => Ok(Tipo::Polar(e)),
        _ => {
            let f = Expr::parse(&format!("({})-({})", if divide_igual(txt).is_some() { &txt[..txt.find('=').unwrap()] } else { "y" }, rhs))?;
            Ok(Tipo::Implicita(f))
        }
    }
}

// ---------------------------------------------------------------- curvas 2D
pub type Seg = Vec<(f64, f64)>;

fn ok(v: f64) -> bool {
    v.is_finite() && v.abs() < 1e12
}
fn vars(x: f64, y: f64) -> Vars {
    [x, y, 0.0, 0.0, 0.0, 0.0]
}

/// y = f(x) em [x0, x1] com `n` amostras (geométricas se `log_x`); quebra nas assíntotas e fora do domínio
pub fn amostra_y(f: &Expr, x0: f64, x1: f64, n: usize, y0: f64, y1: f64, log_x: bool) -> Vec<Seg> {
    let h = (y1 - y0).abs().max(1e-300);
    let mut out: Vec<Seg> = Vec::new();
    let mut atual: Seg = Vec::new();
    let mut ant: Option<f64> = None;
    for i in 0..=n {
        let u = i as f64 / n as f64;
        let x = if log_x && x0 > 0.0 && x1 > 0.0 { x0 * (x1 / x0).powf(u) } else { x0 + (x1 - x0) * u };
        let y = f.eval(&vars(x, 0.0));
        let valido = ok(y) && y.abs() < 1e4 * h.max(y0.abs()).max(y1.abs());
        let salto = match (ant, valido) {
            (Some(a), true) => a.signum() != y.signum() && (a - y).abs() > 1.5 * h,
            _ => false,
        };
        if !valido || salto {
            if atual.len() > 1 {
                out.push(std::mem::take(&mut atual));
            } else {
                atual.clear();
            }
            ant = None;
            if !valido {
                continue;
            }
        }
        atual.push((x, y));
        ant = Some(y);
    }
    if atual.len() > 1 {
        out.push(atual);
    }
    out
}

/// x = g(y) em [y0, y1]
pub fn amostra_x(g: &Expr, y0: f64, y1: f64, n: usize, x0: f64, x1: f64) -> Vec<Seg> {
    amostra_y(&troca_xy(g), y0, y1, n, x0, x1, false).into_iter().map(|s| s.into_iter().map(|(a, b)| (b, a)).collect()).collect()
}
/// a fórmula g(y) vista como função de x (as variáveis x e y trocam de lugar)
fn troca_xy(g: &Expr) -> Expr {
    let mut e = g.clone();
    e.trocar_xy();
    e
}

pub fn amostra_polar(h: &Expr, t0: f64, t1: f64, n: usize) -> Vec<Seg> {
    amostra_param_fn(|t| {
        let mut v = [0.0; NV];
        v[VT as usize] = t;
        let r = h.eval(&v);
        (r * t.cos(), r * t.sin())
    }, t0, t1, n)
}
pub fn amostra_param(fx: &Expr, fy: &Expr, t0: f64, t1: f64, n: usize) -> Vec<Seg> {
    amostra_param_fn(|t| {
        let mut v = [0.0; NV];
        v[VT as usize] = t;
        (fx.eval(&v), fy.eval(&v))
    }, t0, t1, n)
}
fn amostra_param_fn(f: impl Fn(f64) -> (f64, f64), t0: f64, t1: f64, n: usize) -> Vec<Seg> {
    let mut out = Vec::new();
    let mut atual: Seg = Vec::new();
    for i in 0..=n {
        let t = t0 + (t1 - t0) * i as f64 / n as f64;
        let (x, y) = f(t);
        if ok(x) && ok(y) {
            atual.push((x, y));
        } else {
            if atual.len() > 1 {
                out.push(std::mem::take(&mut atual));
            }
            atual.clear();
        }
    }
    if atual.len() > 1 {
        out.push(atual);
    }
    out
}

/// F(x, y) = 0 por "marching squares" numa grade nx × ny
pub fn implicita(f: &Expr, x0: f64, x1: f64, y0: f64, y1: f64, nx: usize, ny: usize) -> Vec<((f64, f64), (f64, f64))> {
    let (dx, dy) = ((x1 - x0) / nx as f64, (y1 - y0) / ny as f64);
    let mut val = vec![f64::NAN; (nx + 1) * (ny + 1)];
    for j in 0..=ny {
        for i in 0..=nx {
            val[j * (nx + 1) + i] = f.eval(&vars(x0 + dx * i as f64, y0 + dy * j as f64));
        }
    }
    let mut segs = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            let (a, b, c, d) = (val[j * (nx + 1) + i], val[j * (nx + 1) + i + 1], val[(j + 1) * (nx + 1) + i + 1], val[(j + 1) * (nx + 1) + i]);
            if !(ok(a) && ok(b) && ok(c) && ok(d)) {
                continue;
            }
            let (xa, ya) = (x0 + dx * i as f64, y0 + dy * j as f64);
            // as quatro arestas: embaixo (a-b), direita (b-c), em cima (d-c), esquerda (a-d)
            let cruz = |p: f64, q: f64| (p > 0.0) != (q > 0.0);
            let ponto = |p: f64, q: f64| p / (p - q);
            let mut e: [Option<(f64, f64)>; 4] = [None; 4];
            if cruz(a, b) {
                e[0] = Some((xa + dx * ponto(a, b), ya));
            }
            if cruz(b, c) {
                e[1] = Some((xa + dx, ya + dy * ponto(b, c)));
            }
            if cruz(d, c) {
                e[2] = Some((xa + dx * ponto(d, c), ya + dy));
            }
            if cruz(a, d) {
                e[3] = Some((xa, ya + dy * ponto(a, d)));
            }
            let pts: Vec<(usize, (f64, f64))> = e.iter().enumerate().filter_map(|(k, p)| p.map(|p| (k, p))).collect();
            match pts.len() {
                2 => segs.push((pts[0].1, pts[1].1)),
                4 => {
                    // ponto de sela: o centro decide como ligar
                    let centro = (a + b + c + d) / 4.0 > 0.0;
                    if centro == (a > 0.0) {
                        segs.push((e[0].unwrap(), e[1].unwrap()));
                        segs.push((e[2].unwrap(), e[3].unwrap()));
                    } else {
                        segs.push((e[0].unwrap(), e[3].unwrap()));
                        segs.push((e[2].unwrap(), e[1].unwrap()));
                    }
                }
                _ => {}
            }
        }
    }
    segs
}

// ---------------------------------------------------------------- superfícies 3D
pub type Grade = Vec<Vec<Option<[f64; 3]>>>;

fn p3(x: f64, y: f64, z: f64) -> Option<[f64; 3]> {
    if ok(x) && ok(y) && ok(z) {
        Some([x, y, z])
    } else {
        None
    }
}

pub fn grade_z(f: &Expr, x0: f64, x1: f64, y0: f64, y1: f64, n: usize) -> Grade {
    (0..=n)
        .map(|j| {
            (0..=n)
                .map(|i| {
                    let (x, y) = (x0 + (x1 - x0) * i as f64 / n as f64, y0 + (y1 - y0) * j as f64 / n as f64);
                    p3(x, y, f.eval(&vars(x, y)))
                })
                .collect()
        })
        .collect()
}
/// r = f(θ, z): as colunas são θ de 0 a 2π, as linhas são z
pub fn grade_cil(f: &Expr, z0: f64, z1: f64, n: usize) -> Grade {
    (0..=n)
        .map(|j| {
            (0..=n)
                .map(|i| {
                    let (t, z) = (TAU * i as f64 / n as f64, z0 + (z1 - z0) * j as f64 / n as f64);
                    let mut v = [0.0; NV];
                    v[VT as usize] = t;
                    v[VZ as usize] = z;
                    let r = f.eval(&v);
                    p3(r * t.cos(), r * t.sin(), z)
                })
                .collect()
        })
        .collect()
}
/// ρ = f(θ, φ): as colunas são θ de 0 a 2π, as linhas são φ de 0 a π
pub fn grade_esf(f: &Expr, n: usize) -> Grade {
    (0..=n)
        .map(|j| {
            (0..=n)
                .map(|i| {
                    let (t, ph) = (TAU * i as f64 / n as f64, PI * j as f64 / n as f64);
                    let mut v = [0.0; NV];
                    v[VT as usize] = t;
                    v[VP as usize] = ph;
                    let r = f.eval(&v);
                    p3(r * ph.sin() * t.cos(), r * ph.sin() * t.sin(), r * ph.cos())
                })
                .collect()
        })
        .collect()
}

// ---------------------------------------------------------------- câmera e sombreamento
#[derive(Clone, Copy, Debug)]
pub struct Cam {
    pub yaw: f64,
    pub pitch: f64,
    /// pixels por unidade
    pub zoom: f64,
    pub cx: f64,
    pub cy: f64,
}
impl Cam {
    /// (x da tela, y da tela com o y para baixo, profundidade: maior = mais longe)
    pub fn proj(&self, p: [f64; 3]) -> (f64, f64, f64) {
        let (sy, cy_) = self.yaw.sin_cos();
        let (x1, y1) = (p[0] * cy_ - p[1] * sy, p[0] * sy + p[1] * cy_);
        let (sp, cp) = self.pitch.sin_cos();
        let (y2, z2) = (y1 * cp - p[2] * sp, y1 * sp + p[2] * cp);
        (self.cx + self.zoom * x1, self.cy - self.zoom * z2, y2)
    }
}

pub fn luz_dir(azimute: f64, elevacao: f64) -> [f64; 3] {
    [elevacao.cos() * azimute.cos(), elevacao.cos() * azimute.sin(), elevacao.sin()]
}
pub fn normal(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> [f64; 3] {
    let (u, v) = ([c[0] - a[0], c[1] - a[1], c[2] - a[2]], [d[0] - b[0], d[1] - b[1], d[2] - b[2]]);
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let m = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if m < 1e-300 {
        [0.0, 0.0, 1.0]
    } else {
        [n[0] / m, n[1] / m, n[2] / m]
    }
}

#[derive(Clone, Debug)]
pub struct Quad {
    pub pts: [(f64, f64); 4],
    pub prof: f64,
    /// o brilho (0..1) da luz sobre a face
    pub br: f64,
    /// a altura média, para colorir por altura
    pub z: f64,
}

/// as faces da grade, já projetadas e ordenadas das mais longe para as mais perto (algoritmo do pintor)
pub fn faces(g: &Grade, cam: &Cam, luz: [f64; 3], ambiente: f64) -> Vec<Quad> {
    let mut out = Vec::new();
    for j in 0..g.len().saturating_sub(1) {
        for i in 0..g[j].len().saturating_sub(1) {
            let (Some(a), Some(b), Some(c), Some(d)) = (g[j][i], g[j][i + 1], g[j + 1][i + 1], g[j + 1][i]) else { continue };
            let n = normal(a, b, c, d);
            let dif = (n[0] * luz[0] + n[1] * luz[1] + n[2] * luz[2]).abs(); // dois lados
            let pr = [cam.proj(a), cam.proj(b), cam.proj(c), cam.proj(d)];
            out.push(Quad {
                pts: [(pr[0].0, pr[0].1), (pr[1].0, pr[1].1), (pr[2].0, pr[2].1), (pr[3].0, pr[3].1)],
                prof: (pr[0].2 + pr[1].2 + pr[2].2 + pr[3].2) / 4.0,
                br: (ambiente + (1.0 - ambiente) * dif).clamp(0.0, 1.0),
                z: (a[2] + b[2] + c[2] + d[2]) / 4.0,
            });
        }
    }
    out.sort_by(|p, q| q.prof.partial_cmp(&p.prof).unwrap_or(std::cmp::Ordering::Equal));
    out
}

// ---------------------------------------------------------------- marcas dos eixos
/// um passo "bonito" (1, 2 ou 5 × 10^k) que dê cerca de `alvo` marcas na faixa
pub fn passo_bom(faixa: f64, alvo: f64) -> f64 {
    let bruto = (faixa / alvo.max(1.0)).abs().max(1e-300);
    let p = 10f64.powf(bruto.log10().floor());
    let m = bruto / p;
    p * if m < 1.5 {
        1.0
    } else if m < 3.5 {
        2.0
    } else if m < 7.5 {
        5.0
    } else {
        10.0
    }
}
pub fn marcas(min: f64, max: f64, passo: f64) -> Vec<f64> {
    if !(passo > 0.0) || !min.is_finite() || !max.is_finite() || (max - min) / passo > 5000.0 {
        return vec![];
    }
    let ini = (min / passo).ceil() as i64;
    let fim = (max / passo).floor() as i64;
    (ini..=fim).map(|k| k as f64 * passo).collect()
}
/// o número com as casas que o passo pede ("0.5", "2", "-1.5"), sem "-0"
pub fn fmt_num(v: f64, passo: f64) -> String {
    let casas = if passo >= 1.0 { 0 } else { (-passo.log10().floor()) as usize + usize::from(passo.log10().fract().abs() > 1e-9 && false) };
    let casas = casas.min(8);
    let s = format!("{:.*}", casas, v);
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s == "-0" {
        "0".into()
    } else {
        s
    }
}
/// ângulos em múltiplos de π: "0.5π", "π", "1.5π" (o gráfico polar do Grapher)
pub fn fmt_pi(v: f64) -> String {
    let k = v / PI;
    if k.abs() < 1e-9 {
        return "0".into();
    }
    let s = format!("{:.2}", k);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    match s {
        "1" => "π".into(),
        "-1" => "-π".into(),
        _ => format!("{s}π"),
    }
}

// ---------------------------------------------------------------- o quadro 3D com bitmap e profundidade
/// Um quadro de pixels (BGRA, opaco) com a profundidade de cada pixel: triângulos e linhas "escondem" uns aos outros
/// certo, sem ordenar nada. A profundidade é a da câmera (`Cam::proj`): menor = mais perto.
pub struct Raster {
    pub w: usize,
    pub h: usize,
    pub cor: Vec<u8>,
    pub z: Vec<f32>,
}

impl Raster {
    pub fn novo(w: usize, h: usize) -> Raster {
        Raster { w, h, cor: vec![255; w * h * 4], z: vec![f32::INFINITY; w * h] }
    }
    pub fn fundo_uniforme(&mut self, c: [u8; 3]) {
        for p in self.cor.chunks_exact_mut(4) {
            p.copy_from_slice(&[c[2], c[1], c[0], 255]);
        }
    }
    pub fn fundo_degrade(&mut self, topo: [u8; 3], base: [u8; 3]) {
        for y in 0..self.h {
            let t = if self.h > 1 { y as f32 / (self.h - 1) as f32 } else { 0.0 };
            let c: Vec<u8> = (0..3).map(|k| (topo[k] as f32 + (base[k] as f32 - topo[k] as f32) * t + 0.5) as u8).collect();
            for x in 0..self.w {
                let i = (y * self.w + x) * 4;
                self.cor[i..i + 4].copy_from_slice(&[c[2], c[1], c[0], 255]);
            }
        }
    }
    fn pinta(&mut self, i: usize, c: [u8; 3]) {
        self.cor[i * 4..i * 4 + 4].copy_from_slice(&[c[2], c[1], c[0], 255]);
    }
    /// um triângulo preenchido; cada ponto é (x da tela, y da tela, profundidade)
    pub fn triangulo(&mut self, a: (f64, f64, f64), b: (f64, f64, f64), c: (f64, f64, f64), cor: [u8; 3]) {
        let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        if area.abs() < 1e-12 || !area.is_finite() {
            return;
        }
        let x0 = a.0.min(b.0).min(c.0).floor().max(0.0) as i64;
        let x1 = a.0.max(b.0).max(c.0).ceil().min(self.w as f64 - 1.0) as i64;
        let y0 = a.1.min(b.1).min(c.1).floor().max(0.0) as i64;
        let y1 = a.1.max(b.1).max(c.1).ceil().min(self.h as f64 - 1.0) as i64;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let w0 = ((b.0 - px) * (c.1 - py) - (b.1 - py) * (c.0 - px)) / area;
                let w1 = ((c.0 - px) * (a.1 - py) - (c.1 - py) * (a.0 - px)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-9 || w1 < -1e-9 || w2 < -1e-9 {
                    continue;
                }
                let z = (w0 * a.2 + w1 * b.2 + w2 * c.2) as f32;
                let i = y as usize * self.w + x as usize;
                if z < self.z[i] {
                    self.z[i] = z;
                    self.pinta(i, cor);
                }
            }
        }
    }
    /// uma linha de 1 pixel que respeita a profundidade (não a muda); `folga` deixa a linha aparecer sobre a superfície que ela toca
    pub fn linha(&mut self, a: (f64, f64, f64), b: (f64, f64, f64), cor: [u8; 3], folga: f32) {
        if !(a.0.is_finite() && a.1.is_finite() && b.0.is_finite() && b.1.is_finite()) {
            return;
        }
        let passos = ((b.0 - a.0).abs().max((b.1 - a.1).abs()).ceil() as usize).clamp(1, 20000);
        for k in 0..=passos {
            let t = k as f64 / passos as f64;
            let (x, y, z) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t);
            if x < 0.0 || y < 0.0 || x >= self.w as f64 || y >= self.h as f64 {
                continue;
            }
            let i = y as usize * self.w + x as usize;
            if (z as f32) < self.z[i] + folga {
                self.pinta(i, cor);
            }
        }
    }
    /// a média de blocos `f` × `f` (o quadro foi desenhado em escala maior para suavizar as bordas)
    pub fn reduz(&self, f: usize) -> Raster {
        let (nw, nh) = (self.w / f, self.h / f);
        let mut o = Raster::novo(nw, nh);
        for y in 0..nh {
            for x in 0..nw {
                let mut s = [0u32; 3];
                for dy in 0..f {
                    for dx in 0..f {
                        let i = ((y * f + dy) * self.w + x * f + dx) * 4;
                        for k in 0..3 {
                            s[k] += self.cor[i + k] as u32;
                        }
                    }
                }
                let n = (f * f) as u32;
                let j = (y * nw + x) * 4;
                for k in 0..3 {
                    o.cor[j + k] = ((s[k] + n / 2) / n) as u8;
                }
            }
        }
        o
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn cl(s: &str) -> Result<Tipo, String> {
        classifica(s, false, Sistema::Cartesiano, false)
    }
    fn cl3(s: &str, sis: Sistema) -> Result<Tipo, String> {
        classifica(s, true, sis, false)
    }

    #[test]
    fn classifica_2d() {
        assert!(matches!(cl("x^2"), Ok(Tipo::Y(_))));
        assert!(matches!(cl("y = sin(x)"), Ok(Tipo::Y(_))));
        assert!(matches!(cl("y=2"), Ok(Tipo::Y(_))));
        assert!(matches!(cl("x = y^2"), Ok(Tipo::X(_))));
        assert!(matches!(cl("r = 1 + cos(θ)"), Ok(Tipo::Polar(_))));
        assert!(matches!(cl("x^2 + y^2 = 1"), Ok(Tipo::Implicita(_))));
        assert!(matches!(cl("y = x*y"), Ok(Tipo::Implicita(_))), "y dos dois lados: implícita");
        assert!(matches!(cl("(cos(t), sin(t))"), Ok(Tipo::Param(_, _))));
        assert!(matches!(cl("(cos(min(t, 2)), t)"), Ok(Tipo::Param(_, _))), "a vírgula de dentro da função não separa");
        assert!(cl("").is_err() && cl("y =").is_err() && cl("sin(").is_err());
        assert!(matches!(classifica("1 + cos(θ)", false, Sistema::Cartesiano, true), Ok(Tipo::Polar(_))), "no gráfico polar, sem lado esquerdo é r =");
    }
    #[test]
    fn classifica_3d() {
        assert!(matches!(cl3("x^2 + y^2", Sistema::Cartesiano), Ok(Tipo::Superficie(_))));
        assert!(matches!(cl3("z = sin(x) cos(y)", Sistema::Cartesiano), Ok(Tipo::Superficie(_))));
        assert!(matches!(cl3("r = 1 + z^2", Sistema::Cilindrico), Ok(Tipo::Cilindrica(_))));
        assert!(matches!(cl3("ρ = 2", Sistema::Esferico), Ok(Tipo::Esferica(_))));
        assert!(cl3("y = x", Sistema::Cartesiano).is_err());
    }
    #[test]
    fn explicita_quebra_nas_assintotas() {
        let f = Expr::parse("tan(x)").unwrap();
        let segs = amostra_y(&f, -6.0, 6.0, 1200, -5.0, 5.0, false);
        // tan tem assíntotas em ±π/2 e ±3π/2: 4 assíntotas -> 5 ramos
        assert_eq!(segs.len(), 5, "ramos: {}", segs.len());
        // nenhum segmento atravessa uma assíntota
        for s in &segs {
            for w in s.windows(2) {
                assert!((w[1].1 - w[0].1).abs() < 10.0 || w[1].1.signum() == w[0].1.signum());
            }
        }
        // uma parábola é um ramo só
        let p = Expr::parse("x^2").unwrap();
        assert_eq!(amostra_y(&p, -3.0, 3.0, 300, -1.0, 9.0, false).len(), 1);
        // raiz: só onde existe
        let r = Expr::parse("sqrt(x)").unwrap();
        let s = amostra_y(&r, -4.0, 4.0, 400, -1.0, 3.0, false);
        assert_eq!(s.len(), 1);
        assert!(s[0].iter().all(|p| p.0 >= 0.0));
    }
    #[test]
    fn explicita_log_amostra_geometrica() {
        let f = Expr::parse("x").unwrap();
        let s = amostra_y(&f, 0.01, 100.0, 400, 0.0, 100.0, true);
        let p = &s[0];
        assert!((p[0].0 - 0.01).abs() < 1e-12 && (p.last().unwrap().0 - 100.0).abs() < 1e-9);
        // razão constante entre amostras vizinhas
        let r1 = p[1].0 / p[0].0;
        let r2 = p[201].0 / p[200].0;
        assert!((r1 - r2).abs() < 1e-9);
    }
    #[test]
    fn x_igual_a_funcao_de_y() {
        let g = Expr::parse("y^2").unwrap();
        let s = amostra_x(&g, -2.0, 2.0, 200, -1.0, 5.0);
        assert_eq!(s.len(), 1);
        // o ponto (4, 2): x = y^2 com y = 2
        assert!(s[0].iter().any(|&(x, y)| (y - 2.0).abs() < 1e-9 && (x - 4.0).abs() < 1e-9));
    }
    #[test]
    fn polar_cardioide_e_circulo() {
        let h = Expr::parse("1 + cos(θ)").unwrap();
        let s = amostra_polar(&h, 0.0, TAU, 720);
        assert_eq!(s.len(), 1);
        // (2, 0) no começo e na ponta do cardioide
        assert!((s[0][0].0 - 2.0).abs() < 1e-9 && s[0][0].1.abs() < 1e-9);
        let c = Expr::parse("3").unwrap();
        let s = amostra_polar(&c, 0.0, TAU, 360);
        assert!(s[0].iter().all(|&(x, y)| ((x * x + y * y).sqrt() - 3.0).abs() < 1e-9));
    }
    #[test]
    fn parametrica_circulo() {
        let (fx, fy) = (Expr::parse("2cos(t)").unwrap(), Expr::parse("2sin(t)").unwrap());
        let s = amostra_param(&fx, &fy, 0.0, TAU, 360);
        assert!(s[0].iter().all(|&(x, y)| ((x * x + y * y).sqrt() - 2.0).abs() < 1e-9));
    }
    #[test]
    fn implicita_circulo_tem_o_comprimento_certo() {
        let f = Expr::parse("x^2 + y^2 - 1").unwrap();
        let segs = implicita(&f, -2.0, 2.0, -2.0, 2.0, 160, 160);
        let comp: f64 = segs.iter().map(|((ax, ay), (bx, by))| ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt()).sum();
        assert!((comp - TAU).abs() < 0.02 * TAU, "comprimento {comp}");
        // todo ponto está sobre o círculo
        assert!(segs.iter().all(|&((x, y), _)| ((x * x + y * y).sqrt() - 1.0).abs() < 0.02));
    }
    #[test]
    fn implicita_reta_e_hiperbole_e_sela() {
        let reta = Expr::parse("y - x").unwrap();
        let segs = implicita(&reta, -2.0, 2.0, -2.0, 2.0, 40, 40);
        assert!(!segs.is_empty() && segs.iter().all(|&((x, y), (u, v))| (x - y).abs() < 1e-9 && (u - v).abs() < 1e-9));
        // xy = 1: dois ramos, e nenhum segmento perto da origem
        let h = Expr::parse("x*y - 1").unwrap();
        let segs = implicita(&h, -4.0, 4.0, -4.0, 4.0, 200, 200);
        assert!(segs.iter().all(|&((x, y), _)| (x * y - 1.0).abs() < 0.05 && x.abs() > 0.2));
        // a sela x*y = 0 (dois eixos) não pode dar erro
        let eixos = Expr::parse("x*y").unwrap();
        assert!(!implicita(&eixos, -1.0, 1.0, -1.0, 1.0, 21, 21).is_empty());
    }
    #[test]
    fn superficies_tem_o_tamanho_certo() {
        let f = Expr::parse("x^2 + y^2").unwrap();
        let g = grade_z(&f, -2.0, 2.0, -2.0, 2.0, 20);
        assert_eq!((g.len(), g[0].len()), (21, 21));
        assert_eq!(g[10][10], Some([0.0, 0.0, 0.0]));
        assert_eq!(g[20][20], Some([2.0, 2.0, 8.0]));
        // esfera de raio 2: todos os pontos a distância 2
        let e = grade_esf(&Expr::parse("2").unwrap(), 24);
        assert!(e.iter().flatten().flatten().all(|p| ((p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt() - 2.0).abs() < 1e-9));
        // cilindro de raio 1
        let c = grade_cil(&Expr::parse("1").unwrap(), -1.0, 1.0, 16);
        assert!(c.iter().flatten().flatten().all(|p| ((p[0] * p[0] + p[1] * p[1]).sqrt() - 1.0).abs() < 1e-9));
        // fora do domínio vira buraco, não erro
        let r = grade_z(&Expr::parse("sqrt(x)").unwrap(), -1.0, 1.0, -1.0, 1.0, 4);
        assert!(r[0][0].is_none() && r[0][4].is_some());
    }
    #[test]
    fn camera_projeta_certo() {
        let cam = Cam { yaw: 0.0, pitch: 0.0, zoom: 10.0, cx: 100.0, cy: 100.0 };
        assert_eq!(cam.proj([1.0, 0.0, 0.0]).0, 110.0);
        assert_eq!(cam.proj([0.0, 0.0, 1.0]).1, 90.0, "z para cima na tela");
        assert!(cam.proj([0.0, 1.0, 0.0]).2 > cam.proj([0.0, -1.0, 0.0]).2, "y maior = mais longe");
        // a rotação não muda distâncias (só o plano da tela as mostra)
        let c = Cam { yaw: 0.7, pitch: 0.4, ..cam };
        let a = c.proj([1.0, 2.0, 3.0]);
        let o = c.proj([0.0, 0.0, 0.0]);
        let len = ((a.0 - o.0) / 10.0).powi(2) + ((a.1 - o.1) / 10.0).powi(2) + a.2.powi(2);
        assert!((len - 14.0).abs() < 1e-9, "{len}");
        // volta de 90° em yaw: o eixo x passa a apontar para o fundo
        let c = Cam { yaw: PI / 2.0, ..cam };
        let p = c.proj([1.0, 0.0, 0.0]);
        assert!((p.0 - 100.0).abs() < 1e-9 && (p.2 - 1.0).abs() < 1e-9);
    }
    #[test]
    fn faces_ordenadas_do_fundo_para_a_frente_e_com_luz() {
        let f = Expr::parse("x^2 + y^2").unwrap();
        let g = grade_z(&f, -2.0, 2.0, -2.0, 2.0, 12);
        let cam = Cam { yaw: 0.6, pitch: 0.5, zoom: 30.0, cx: 0.0, cy: 0.0 };
        let q = faces(&g, &cam, luz_dir(0.8, 0.7), 0.3);
        assert_eq!(q.len(), 144);
        assert!(q.windows(2).all(|w| w[0].prof >= w[1].prof));
        assert!(q.iter().all(|f| (0.0..=1.0).contains(&f.br)));
        // um plano horizontal com a luz de cima é mais claro do que com a luz rasante
        let plano = grade_z(&Expr::parse("0").unwrap(), -1.0, 1.0, -1.0, 1.0, 2);
        let cima = faces(&plano, &cam, luz_dir(0.0, 1.5), 0.2)[0].br;
        let rasante = faces(&plano, &cam, luz_dir(0.0, 0.05), 0.2)[0].br;
        assert!(cima > rasante + 0.3);
    }
    #[test]
    fn marcas_e_numeros() {
        assert_eq!(passo_bom(10.0, 5.0), 2.0);
        assert_eq!(passo_bom(1.0, 5.0), 0.2);
        assert_eq!(passo_bom(100.0, 8.0), 10.0);
        assert_eq!(passo_bom(7.0, 5.0), 1.0);
        let m = marcas(-4.2, 4.2, 2.0);
        assert_eq!(m, vec![-4.0, -2.0, 0.0, 2.0, 4.0]);
        assert!(marcas(0.0, 1e9, 1.0).is_empty(), "marcas demais: não gera");
        assert_eq!(fmt_num(0.5, 0.5), "0.5");
        assert_eq!(fmt_num(-1.0, 0.5), "-1");
        assert_eq!(fmt_num(2.0, 2.0), "2");
        assert_eq!(fmt_num(-0.0, 0.1), "0");
        assert_eq!(fmt_num(0.30000000000000004, 0.1), "0.3");
        assert_eq!(fmt_pi(PI), "π");
        assert_eq!(fmt_pi(0.5 * PI), "0.5π");
        assert_eq!(fmt_pi(1.5 * PI), "1.5π");
        assert_eq!(fmt_pi(0.0), "0");
    }

    fn pixel(r: &Raster, x: usize, y: usize) -> [u8; 3] {
        let i = (y * r.w + x) * 4;
        [r.cor[i + 2], r.cor[i + 1], r.cor[i]]
    }
    #[test]
    fn raster_o_mais_perto_ganha_em_qualquer_ordem() {
        let mut r = Raster::novo(40, 40);
        r.fundo_uniforme([255, 255, 255]);
        let perto = [[0.0, 0.0, 1.0], [30.0, 0.0, 1.0], [0.0, 30.0, 1.0]];
        let longe = [[0.0, 0.0, 5.0], [30.0, 0.0, 5.0], [0.0, 30.0, 5.0]];
        let t = |p: &[[f64; 3]; 3]| ((p[0][0], p[0][1], p[0][2]), (p[1][0], p[1][1], p[1][2]), (p[2][0], p[2][1], p[2][2]));
        // o perto (verde) primeiro, o longe (vermelho) depois: o verde fica
        let (a, b, c) = t(&perto);
        r.triangulo(a, b, c, [0, 200, 0]);
        let (a, b, c) = t(&longe);
        r.triangulo(a, b, c, [200, 0, 0]);
        assert_eq!(pixel(&r, 5, 5), [0, 200, 0]);
        // ao contrário: o longe primeiro, o perto depois
        let mut r = Raster::novo(40, 40);
        let (a, b, c) = t(&longe);
        r.triangulo(a, b, c, [200, 0, 0]);
        let (a, b, c) = t(&perto);
        r.triangulo(a, b, c, [0, 200, 0]);
        assert_eq!(pixel(&r, 5, 5), [0, 200, 0]);
        // fora do triângulo o fundo continua
        assert_eq!(pixel(&r, 35, 35), [255, 255, 255]);
    }
    #[test]
    fn raster_area_do_triangulo_e_profundidade_inclinada() {
        let mut r = Raster::novo(100, 100);
        r.fundo_uniforme([0, 0, 0]);
        r.triangulo((10.0, 10.0, 0.0), (90.0, 10.0, 0.0), (10.0, 90.0, 0.0), [255, 255, 255]);
        let n = r.cor.chunks(4).filter(|p| p[0] == 255).count() as f64;
        assert!((n - 3200.0).abs() < 200.0, "área {n}");
        // um plano inclinado: a profundidade cresce da esquerda para a direita
        let mut r = Raster::novo(50, 10);
        r.triangulo((0.0, 0.0, 0.0), (50.0, 0.0, 10.0), (0.0, 10.0, 0.0), [1, 1, 1]);
        r.triangulo((50.0, 0.0, 10.0), (50.0, 10.0, 10.0), (0.0, 10.0, 0.0), [1, 1, 1]);
        assert!(r.z[2] < r.z[40] && (r.z[25] - 5.0).abs() < 0.2);
    }
    #[test]
    fn raster_linha_respeita_a_profundidade() {
        let mut r = Raster::novo(30, 30);
        r.fundo_uniforme([255, 255, 255]);
        r.triangulo((0.0, 0.0, 2.0), (30.0, 0.0, 2.0), (0.0, 30.0, 2.0), [0, 0, 200]);
        // atrás da superfície: some; na frente: aparece; encostada (dentro da folga): aparece
        r.linha((2.0, 5.0, 9.0), (20.0, 5.0, 9.0), [255, 0, 0], 0.01);
        assert_eq!(pixel(&r, 10, 5), [0, 0, 200]);
        r.linha((2.0, 8.0, 1.0), (20.0, 8.0, 1.0), [255, 0, 0], 0.01);
        assert_eq!(pixel(&r, 10, 8), [255, 0, 0]);
        r.linha((2.0, 11.0, 2.0), (20.0, 11.0, 2.0), [0, 255, 0], 0.05);
        assert_eq!(pixel(&r, 10, 11), [0, 255, 0]);
        // linhas fora do quadro e com valores ruins não estouram
        r.linha((-100.0, -100.0, 1.0), (500.0, 500.0, 1.0), [1, 2, 3], 0.0);
        r.linha((f64::NAN, 0.0, 0.0), (1.0, 1.0, 1.0), [1, 2, 3], 0.0);
    }
    #[test]
    fn raster_degrade_e_reducao() {
        let mut r = Raster::novo(4, 11);
        r.fundo_degrade([0, 0, 0], [200, 100, 50]);
        assert_eq!(pixel(&r, 0, 0), [0, 0, 0]);
        assert_eq!(pixel(&r, 3, 10), [200, 100, 50]);
        let mut g = Raster::novo(2, 2);
        g.fundo_uniforme([0, 0, 0]);
        g.cor[0..4].copy_from_slice(&[255, 255, 255, 255]);
        g.cor[4..8].copy_from_slice(&[255, 255, 255, 255]);
        let m = g.reduz(2);
        assert_eq!((m.w, m.h), (1, 1));
        assert!((m.cor[0] as i32 - 128).abs() <= 1);
    }
}
