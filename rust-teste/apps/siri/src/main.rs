//! Siri (o app): uma janela de conversa, no estilo do app da Siri do macOS 27. À esquerda, a lista das conversas (a hora, o
//! título e o começo da resposta, sem imagem); à direita, as mensagens e, embaixo, o campo "Pergunte à Siri" com o + e o
//! microfone. O serviço, a chave e o modelo são os que a Siri já usa (Ajustes > Apple Intelligence e Siri): o pedido vai
//! por `comum::siri::gera`, com a conversa até ali junto, para ela entender as perguntas de seguimento.
//! As conversas ficam em %APPDATA%\Shell\siri-conversas.txt.
#![windows_subsystem = "windows"]

use std::collections::HashMap;
use std::ffi::c_void;

use comum::app2d::{self, *};
use comum::siri;
use comum::windows::core::*;
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::Graphics::DirectWrite::*;
use comum::windows::Win32::Graphics::Gdi::*;
use comum::windows::Win32::UI::Input::KeyboardAndMouse::*;
use comum::windows::Win32::UI::WindowsAndMessaging::*;
use comum::*;

const WM_FIELDLOST: u32 = WM_APP + 77;
/// a resposta do serviço chegou (wParam: a conversa; lParam: o `Gerado`)
const WM_RESPOSTA: u32 = WM_APP + 20;
/// o título que a IA deu à conversa chegou (wParam: a conversa; lParam: o `Gerado`)
const WM_TITULO: u32 = WM_APP + 21;
const T_PONTOS: usize = 1;
const CABECA: f32 = 52.0;
const CARTAO: f32 = 92.0;
/// quantas mensagens e quantas letras da conversa vão junto em cada pedido
const VOLTAS: usize = 16;
const LETRAS: usize = 12000;

#[derive(Clone)]
struct Msg {
    eu: bool,
    erro: bool,
    texto: String,
}
#[derive(Clone)]
struct Conv {
    id: i64,
    /// minutos (app2d::now_min) da última mensagem
    quando: i64,
    titulo: String,
    msgs: Vec<Msg>,
}
struct Hit {
    kind: i32,
    arg: i64,
    r: RectF,
}
#[derive(Default)]
struct App {
    convs: Vec<Conv>,
    /// a conversa aberta (0: nenhuma ainda; ela nasce na primeira pergunta)
    sel: i64,
    prox_id: i64,
    sb: f32,
    hide_side: bool,
    scroll: f32,
    side_scroll: f32,
    /// colada no fim: as mensagens novas rolam sozinhas
    grude: bool,
    /// a conversa que espera a resposta (0: nenhuma)
    busy: i64,
    pontos: u32,
    rascunho: String,
    filtro: String,
    hits: Vec<Hit>,
    tf: HashMap<&'static str, IDWriteTextFormat>,
    file: std::path::PathBuf,
    /// o retângulo do campo de perguntas e a área das mensagens (DIP), da última pintura
    campo: RectF,
    area: RectF,
    conteudo: f32,
    /// já pintou uma vez (aí o campo de perguntas já sabe onde fica e pode abrir)
    pronto: bool,
}
static A: Global<Option<App>> = Global::new(None);
fn a() -> &'static mut App {
    A.get().as_mut().unwrap()
}
fn tf(n: &str) -> &'static IDWriteTextFormat {
    &a().tf[n]
}
fn hit(kind: i32, arg: i64, r: RectF) {
    a().hits.push(Hit { kind, arg, r });
}

