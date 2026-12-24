//! O leitor de fórmulas do Grapher: "2x^2 - sin(x)/3", "x sin(x)", "sqrt(1 - x^2)", "r = 1 + cos(θ)".
//! Aceita a multiplicação sem sinal ("2x", "2(x+1)", "(x+1)(x-1)", "xy"), `^` com a direita primeiro, `-x^2` = -(x^2), funções com
//! ou sem parênteses ("sin x"), as constantes pi/π, e, tau e as variáveis x, y, z, r/ρ, t/θ, phi/φ. Só `std`.

pub const NV: usize = 6;
/// os valores das variáveis: x, y, z, r, theta, phi
pub type Vars = [f64; NV];
pub const VX: u8 = 0;
pub const VY: u8 = 1;
pub const VZ: u8 = 2;
pub const VR: u8 = 3;
pub const VT: u8 = 4;
pub const VP: u8 = 5;

#[derive(Clone, Copy)]
enum Fun {
    F1(fn(f64) -> f64),
    F2(fn(f64, f64) -> f64),
}

fn sgn(a: f64) -> f64 {
    if a > 0.0 {
        1.0
    } else if a < 0.0 {
        -1.0
    } else {
        0.0
    }
}

const FUNCS: &[(&str, Fun)] = &[
    ("sin", Fun::F1(|a| a.sin())),
    ("cos", Fun::F1(|a| a.cos())),
    ("tan", Fun::F1(|a| a.tan())),
    ("cot", Fun::F1(|a| 1.0 / a.tan())),
    ("sec", Fun::F1(|a| 1.0 / a.cos())),
    ("csc", Fun::F1(|a| 1.0 / a.sin())),
    ("asin", Fun::F1(|a| a.asin())),
    ("acos", Fun::F1(|a| a.acos())),
    ("atan", Fun::F1(|a| a.atan())),
    ("arcsin", Fun::F1(|a| a.asin())),
    ("arccos", Fun::F1(|a| a.acos())),
    ("arctan", Fun::F1(|a| a.atan())),
    ("sinh", Fun::F1(|a| a.sinh())),
    ("cosh", Fun::F1(|a| a.cosh())),
    ("tanh", Fun::F1(|a| a.tanh())),
    ("asinh", Fun::F1(|a| a.asinh())),
    ("acosh", Fun::F1(|a| a.acosh())),
    ("atanh", Fun::F1(|a| a.atanh())),
    ("exp", Fun::F1(|a| a.exp())),
    ("ln", Fun::F1(|a| a.ln())),
    ("log", Fun::F1(|a| a.log10())),
    ("log10", Fun::F1(|a| a.log10())),
    ("log2", Fun::F1(|a| a.log2())),
    ("sqrt", Fun::F1(|a| a.sqrt())),
    ("cbrt", Fun::F1(|a| a.cbrt())),
    ("abs", Fun::F1(|a| a.abs())),
    ("sign", Fun::F1(sgn)),
    ("sgn", Fun::F1(sgn)),
    ("floor", Fun::F1(|a| a.floor())),
    ("ceil", Fun::F1(|a| a.ceil())),
    ("round", Fun::F1(|a| a.round())),
    ("fract", Fun::F1(|a| a.fract())),
    ("min", Fun::F2(|a, b| a.min(b))),
    ("max", Fun::F2(|a, b| a.max(b))),
    ("pow", Fun::F2(|a, b| a.powf(b))),
    ("atan2", Fun::F2(|a, b| a.atan2(b))),
    ("hypot", Fun::F2(|a, b| a.hypot(b))),
    ("mod", Fun::F2(|a, b| a.rem_euclid(b))),
];

fn funcao(n: &str) -> Option<Fun> {
    FUNCS.iter().find(|(k, _)| *k == n).map(|(_, f)| *f)
}
fn variavel(n: &str) -> Option<u8> {
    Some(match n {
        "x" => VX,
        "y" => VY,
        "z" => VZ,
        "r" | "rho" | "ρ" => VR,
        "t" | "theta" | "θ" => VT,
        "phi" | "φ" => VP,
        _ => return None,
    })
}
fn constante(n: &str) -> Option<f64> {
    Some(match n {
        "pi" | "π" => std::f64::consts::PI,
        "e" => std::f64::consts::E,
        "tau" | "τ" => std::f64::consts::TAU,
        _ => return None,
    })
}
fn conhecido(n: &str) -> bool {
    funcao(n).is_some() || variavel(n).is_some() || constante(n).is_some()
}

