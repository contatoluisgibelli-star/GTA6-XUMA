//! XUMA In-Game Mod Menu (`F4` or `RB + D-Pad Left`).
//!
//! Renders using the GTA6-XUMA dark-navy + neon-cyan overlay (`larp_gpu::overlay`)
//! while holding navigation input away from the title. Integrates directly with
//! build 1.0.2.1's verified `LOCAL_PLAYER` + ECS hooks (`crate::vehicle`),
//! `crate::firstperson`, `larp_gpu::overlay::perf`, and `LARP_TRAINER=1`.

use std::path::PathBuf;
use std::sync::Mutex;

use larp_gpu::overlay::{self, Band, Panel, Row, Span, Tone};

const COLUMNS: u16 = 62;
const TAB_COUNT: usize = 4;
const TAB_NAMES: [&str; TAB_COUNT] = ["JOGADOR", "TELEPORTE", "MUNDO", "MODS / ECS"];

pub const TOGGLE: u32 = 1 << 0;
pub const UP: u32 = 1 << 1;
pub const DOWN: u32 = 1 << 2;
pub const LEFT: u32 = 1 << 3;
pub const RIGHT: u32 = 1 << 4;
pub const CONFIRM: u32 = 1 << 5;
pub const BACK: u32 = 1 << 6;
pub const PREV_TAB: u32 = 1 << 7;
pub const NEXT_TAB: u32 = 1 << 8;

#[derive(Default)]
struct State {
    open: bool,
    held: u32,
    tab: usize,
    cursor: [usize; TAB_COUNT],
    slots: [Option<[f32; 3]>; 3],
    slots_loaded: bool,
    note: Option<String>,
}

static STATE: Mutex<State> = Mutex::new(State {
    open: false,
    held: 0,
    tab: 0,
    cursor: [0; TAB_COUNT],
    slots: [None; 3],
    slots_loaded: false,
    note: None,
});

pub fn is_open() -> bool {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).open
}

fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("LARP_DATA_DIR") {
        let t = d.trim();
        if !t.is_empty() {
            return PathBuf::from(t);
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("victory").join("larp-data");
    }
    PathBuf::from(".")
}

fn teleports_path() -> PathBuf {
    data_dir().join("xuma-teleports.txt")
}

fn load_slots(s: &mut State) {
    if s.slots_loaded {
        return;
    }
    s.slots_loaded = true;
    if let Ok(raw) = std::fs::read_to_string(teleports_path()) {
        for line in raw.lines() {
            let parts: Vec<&str> = line.split(',').collect();
            if parts.len() == 4 {
                if let (Ok(idx), Ok(x), Ok(y), Ok(z)) = (
                    parts[0].trim().parse::<usize>(),
                    parts[1].trim().parse::<f32>(),
                    parts[2].trim().parse::<f32>(),
                    parts[3].trim().parse::<f32>(),
                ) {
                    if idx < 3 {
                        s.slots[idx] = Some([x, y, z]);
                    }
                }
            }
        }
    }
}

fn save_slots(s: &State) {
    let path = teleports_path();
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let mut out = String::new();
    for (i, slot) in s.slots.iter().enumerate() {
        if let Some([x, y, z]) = slot {
            out.push_str(&format!("{i},{x:.3},{y:.3},{z:.3}\n"));
        }
    }
    let _ = std::fs::write(path, out);
}

fn tab_len(tab: usize) -> usize {
    match tab {
        0 => 7, // Jogador (God Mode, Curar, FPS, Camera, 3 Slots)
        1 => 6, // Teleporte (Waypoint, Subir, Descer, 3 Slots)
        2 => 3, // Mundo
        _ => 4, // Mods / ECS
    }
}

/// Called from `gameinput` with the current menu action bitmask.
/// Returns `true` when the XUMA Mod Menu is open (title input should be suppressed).
pub fn step(actions: u32) -> bool {
    crate::vehicle::tick_god_mode();
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let pressed = actions & !s.held;
    s.held = actions;

    if pressed & TOGGLE != 0 {
        // Do not collide with F1 settings menu
        if crate::settings::is_open() {
            return false;
        }
        s.open = !s.open;
        if s.open {
            load_slots(&mut s);
            s.note = None;
            render(&s);
        } else {
            overlay::hide();
        }
        return s.open;
    }

    if !s.open {
        return false;
    }

    let mut dirty = false;
    if pressed & BACK != 0 {
        s.open = false;
        overlay::hide();
        return false;
    }
    if pressed & (PREV_TAB | LEFT) != 0 {
        s.tab = (s.tab + TAB_COUNT - 1) % TAB_COUNT;
        dirty = true;
    } else if pressed & (NEXT_TAB | RIGHT) != 0 {
        s.tab = (s.tab + 1) % TAB_COUNT;
        dirty = true;
    } else if pressed & UP != 0 {
        let tab = s.tab;
        let len = tab_len(tab);
        s.cursor[tab] = (s.cursor[tab] + len - 1) % len;
        dirty = true;
    } else if pressed & DOWN != 0 {
        let tab = s.tab;
        let len = tab_len(tab);
        s.cursor[tab] = (s.cursor[tab] + 1) % len;
        dirty = true;
    } else if pressed & CONFIRM != 0 {
        activate(&mut s);
        dirty = true;
    }

    if dirty {
        render(&s);
    }
    true
}