// ---- as conversas no disco
fn salvar() {
    let mut v: Vec<String> = Vec::new();
    for c in &a().convs {
        v.push(format!("C|{}|{}|{}", c.id, c.quando, esc(&c.titulo)));
        for m in c.msgs.iter().filter(|m| !m.erro) {
            v.push(format!("{}|{}", if m.eu { "U" } else { "S" }, esc(&m.texto)));
        }
    }
    let _ = write_lines(&a().file, &v);
}
fn carregar() {
    a().convs.clear();
    for l in read_lines(&a().file) {
        let p: Vec<&str> = l.splitn(4, '|').collect();
        match p.first().copied() {
            Some("C") if p.len() == 4 => {
                let id: i64 = p[1].parse().unwrap_or(0);
                a().prox_id = a().prox_id.max(id + 1);
                a().convs.push(Conv { id, quando: p[2].parse().unwrap_or(0), titulo: unesc(p[3]), msgs: Vec::new() });
            }
            Some(k @ ("U" | "S")) if p.len() >= 2 => {
                let texto = unesc(&l[2..]);
                if let Some(c) = a().convs.last_mut() {
                    c.msgs.push(Msg { eu: k == "U", erro: false, texto });
                }
            }
            _ => {}
        }
    }
    a().convs.sort_by(|x, y| y.quando.cmp(&x.quando));
}
fn conv(id: i64) -> Option<&'static mut Conv> {
    a().convs.iter_mut().find(|c| c.id == id)
}

// ---- o texto
fn altura(t: &str, f: &IDWriteTextFormat, larg: f32) -> f32 {
    medida(t, f, larg).1
}
/// (a largura da linha mais comprida, a altura) do texto quebrado em `larg`
fn medida(t: &str, f: &IDWriteTextFormat, larg: f32) -> (f32, f32) {
    unsafe {
        if let Ok(l) = dw().CreateTextLayout(&w(t), f, larg, 100000.0) {
            let mut m = DWRITE_TEXT_METRICS::default();
            if l.GetMetrics(&mut m).is_ok() {
                return (m.width, m.height);
            }
        }
    }
    (larg, 20.0)
}
fn encurta(t: &str, n: usize) -> String {
    let t: String = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > n {
        t.chars().take(n).collect::<String>() + "…"
    } else {
        t
    }
}
/// a hora do cartão: hoje, a hora; ontem, "Ontem"; antes, o dia/mês
fn quando_txt(m: i64) -> String {
    let hoje = day_start(now_min());
    let d = day_start(m);
    let st = from_min(m);
    if d == hoje {
        format!("{}:{:02}", st.wHour, st.wMinute)
    } else if d == hoje - 1440 {
        tr("Ontem")
    } else {
        format!("{:02}/{:02}", st.wDay, st.wMonth)
    }
}
fn bate(c: &Conv, f: &str) -> bool {
    let f = f.to_lowercase();
    f.is_empty() || c.titulo.to_lowercase().contains(&f) || c.msgs.iter().any(|m| m.texto.to_lowercase().contains(&f))
}
/// o serviço de IA e o modelo escolhidos em Ajustes > Apple Intelligence e Siri
fn servico() -> (usize, String) {
    let p: usize = ajuste_da_siri("siri_provedor", "0").trim().parse().unwrap_or(0);
    (if p < siri::PROVEDORES.len() { p } else { 0 }, ajuste_da_siri("siri_modelo", ""))
}
/// o título que a IA deu: a primeira linha, sem aspas, asteriscos, "Título:" nem ponto final, em até 40 letras
fn limpa_titulo(t: &str) -> String {
    let l = t.lines().map(|l| l.trim()).find(|l| !l.is_empty()).unwrap_or("");
    let mut l = l.trim_matches(|c: char| matches!(c, '"' | '\'' | '*' | '#' | '`' | '“' | '”' | '‘' | '’') || c.is_whitespace());
    for pre in ["title:", "título:", "titulo:", "tiêu đề:"] {
        if l.to_lowercase().starts_with(pre) {
            l = l.trim_start_matches(|c: char| c != ':').trim_start_matches(':').trim();
            l = l.trim_matches(|c: char| matches!(c, '"' | '\'' | '*' | '“' | '”') || c.is_whitespace());
            break;
        }
    }
    let l = l.trim_end_matches(['.', '。', '!']);
    encurta(l, 40)
}
/// Pede à IA um título curto para a conversa, depois da primeira resposta (o título de antes, a pergunta cortada, fica até
/// ele chegar). Desligado com siri_titulo_ia=0 no ajustes.txt.
fn pedir_titulo(id: i64, pergunta: &str, resposta: &str) {
    if ajuste_da_siri("siri_titulo_ia", "1") == "0" {
        return;
    }
    let (p, modelo) = servico();
    let sistema = "You write very short titles for chats. Reply with only the title.".to_string();
    let pedido = format!(
        "Write a title of at most 5 words for the conversation below, in the same language as the user's message. No quotes, no period, no Markdown.\n\nUser: {}\nSiri: {}",
        encurta(pergunta, 400),
        encurta(resposta, 400)
    );
    let hw = wnd().0 as isize;
    std::thread::spawn(move || {
        let g = Box::into_raw(Box::new(siri::gera(p, modelo, &sistema, &pedido)));
        unsafe {
            if PostMessageW(HWND(hw as *mut c_void), WM_TITULO, WPARAM(id as usize), LPARAM(g as isize)).is_err() {
                drop(Box::from_raw(g)); // a janela já fechou
            }
        }
    });
}
fn ajuste_da_siri(k: &str, padrao: &str) -> String {
    read_lines(&data_path("ajustes.txt")).iter().rev().find_map(|l| l.strip_prefix(&format!("{k}=")).map(|v| v.to_string())).unwrap_or(padrao.to_string())
}

