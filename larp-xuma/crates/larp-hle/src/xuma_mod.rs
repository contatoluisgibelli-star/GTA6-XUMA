//! XUMA In-Game Mod Menu (`F4` or `RB + D-Pad Left`).
//!
//! Friendly, scrollable, categorized 6-tab trainer powered by the verified
//! Scarlett 1.0.2.1 RAGE Native Invoker (`crate::xuma_natives`) and complete
//! Vehicle (329) & Weapon (106) catalogs (`crate::xuma_catalog`).

use std::path::PathBuf;
use std::sync::Mutex;

use larp_gpu::overlay::{self, Band, Panel, Row, Span, Tone};

use crate::xuma_catalog as cat;
use crate::xuma_natives as nat;

const COLUMNS: u16 = 68;
const VISIBLE_ROWS: usize = 11;
const TAB_COUNT: usize = 7;
const TAB_NAMES: [&str; TAB_COUNT] = [
    "JOGADOR",
    "VEÍCULOS",
    "ARMAS",
    "SKINS",
    "FÍSICO",
    "TELEPORTE",
    "MUNDO",
];

pub const TOGGLE: u32 = 1 << 0;
pub const UP: u32 = 1 << 1;
pub const DOWN: u32 = 1 << 2;
pub const LEFT: u32 = 1 << 3;
pub const RIGHT: u32 = 1 << 4;
pub const CONFIRM: u32 = 1 << 5;
pub const BACK: u32 = 1 << 6;
pub const PREV_TAB: u32 = 1 << 7;
pub const NEXT_TAB: u32 = 1 << 8;

struct State {
    open: bool,
    held: u32,
    tab: usize,
    cursor: [usize; TAB_COUNT],
    veh_cat: usize,
    wpn_cat: usize, // 0 = Coleções/Ações Rápidas, 1..=10 = WEAPON_CATEGORIES[wpn_cat - 1]
    slots: [Option<[f32; 3]>; 3],
    slots_loaded: bool,
    note: Option<String>,
}

static STATE: Mutex<State> = Mutex::new(State {
    open: false,
    held: 0,
    tab: 0,
    cursor: [0; TAB_COUNT],
    veh_cat: 0,
    wpn_cat: 0,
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

fn vehicles_in_cat(c: usize) -> Vec<&'static cat::VehicleEntry> {
    cat::VEHICLES.iter().filter(|v| v.cat == c).collect()
}

fn weapons_in_cat(c: usize) -> Vec<&'static cat::WeaponEntry> {
    cat::WEAPONS.iter().filter(|w| w.cat == c).collect()
}

fn step_veh_cat(cur: usize, dir: isize) -> usize {
    let n = cat::VEHICLE_CATEGORIES.len();
    let mut idx = cur;
    for _ in 0..n {
        idx = ((idx as isize + dir).rem_euclid(n as isize)) as usize;
        if cat::VEHICLES.iter().any(|v| v.cat == idx) {
            return idx;
        }
    }
    cur
}

fn step_wpn_cat(cur: usize, dir: isize) -> usize {
    let n = cat::WEAPON_CATEGORIES.len() + 1; // 0 = Coleções, 1..=10 = categorias
    let mut idx = cur;
    for _ in 0..n {
        idx = ((idx as isize + dir).rem_euclid(n as isize)) as usize;
        if idx == 0 || cat::WEAPONS.iter().any(|w| w.cat == idx - 1) {
            return idx;
        }
    }
    cur
}

fn tab_len(s: &State) -> usize {
    match s.tab {
        0 => 20, // Jogador
        1 => vehicles_in_cat(s.veh_cat).len().max(1),
        2 => {
            if s.wpn_cat == 0 {
                2 + cat::WEAPON_COLLECTIONS.len() // InfAmmo, Refill, + 4 collections
            } else {
                weapons_in_cat(s.wpn_cat - 1).len().max(1)
            }
        }
        3 => 9,                             // Skins / Peds / Roupas
        4 => 8 + nat::BODY_SLIDERS.len(),   // Físico / Shape
        5 => 6,                             // Teleporte
        _ => 10,                            // Mundo
    }
}