fn activate(s: &mut State) {
    let row = s.cursor[s.tab];
    match (s.tab, row) {
        // Tab 0: JOGADOR
        (0, 0) => {
            let next = !crate::vehicle::god_mode_on();
            s.note = Some(crate::vehicle::set_god_mode(next));
        }
        (0, 1) => {
            s.note = Some(match crate::vehicle::find_or_heal_health(true) {
                Some((cid, off, hp)) => format!("Vida restaurada para {hp:.0} (comp 0x{cid:02X}+0x{off:X})!"),
                None => "Não foi possível localizar HP no ECS (entre no mundo primeiro).".to_owned(),
            });
        }
        (0, 2) => {
            let next = !crate::firstperson::on();
            crate::firstperson::set(next);
            s.note = Some(if next {
                "Primeira Pessoa (FPS) ATIVADA.".to_owned()
            } else {
                "Primeira Pessoa (FPS) DESATIVADA.".to_owned()
            });
        }
        (0, 3) => {
            let mode = crate::vehicle::cycle_auto_center();
            s.note = Some(format!("Câmera de Veículo: {}", mode.as_str()));
        }
        (0, 4) => save_slot_now(s, 0),
        (0, 5) => save_slot_now(s, 1),
        (0, 6) => save_slot_now(s, 2),

        // Tab 1: TELEPORTE
        (1, 0) => teleport_to_waypoint(s),
        (1, 1) => teleport_vertical(s, 25.0),
        (1, 2) => teleport_vertical(s, -5.0),
        (1, 3) => teleport_to_slot(s, 0),
        (1, 4) => teleport_to_slot(s, 1),
        (1, 5) => teleport_to_slot(s, 2),

        // Tab 2: MUNDO
        (2, 0) => {
            larp_gpu::overlay::perf::toggle();
            s.note = Some("Painel de desempenho (F3) alternado.".to_owned());
        }
        (2, 1) => {
            s.note = Some("Use F1 -> Tela -> Exposição para ajuste fino de brilho/clima.".to_owned());
        }
        (2, 2) => {
            s.note = Some("Use F1 -> Qualidade/Água/Sombras para ajustar mundo ao vivo.".to_owned());
        }

        // Tab 3: MODS / ECS
        (3, 0) => {
            let dump_path = data_dir().join("xuma-entity-dump.txt");
            match crate::vehicle::dump_ped_ecs_to_file(&dump_path) {
                Ok(msg) => s.note = Some(msg),
                Err(err) => s.note = Some(err),
            }
        }
        (3, 1) => {
            s.note = Some(format!(
                "LARP_TRAINER={} (0x5A524F580000) · pasta mods\\ pronta para .asi/.dll.",
                if crate::modules::trainer() { "ON" } else { "OFF" }
            ));
        }
        (3, 2) => {
            if let Some(snap) = crate::vehicle::live_player_snapshot() {
                s.note = Some(format!(
                    "CPed=0x{:X} · Handle=0x{:08X} · Veh={}",
                    snap.ped_ptr,
                    snap.ped_handle,
                    snap.veh_ptr.map_or_else(|| "A pé".to_owned(), |v| format!("0x{v:X}"))
                ));
            } else {
                s.note = Some("Entre no mundo do jogo para ler CPed/CVehicle.".to_owned());
            }
        }
        _ => {
            s.note = Some("Ação executada.".to_owned());
        }
    }
}

fn save_slot_now(s: &mut State, idx: usize) {
    if let Some(snap) = crate::vehicle::live_player_snapshot() {
        if let Some(pos) = snap.pos {
            s.slots[idx] = Some(pos);
            save_slots(s);
            s.note = Some(format!(
                "Slot {} salvo: ({:.1}, {:.1}, {:.1})",
                idx + 1,
                pos[0],
                pos[1],
                pos[2]
            ));
            return;
        }
    }
    s.note = Some("Coordenadas indisponíveis (entre no mundo primeiro).".to_owned());
}

