//! XUMA In-Game Mod Menu (`F4` or `RB + D-Pad Left`).
//!
//! Renders using the GTA6-XUMA dark-navy + neon-cyan overlay (`larp_gpu::overlay`)
//! while holding navigation input away from the title. Integrates directly with
//! build 1.0.2.1's verified `LOCAL_PLAYER` + ECS hooks (`crate::vehicle`),
//! `crate::firstperson`, `larp_gpu::overlay::perf`, and `LARP_TRAINER=1`.

use std::path::PathBuf;
use std::sync::Mutex;

use larp_gpu::overlay::{self, Band, Panel, Row, Span, Tone};

const COLUMNS: u16 = 66;
const TAB_COUNT: usize = 5;
const TAB_NAMES: [&str; TAB_COUNT] = ["JOGADOR", "TELEPORTE", "VEÍCULOS", "MUNDO", "MODS"];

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
        0 => 10,                                       // Jogador
        1 => 6,                                        // Teleporte
        2 => crate::xuma_natives::VEHICLE_PRESETS.len(), // Veículos (12 modelos)
        3 => 9,                                        // Mundo
        _ => 4,                                        // Mods
    }
}

/// Called from `gameinput` with the current menu action bitmask.
/// Returns `true` when the XUMA Mod Menu is open (title input should be suppressed).
pub fn step(actions: u32) -> bool {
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
    if let Some(msg) = crate::xuma_natives::take_status() {
        s.note = Some(msg);
        dirty = true;
    }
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
            let next = !crate::xuma_natives::god_mode_on();
            s.note = Some(crate::xuma_natives::set_god_mode(next));
        }
        (0, 1) => {
            s.note = Some(crate::xuma_natives::request_heal());
        }
        (0, 2) => {
            let next = !crate::xuma_natives::never_wanted_on();
            s.note = Some(crate::xuma_natives::set_never_wanted(next));
        }
        (0, 3) => {
            s.note = Some(crate::xuma_natives::request_clear_wanted());
        }
        (0, 4) => {
            let next = !crate::xuma_natives::infinite_ammo_on();
            s.note = Some(crate::xuma_natives::set_infinite_ammo(next));
        }
        (0, 5) => {
            let next = !crate::xuma_natives::veh_god_mode_on();
            s.note = Some(crate::xuma_natives::set_veh_god_mode(next));
        }
        (0, 6) => {
            let next = !crate::firstperson::on();
            crate::firstperson::set(next);
            s.note = Some(if next {
                "Primeira Pessoa (FPS) ATIVADA.".to_owned()
            } else {
                "Primeira Pessoa (FPS) DESATIVADA.".to_owned()
            });
        }
        (0, 7) => {
            let mode = crate::vehicle::cycle_auto_center();
            s.note = Some(format!("Câmera de Veículo: {}", mode.as_str()));
        }
        (0, 8) => save_slot_now(s, 0),
        (0, 9) => save_slot_now(s, 1),

        // Tab 1: TELEPORTE
        (1, 0) => {
            s.note = Some(crate::xuma_natives::request_teleport_waypoint());
        }
        (1, 1) => {
            s.note = Some(crate::xuma_natives::request_teleport_vertical(25.0));
        }
        (1, 2) => {
            s.note = Some(crate::xuma_natives::request_teleport_vertical(-5.0));
        }
        (1, 3) => teleport_to_slot(s, 0),
        (1, 4) => teleport_to_slot(s, 1),
        (1, 5) => teleport_to_slot(s, 2),

        // Tab 2: VEÍCULOS (Spawn de 12 modelos verificados)
        (2, idx) => {
            s.note = Some(crate::xuma_natives::request_spawn_vehicle(idx));
        }

        // Tab 3: MUNDO
        (3, 0) => {
            s.note = Some(crate::xuma_natives::cycle_clock());
        }
        (3, 1) => {
            s.note = Some(crate::xuma_natives::toggle_clock_pause());
        }
        (3, 2) => {
            s.note = Some(crate::xuma_natives::cycle_weather());
        }
        (3, 3) => {
            s.note = Some(crate::xuma_natives::cycle_timescale());
        }
        (3, 4) => {
            s.note = Some(crate::xuma_natives::cycle_gravity());
        }
        (3, 5) => {
            s.note = Some(crate::xuma_natives::request_set_wanted(3));
        }
        (3, 6) => {
            s.note = Some(crate::xuma_natives::request_set_wanted(5));
        }
        (3, 7) => {
            s.note = Some(crate::xuma_natives::request_clear_wanted());
        }
        (3, 8) => {
            larp_gpu::overlay::perf::toggle();
            s.note = Some("Painel de desempenho (F3) alternado.".to_owned());
        }

        // Tab 4: MODS / ECS
        (4, 0) => {
            let dump_path = data_dir().join("xuma-entity-dump.txt");
            match crate::vehicle::dump_ped_ecs_to_file(&dump_path) {
                Ok(msg) => s.note = Some(msg),
                Err(err) => s.note = Some(err),
            }
        }
        (4, 1) => {
            s.note = Some(format!(
                "LARP_TRAINER={} (0x5A524F580000) · pasta mods\\ pronta para .asi/.dll.",
                if crate::modules::trainer() { "ON" } else { "OFF" }
            ));
        }
        (4, 2) => {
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
    s.note = Some(crate::xuma_natives::request_teleport(x, y, z));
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
                "Modo Deus (Invencível)",
                if crate::xuma_natives::god_mode_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if crate::xuma_natives::god_mode_on() { Tone::Now } else { Tone::Dim },
            ),
            (
                "Curar Personagem + Stamina 100%",
                "APLICAR".to_owned(),
                Tone::Now,
            ),
            (
                "Nunca Procurado (Polícia 0★)",
                if crate::xuma_natives::never_wanted_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if crate::xuma_natives::never_wanted_on() { Tone::Now } else { Tone::Dim },
            ),
            (
                "Limpar Nível de Procurado Agora",
                "0★".to_owned(),
                Tone::Now,
            ),
            (
                "Munição Infinita (Arma Atual)",
                if crate::xuma_natives::infinite_ammo_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if crate::xuma_natives::infinite_ammo_on() { Tone::Now } else { Tone::Dim },
            ),
            (
                "Veículo Indestrutível + Reparar",
                if crate::xuma_natives::veh_god_mode_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if crate::xuma_natives::veh_god_mode_on() { Tone::Now } else { Tone::Dim },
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
        ],
        1 => vec![
            (
                "Teleportar para Ponto Marcado no Mapa",
                "WAYPOINT".to_owned(),
                Tone::Now,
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
        2 => crate::xuma_natives::VEHICLE_PRESETS
            .iter()
            .map(|(name, _)| (*name, "SPAWNAR".to_owned(), Tone::Now))
            .collect(),
        3 => vec![
            ("Hora do Dia (Alternar)", crate::xuma_natives::clock_label().to_owned(), Tone::Value),
            (
                "Congelar Relógio do Mundo",
                if crate::xuma_natives::clock_paused_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if crate::xuma_natives::clock_paused_on() { Tone::Now } else { Tone::Dim },
            ),
            ("Clima (Alternar)", crate::xuma_natives::weather_label().to_owned(), Tone::Value),
            ("Velocidade / Slow-Mo", crate::xuma_natives::timescale_label().to_owned(), Tone::Value),
            ("Gravidade do Mundo", crate::xuma_natives::gravity_label().to_owned(), Tone::Value),
            ("Definir Polícia: 3 Estrelas", "3★".to_owned(), Tone::Later),
            ("Definir Polícia: 5 Estrelas", "5★".to_owned(), Tone::Later),
            ("Limpar Polícia (0 Estrelas)", "0★".to_owned(), Tone::Now),
            ("Alternar Painel de Desempenho (F3)", "EXECUTAR".to_owned(), Tone::Dim),
        ],
        _ => vec![
            (
                "RAGE Native Invoker (Build 1.0.2.1)",
                if crate::xuma_natives::is_ready() {
                    format!("ATIVO ({})", crate::xuma_natives::handler_count())
                } else {
                    "INICIANDO".to_owned()
                },
                if crate::xuma_natives::is_ready() { Tone::Now } else { Tone::Later },
            ),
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