/// Called from `gameinput` with the current menu action bitmask.
/// Returns `true` when the XUMA Mod Menu is open (title input should be suppressed).
pub fn step(actions: u32) -> bool {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let pressed = actions & !s.held;
    s.held = actions;

    if pressed & TOGGLE != 0 {
        if crate::settings::is_open() {
            return false;
        }
        s.open = !s.open;
        if s.open {
            load_slots(&mut s);
            if vehicles_in_cat(s.veh_cat).is_empty() {
                s.veh_cat = step_veh_cat(0, 1);
            }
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
    if let Some(msg) = nat::take_status() {
        s.note = Some(msg);
        dirty = true;
    }

    if pressed & BACK != 0 {
        s.open = false;
        overlay::hide();
        return false;
    }

    // LB/RB or Q/E/Tab always switch main tabs
    if pressed & PREV_TAB != 0 {
        s.tab = (s.tab + TAB_COUNT - 1) % TAB_COUNT;
        dirty = true;
    } else if pressed & NEXT_TAB != 0 {
        s.tab = (s.tab + 1) % TAB_COUNT;
        dirty = true;
    } else if pressed & LEFT != 0 {
        match s.tab {
            1 => {
                s.veh_cat = step_veh_cat(s.veh_cat, -1);
                s.cursor[1] = 0;
            }
            2 => {
                s.wpn_cat = step_wpn_cat(s.wpn_cat, -1);
                s.cursor[2] = 0;
            }
            4 if s.cursor[4] >= 6 => {
                let r = s.cursor[4];
                s.note = Some(match r {
                    6 => nat::body_adjust_group(0, -nat::BODY_STEP),
                    7 => nat::body_adjust_group(1, -nat::BODY_STEP),
                    _ => nat::body_adjust(r - 8, -nat::BODY_STEP),
                });
            }
            _ => {
                s.tab = (s.tab + TAB_COUNT - 1) % TAB_COUNT;
            }
        }
        dirty = true;
    } else if pressed & RIGHT != 0 {
        match s.tab {
            1 => {
                s.veh_cat = step_veh_cat(s.veh_cat, 1);
                s.cursor[1] = 0;
            }
            2 => {
                s.wpn_cat = step_wpn_cat(s.wpn_cat, 1);
                s.cursor[2] = 0;
            }
            4 if s.cursor[4] >= 6 => {
                let r = s.cursor[4];
                s.note = Some(match r {
                    6 => nat::body_adjust_group(0, nat::BODY_STEP),
                    7 => nat::body_adjust_group(1, nat::BODY_STEP),
                    _ => nat::body_adjust(r - 8, nat::BODY_STEP),
                });
            }
            _ => {
                s.tab = (s.tab + 1) % TAB_COUNT;
            }
        }
        dirty = true;
    } else if pressed & UP != 0 {
        let len = tab_len(&s);
        let tab = s.tab;
        s.cursor[tab] = (s.cursor[tab] + len - 1) % len;
        dirty = true;
    } else if pressed & DOWN != 0 {
        let len = tab_len(&s);
        let tab = s.tab;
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
            let next = !nat::god_mode_on();
            s.note = Some(nat::set_god_mode(next));
        }
        (0, 1) => s.note = Some(nat::request_heal()),
        (0, 2) => s.note = Some(nat::request_refill_armour()),
        (0, 3) => s.note = Some(nat::request_add_cash(100_000.0)),
        (0, 4) => s.note = Some(nat::request_add_cash(1_000_000.0)),
        (0, 5) => s.note = Some(nat::request_max_attributes()),
        (0, 6) => s.note = Some(nat::cycle_run_speed()),
        (0, 7) => s.note = Some(nat::request_super_jump()),
        (0, 8) => {
            let next = !nat::no_ragdoll_on();
            s.note = Some(nat::set_no_ragdoll(next));
        }
        (0, 9) => {
            let next = !nat::inf_breath_on();
            s.note = Some(nat::set_inf_breath(next));
        }
        (0, 10) => s.note = Some(nat::cycle_alpha()),
        (0, 11) => {
            let next = !nat::drunk_mode_on();
            s.note = Some(nat::set_drunk_mode(next));
        }
        (0, 12) => {
            let next = !nat::never_wanted_on();
            s.note = Some(nat::set_never_wanted(next));
        }
        (0, 13) => s.note = Some(nat::request_clear_wanted()),
        (0, 14) => {
            let next = !nat::veh_god_mode_on();
            s.note = Some(nat::set_veh_god_mode(next));
        }
        (0, 15) => {
            let next = !crate::firstperson::on();
            crate::firstperson::set(next);
            s.note = Some(if next {
                "Primeira Pessoa (FPS) ATIVADA.".to_owned()
            } else {
                "Primeira Pessoa (FPS) DESATIVADA.".to_owned()
            });
        }
        (0, 16) => {
            let mode = crate::vehicle::cycle_auto_center();
            s.note = Some(format!("Câmera de Veículo: {}", mode.as_str()));
        }
        (0, 17) => save_slot_now(s, 0),
        (0, 18) => save_slot_now(s, 1),
        (0, 19) => save_slot_now(s, 2),

        // Tab 1: VEÍCULOS (329 modelos por categoria)
        (1, idx) => {
            let list = vehicles_in_cat(s.veh_cat);
            if let Some(v) = list.get(idx) {
                s.note = Some(nat::request_spawn_vehicle_model(v.model, v.name));
            }
        }

        // Tab 2: ARMAS (Coleções + 106 armas por categoria)
        (2, idx) => {
            if s.wpn_cat == 0 {
                match idx {
                    0 => {
                        let next = !nat::infinite_ammo_on();
                        s.note = Some(nat::set_infinite_ammo(next));
                    }
                    1 => s.note = Some(nat::request_refill_ammo()),
                    i => {
                        if let Some(&(name, hash)) = cat::WEAPON_COLLECTIONS.get(i - 2) {
                            s.note = Some(nat::request_give_weapon_collection(hash, name));
                        }
                    }
                }
            } else {
                let list = weapons_in_cat(s.wpn_cat - 1);
                if let Some(w) = list.get(idx) {
                    s.note = Some(nat::request_equip_weapon(w.hash, w.name));
                }
            }
        }

        // Tab 3: SKINS / PEDS
        (3, 0) => s.note = Some(nat::request_swap_partner()),
        (3, 1) => s.note = Some(nat::request_clean_ped()),
        (3, 2) => s.note = Some(nat::request_spawn_clone_ped()),
        (3, 3) => s.note = Some(nat::request_teleport_to_partner()),
        (3, 4) => s.note = Some(nat::request_clear_spawned_peds()),
        (3, 5) => {
            let n = nat::handler_count();
            s.note = Some(format!(
                "RAGE Native Invoker: {} ({n} nativos) · XUID {:016X}",
                if nat::is_ready() { "ATIVO" } else { "AGUARDANDO" },
                crate::modules::xuser::active_xuid()
            ));
        }
        (3, 6) => s.note = Some(nat::request_strip_outfit()),
        (3, 7) => s.note = Some(nat::request_restore_outfit()),
        (3, 8) => s.note = Some(nat::toggle_strip_pubic()),

        // Tab 4: FÍSICO / SHAPE (Presets + Controles Pontuais)
        (4, 0) => s.note = Some(nat::body_reset_all()),
        (4, 1) => s.note = Some(nat::body_apply_preset(0)),
        (4, 2) => s.note = Some(nat::body_apply_preset(1)),
        (4, 3) => s.note = Some(nat::body_apply_preset(2)),
        (4, 4) => s.note = Some(nat::body_apply_preset(3)),
        (4, 5) => s.note = Some(nat::body_apply_preset(4)),
        (4, 6) => s.note = Some(nat::body_reset_group(0)),
        (4, 7) => s.note = Some(nat::body_reset_group(1)),
        (4, idx) => s.note = Some(nat::body_reset_one(idx - 8)),

        // Tab 5: TELEPORTE
        (5, 0) => s.note = Some(nat::request_teleport_waypoint()),
        (5, 1) => s.note = Some(nat::request_teleport_vertical(25.0)),
        (5, 2) => s.note = Some(nat::request_teleport_vertical(-5.0)),
        (5, 3) => teleport_to_slot(s, 0),
        (5, 4) => teleport_to_slot(s, 1),
        (5, 5) => teleport_to_slot(s, 2),

        // Tab 6: MUNDO
        (6, 0) => s.note = Some(nat::cycle_clock()),
        (6, 1) => s.note = Some(nat::toggle_clock_pause()),
        (6, 2) => s.note = Some(nat::cycle_weather()),
        (6, 3) => s.note = Some(nat::cycle_timescale()),
        (6, 4) => s.note = Some(nat::cycle_gravity()),
        (6, 5) => {
            let next = !nat::peds_flee_on();
            s.note = Some(nat::set_peds_flee(next));
        }
        (6, 6) => s.note = Some(nat::request_set_wanted(3)),
        (6, 7) => s.note = Some(nat::request_set_wanted(5)),
        (6, 8) => s.note = Some(nat::request_clear_wanted()),
        (6, 9) => {
            larp_gpu::overlay::perf::toggle();
            s.note = Some("Painel de desempenho (F3) alternado.".to_owned());
        }
        _ => {}
    }
}

fn save_slot_now(s: &mut State, idx: usize) {
    if let Some(pos) = nat::live_player_pos() {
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
    s.note = Some("Coordenadas indisponíveis (entre no mundo primeiro).".to_owned());
}

fn teleport_to_slot(s: &mut State, idx: usize) {
    let Some([x, y, z]) = s.slots[idx] else {
        s.note = Some(format!("Slot {} vazio — salve uma posição na aba JOGADOR.", idx + 1));
        return;
    };
    s.note = Some(nat::request_teleport(x, y, z));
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
    let live_pos = nat::live_player_pos();
    let mut rows = Vec::new();

    // Title & tabs bar
    let mut header_spans = vec![span(1, "XUMA F4", Tone::Heading)];
    let mut col = 10u16;
    for (i, name) in TAB_NAMES.iter().enumerate() {
        let tone = if i == s.tab { Tone::Now } else { Tone::Dim };
        let label = if i == s.tab {
            format!("[{name}]")
        } else {
            (*name).to_owned()
        };
        let w = label.chars().count() as u16;
        header_spans.push(span(col, label, tone));
        col += w + 1;
    }
    rows.push(row(Band::Title, header_spans));

    // Sub-header: Category selector on VEÍCULOS/ARMAS, or Live Telemetry on other tabs
    if s.tab == 1 {
        let list = vehicles_in_cat(s.veh_cat);
        let cat_name = cat::VEHICLE_CATEGORIES[s.veh_cat];
        let title = format!("◄  Categoria: {cat_name} ({} veículos)  ►", list.len());
        rows.push(row(
            Band::Plain,
            vec![
                span(1, title, Tone::Value),
                span(COLUMNS.saturating_sub(17), "Esq/Dir: Trocar", Tone::Dim),
            ],
        ));
    } else if s.tab == 2 {
        let (cat_name, cnt) = if s.wpn_cat == 0 {
            ("Pacotes & Ações Rápidas", 2 + cat::WEAPON_COLLECTIONS.len())
        } else {
            let c = s.wpn_cat - 1;
            (cat::WEAPON_CATEGORIES[c], weapons_in_cat(c).len())
        };
        let title = format!("◄  Categoria: {cat_name} ({cnt})  ►");
        rows.push(row(
            Band::Plain,
            vec![
                span(1, title, Tone::Value),
                span(COLUMNS.saturating_sub(17), "Esq/Dir: Trocar", Tone::Dim),
            ],
        ));
    } else {
        let telem = if let Some([x, y, z]) = live_pos {
            format!(
                "Pos: ({x:.0}, {y:.0}, {z:.0})  |  Nativos: {}",
                if nat::is_ready() { "OK" } else { "..." }
            )
        } else {
            format!(
                "GTA6-XUMA Mod Menu  |  Nativos: {}",
                if nat::is_ready() { "ATIVO" } else { "INICIANDO" }
            )
        };
        rows.push(row(Band::Plain, vec![span(1, telem, Tone::Dim)]));
    }
    rows.push(rule());

    // Build items for current tab
    let items: Vec<(String, String, Tone)> = match s.tab {
        0 => vec![
            (
                "Modo Deus (Invencível)".to_owned(),
                if nat::god_mode_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if nat::god_mode_on() { Tone::Now } else { Tone::Dim },
            ),
            ("Curar Personagem + Stamina 100%".to_owned(), "APLICAR".to_owned(), Tone::Now),
            ("Recarregar Armadura / Colete 100%".to_owned(), "APLICAR".to_owned(), Tone::Now),
            ("Adicionar Dinheiro (+$100.000)".to_owned(), "+$100K".to_owned(), Tone::Now),
            ("Adicionar Dinheiro (+$1.000.000)".to_owned(), "+$1M".to_owned(), Tone::Now),
            ("Atributos 100% (Vida/Stamina/Combate/Foco)".to_owned(), "MAX".to_owned(), Tone::Value),
            ("Super Corrida (Velocidade)".to_owned(), nat::run_speed_label().to_owned(), Tone::Value),
            ("Super Pulo / Impulso Vertical".to_owned(), "PULAR".to_owned(), Tone::Value),
            (
                "Sem Ragdoll (Nunca Cai/Tropeça)".to_owned(),
                if nat::no_ragdoll_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if nat::no_ragdoll_on() { Tone::Now } else { Tone::Dim },
            ),
            (
                "Respiração Infinita (Água)".to_owned(),
                if nat::inf_breath_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if nat::inf_breath_on() { Tone::Now } else { Tone::Dim },
            ),
            ("Visibilidade / Invisibilidade".to_owned(), nat::alpha_label().to_owned(), Tone::Value),
            (
                "Modo Bêbado".to_owned(),
                if nat::drunk_mode_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if nat::drunk_mode_on() { Tone::Now } else { Tone::Dim },
            ),
            (
                "Nunca Procurado (Polícia 0★)".to_owned(),
                if nat::never_wanted_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if nat::never_wanted_on() { Tone::Now } else { Tone::Dim },
            ),
            ("Limpar Nível de Procurado Agora".to_owned(), "0★".to_owned(), Tone::Now),
            (
                "Veículo Indestrutível + Reparar".to_owned(),
                if nat::veh_god_mode_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if nat::veh_god_mode_on() { Tone::Now } else { Tone::Dim },
            ),
            (
                "Primeira Pessoa (Modo FPS)".to_owned(),
                if crate::firstperson::on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if crate::firstperson::on() { Tone::Now } else { Tone::Dim },
            ),
            (
                "Câmera Livre em Veículos".to_owned(),
                "ALTERNAR".to_owned(),
                Tone::Value,
            ),
            (
                "Salvar Posição Atual -> Slot 1".to_owned(),
                s.slots[0].map_or_else(|| "[Vazio]".to_owned(), |[x, y, _]| format!("{x:.0}, {y:.0}")),
                Tone::Value,
            ),
            (
                "Salvar Posição Atual -> Slot 2".to_owned(),
                s.slots[1].map_or_else(|| "[Vazio]".to_owned(), |[x, y, _]| format!("{x:.0}, {y:.0}")),
                Tone::Value,
            ),
            (
                "Salvar Posição Atual -> Slot 3".to_owned(),
                s.slots[2].map_or_else(|| "[Vazio]".to_owned(), |[x, y, _]| format!("{x:.0}, {y:.0}")),
                Tone::Value,
            ),
        ],
        1 => vehicles_in_cat(s.veh_cat)
            .into_iter()
            .map(|v| (v.name.to_owned(), "SPAWNAR".to_owned(), Tone::Now))
            .collect(),
        2 => {
            if s.wpn_cat == 0 {
                let mut v = vec![
                    (
                        "Munição Infinita (Arma Atual)".to_owned(),
                        if nat::infinite_ammo_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                        if nat::infinite_ammo_on() { Tone::Now } else { Tone::Dim },
                    ),
                    ("Recarregar Munição da Arma Atual".to_owned(), "RECARREGAR".to_owned(), Tone::Now),
                ];
                for &(name, _) in &cat::WEAPON_COLLECTIONS {
                    v.push((name.to_owned(), "DAR ARMAS".to_owned(), Tone::Value));
                }
                v
            } else {
                weapons_in_cat(s.wpn_cat - 1)
                    .into_iter()
                    .map(|w| (w.name.to_owned(), "EQUIPAR".to_owned(), Tone::Now))
                    .collect()
            }
        }
        3 => vec![
            ("Alternar Personagem (Jason <-> Lucia)".to_owned(), "TROCAR".to_owned(), Tone::Now),
            ("Limpar Sangue e Umidade da Roupa".to_owned(), "LIMPAR".to_owned(), Tone::Now),
            ("Spawnar Clone / Companheiro na Frente".to_owned(), "SPAWNAR".to_owned(), Tone::Value),
            ("Teleportar até o Parceiro (Jason / Lucia)".to_owned(), "IR ATÉ".to_owned(), Tone::Value),
            (
                "Remover Peds / Clones Spawnados".to_owned(),
                format!("{} ATIVO(S)", nat::spawned_ped_count()),
                Tone::Later,
            ),
            (
                "Status RAGE Native Invoker & Conta".to_owned(),
                if nat::is_ready() { format!("{} NATIVOS", nat::handler_count()) } else { "AGUARDANDO".to_owned() },
                Tone::Dim,
            ),
            ("Remover Roupas".to_owned(), "APLICAR".to_owned(), Tone::Value),
            ("Restaurar Outfit Salvo".to_owned(), "RESTAURAR".to_owned(), Tone::Now),
            (
                "Pelos Pubianos ao Remover Roupas".to_owned(),
                if nat::strip_pubic_on() { "REMOVER" } else { "MANTER" }.to_owned(),
                if nat::strip_pubic_on() { Tone::Later } else { Tone::Dim },
            ),
        ],
        4 => {
            let fmt_slider = |v: f32| -> (String, Tone) {
                if v.abs() < 0.005 {
                    ("◄ 0.0 ►".to_owned(), Tone::Dim)
                } else {
                    (format!("◄ {v:+.1} ►"), Tone::Value)
                }
            };
            let (fg, fgt) = fmt_slider(nat::body_group_offset(0));
            let (mg, mgt) = fmt_slider(nat::body_group_offset(1));
            let mut v = vec![
                ("Restaurar Corpo Original".to_owned(), "RESETAR".to_owned(), Tone::Now),
                ("Preset: Atlético / Forte (+Músculo)".to_owned(), "APLICAR".to_owned(), Tone::Value),
                ("Preset: Fisiculturista / Monstro (Máx)".to_owned(), "APLICAR".to_owned(), Tone::Value),
                ("Preset: Mais Gordo (+Gordura)".to_owned(), "APLICAR".to_owned(), Tone::Value),
                ("Preset: Mais Magro (-Gordura)".to_owned(), "APLICAR".to_owned(), Tone::Value),
                ("Preset: Curvilínea / Volumosa (Lucia)".to_owned(), "APLICAR".to_owned(), Tone::Value),
                ("Gordura Geral (Corpo Todo)".to_owned(), fg, fgt),
                ("Músculo Geral (Corpo Todo)".to_owned(), mg, mgt),
            ];
            for (i, sl) in nat::BODY_SLIDERS.iter().enumerate() {
                let (val, tone) = if !nat::body_present(i) {
                    ("N/A".to_owned(), Tone::Dim)
                } else {
                    fmt_slider(nat::body_offset(i))
                };
                v.push((sl.label.to_owned(), val, tone));
            }
            v
        }
        5 => vec![
            ("Teleportar para Ponto Marcado no Mapa".to_owned(), "WAYPOINT".to_owned(), Tone::Now),
            ("Subir Verticalmente (+25m)".to_owned(), "EXECUTAR".to_owned(), Tone::Value),
            ("Descer Verticalmente (-5m)".to_owned(), "EXECUTAR".to_owned(), Tone::Value),
            (
                "Ir para Slot 1".to_owned(),
                s.slots[0].map_or_else(|| "Vazio".to_owned(), |[x, y, z]| format!("{x:.0},{y:.0},{z:.0}")),
                if s.slots[0].is_some() { Tone::Now } else { Tone::Dim },
            ),
            (
                "Ir para Slot 2".to_owned(),
                s.slots[1].map_or_else(|| "Vazio".to_owned(), |[x, y, z]| format!("{x:.0},{y:.0},{z:.0}")),
                if s.slots[1].is_some() { Tone::Now } else { Tone::Dim },
            ),
            (
                "Ir para Slot 3".to_owned(),
                s.slots[2].map_or_else(|| "Vazio".to_owned(), |[x, y, z]| format!("{x:.0},{y:.0},{z:.0}")),
                if s.slots[2].is_some() { Tone::Now } else { Tone::Dim },
            ),
        ],
        _ => vec![
            ("Hora do Dia (Alternar)".to_owned(), nat::clock_label().to_owned(), Tone::Value),
            (
                "Congelar Relógio do Mundo".to_owned(),
                if nat::clock_paused_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if nat::clock_paused_on() { Tone::Now } else { Tone::Dim },
            ),
            ("Clima (Alternar)".to_owned(), nat::weather_label().to_owned(), Tone::Value),
            ("Velocidade / Slow-Mo".to_owned(), nat::timescale_label().to_owned(), Tone::Value),
            ("Gravidade do Mundo".to_owned(), nat::gravity_label().to_owned(), Tone::Value),
            (
                "Pânico Geral (Todos os NPCs Fogem)".to_owned(),
                if nat::peds_flee_on() { "ATIVO" } else { "DESLIGADO" }.to_owned(),
                if nat::peds_flee_on() { Tone::Now } else { Tone::Dim },
            ),
            ("Definir Polícia: 3 Estrelas".to_owned(), "3★".to_owned(), Tone::Later),
            ("Definir Polícia: 5 Estrelas".to_owned(), "5★".to_owned(), Tone::Later),
            ("Limpar Polícia (0 Estrelas)".to_owned(), "0★".to_owned(), Tone::Now),
            ("Alternar Painel de Desempenho (F3)".to_owned(), "EXECUTAR".to_owned(), Tone::Dim),
        ],
    };

    // Smooth scrolling window (VISIBLE_ROWS at a time)
    let total = items.len();
    let sel = s.cursor[s.tab].min(total.saturating_sub(1));
    let start = if total <= VISIBLE_ROWS {
        0
    } else if sel < VISIBLE_ROWS / 2 {
        0
    } else if sel + (VISIBLE_ROWS - VISIBLE_ROWS / 2) >= total {
        total - VISIBLE_ROWS
    } else {
        sel - VISIBLE_ROWS / 2
    };
    let end = (start + VISIBLE_ROWS).min(total);

    for i in start..end {
        let (ref label, ref val, vtone) = items[i];
        let is_sel = i == sel;
        let ltone = if is_sel { Tone::Heading } else { Tone::Text };
        let prefix = if is_sel { "▸ " } else { "  " };
        let display_label = format!("{prefix}{label}");
        let val_col = COLUMNS.saturating_sub(val.chars().count() as u16 + 2).max(42);
        rows.push(row(
            if is_sel { Band::Selected } else { Band::Plain },
            vec![span(1, display_label, ltone), span(val_col, val.clone(), vtone)],
        ));
    }

    rows.push(rule());
    let default_note = if total > VISIBLE_ROWS {
        format!("Item {}/{}  ·  Use Cima/Baixo para rolar a lista.", sel + 1, total)
    } else {
        "Pronto. Selecione uma opção e aperte Enter / A.".to_owned()
    };
    let note = s.note.as_deref().unwrap_or(&default_note);
    let scroll_badge = format!("{}/{}", sel + 1, total.max(1));
    rows.push(row(
        Band::Plain,
        vec![
            span(1, note, Tone::Now),
            span(COLUMNS.saturating_sub(scroll_badge.len() as u16 + 1), scroll_badge, Tone::Dim),
        ],
    ));
    rows.push(rule());
    let footer = if s.tab == 1 || s.tab == 2 {
        "Cima/Baixo: Rolar   Esq/Dir: Categoria   LB/RB ou Q/E: Aba   Enter/A: Usar   F4: Fechar"
    } else if s.tab == 4 {
        "Cima/Baixo: Rolar   Esq/Dir: Ajustar   LB/RB ou Q/E: Aba   Enter: Aplicar/Zerar"
    } else {
        "Cima/Baixo: Mover   Esq/Dir ou Q/E: Aba   Enter/A: Aplicar   Esc/F4: Fechar"
    };
    rows.push(row(Band::Plain, vec![span(1, footer, Tone::Dim)]));

    overlay::show(Panel { columns: COLUMNS, rows }.fit(COLUMNS));
}