#[derive(Clone, Debug)]
enum Ast {
    Num(f64),
    Var(u8),
    Neg(Box<Ast>),
    Bin(u8, Box<Ast>, Box<Ast>),
    F1(usize, Box<Ast>),
    F2(usize, Box<Ast>, Box<Ast>),
}

#[derive(Clone, Debug)]
pub struct Expr {
    ast: Ast,
    /// quais variáveis a fórmula usa
    pub usa: [bool; NV],
}

impl Expr {
    pub fn eval(&self, v: &Vars) -> f64 {
        ev(&self.ast, v)
    }
    pub fn parse(s: &str) -> Result<Expr, String> {
        let toks = tokens(s)?;
        let mut p = P { t: toks, i: 0, usa: [false; NV] };
        if p.t.is_empty() {
            return Err("vazia".into());
        }
        let ast = p.soma()?;
        if p.i < p.t.len() {
            return Err(format!("sobrou '{}'", p.t[p.i].txt()));
        }
        Ok(Expr { ast, usa: p.usa })
    }
    /// troca as variáveis x e y de lugar (para x = g(y) virar uma função de x)
    pub fn trocar_xy(&mut self) {
        fn troca(a: &mut Ast) {
            match a {
                Ast::Var(v) => {
                    if *v == VX {
                        *v = VY;
                    } else if *v == VY {
                        *v = VX;
                    }
                }
                Ast::Neg(x) | Ast::F1(_, x) => troca(x),
                Ast::Bin(_, l, r) | Ast::F2(_, l, r) => {
                    troca(l);
                    troca(r);
                }
                Ast::Num(_) => {}
            }
        }
        troca(&mut self.ast);
        self.usa.swap(VX as usize, VY as usize);
    }
    pub fn constante(&self) -> bool {
        !self.usa.iter().any(|&u| u)
    }
}

fn ev(a: &Ast, v: &Vars) -> f64 {
    match a {
        Ast::Num(n) => *n,
        Ast::Var(i) => v[*i as usize],
        Ast::Neg(x) => -ev(x, v),
        Ast::Bin(op, l, r) => {
            let (a, b) = (ev(l, v), ev(r, v));
            match op {
                b'+' => a + b,
                b'-' => a - b,
                b'*' => a * b,
                b'/' => a / b,
                _ => a.powf(b),
            }
        }
        Ast::F1(i, x) => match FUNCS[*i].1 {
            Fun::F1(f) => f(ev(x, v)),
            _ => f64::NAN,
        },
        Ast::F2(i, x, y) => match FUNCS[*i].1 {
            Fun::F2(f) => f(ev(x, v), ev(y, v)),
            _ => f64::NAN,
        },
    }
}

#[derive(Clone, Debug, PartialEq)]
enum T {
    Num(f64),
    Id(String),
    Op(char),
}
impl T {
    fn txt(&self) -> String {
        match self {
            T::Num(n) => n.to_string(),
            T::Id(s) => s.clone(),
            T::Op(c) => c.to_string(),
        }
    }
}