// ---- o desenho
fn paint() {
    if !begin_paint() {
        return;
    }
    a().hits.clear();
    let dark = dark();
    let sz = size();
    let text_c = if dark { rgb(245, 245, 247, 1.0) } else { rgb(29, 29, 31, 1.0) };
    let gray = if dark { rgb(152, 152, 157, 1.0) } else { rgb(134, 134, 139, 1.0) };
    clear(if dark { rgb(30, 30, 30, 1.0) } else { rgb(255, 255, 255, 1.0) });
    let sb = if a().hide_side { 0.0 } else { a().sb };
    let ic = tf("icon");
    // ---- a lista das conversas
    if sb > 0.0 {
        fill(rf(0.0, 0.0, sb, sz.height), sidebar_color(), 0.0);
        fill(rf(sb - 1.0, 0.0, sb, sz.height), if dark { rgb(0, 0, 0, 0.5) } else { rgb(0, 0, 0, 0.08) }, 0.0);
        // o botão de esconder a lista (na barra)
        let bt = rf(sb - 48.0, 8.0, sb - 12.0, 44.0);
        glass_button(bt, dark, false);
        icon_sidebar(pt((bt.left + bt.right) / 2.0, (bt.top + bt.bottom) / 2.0), gray);
        bar_button(bt);
        hit(9, 0, bt);
        // o campo de busca
        let busca = rf(12.0, CABECA + 6.0, sb - 12.0, CABECA + 38.0);
        glass_field(busca, dark);
        icon_search(pt(busca.left + 16.0, (busca.top + busca.bottom) / 2.0 - 1.0), gray, 0.85);
        let (t, c) = if a().filtro.is_empty() { (tr("Buscar"), gray) } else { (a().filtro.clone(), text_c) };
        text(&t, tf("side"), rf(busca.left + 34.0, busca.top, busca.right - 10.0, busca.bottom), c);
        hit(5, 0, busca);
        // os cartões
        let topo = CABECA + 48.0;
        let lista: Vec<Conv> = a().convs.iter().filter(|c| bate(c, &a().filtro)).cloned().collect();
        let total = lista.len() as f32 * (CARTAO + 10.0);
        a().side_scroll = a().side_scroll.clamp(0.0, (total - (sz.height - topo) + 10.0).max(0.0));
        push_clip(rf(0.0, topo, sb - 1.0, sz.height));
        let mut y = topo - a().side_scroll;
        for c in &lista {
            let r = rf(12.0, y, sb - 12.0, y + CARTAO);
            y += CARTAO + 10.0;
            if r.bottom < topo || r.top > sz.height {
                continue;
            }
            let on = c.id == a().sel;
            fill(r, if on { if dark { rgb(255, 255, 255, 0.17) } else { rgb(255, 255, 255, 1.0) } } else if dark { rgb(255, 255, 255, 0.07) } else { rgb(255, 255, 255, 0.62) }, 16.0);
            stroke_rect(r, if on { rgb(10, 132, 255, 0.9) } else if dark { rgb(255, 255, 255, 0.08) } else { rgb(0, 0, 0, 0.06) }, 16.0, if on { 1.5 } else { 0.5 });
            text(&quando_txt(c.quando), tf("time"), rf(r.left + 14.0, r.top + 8.0, r.right - 12.0, r.top + 24.0), gray);
            push_clip(rf(r.left + 14.0, r.top + 24.0, r.right - 12.0, r.top + 24.0 + 38.0));
            text(&c.titulo, tf("titulo"), rf(r.left + 14.0, r.top + 24.0, r.right - 12.0, r.top + 24.0 + 40.0), text_c);
            pop_clip();
            let resp = c.msgs.iter().rev().find(|m| !m.eu && !m.erro).map(|m| encurta(&m.texto, 90)).unwrap_or_default();
            push_clip(rf(r.left + 14.0, r.bottom - 32.0, r.right - 12.0, r.bottom - 6.0));
            text(&resp, tf("snip"), rf(r.left + 14.0, r.bottom - 32.0, r.right - 12.0, r.bottom - 4.0), gray);
            pop_clip();
            hit(1, c.id, r);
        }
        pop_clip();
        if lista.is_empty() {
            text(&tr(if a().filtro.is_empty() { "Nenhuma conversa" } else { "Nada encontrado" }), tf("side"), rf(0.0, topo + 20.0, sb, topo + 50.0), gray);
        }
    }
    // ---- a conversa
    let cx0 = sb;
    let larg = sz.width - cx0;
    // a barra: nova conversa (e esconder/mostrar a lista) à esquerda, buscar à direita
    let mut bx = cx0 + 16.0;
    if a().hide_side {
        // sem a lista, o botão de mostrá-la vem depois dos botões do semáforo
        let bt = rf(cx0 + 90.0, 8.0, cx0 + 126.0, 44.0);
        glass_button(bt, dark, false);
        icon_sidebar(pt((bt.left + bt.right) / 2.0, (bt.top + bt.bottom) / 2.0), gray);
        bar_button(bt);
        hit(9, 0, bt);
        bx = cx0 + 138.0;
    }
    let novo = rf(bx, 8.0, bx + 36.0, 44.0);
    glass_button(novo, dark, false);
    text("\u{E70F}", ic, novo, gray);
    bar_button(novo);
    hit(2, 0, novo);
    let busca_b = rf(sz.width - 52.0, 8.0, sz.width - 16.0, 44.0);
    glass_button(busca_b, dark, false);
    icon_search(pt((busca_b.left + busca_b.right) / 2.0 - 2.0, (busca_b.top + busca_b.bottom) / 2.0 - 2.0), gray, 1.0);
    bar_button(busca_b);
    hit(5, 0, busca_b);
    // o campo de perguntas
    let col = (larg - 80.0).clamp(300.0, 700.0);
    let x0 = cx0 + (larg - col) / 2.0;
    let campo = rf(x0 - 20.0, sz.height - 20.0 - 44.0, x0 + col + 20.0, sz.height - 20.0);
    a().campo = campo;
    let area = rf(cx0, CABECA, sz.width, campo.top - 12.0);
    a().area = area;
    // as mensagens
    let c = conv(a().sel).map(|c| c.clone());
    push_clip(area);
    if let Some(c) = &c {
        // medir tudo
        let mut itens: Vec<(f32, f32, usize)> = Vec::new(); // (y, altura, índice)
        let mut y = 12.0;
        let (fb, fu) = (tf("corpo"), tf("balao"));
        for (i, m) in c.msgs.iter().enumerate() {
            let h = if m.eu { altura(&m.texto, fu, col * 0.78 - 28.0) + 20.0 } else { altura(&m.texto, fb, col) + 4.0 };
            itens.push((y, h, i));
            y += h + 18.0;
        }
        let esperando = a().busy == c.id;
        if esperando {
            itens.push((y, 24.0, usize::MAX));
            y += 24.0 + 18.0;
        }
        a().conteudo = y + 8.0;
        let vis = area.bottom - area.top;
        let max_s = (a().conteudo - vis).max(0.0);
        if a().grude {
            a().scroll = max_s;
        }
        a().scroll = a().scroll.clamp(0.0, max_s);
        for (iy, ih, i) in itens {
            let top = area.top + iy - a().scroll;
            if top + ih < area.top || top > area.bottom {
                continue;
            }
            if i == usize::MAX {
                let pts = ".".repeat((a().pontos % 3 + 1) as usize);
                text(&format!("{}{}", tr("Pensando"), pts), fb, rf(x0, top, x0 + col, top + 24.0), gray);
                continue;
            }
            let m = &c.msgs[i];
            if m.eu {
                let (mw, _) = medida(&m.texto, fu, col * 0.78 - 28.0);
                let bw = (mw + 28.0).min(col * 0.78);
                let r = rf(x0 + col - bw, top, x0 + col, top + ih);
                fill(r, if dark { rgb(58, 58, 60, 1.0) } else { rgb(233, 233, 235, 1.0) }, 18.0);
                text(&m.texto, fu, rf(r.left + 14.0, r.top + 10.0, r.right - 14.0, r.bottom), text_c);
            } else {
                text(&m.texto, fb, rf(x0, top, x0 + col, top + ih), if m.erro { rgb(255, 105, 97, 1.0) } else { text_c });
            }
        }
    } else {
        a().conteudo = 0.0;
        let cy = (area.top + area.bottom) / 2.0;
        text(&tr("Pergunte à Siri…"), tf("grande"), rf(cx0, cy - 30.0, sz.width, cy + 10.0), gray);
    }
    pop_clip();
    // o campo (o EDIT do Windows fica por cima do desenho)
    glass_field(campo, dark);
    let mais = pt(campo.left + 24.0, (campo.top + campo.bottom) / 2.0);
    icon_plus(mais, gray, 7.0);
    hit(2, 0, rf(campo.left + 6.0, campo.top + 4.0, campo.left + 44.0, campo.bottom - 4.0));
    let mic = rf(campo.right - 46.0, campo.top + 4.0, campo.right - 6.0, campo.bottom - 4.0);
    text("\u{E720}", ic, mic, if a().busy != 0 { gray } else { text_c });
    hit(3, 0, mic);
    hit(4, 0, rf(campo.left + 44.0, campo.top, campo.right - 46.0, campo.bottom));
    if app2d::s().field.h.0.is_null() && a().rascunho.is_empty() {
        text(&tr("Pergunte à Siri…"), tf("campo"), rf(campo.left + 46.0, campo.top, campo.right - 50.0, campo.bottom), gray);
    } else if app2d::s().field.h.0.is_null() {
        text(&a().rascunho, tf("campo"), rf(campo.left + 46.0, campo.top, campo.right - 50.0, campo.bottom), text_c);
    }
    if !a().pronto {
        a().pronto = true;
        post(wnd(), WM_APP + 30, 0, 0); // o campo abre depois desta pintura
    }
    end_paint();
}