fn teleport_to_slot(s: &mut State, idx: usize) {
    let Some([x, y, z]) = s.slots[idx] else {
        s.note = Some(format!("Slot {} vazio — salve uma posição na aba JOGADOR.", idx + 1));
        return;
    };
    let n = crate::vehicle::teleport_live_player(x, y, z);
    if n > 0 {
        s.note = Some(format!("Teleportado para Slot {} ({x:.1}, {y:.1}, {z:.1}) [{n} sync]!", idx + 1));
    } else {
        s.note = Some("Não foi possível teleportar (CPed fora do mundo).".to_owned());
    }
}

fn teleport_to_waypoint(s: &mut State) {
    let Some([wx, wy, wz]) = crate::mapmouse::last_waypoint() else {
        s.note = Some("Nenhum ponto marcado — abra o Mapa, clique onde quer ir e tente de novo.".to_owned());
        return;
    };
    let cur_z = crate::vehicle::live_player_snapshot()
        .and_then(|sp| sp.pos)
        .map_or(25.0, |[_, _, z]| z);
    let safe_z = if wz > 1.0 && wz < 500.0 { wz + 2.0 } else { cur_z.max(25.0) + 5.0 };
    let n = crate::vehicle::teleport_live_player(wx, wy, safe_z);
    if n > 0 {
        s.note = Some(format!("Teleportado para o Mapa ({wx:.0}, {wy:.0}, {safe_z:.0}) [{n} sync]!"));
    } else {
        s.note = Some("Entre no mundo para teleportar ao ponto marcado.".to_owned());
    }
}

fn teleport_vertical(s: &mut State, dz: f32) {
    if let Some(snap) = crate::vehicle::live_player_snapshot() {
        if let Some([x, y, z]) = snap.pos {
            let n = crate::vehicle::teleport_live_player(x, y, z + dz);
            if n > 0 {
                s.note = Some(format!("Altura ajustada ({dz:+.0}m) -> Z={:.1} [{n} sync]", z + dz));
                return;
            }
        }
    }
    s.note = Some("Entre no mundo para ajustar altura.".to_owned());
}

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span {
        column,
        text: text.into(),
        tone,
    }
}

fn row(band: Band, spans: Vec<Span>) -> Row {
    Row { band, spans }
}

fn rule() -> Row {
    Row {
        band: Band::Rule,
        spans: Vec::new(),
    }
}