fn tokens(s: &str) -> Result<Vec<T>, String> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch.is_ascii_digit() || ch == '.' {
            let ini = i;
            let mut ponto = false;
            while i < c.len() && (c[i].is_ascii_digit() || (c[i] == '.' && !ponto)) {
                if c[i] == '.' {
                    ponto = true;
                }
                i += 1;
            }
            // expoente: 1e3, 2.5e-4 (só se depois do e vier um dígito)
            if i < c.len() && (c[i] == 'e' || c[i] == 'E') {
                let mut j = i + 1;
                if j < c.len() && (c[j] == '+' || c[j] == '-') {
                    j += 1;
                }
                if j < c.len() && c[j].is_ascii_digit() {
                    while j < c.len() && c[j].is_ascii_digit() {
                        j += 1;
                    }
                    i = j;
                }
            }
            let t: String = c[ini..i].iter().collect();
            out.push(T::Num(t.parse::<f64>().map_err(|_| format!("número '{t}'"))?));
        } else if ch.is_alphabetic() {
            let ini = i;
            while i < c.len() && c[i].is_alphabetic() {
                i += 1;
            }
            // log2, log10, atan2...: letras seguidas de dígitos, se o nome inteiro for uma função
            let mut j = i;
            while j < c.len() && c[j].is_ascii_digit() {
                j += 1;
            }
            let base: String = c[ini..i].iter().collect();
            if j > i {
                let com: String = c[ini..j].iter().collect();
                if funcao(&com).is_some() {
                    out.push(T::Id(com));
                    i = j;
                    continue;
                }
            }
            out.push(T::Id(base));
        } else if "+-*/^()|,√×·÷−".contains(ch) {
            out.push(T::Op(match ch {
                '×' | '·' => '*',
                '÷' => '/',
                '−' => '-',
                o => o,
            }));
            i += 1;
        } else {
            return Err(format!("símbolo '{ch}'"));
        }
    }
    Ok(out)
}

/// parte "xy", "sinx", "2pi" em nomes conhecidos
fn parte(nome: &str) -> Option<Vec<String>> {
    if nome.is_empty() {
        return Some(vec![]);
    }
    if conhecido(nome) {
        return Some(vec![nome.to_string()]);
    }
    let cs: Vec<char> = nome.chars().collect();
    // o prefixo mais longo que é um nome conhecido
    for n in (1..=cs.len()).rev() {
        let pre: String = cs[..n].iter().collect();
        if conhecido(&pre) {
            let resto: String = cs[n..].iter().collect();
            if let Some(mut r) = parte(&resto) {
                let mut v = vec![pre];
                v.append(&mut r);
                return Some(v);
            }
        }
    }
    None
}

struct P {
    t: Vec<T>,
    i: usize,
    usa: [bool; NV],
}