// ---- o campo de perguntas
fn abrir_campo() {
    let c = a().campo;
    if c.right <= c.left {
        return;
    }
    let r = rf(c.left + 46.0, c.top + 4.0, c.right - 50.0, c.bottom - 4.0);
    let rascunho = a().rascunho.clone();
    field_open(r, &rascunho, 15.0, false, |t, key| {
        if key == 13 {
            let t = t.trim().to_string();
            if a().busy != 0 || t.is_empty() {
                a().rascunho = t; // esperando a resposta: o texto fica
            } else {
                a().rascunho.clear();
                enviar(&t);
            }
            abrir_campo();
        } else if key == 27 {
            a().rascunho.clear();
        } else {
            a().rascunho = t;
        }
        invalidate();
    });
    // o convite em cinza enquanto o campo está vazio
    unsafe {
        let fh = app2d::s().field.h;
        if !fh.0.is_null() {
            let dica = wz(&tr("Pergunte à Siri…"));
            SendMessageW(fh, 0x1501 /* EM_SETCUEBANNER */, WPARAM(1), LPARAM(dica.as_ptr() as isize));
        }
    }
}
fn campo_busca() {
    let f0 = a().filtro.clone();
    let r = rf(12.0 + 34.0, CABECA + 8.0, a().sb - 14.0, CABECA + 36.0);
    if a().hide_side {
        a().hide_side = false;
    }
    field_open(r, &f0, 13.0, false, |q, key| {
        a().filtro = if key == 27 { String::new() } else { q.trim().to_string() };
        a().side_scroll = 0.0;
        invalidate();
    });
}
fn nova_conversa() {
    a().sel = 0;
    a().scroll = 0.0;
    a().grude = true;
    invalidate();
}