fn render(s: &State) {
    let snap = crate::vehicle::live_player_snapshot();
    let mut rows = Vec::new();

    // Title & tabs
    let mut header_spans = vec![span(1, "GTA6-XUMA · MOD MENU", Tone::Heading)];
    let mut col = 24u16;
    for (i, name) in TAB_NAMES.iter().enumerate() {
        let tone = if i == s.tab { Tone::Value } else { Tone::Dim };
        let label = if i == s.tab {
            format!("[{name}]")
        } else {
            (*name).to_owned()
        };
        let w = label.chars().count() as u16;
        header_spans.push(span(col, label, tone));
        col += w + 2;
    }
    rows.push(row(Band::Title, header_spans));

    // Live telemetry line
    let telem = if let Some(ref sp) = snap {
        let pos_s = sp
            .pos
            .map_or_else(|| "---".to_owned(), |[x, y, z]| format!("{x:.0}, {y:.0}, {z:.0}"));
        let mode_s = if sp.veh_ptr.is_some() { "VEÍCULO" } else { "A PÉ" };
        format!("Status: {mode_s}  |  Pos: ({pos_s})")
    } else {
        "Status: No Menu / Carregando Mundo".to_owned()
    };
    rows.push(row(Band::Plain, vec![span(1, telem, Tone::Dim)]));
    rows.push(rule());

    let items: Vec<(&str, String, Tone)> = match s.tab {
        0 => vec![
            (
                "Modo Deus (Vida Infinita)",
                if crate::vehicle::god_mode_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if crate::vehicle::god_mode_on() { Tone::Now } else { Tone::Dim },
            ),
            (
                "Curar Personagem Agora (HP Máximo)",
                "APLICAR".to_owned(),
                Tone::Now,
            ),
            (
                "Primeira Pessoa (Modo FPS)",
                if crate::firstperson::on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if crate::firstperson::on() { Tone::Now } else { Tone::Dim },
            ),
            (
                "Câmera Livre em Veículos",
                crate::vehicle::auto_center_mode().as_str().to_uppercase(),
                Tone::Value,
            ),
            (
                "Salvar Posição Atual -> Slot 1",
                s.slots[0].map_or_else(|| "[Vazio]".to_owned(), |[x, y, _]| format!("{x:.0}, {y:.0}")),
                Tone::Value,
            ),
            (
                "Salvar Posição Atual -> Slot 2",
                s.slots[1].map_or_else(|| "[Vazio]".to_owned(), |[x, y, _]| format!("{x:.0}, {y:.0}")),
                Tone::Value,
            ),
            (
                "Salvar Posição Atual -> Slot 3",
                s.slots[2].map_or_else(|| "[Vazio]".to_owned(), |[x, y, _]| format!("{x:.0}, {y:.0}")),
                Tone::Value,
            ),
        ],
        1 => vec![
            (
                "Teleportar para Ponto Marcado no Mapa",
                crate::mapmouse::last_waypoint()
                    .map_or_else(|| "Marque no Mapa".to_owned(), |[x, y, _]| format!("{x:.0}, {y:.0}")),
                if crate::mapmouse::last_waypoint().is_some() { Tone::Now } else { Tone::Later },
            ),
            ("Subir Verticalmente (+25m)", "EXECUTAR".to_owned(), Tone::Value),
            ("Descer Verticalmente (-5m)", "EXECUTAR".to_owned(), Tone::Value),
            (
                "Ir para Slot 1",
                s.slots[0].map_or_else(|| "Vazio".to_owned(), |[x, y, z]| format!("{x:.0},{y:.0},{z:.0}")),
                if s.slots[0].is_some() { Tone::Now } else { Tone::Dim },
            ),
            (
                "Ir para Slot 2",
                s.slots[1].map_or_else(|| "Vazio".to_owned(), |[x, y, z]| format!("{x:.0},{y:.0},{z:.0}")),
                if s.slots[1].is_some() { Tone::Now } else { Tone::Dim },
            ),
            (
                "Ir para Slot 3",
                s.slots[2].map_or_else(|| "Vazio".to_owned(), |[x, y, z]| format!("{x:.0},{y:.0},{z:.0}")),
                if s.slots[2].is_some() { Tone::Now } else { Tone::Dim },
            ),
        ],
        2 => vec![
            ("Alternar Painel de Desempenho (F3)", "EXECUTAR".to_owned(), Tone::Value),
            ("Ajuste de Exposição / Brilho", "F1 -> TELA".to_owned(), Tone::Dim),
            ("Água / Sombras / Volumétricos", "F1 -> QUALIDADE".to_owned(), Tone::Dim),
        ],
        _ => vec![
            ("Dump CPed + ECS (Mapear Deus/Wanted/Clima)", "SALVAR TXT".to_owned(), Tone::Now),
            (
                "Ponte Z-ROX / Mods Externos (LARP_TRAINER)",
                if crate::modules::trainer() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if crate::modules::trainer() { Tone::Now } else { Tone::Later },
            ),
            (
                "Inspecionar CPed / CVehicle / Arma",
                snap.and_then(|sp| sp.weapon_hash)
                    .map_or_else(|| "---".to_owned(), |h| format!("0x{h:08X}")),
                Tone::Value,
            ),
            (
                "Conta Xbox Ativa (XUID)",
                format!("{:016X}", crate::modules::xuser::active_xuid()),
                Tone::Value,
            ),
        ],
    };

    let sel = s.cursor[s.tab].min(items.len().saturating_sub(1));
    for (i, (label, val, vtone)) in items.iter().enumerate() {
        let is_sel = i == sel;
        let ltone = if is_sel { Tone::Heading } else { Tone::Text };
        let val_col = COLUMNS.saturating_sub(val.chars().count() as u16 + 2).max(36);
        rows.push(row(
            if is_sel { Band::Selected } else { Band::Plain },
            vec![span(2, *label, ltone), span(val_col, val.clone(), *vtone)],
        ));
    }

    rows.push(rule());
    let note = s
        .note
        .as_deref()
        .unwrap_or("Pronto. Use Dump CPed+ECS em jogo para mapear Deus/Wanted/Spawn.");
    rows.push(row(Band::Plain, vec![span(1, note, Tone::Now)]));
    rows.push(rule());
    rows.push(row(
        Band::Plain,
        vec![span(
            1,
            "Cima/Baixo mover   Esq/Dir aba   Enter/A aplicar   Esc/F4 fechar",
            Tone::Dim,
        )],
    ));

    overlay::show(Panel {
        columns: COLUMNS,
        rows,
    }.fit(COLUMNS));
}