impl P {
    fn olha(&self) -> Option<&T> {
        self.t.get(self.i)
    }
    fn op(&mut self, c: char) -> bool {
        if self.olha() == Some(&T::Op(c)) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn soma(&mut self) -> Result<Ast, String> {
        let mut a = self.termo()?;
        loop {
            if self.op('+') {
                let b = self.termo()?;
                a = Ast::Bin(b'+', Box::new(a), Box::new(b));
            } else if self.op('-') {
                let b = self.termo()?;
                a = Ast::Bin(b'-', Box::new(a), Box::new(b));
            } else {
                return Ok(a);
            }
        }
    }
    /// começa um fator? (para a multiplicação sem sinal)
    fn comeca_fator(&self) -> bool {
        matches!(self.olha(), Some(T::Num(_)) | Some(T::Id(_)) | Some(T::Op('(')) | Some(T::Op('√')))
    }
    fn termo(&mut self) -> Result<Ast, String> {
        let mut a = self.unario()?;
        loop {
            if self.op('*') {
                let b = self.unario()?;
                a = Ast::Bin(b'*', Box::new(a), Box::new(b));
            } else if self.op('/') {
                let b = self.unario()?;
                a = Ast::Bin(b'/', Box::new(a), Box::new(b));
            } else if self.comeca_fator() {
                let b = self.potencia()?;
                a = Ast::Bin(b'*', Box::new(a), Box::new(b));
            } else {
                return Ok(a);
            }
        }
    }
    fn unario(&mut self) -> Result<Ast, String> {
        if self.op('-') {
            return Ok(Ast::Neg(Box::new(self.unario()?)));
        }
        if self.op('+') {
            return self.unario();
        }
        self.potencia()
    }
    fn potencia(&mut self) -> Result<Ast, String> {
        let base = self.atomo()?;
        if self.op('^') {
            let e = self.unario()?; // 2^-x, 2^3^2 = 2^(3^2)
            return Ok(Ast::Bin(b'^', Box::new(base), Box::new(e)));
        }
        Ok(base)
    }
    fn atomo(&mut self) -> Result<Ast, String> {
        let Some(t) = self.olha().cloned() else { return Err("fim inesperado".into()) };
        self.i += 1;
        match t {
            T::Num(n) => Ok(Ast::Num(n)),
            T::Op('(') => {
                let a = self.soma()?;
                if !self.op(')') {
                    return Err("falta )".into());
                }
                Ok(a)
            }
            T::Op('|') => {
                let a = self.soma()?;
                if !self.op('|') {
                    return Err("falta |".into());
                }
                let abs = FUNCS.iter().position(|(k, _)| *k == "abs").unwrap();
                Ok(Ast::F1(abs, Box::new(a)))
            }
            T::Op('√') => {
                let a = self.potencia()?;
                let sq = FUNCS.iter().position(|(k, _)| *k == "sqrt").unwrap();
                Ok(Ast::F1(sq, Box::new(a)))
            }
            T::Id(nome) => {
                let Some(nomes) = parte(&nome) else { return Err(format!("não conheço '{nome}'")) };
                // vários nomes colados: "xy" = x*y, "sinx" = sin(x), "xsin(x)" = x*sin(x)
                let mut ast: Option<Ast> = None;
                let mut k = 0;
                while k < nomes.len() {
                    let nm = &nomes[k];
                    let ultimo = k + 1 == nomes.len();
                    let a = if let Some(f) = funcao(nm) {
                        let idx = FUNCS.iter().position(|(kk, _)| kk == nm).unwrap();
                        if !ultimo {
                            // "sinx": a função pega o nome colado logo depois
                            let prox = &nomes[k + 1];
                            let arg = if let Some(v) = variavel(prox) {
                                self.usa[v as usize] = true;
                                Ast::Var(v)
                            } else if let Some(c) = constante(prox) {
                                Ast::Num(c)
                            } else {
                                return Err(format!("{nm} sem argumento"));
                            };
                            k += 1;
                            match f {
                                Fun::F1(_) => Ast::F1(idx, Box::new(arg)),
                                _ => return Err(format!("{nm} pede dois argumentos")),
                            }
                        } else if self.olha() == Some(&T::Op('(')) {
                            self.i += 1;
                            let a1 = self.soma()?;
                            let a2 = if self.op(',') { Some(self.soma()?) } else { None };
                            if !self.op(')') {
                                return Err("falta )".into());
                            }
                            match (f, a2) {
                                (Fun::F1(_), None) => Ast::F1(idx, Box::new(a1)),
                                (Fun::F2(_), Some(a2)) => Ast::F2(idx, Box::new(a1), Box::new(a2)),
                                _ => return Err(format!("argumentos de {nm}")),
                            }
                        } else {
                            match f {
                                Fun::F1(_) => Ast::F1(idx, Box::new(self.potencia_unaria()?)),
                                _ => return Err(format!("{nm} pede dois argumentos")),
                            }
                        }
                    } else if let Some(v) = variavel(nm) {
                        self.usa[v as usize] = true;
                        Ast::Var(v)
                    } else {
                        Ast::Num(constante(nm).unwrap())
                    };
                    ast = Some(match ast {
                        None => a,
                        Some(prev) => Ast::Bin(b'*', Box::new(prev), Box::new(a)),
                    });
                    k += 1;
                }
                Ok(ast.unwrap())
            }
            T::Op(c) => Err(format!("não esperava '{c}'")),
        }
    }
    /// o argumento de uma função sem parênteses: -x, x^2, cos x...
    fn potencia_unaria(&mut self) -> Result<Ast, String> {
        if self.op('-') {
            return Ok(Ast::Neg(Box::new(self.potencia_unaria()?)));
        }
        self.potencia()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn v(x: f64, y: f64) -> Vars {
        [x, y, 0.0, 0.0, 0.0, 0.0]
    }
    fn calc(s: &str, x: f64) -> f64 {
        Expr::parse(s).unwrap_or_else(|e| panic!("{s}: {e}")).eval(&v(x, 0.0))
    }
    fn perto(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9 * (1.0 + b.abs())
    }

    #[test]
    fn precedencia_e_potencia() {
        assert!(perto(calc("1+2*3", 0.0), 7.0));
        assert!(perto(calc("(1+2)*3", 0.0), 9.0));
        assert!(perto(calc("2^3^2", 0.0), 512.0), "potência associa pela direita");
        assert!(perto(calc("-x^2", 3.0), -9.0), "-x^2 = -(x^2)");
        assert!(perto(calc("2^-1", 0.0), 0.5));
        assert!(perto(calc("10/4/5", 0.0), 0.5));
        assert!(perto(calc("1-2-3", 0.0), -4.0));
    }
    #[test]
    fn multiplicacao_sem_sinal() {
        assert!(perto(calc("2x", 5.0), 10.0));
        assert!(perto(calc("2(x+1)", 2.0), 6.0));
        assert!(perto(calc("(x+1)(x-1)", 3.0), 8.0));
        assert!(perto(calc("x(x+1)", 3.0), 12.0));
        assert!(perto(calc("3x^2", 2.0), 12.0));
        assert!(perto(calc("2pi", 0.0), 2.0 * std::f64::consts::PI));
        assert!(perto(calc("x sin(x)", 1.0), 1f64.sin()));
        let e = Expr::parse("xy").unwrap();
        assert!(perto(e.eval(&v(3.0, 4.0)), 12.0));
    }
    #[test]
    fn funcoes_com_e_sem_parenteses() {
        assert!(perto(calc("sin(pi/2)", 0.0), 1.0));
        assert!(perto(calc("sin x", 1.0), 1f64.sin()));
        assert!(perto(calc("sinx", 1.0), 1f64.sin()));
        assert!(perto(calc("sin x^2", 2.0), 4f64.sin()));
        assert!(perto(calc("sin x cos x", 1.0), 1f64.sin() * 1f64.cos()));
        assert!(perto(calc("cos -x", 1.0), (-1f64).cos()));
        assert!(perto(calc("sqrt(16)", 0.0), 4.0));
        assert!(perto(calc("√16", 0.0), 4.0));
        assert!(perto(calc("|x-5|", 2.0), 3.0));
        assert!(perto(calc("log(1000)", 0.0), 3.0));
        assert!(perto(calc("ln(e)", 0.0), 1.0));
        assert!(perto(calc("log2(8)", 0.0), 3.0));
        assert!(perto(calc("max(2, x)", 5.0), 5.0));
        assert!(perto(calc("atan2(1,1)", 0.0), std::f64::consts::FRAC_PI_4));
        assert!(perto(calc("mod(-1,3)", 0.0), 2.0));
    }
    #[test]
    fn numeros_e_constantes() {
        assert!(perto(calc("1e3", 0.0), 1000.0));
        assert!(perto(calc("2.5e-2", 0.0), 0.025));
        assert!(perto(calc(".5", 0.0), 0.5));
        assert!(perto(calc("2e", 0.0), 2.0 * std::f64::consts::E), "2e = 2*e, não é um expoente");
        assert!(perto(calc("π", 0.0), std::f64::consts::PI));
        assert!(perto(calc("tau", 0.0), std::f64::consts::TAU));
    }
    #[test]
    fn variaveis_usadas() {
        let e = Expr::parse("x^2 + y").unwrap();
        assert!(e.usa[VX as usize] && e.usa[VY as usize] && !e.usa[VZ as usize]);
        let e = Expr::parse("1 + cos(θ)").unwrap();
        assert!(e.usa[VT as usize] && !e.usa[VX as usize]);
        let e = Expr::parse("ρ sin(φ)").unwrap();
        assert!(e.usa[VR as usize] && e.usa[VP as usize]);
        assert!(Expr::parse("3+4").unwrap().constante());
    }
    #[test]
    fn erros_claros() {
        for s in ["", "2+", "(1+2", "1+2)", "foo(1)", "sin(", "@", "2**3", "min(1)", "sin(1,2)"] {
            assert!(Expr::parse(s).is_err(), "devia dar erro: {s:?}");
        }
    }
    #[test]
    fn dominio_vira_nan_ou_infinito() {
        assert!(calc("sqrt(x)", -1.0).is_nan());
        assert!(calc("1/x", 0.0).is_infinite());
        assert!(calc("ln(x)", 0.0).is_infinite());
    }
}