// ---- perguntar
fn enviar(q: &str) {
    let h = wnd();
    let id = if conv(a().sel).is_some() {
        a().sel
    } else {
        let id = a().prox_id.max(1);
        a().prox_id = id + 1;
        a().convs.insert(0, Conv { id, quando: now_min(), titulo: encurta(q, 40), msgs: Vec::new() });
        a().sel = id;
        id
    };
    let c = conv(id).unwrap();
    c.msgs.push(Msg { eu: true, erro: false, texto: q.to_string() });
    c.quando = now_min();
    // o pedido: a conversa até aqui (sem as respostas com erro) e a pergunta de agora
    let mut hist: Vec<&Msg> = c.msgs[..c.msgs.len() - 1].iter().filter(|m| !m.erro).collect();
    if hist.len() > VOLTAS {
        hist.drain(..hist.len() - VOLTAS);
    }
    while hist.len() > 1 && hist.iter().map(|m| m.texto.len()).sum::<usize>() > LETRAS {
        hist.remove(0);
    }
    let pedido = if hist.is_empty() {
        q.to_string()
    } else {
        let mut t = String::from("Conversation so far:\n");
        for m in &hist {
            t += &format!("{}: {}\n", if m.eu { "User" } else { "Siri" }, m.texto);
        }
        format!("{t}\nNew message from the user (reply only to this one, using the conversation above as context): {q}")
    };
    let hoje = local_now();
    let sistema = siri::com_instrucoes(&format!(
        "You are Siri inside WacOS, a macOS-style desktop for Windows. Answer clearly, in the same language as the question. Use plain text, without Markdown; for lists use a dash at the start of each line. Today is {:04}-{:02}-{:02}. For anything that may have happened recently, rely on the current date and on web search results when available, not on what you remember.",
        hoje.wYear, hoje.wMonth, hoje.wDay
    ));
    let (p, modelo) = servico();
    // a pesquisa na web (o mesmo ajuste do painel: Ajustes > Apple Intelligence e Siri > Pesquisar na web): só no Gemini
    let web = ajuste_da_siri("siri_web", "1") != "0";
    a().busy = id;
    a().pontos = 0;
    a().grude = true;
    salvar();
    unsafe {
        SetTimer(h, T_PONTOS, 450, None);
    }
    invalidate();
    let hw = h.0 as isize;
    std::thread::spawn(move || {
        let g = Box::into_raw(Box::new(siri::gera_web(p, modelo, &sistema, &pedido, web)));
        unsafe {
            if PostMessageW(HWND(hw as *mut c_void), WM_RESPOSTA, WPARAM(id as usize), LPARAM(g as isize)).is_err() {
                drop(Box::from_raw(g)); // a janela já fechou
            }
        }
    });
}
fn resposta(id: i64, g: siri::Gerado) {
    unsafe {
        let _ = KillTimer(wnd(), T_PONTOS);
    }
    a().busy = 0;
    let (mut texto, mut erro) = (g.texto.trim().to_string(), false);
    let msg = match g.erro {
        0 => String::new(),
        1 => tr("Escolha um serviço de IA em Ajustes do Sistema > Apple Intelligence e Siri."),
        2 => tr("Falta a chave da API. Cole a chave em Ajustes do Sistema > Apple Intelligence e Siri."),
        3 => tr("Não deu para falar com o serviço. Confira a internet."),
        5 => format!("{} ({})", tr("O app não respondeu. Ele está instalado e com a conta entrada?"), g.msg),
        _ => format!("{} {}", tr("O serviço recusou o pedido:"), g.msg),
    };
    if !msg.is_empty() {
        texto = msg;
        erro = true;
    } else if texto.is_empty() {
        texto = tr("O serviço respondeu sem texto.");
        erro = true;
    }
    let mut titular: Option<(String, String)> = None;
    if let Some(c) = conv(id) {
        c.msgs.push(Msg { eu: false, erro, texto });
        c.quando = now_min();
        // a primeira resposta boa da conversa: a IA dá um título (a pergunta que a abriu e a resposta)
        if !erro && c.msgs.iter().filter(|m| !m.eu && !m.erro).count() == 1 {
            if let (Some(q), Some(r)) = (c.msgs.iter().find(|m| m.eu), c.msgs.last()) {
                titular = Some((q.texto.clone(), r.texto.clone()));
            }
        }
        a().convs.sort_by(|x, y| y.quando.cmp(&x.quando));
        if a().sel == id {
            a().grude = true;
        }
    }
    salvar();
    invalidate();
    if let Some((q, r)) = titular {
        pedir_titulo(id, &q, &r);
    }
}
fn menu_cartao(id: i64, scr: POINT) {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        append_menu(m, MF_STRING, 1, &tr("Excluir"));
        let c = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, scr.x, scr.y, 0, wnd(), None).0;
        let _ = DestroyMenu(m);
        if c == 1 {
            a().convs.retain(|x| x.id != id);
            if a().sel == id {
                a().sel = 0;
            }
            salvar();
        }
        invalidate();
    }
}
/// o microfone: o ditado do Windows (Win + H) escreve no campo
fn ditar() {
    abrir_campo();
    unsafe {
        let f = KEYBD_EVENT_FLAGS(0);
        keybd_event(VK_LWIN.0 as u8, 0, f, 0);
        keybd_event(b'H', 0, f, 0);
        keybd_event(b'H', 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_LWIN.0 as u8, 0, KEYEVENTF_KEYUP, 0);
    }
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
                // o fundo do campo é o do vidro do campo (ele está sobre a pílula)
                let vidro = comum::tema::vidro();
                return field_colors(HDC(w_.0 as *mut _), if dark() { colorref(47, 47, 47) } else if vidro { colorref(249, 250, 251) } else { colorref(242, 242, 242) });
            }
            WM_FIELDLOST => {
                let fh = app2d::s().field.h;
                if !fh.0.is_null() && GetFocus() != fh {
                    field_close();
                }
                return LRESULT(0);
            }
            x if x == WM_APP + 30 => {
                if app2d::s().field.h.0.is_null() {
                    abrir_campo();
                }
                return LRESULT(0);
            }
            WM_TITULO => {
                let g = Box::from_raw(l.0 as *mut siri::Gerado);
                if g.erro == 0 {
                    let t = limpa_titulo(&g.texto);
                    if !t.is_empty() {
                        if let Some(c) = conv(w_.0 as i64) {
                            c.titulo = t;
                            salvar();
                            invalidate();
                        }
                    }
                }
                return LRESULT(0);
            }
            WM_RESPOSTA => {
                let g = Box::from_raw(l.0 as *mut siri::Gerado);
                resposta(w_.0 as i64, *g);
                return LRESULT(0);
            }
            WM_TIMER => {
                if w_.0 == T_PONTOS {
                    a().pontos += 1;
                    invalidate();
                }
                return LRESULT(0);
            }
            WM_ACTIVATE => {
                if loword(w_.0) != WA_INACTIVE as u32 && app2d::s().field.h.0.is_null() {
                    abrir_campo();
                }
                return LRESULT(0);
            }
            WM_MOUSEWHEEL => {
                let p = screen_to_client(h, l);
                let s_ = sc();
                let x = p.x as f32 / s_;
                let d = wheel_delta(w_) / 120.0 * 60.0;
                if !a().hide_side && x < a().sb {
                    a().side_scroll = (a().side_scroll - d).max(0.0);
                } else {
                    a().scroll = (a().scroll - d).max(0.0);
                    let max_s = (a().conteudo - (a().area.bottom - a().area.top)).max(0.0);
                    a().grude = a().scroll >= max_s - 2.0; // no fim, volta a acompanhar as mensagens
                }
                invalidate();
                return LRESULT(0);
            }
            WM_LBUTTONDOWN | WM_RBUTTONUP => {
                if !app2d::s().field.h.0.is_null() {
                    field_close(); // guarda o que estava sendo digitado
                }
                let s_ = sc();
                let (x, y) = (get_x_lparam(l) as f32 / s_, get_y_lparam(l) as f32 / s_);
                let direito = m == WM_RBUTTONUP;
                let scr = to_screen(h, get_x_lparam(l), get_y_lparam(l));
                let mut abre_campo = true;
                for ht in a().hits.iter().map(|k| (k.kind, k.arg, k.r)).collect::<Vec<_>>() {
                    if !in_rect(&ht.2, x, y) {
                        continue;
                    }
                    match ht.0 {
                        1 => {
                            if direito {
                                menu_cartao(ht.1, scr);
                            } else {
                                a().sel = ht.1;
                                a().grude = true;
                            }
                        }
                        2 if !direito => nova_conversa(),
                        3 if !direito => {
                            ditar();
                            return LRESULT(0);
                        }
                        4 => {}
                        5 if !direito => {
                            campo_busca();
                            abre_campo = false;
                        }
                        9 if !direito => a().hide_side = !a().hide_side,
                        _ => {}
                    }
                    break;
                }
                if abre_campo {
                    abrir_campo();
                }
                invalidate();
                return LRESULT(0);
            }
            WM_KEYDOWN => {
                if key_down(VK_CONTROL.0) && w_.0 == 'W' as usize {
                    let _ = DestroyWindow(h);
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
    // um só: com o app já aberto, só o traz para a frente
    unsafe {
        if let Ok(j) = FindWindowW(w!("SiriAppJanela"), PCWSTR::null()) {
            if !j.0.is_null() {
                let _ = ShowWindow(j, SW_RESTORE);
                let _ = SetForegroundWindow(j);
                std::process::exit(0);
            }
        }
    }
    *A.get() = Some(App { sb: 320.0, prox_id: 1, grude: true, file: data_path("siri-conversas.txt"), ..Default::default() });
    if let Some(p) = arg_valor("--dados") {
        a().file = p.into();
    }
    carregar();
    let ic = icon_family();
    use DWRITE_TEXT_ALIGNMENT_CENTER as C;
    use DWRITE_TEXT_ALIGNMENT_LEADING as L;
    let f = |s: f32, w_: DWRITE_FONT_WEIGHT, al: DWRITE_TEXT_ALIGNMENT, wrap: bool, fam: Option<&str>| fmt_full(s, w_, al, wrap, fam);
    let n = DWRITE_FONT_WEIGHT_NORMAL;
    let sb_ = DWRITE_FONT_WEIGHT_SEMI_BOLD;
    let t = &mut a().tf;
    for (k, v) in [
        ("titulo", f(14.0, sb_, L, true, None)),
        ("time", f(11.0, n, L, false, None)),
        ("snip", f(12.0, n, L, true, None)),
        ("side", f(13.0, n, L, false, None)),
        ("corpo", f(15.0, n, L, true, None)),
        ("balao", f(15.0, n, L, true, None)),
        ("campo", f(15.0, n, L, false, None)),
        ("grande", f(24.0, sb_, C, false, None)),
        ("icon", f(16.0, n, C, false, Some(&ic))),
    ] {
        t.insert(k, v);
    }
    set_bar_wanted(CABECA);
    set_bar_sempre();
    let Some(h) = create_main("SiriAppJanela", &tr("Siri"), proc_, 1040, 720) else { std::process::exit(1) };
    show(h, SW_SHOWNORMAL);
    std::process::exit(run());
}
