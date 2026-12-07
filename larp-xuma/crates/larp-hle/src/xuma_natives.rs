//! Scarlett 1.0.2.1 RAGE Native Invoker for the XUMA Mod Menu (`F4`).
//!
//! Resolves native handlers directly from the mapped title's PE Exception
//! Directory (`RUNTIME_FUNCTION` entries) and hooks `scrThread::UpdateAll`
//! via `larp_loader::callhook::hook_entry` so every native executes safely on
//! the game's own script thread.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};

use larp_loader::callhook::{self, Regs};

// Verified Scarlett build 1.0.2.1 native hashes
const N_GET_PLAYER_PED: u64 = 0x2DFE_46C8_D8A0_DAA1;
const N_DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const N_GET_VEHICLE_PED_IS_IN: u64 = 0xE5D1_5782_9F6B_52FE;
const N_SET_ENTITY_INVINCIBLE: u64 = 0x3BD9_0347_5A3C_78C9;
const N_SET_ENTITY_CAN_BE_DAMAGED: u64 = 0x46F1_79E0_F2F9_2ADD;
const N_SET_ENTITY_PROOFS: u64 = 0x9076_F447_0511_F663;
const N_GET_ENTITY_MAX_HEALTH: u64 = 0x92E8_F3C3_EA28_A89F;
const N_SET_ENTITY_HEALTH: u64 = 0x7420_54EA_53D8_9812;
const N_RESTORE_PED_STAMINA: u64 = 0x7640_5DE0_98A9_7F2F;
const N_IS_WAYPOINT_ACTIVE: u64 = 0x3954_A11B_DFD4_E440;
const N_GET_WAYPOINT_COORDS: u64 = 0x3C08_78C4_D64C_F2F8;
const N_SET_ENTITY_COORDS: u64 = 0x53E2_5C7A_DC65_CCAE;
const N_GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const N_GET_PLAYER_WANTED_LEVEL: u64 = 0xF674_0262_543A_CD06;
const N_SET_PLAYER_WANTED_LEVEL: u64 = 0x88C9_7E5E_37D8_2C5F;
const N_SET_MAX_WANTED_LEVEL: u64 = 0x11DC_91E6_D75B_42D3;
const N_REFILL_AMMO_CURRENT_WEAPON: u64 = 0x543F_AA0B_F5D5_4848;
const N_SET_VEHICLE_FIXED: u64 = 0x562E_51A9_867E_ED7D;
const N_SET_VEHICLE_STRONG: u64 = 0x3607_7FC2_54CE_AAEA;
const N_SET_VEHICLE_TYRES_CAN_BURST: u64 = 0xCAEF_901A_142F_5B16;
const N_SET_CLOCK: u64 = 0x04D2_1127_C5AD_3A60;
const N_PAUSE_CLOCK: u64 = 0x6D40_C881_B2E5_A6F3;
const N_SET_TIME_SCALE: u64 = 0xAF7A_B7A9_697D_509F;
const N_SET_WEATHER_TYPE: u64 = 0x01F6_A4A5_A6E8_B0E5;
const N_CLEAR_OVERRIDE_WEATHER: u64 = 0x9001_C33C_7F5C_670E;
const N_CLEAR_WEATHER_PERSIST: u64 = 0xECE1_B516_27A2_01A3;
const N_SET_GRAVITY_LEVEL: u64 = 0x469B_4D71_49A5_CD26;
const N_GET_ENTITY_HEADING: u64 = 0x91D0_AAF8_3DCF_226A;
const N_MODEL_REQUEST: u64 = 0x9DB9_03CF_05D7_01C5;
const N_MODEL_LOADED: u64 = 0x622A_2E49_ED7C_4747;
const N_MODEL_RELEASE: u64 = 0xD742_B065_B526_9106;
const N_COLLISION_REQUEST: u64 = 0xAF2E_76B0_7C57_28E9;
const N_GIVE_WEAPON_COLLECTION: u64 = 0x338D_A2FB_7665_FB50;
const N_SET_CURRENT_PED_WEAPON: u64 = 0xAB68_83F3_5209_6D4D;
const N_HAS_PED_GOT_WEAPON: u64 = 0x770B_D743_7213_4FD0;
const N_SET_INFINITE_AMMO: u64 = 0x4943_58BE_0455_E1F9;
const N_GET_SECONDARY_PLAYER_PED: u64 = 0xDA47_D31E_9BE2_9968;
const N_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
const N_CREATE_PED: u64 = 0xC3A8_018F_37C8_3A00;
const N_DELETE_ENTITY: u64 = 0x18DF_83E9_A16B_15F6;
const VEHICLE_SPAWN_SUBMIT_RVA: usize = 0x04AB_E250;
const WEAPON_INVALID_TX_RVA: usize = 0x0AB3_CD80;
const WEAPON_RESOLVE_PED_RVA: usize = 0x0526_E340;
const WEAPON_GET_INVENTORY_RVA: usize = 0x004D_D470;
const WEAPON_SUBMIT_RVA: usize = 0x02EE_4C60;

pub const VEHICLE_PRESETS: [(&str, u64); 12] = [
    ("Invetero Coquette D10 (Super)", 0x96F7_9E5E_3405_B7E9),
    ("Pfister Comet S2 (Esportivo)", 0xF061_C096_18DF_81F2),
    ("'95 Grotti Cheetah (Clássico)", 0xA7F6_AF9F_0637_077C),
    ("'96 Pegassi Infernus (Clássico)", 0x5416_13F9_417C_82BA),
    ("Bravado Banshee (Esportivo)", 0x4892_BE1F_9E76_DE37),
    ("Gauntlet Hellfire (Muscle)", 0x1E4C_5B33_9626_C217),
    ("Pegassi Toros (SUV)", 0xA018_97A6_CC17_886A),
    ("Maibatsu Sanchez (Moto)", 0x10D3_23D5_55AC_74DB),
    ("Brute Police Riot (Blindado)", 0x0BB9_FDEF_C4BD_E3DB),
    ("Buckingham Maverick (Heli)", 0x7261_F9EA_A39B_720E),
    ("Bottcher Buzzard (Heli Ataque)", 0x964E_35F7_7D2E_6F77),
    ("Hydroblast (Jet Ski)", 0x22E9_AE3C_D4DC_5EFF),
];

#[repr(C, align(16))]
struct VehicleSpawnRequest {
    model: u64,
    random_type: u32,
    reserved0: u32,
    variation: *mut std::ffi::c_void,
    variation_hash: u32,
    region: i32,
    position: NativeVec3,
    heading: f32,
    ground_offset: f32,
    flags: [u8; 0x18],
    tuning: f32,
    placement_radius: f32,
    reserved1: u64,
    mod_capacity: u32,
    mod_count: u32,
    mods: *mut u32,
    inline_mods: [u32; 9],
    reserved2: [u32; 3],
    rotation: NativeVec3,
    script_hash: u32,
    source_index: i32,
    extra_tuning: f32,
    reserved3: u32,
}

const _: () = assert!(std::mem::size_of::<VehicleSpawnRequest>() == 0xC0);

#[repr(C, align(16))]
struct WeaponInventoryRequest {
    reserved: [u8; 0x28],
    inventory_slot_override: u64,
    context: [u8; 0x34],
    weapon: u32,
    source_context: u32,
    source_inventory: u32,
    reason: u32,
    ammo_quantity: u32,
    slot_key: u32,
    reserved_after_slot: u32,
    flags: [u8; 8],
}

const _: () = assert!(std::mem::size_of::<WeaponInventoryRequest>() == 0x90);
const _: () = assert!(std::mem::offset_of!(WeaponInventoryRequest, weapon) == 0x64);
const _: () = assert!(std::mem::offset_of!(WeaponInventoryRequest, reason) == 0x70);
const _: () = assert!(std::mem::offset_of!(WeaponInventoryRequest, flags) == 0x80);

const fn joaat(s: &str) -> u32 {
    let bytes = s.as_bytes();
    let mut hash = 0u32;
    let mut i = 0;
    while i < bytes.len() {
        let mut b = bytes[i];
        if b >= b'A' && b <= b'Z' {
            b += 32;
        }
        hash = hash.wrapping_add(b as u32);
        hash = hash.wrapping_add(hash << 10);
        hash ^= hash >> 6;
        i += 1;
    }
    hash = hash.wrapping_add(hash << 3);
    hash ^= hash >> 11;
    hash = hash.wrapping_add(hash << 15);
    hash
}

const WEATHER_PRESETS: [(&str, Option<u32>); 7] = [
    ("Sol (ExtraSunny)", Some(joaat("extrasunny"))),
    ("Nublado (Clouds)", Some(joaat("clouds"))),
    ("Chuva (Rain)", Some(joaat("rain"))),
    ("Tempestade (Thunder)", Some(joaat("thunder"))),
    ("Neblina (Foggy)", Some(joaat("foggy"))),
    ("Furacão (Hurricane)", Some(joaat("hurricane"))),
    ("Automático (Padrão)", None),
];

const CLOCK_PRESETS: [(&str, i32, i32); 4] = [
    ("08:00 (Manhã)", 8, 0),
    ("12:00 (Meio-Dia)", 12, 0),
    ("18:30 (Pôr do Sol)", 18, 30),
    ("00:00 (Meia-Noite)", 0, 0),
];

const TIMESCALE_PRESETS: [(&str, f32); 3] = [
    ("Normal (1.0x)", 1.0),
    ("Lento (0.5x)", 0.5),
    ("Super Lento (0.25x)", 0.25),
];

const GRAVITY_PRESETS: [(&str, i32); 3] = [
    ("Normal", 0),
    ("Baixa", 1),
    ("Lunar", 2),
];

const UPDATE_ALL_PATTERN: [u8; 19] = [
    0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x8D, 0xB1, 0x10,
    0x07, 0x00, 0x00,
];
const UPDATE_ALL_PROLOGUE: [u8; 12] = [
    0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28,
];

#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScrGuid {
    pub low: u64,
    pub high: u64,
}

impl ScrGuid {
    pub const ZERO: Self = Self { low: 0, high: 0 };
    #[inline]
    pub fn is_valid(self) -> bool {
        self.low != 0 || self.high != 0
    }
}

#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeVec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub _pad: f32,
}

#[repr(C, align(16))]
struct CallContext {
    arguments: *mut u64,
    return_value: *mut u64,
    argument_count: i32,
    reserved: u32,
    valid: u8,
    _pad: [u8; 7],
    argument_slots: [u64; 32],
    return_slots: [u64; 4],
}

impl CallContext {
    fn new() -> Self {
        Self {
            arguments: std::ptr::null_mut(),
            return_value: std::ptr::null_mut(),
            argument_count: 0,
            reserved: 0,
            valid: 1,
            _pad: [0; 7],
            argument_slots: [0; 32],
            return_slots: [0; 4],
        }
    }

    fn init_ptrs(&mut self) {
        self.arguments = self.argument_slots.as_mut_ptr();
        self.return_value = self.return_slots.as_mut_ptr();
        self.argument_count = 0;
        self.reserved = 0;
        self.valid = 1;
        self.argument_slots = [0; 32];
        self.return_slots = [0; 4];
    }

    fn push_u64(&mut self, v: u64) {
        let idx = self.argument_count as usize;
        if idx < 32 {
            self.argument_slots[idx] = v;
            self.argument_count += 1;
        }
    }

    fn push_i32(&mut self, v: i32) {
        self.push_u64((v as u32) as u64);
    }

    fn push_bool(&mut self, v: bool) {
        self.push_u64(if v { 1 } else { 0 });
    }

    fn push_f32(&mut self, v: f32) {
        self.push_u64(v.to_bits() as u64);
    }

    fn push_guid(&mut self, g: ScrGuid) {
        self.push_u64(g.low);
        self.push_u64(g.high);
    }

    fn push_vec3(&mut self, v: NativeVec3) {
        let lo = (v.x.to_bits() as u64) | ((v.y.to_bits() as u64) << 32);
        let hi = (v.z.to_bits() as u64) | ((v._pad.to_bits() as u64) << 32);
        self.push_u64(lo);
        self.push_u64(hi);
    }

    fn ret_bool(&self) -> bool {
        (self.return_slots[0] & 0xFF) != 0
    }

    fn ret_i32(&self) -> i32 {
        (self.return_slots[0] & 0xFFFF_FFFF) as u32 as i32
    }

    fn ret_guid(&self) -> ScrGuid {
        ScrGuid {
            low: self.return_slots[0],
            high: self.return_slots[1],
        }
    }

    fn ret_vec3(&self) -> NativeVec3 {
        let lo = self.return_slots[0];
        let hi = self.return_slots[1];
        NativeVec3 {
            x: f32::from_bits(lo as u32),
            y: f32::from_bits((lo >> 32) as u32),
            z: f32::from_bits(hi as u32),
            _pad: f32::from_bits((hi >> 32) as u32),
        }
    }
}

type HandlerFn = unsafe extern "C" fn(*mut CallContext);

static HANDLERS: OnceLock<HashMap<u64, HandlerFn>> = OnceLock::new();
static IMAGE_BASE: AtomicUsize = AtomicUsize::new(0);
static READY: AtomicBool = AtomicBool::new(false);
static HANDLER_COUNT: AtomicUsize = AtomicUsize::new(0);
static TICK_COUNTER: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Debug)]
struct SpawnJob {
    model: u64,
    name: &'static str,
    requested: bool,
    ticks: u32,
    target: NativeVec3,
    heading_rad: f32,
}

static PENDING_SPAWN: LazyLock<Mutex<Option<SpawnJob>>> = LazyLock::new(|| Mutex::new(None));

#[derive(Clone, Debug)]
struct WeaponJob {
    hash: u32,
    name: &'static str,
    ticks: u32,
}

static PENDING_WEAPON: LazyLock<Mutex<Option<WeaponJob>>> = LazyLock::new(|| Mutex::new(None));
static SPAWNED_PEDS: LazyLock<Mutex<Vec<ScrGuid>>> = LazyLock::new(|| Mutex::new(Vec::new()));

static GOD_MODE: AtomicBool = AtomicBool::new(false);
static GOD_NEEDS_RESTORE: AtomicBool = AtomicBool::new(false);
static NEVER_WANTED: AtomicBool = AtomicBool::new(false);
static NEVER_WANTED_NEEDS_RESTORE: AtomicBool = AtomicBool::new(false);
static INFINITE_AMMO: AtomicBool = AtomicBool::new(false);
static INFINITE_AMMO_NEEDS_RESTORE: AtomicBool = AtomicBool::new(false);
static VEH_GOD_MODE: AtomicBool = AtomicBool::new(false);
static CLOCK_PAUSED: AtomicBool = AtomicBool::new(false);
static CLOCK_IDX: AtomicUsize = AtomicUsize::new(1);
static WEATHER_IDX: AtomicUsize = AtomicUsize::new(6);
static TIMESCALE_IDX: AtomicUsize = AtomicUsize::new(0);
static GRAVITY_IDX: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Debug)]
enum Action {
    Heal,
    Teleport(f32, f32, f32),
    TeleportVertical(f32),
    TeleportWaypoint,
    ClearWanted,
    SetWanted(i32),
    FixVehicle,
    SetClock(i32, i32),
    PauseClock(bool),
    SetWeather(Option<u32>, &'static str),
    SetTimeScale(f32, &'static str),
    SetGravity(i32, &'static str),
    GiveWeaponCollection(u32, &'static str),
    EquipWeapon(u32, &'static str),
    RefillAmmo,
    SpawnClonePed,
    ClearSpawnedPeds,
    TeleportToPartner,
}

static QUEUE: LazyLock<Mutex<VecDeque<Action>>> = LazyLock::new(|| Mutex::new(VecDeque::new()));
static LAST_STATUS: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));

fn set_status(msg: String) {
    if let Ok(mut g) = LAST_STATUS.lock() {
        *g = Some(msg);
    }
}

pub fn take_status() -> Option<String> {
    LAST_STATUS.lock().ok().and_then(|mut g| g.take())
}

pub fn is_ready() -> bool {
    READY.load(Ordering::Acquire)
}

pub fn handler_count() -> usize {
    HANDLER_COUNT.load(Ordering::Relaxed)
}

pub fn god_mode_on() -> bool {
    GOD_MODE.load(Ordering::Acquire)
}

pub fn set_god_mode(on: bool) -> String {
    GOD_MODE.store(on, Ordering::Release);
    if !on {
        GOD_NEEDS_RESTORE.store(true, Ordering::Release);
        "Modo Deus DESATIVADO.".to_owned()
    } else if is_ready() {
        "Modo Deus ATIVADO (Nativo RAGE — Invencível).".to_owned()
    } else {
        "Modo Deus marcado (aguardando script thread).".to_owned()
    }
}

pub fn never_wanted_on() -> bool {
    NEVER_WANTED.load(Ordering::Acquire)
}

pub fn set_never_wanted(on: bool) -> String {
    NEVER_WANTED.store(on, Ordering::Release);
    if !on {
        NEVER_WANTED_NEEDS_RESTORE.store(true, Ordering::Release);
        "Nunca Procurado DESATIVADO (máx. 5★ restaurado).".to_owned()
    } else {
        "Nunca Procurado ATIVADO (0★ permanente).".to_owned()
    }
}

pub fn infinite_ammo_on() -> bool {
    INFINITE_AMMO.load(Ordering::Acquire)
}

pub fn set_infinite_ammo(on: bool) -> String {
    INFINITE_AMMO.store(on, Ordering::Release);
    if on {
        "Munição Infinita ATIVADA.".to_owned()
    } else {
        INFINITE_AMMO_NEEDS_RESTORE.store(true, Ordering::Release);
        "Munição Infinita DESATIVADA.".to_owned()
    }
}

fn enqueue(action: Action) {
    if let Ok(mut q) = QUEUE.lock() {
        if q.len() < 32 {
            q.push_back(action);
        }
    }
}

pub fn request_heal() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando — entre no mundo primeiro.".to_owned();
    }
    enqueue(Action::Heal);
    "Restaurando Vida + Stamina ao máximo...".to_owned()
}

pub fn request_teleport(x: f32, y: f32, z: f32) -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando — entre no mundo primeiro.".to_owned();
    }
    enqueue(Action::Teleport(x, y, z));
    format!("Teleportando para ({x:.1}, {y:.1}, {z:.1})...")
}

pub fn request_teleport_vertical(dz: f32) -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando — entre no mundo primeiro.".to_owned();
    }
    enqueue(Action::TeleportVertical(dz));
    format!("Ajustando altura ({dz:+.0}m)...")
}

pub fn request_teleport_waypoint() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando — entre no mundo primeiro.".to_owned();
    }
    enqueue(Action::TeleportWaypoint);
    "Buscando ponto marcado no mapa e teleportando...".to_owned()
}

pub fn request_clear_wanted() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::ClearWanted);
    "Limpando nível de procurado (0★)...".to_owned()
}

pub fn request_set_wanted(level: i32) -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::SetWanted(level.clamp(0, 5)));
    format!("Definindo nível de procurado para {level}★...")
}

pub fn request_fix_vehicle() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::FixVehicle);
    "Reparando veículo atual...".to_owned()
}

pub fn veh_god_mode_on() -> bool {
    VEH_GOD_MODE.load(Ordering::Acquire)
}

pub fn set_veh_god_mode(on: bool) -> String {
    VEH_GOD_MODE.store(on, Ordering::Release);
    if on {
        enqueue(Action::FixVehicle);
        "Veículo Indestrutível ATIVADO (Pneus + Lataria + Motor).".to_owned()
    } else {
        "Veículo Indestrutível DESATIVADO.".to_owned()
    }
}

pub fn clock_label() -> &'static str {
    CLOCK_PRESETS[CLOCK_IDX.load(Ordering::Relaxed) % CLOCK_PRESETS.len()].0
}

pub fn cycle_clock() -> String {
    let next = (CLOCK_IDX.load(Ordering::Relaxed) + 1) % CLOCK_PRESETS.len();
    CLOCK_IDX.store(next, Ordering::Relaxed);
    let (label, h, m) = CLOCK_PRESETS[next];
    enqueue(Action::SetClock(h, m));
    format!("Hora do Dia alterada para {label}.")
}

pub fn clock_paused_on() -> bool {
    CLOCK_PAUSED.load(Ordering::Acquire)
}

pub fn toggle_clock_pause() -> String {
    let next = !CLOCK_PAUSED.load(Ordering::Acquire);
    CLOCK_PAUSED.store(next, Ordering::Release);
    enqueue(Action::PauseClock(next));
    if next {
        "Relógio do Mundo CONGELADO.".to_owned()
    } else {
        "Relógio do Mundo DESCONGELADO.".to_owned()
    }
}

pub fn weather_label() -> &'static str {
    WEATHER_PRESETS[WEATHER_IDX.load(Ordering::Relaxed) % WEATHER_PRESETS.len()].0
}

pub fn cycle_weather() -> String {
    let next = (WEATHER_IDX.load(Ordering::Relaxed) + 1) % WEATHER_PRESETS.len();
    WEATHER_IDX.store(next, Ordering::Relaxed);
    let (label, hash) = WEATHER_PRESETS[next];
    enqueue(Action::SetWeather(hash, label));
    format!("Aplicando Clima: {label}...")
}

pub fn timescale_label() -> &'static str {
    TIMESCALE_PRESETS[TIMESCALE_IDX.load(Ordering::Relaxed) % TIMESCALE_PRESETS.len()].0
}

pub fn cycle_timescale() -> String {
    let next = (TIMESCALE_IDX.load(Ordering::Relaxed) + 1) % TIMESCALE_PRESETS.len();
    TIMESCALE_IDX.store(next, Ordering::Relaxed);
    let (label, scale) = TIMESCALE_PRESETS[next];
    enqueue(Action::SetTimeScale(scale, label));
    format!("Velocidade do Jogo: {label}")
}

pub fn gravity_label() -> &'static str {
    GRAVITY_PRESETS[GRAVITY_IDX.load(Ordering::Relaxed) % GRAVITY_PRESETS.len()].0
}

pub fn cycle_gravity() -> String {
    let next = (GRAVITY_IDX.load(Ordering::Relaxed) + 1) % GRAVITY_PRESETS.len();
    GRAVITY_IDX.store(next, Ordering::Relaxed);
    let (label, lvl) = GRAVITY_PRESETS[next];
    enqueue(Action::SetGravity(lvl, label));
    format!("Gravidade do Mundo: {label}")
}

pub fn request_spawn_vehicle(idx: usize) -> String {
    let Some(&(name, model)) = VEHICLE_PRESETS.get(idx) else {
        return "Veículo inválido.".to_owned();
    };
    request_spawn_vehicle_model(model, name)
}

pub fn request_spawn_vehicle_model(model: u64, name: &'static str) -> String {
    if !is_ready() || IMAGE_BASE.load(Ordering::Acquire) == 0 {
        return "Native Invoker ainda inicializando — entre no mundo primeiro.".to_owned();
    }
    if let Ok(mut slot) = PENDING_SPAWN.lock() {
        *slot = Some(SpawnJob {
            model,
            name,
            requested: false,
            ticks: 0,
            target: NativeVec3::default(),
            heading_rad: 0.0,
        });
    }
    format!("Carregando modelo: {name}...")
}

pub fn request_give_weapon_collection(hash: u32, name: &'static str) -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::GiveWeaponCollection(hash, name));
    format!("Aplicando pacote de armas: {name}...")
}

pub fn request_equip_weapon(hash: u32, name: &'static str) -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::EquipWeapon(hash, name));
    format!("Equipando arma: {name}...")
}

pub fn request_refill_ammo() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::RefillAmmo);
    "Recarregando munição da arma atual...".to_owned()
}

pub fn request_spawn_clone_ped() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::SpawnClonePed);
    "Spawnando clone/companheiro na sua frente...".to_owned()
}

pub fn request_clear_spawned_peds() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::ClearSpawnedPeds);
    "Removendo peds spawnados...".to_owned()
}

pub fn spawned_ped_count() -> usize {
    SPAWNED_PEDS.lock().map(|v| v.len()).unwrap_or(0)
}

pub fn request_teleport_to_partner() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::TeleportToPartner);
    "Teleportando até o parceiro (Jason / Lucia)...".to_owned()
}

#[inline]
unsafe fn invoke(hash: u64, ctx: &mut CallContext) -> bool {
    let Some(map) = HANDLERS.get() else {
        return false;
    };
    let Some(&handler) = map.get(&hash) else {
        return false;
    };
    // SAFETY: invoked exclusively inside the hooked `scrThread::UpdateAll` script thread.
    unsafe { handler(ctx as *mut CallContext) };
    true
}

unsafe fn get_player_ped() -> ScrGuid {
    let mut ctx = CallContext::new();
    ctx.init_ptrs();
    ctx.push_i32(0);
    if unsafe { invoke(N_GET_PLAYER_PED, &mut ctx) } {
        ctx.ret_guid()
    } else {
        ScrGuid::ZERO
    }
}

unsafe fn does_entity_exist(ent: ScrGuid) -> bool {
    if !ent.is_valid() {
        return false;
    }
    let mut ctx = CallContext::new();
    ctx.init_ptrs();
    ctx.push_guid(ent);
    (unsafe { invoke(N_DOES_ENTITY_EXIST, &mut ctx) }) && ctx.ret_bool()
}

unsafe fn get_player_target(ped: ScrGuid) -> ScrGuid {
    let mut ctx = CallContext::new();
    ctx.init_ptrs();
    ctx.push_guid(ped);
    ctx.push_bool(false);
    if unsafe { invoke(N_GET_VEHICLE_PED_IS_IN, &mut ctx) } {
        let veh = ctx.ret_guid();
        if unsafe { does_entity_exist(veh) } {
            return veh;
        }
    }
    ped
}

unsafe fn set_entity_coords(target: ScrGuid, x: f32, y: f32, z: f32) {
    let mut ctx = CallContext::new();
    ctx.init_ptrs();
    ctx.push_guid(target);
    ctx.push_vec3(NativeVec3 { x, y, z, _pad: 0.0 });
    ctx.push_bool(false);
    ctx.push_bool(false);
    ctx.push_bool(false);
    ctx.push_bool(false);
    ctx.push_f32(-1.0);
    unsafe {
        let _ = invoke(N_SET_ENTITY_COORDS, &mut ctx);
    }
}

unsafe fn get_entity_coords(target: ScrGuid) -> Option<NativeVec3> {
    let mut ctx = CallContext::new();
    ctx.init_ptrs();
    ctx.push_guid(target);
    if unsafe { invoke(N_GET_ENTITY_COORDS, &mut ctx) } {
        let v = ctx.ret_vec3();
        if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() {
            return Some(v);
        }
    }
    None
}

unsafe fn run_action(action: Action, ped: ScrGuid) {
    match action {
        Action::Heal => {
            let mut max_ctx = CallContext::new();
            max_ctx.init_ptrs();
            max_ctx.push_guid(ped);
            max_ctx.push_bool(false);
            let max_hp = if unsafe { invoke(N_GET_ENTITY_MAX_HEALTH, &mut max_ctx) } {
                let m = max_ctx.ret_i32();
                if m > 0 { m } else { 130 }
            } else {
                130
            };

            let mut hp_ctx = CallContext::new();
            hp_ctx.init_ptrs();
            hp_ctx.push_guid(ped);
            hp_ctx.push_i32(max_hp);
            hp_ctx.push_guid(ScrGuid::ZERO);
            hp_ctx.push_bool(false);
            hp_ctx.push_i32(0);
            unsafe {
                let _ = invoke(N_SET_ENTITY_HEALTH, &mut hp_ctx);
            }

            let mut st_ctx = CallContext::new();
            st_ctx.init_ptrs();
            st_ctx.push_guid(ped);
            st_ctx.push_f32(1.0);
            unsafe {
                let _ = invoke(N_RESTORE_PED_STAMINA, &mut st_ctx);
            }
            set_status(format!("Vida restaurada para {max_hp} + Stamina 100%!"));
        }
        Action::Teleport(x, y, z) => {
            let target = unsafe { get_player_target(ped) };
            unsafe { set_entity_coords(target, x, y, z) };
            set_status(format!("Teleportado para ({x:.1}, {y:.1}, {z:.1})!"));
        }
        Action::TeleportVertical(dz) => {
            let target = unsafe { get_player_target(ped) };
            if let Some(pos) = unsafe { get_entity_coords(target) } {
                let nz = pos.z + dz;
                unsafe { set_entity_coords(target, pos.x, pos.y, nz) };
                set_status(format!("Altura ajustada ({dz:+.0}m -> Z={nz:.1})!"));
            }
        }
        Action::TeleportWaypoint => {
            let mut active_ctx = CallContext::new();
            active_ctx.init_ptrs();
            let active = unsafe { invoke(N_IS_WAYPOINT_ACTIVE, &mut active_ctx) } && active_ctx.ret_bool();
            if !active {
                set_status("Nenhum ponto marcado no mapa! Abra o Mapa e marque um destino primeiro.".to_owned());
                return;
            }
            let mut wp_ctx = CallContext::new();
            wp_ctx.init_ptrs();
            if !unsafe { invoke(N_GET_WAYPOINT_COORDS, &mut wp_ctx) } {
                set_status("Não foi possível ler as coordenadas do ponto marcado.".to_owned());
                return;
            }
            let wp = wp_ctx.ret_vec3();
            if !wp.x.is_finite() || !wp.y.is_finite() || (wp.x == 0.0 && wp.y == 0.0) {
                set_status("Coordenadas do waypoint inválidas — marque outro ponto no mapa.".to_owned());
                return;
            }
            let safe_z = if wp.z.is_finite() && wp.z > 1.0 && wp.z < 500.0 {
                wp.z + 2.0
            } else {
                35.0
            };
            let target = unsafe { get_player_target(ped) };
            unsafe { set_entity_coords(target, wp.x, wp.y, safe_z) };
            set_status(format!("Teleportado para o Ponto Marcado ({:.0}, {:.0}, {:.0})!", wp.x, wp.y, safe_z));
        }
        Action::ClearWanted => {
            let mut ctx = CallContext::new();
            ctx.init_ptrs();
            ctx.push_guid(ped);
            ctx.push_i32(0);
            unsafe {
                let _ = invoke(N_SET_PLAYER_WANTED_LEVEL, &mut ctx);
            }
            set_status("Nível de procurado limpo (0★)!".to_owned());
        }
        Action::SetWanted(lvl) => {
            if lvl > 0 && NEVER_WANTED.load(Ordering::Relaxed) {
                NEVER_WANTED.store(false, Ordering::Release);
                let mut mctx = CallContext::new();
                mctx.init_ptrs();
                mctx.push_i32(5);
                unsafe {
                    let _ = invoke(N_SET_MAX_WANTED_LEVEL, &mut mctx);
                }
            }
            let mut ctx = CallContext::new();
            ctx.init_ptrs();
            ctx.push_guid(ped);
            ctx.push_i32(lvl);
            unsafe {
                let _ = invoke(N_SET_PLAYER_WANTED_LEVEL, &mut ctx);
            }
            set_status(format!("Nível de procurado definido para {lvl}★!"));
        }
        Action::FixVehicle => {
            let mut vctx = CallContext::new();
            vctx.init_ptrs();
            vctx.push_guid(ped);
            vctx.push_bool(false);
            if unsafe { invoke(N_GET_VEHICLE_PED_IS_IN, &mut vctx) } {
                let veh = vctx.ret_guid();
                if unsafe { does_entity_exist(veh) } {
                    let mut fctx = CallContext::new();
                    fctx.init_ptrs();
                    fctx.push_guid(veh);
                    unsafe {
                        let _ = invoke(N_SET_VEHICLE_FIXED, &mut fctx);
                    }
                    set_status("Veículo reparado 100%!".to_owned());
                    return;
                }
            }
            set_status("Entre em um veículo primeiro para reparar.".to_owned());
        }
        Action::SetClock(h, m) => {
            let mut ctx = CallContext::new();
            ctx.init_ptrs();
            ctx.push_i32(h);
            ctx.push_i32(m);
            ctx.push_i32(0);
            ctx.push_bool(false);
            unsafe {
                let _ = invoke(N_SET_CLOCK, &mut ctx);
            }
            set_status(format!("Relógio definido para {h:02}:{m:02}!"));
        }
        Action::PauseClock(pause) => {
            let mut ctx = CallContext::new();
            ctx.init_ptrs();
            ctx.push_bool(pause);
            unsafe {
                let _ = invoke(N_PAUSE_CLOCK, &mut ctx);
            }
            set_status(if pause {
                "Relógio congelado!".to_owned()
            } else {
                "Relógio descongelado!".to_owned()
            });
        }
        Action::SetWeather(hash_opt, label) => {
            if let Some(h) = hash_opt {
                let mut ctx = CallContext::new();
                ctx.init_ptrs();
                ctx.push_u64(h as u64);
                ctx.push_bool(true);
                ctx.push_bool(true);
                ctx.push_bool(false);
                ctx.push_f32(0.0);
                ctx.push_bool(false);
                ctx.push_bool(true);
                unsafe {
                    let _ = invoke(N_SET_WEATHER_TYPE, &mut ctx);
                }
                set_status(format!("Clima alterado: {label}!"));
            } else {
                let mut c1 = CallContext::new();
                c1.init_ptrs();
                let mut c2 = CallContext::new();
                c2.init_ptrs();
                unsafe {
                    let _ = invoke(N_CLEAR_OVERRIDE_WEATHER, &mut c1);
                    let _ = invoke(N_CLEAR_WEATHER_PERSIST, &mut c2);
                }
                set_status("Clima restaurado para Automático!".to_owned());
            }
        }
        Action::SetTimeScale(scale, label) => {
            let mut ctx = CallContext::new();
            ctx.init_ptrs();
            ctx.push_f32(scale);
            unsafe {
                let _ = invoke(N_SET_TIME_SCALE, &mut ctx);
            }
            set_status(format!("Velocidade do Jogo: {label}!"));
        }
        Action::SetGravity(lvl, label) => {
            let mut ctx = CallContext::new();
            ctx.init_ptrs();
            ctx.push_i32(lvl);
            unsafe {
                let _ = invoke(N_SET_GRAVITY_LEVEL, &mut ctx);
            }
            set_status(format!("Gravidade alterada: {label}!"));
        }
        Action::GiveWeaponCollection(hash, name) => {
            let mut ctx = CallContext::new();
            ctx.init_ptrs();
            ctx.push_guid(ped);
            ctx.push_u64(hash as u64);
            ctx.push_u64(0x0665_32DDu64);
            unsafe {
                let _ = invoke(N_GIVE_WEAPON_COLLECTION, &mut ctx);
            }
            set_status(format!("Pacote de armas aplicado: {name}!"));
        }
        Action::EquipWeapon(hash, name) => {
            let already_owned = unsafe { owns_weapon(ped, hash) };
            let submitted = unsafe { submit_weapon_acquisition(ped, hash, 250) };
            if already_owned {
                unsafe { select_weapon(ped, hash) };
                let mut rctx = CallContext::new();
                rctx.init_ptrs();
                rctx.push_guid(ped);
                unsafe {
                    let _ = invoke(N_REFILL_AMMO_CURRENT_WEAPON, &mut rctx);
                }
                set_status(format!("Arma equipada + munição cheia: {name}!"));
            } else if submitted {
                if let Ok(mut guard) = PENDING_WEAPON.lock() {
                    *guard = Some(WeaponJob { hash, name, ticks: 0 });
                }
                set_status(format!("Entregando arma no inventário: {name}..."));
            } else {
                // Fallback: try equipping anyway in case it's already accessible
                unsafe { select_weapon(ped, hash) };
                set_status(format!("Não foi possível entregar {name} neste momento."));
            }
        }
        Action::RefillAmmo => {
            let mut rctx = CallContext::new();
            rctx.init_ptrs();
            rctx.push_guid(ped);
            let ok = (unsafe { invoke(N_REFILL_AMMO_CURRENT_WEAPON, &mut rctx) }) && rctx.ret_bool();
            set_status(if ok {
                "Munição da arma atual recarregada!".to_owned()
            } else {
                "Equipe uma arma de fogo primeiro para recarregar.".to_owned()
            });
        }
        Action::SpawnClonePed => {
            let mut mctx = CallContext::new();
            mctx.init_ptrs();
            mctx.push_guid(ped);
            let model = if unsafe { invoke(N_ENTITY_MODEL, &mut mctx) } {
                mctx.return_slots[0]
            } else {
                0
            };
            if model == 0 {
                set_status("Não foi possível ler o modelo do personagem atual.".to_owned());
                return;
            }
            let pos = unsafe { get_entity_coords(ped) }.unwrap_or_default();
            let mut hctx = CallContext::new();
            hctx.init_ptrs();
            hctx.push_guid(ped);
            let heading_deg = if unsafe { invoke(N_GET_ENTITY_HEADING, &mut hctx) } {
                f32::from_bits(hctx.return_slots[0] as u32)
            } else {
                0.0
            };
            let rad = heading_deg.to_radians();
            let target = NativeVec3 {
                x: pos.x - rad.sin() * 2.5,
                y: pos.y + rad.cos() * 2.5,
                z: pos.z,
                _pad: 0.0,
            };
            let mut cctx = CallContext::new();
            cctx.init_ptrs();
            cctx.push_u64(model);
            cctx.push_vec3(target);
            cctx.push_f32(heading_deg);
            if unsafe { invoke(N_CREATE_PED, &mut cctx) } {
                let spawned = cctx.ret_guid();
                if unsafe { does_entity_exist(spawned) } {
                    if let Ok(mut list) = SPAWNED_PEDS.lock() {
                        list.push(spawned);
                        set_status(format!("Clone/Companheiro spawnado na sua frente! (Total: {})", list.len()));
                    }
                    return;
                }
            }
            set_status("Não foi possível spawnar o clone neste local.".to_owned());
        }
        Action::ClearSpawnedPeds => {
            let mut removed = 0usize;
            if let Ok(mut list) = SPAWNED_PEDS.lock() {
                for p in list.drain(..) {
                    if unsafe { does_entity_exist(p) } {
                        let mut dctx = CallContext::new();
                        dctx.init_ptrs();
                        dctx.push_guid(p);
                        unsafe {
                            let _ = invoke(N_DELETE_ENTITY, &mut dctx);
                        }
                        removed += 1;
                    }
                }
            }
            set_status(format!("{removed} ped(s) spawnado(s) removido(s)."));
        }
        Action::TeleportToPartner => {
            let mut pctx = CallContext::new();
            pctx.init_ptrs();
            if unsafe { invoke(N_GET_SECONDARY_PLAYER_PED, &mut pctx) } {
                let partner = pctx.ret_guid();
                if unsafe { does_entity_exist(partner) } {
                    if let Some(pos) = unsafe { get_entity_coords(partner) } {
                        let target = unsafe { get_player_target(ped) };
                        unsafe { set_entity_coords(target, pos.x + 1.5, pos.y, pos.z + 0.5) };
                        set_status(format!("Teleportado até o parceiro ({:.0}, {:.0}, {:.0})!", pos.x, pos.y, pos.z));
                        return;
                    }
                }
            }
            set_status("Parceiro (Jason/Lucia) não está carregado no mundo agora.".to_owned());
        }
    }
}

unsafe fn owns_weapon(ped: ScrGuid, weapon: u32) -> bool {
    let mut ctx = CallContext::new();
    ctx.init_ptrs();
    ctx.push_guid(ped);
    ctx.push_u64(weapon as u64);
    ctx.push_i32(0);
    ctx.push_bool(false);
    (unsafe { invoke(N_HAS_PED_GOT_WEAPON, &mut ctx) }) && ctx.ret_bool()
}

unsafe fn select_weapon(ped: ScrGuid, weapon: u32) {
    let mut ctx = CallContext::new();
    ctx.init_ptrs();
    ctx.push_guid(ped);
    ctx.push_u64(weapon as u64);
    ctx.push_bool(true);
    ctx.push_i32(0);
    ctx.push_bool(false);
    ctx.push_bool(false);
    ctx.push_i32(4);
    unsafe {
        let _ = invoke(N_SET_CURRENT_PED_WEAPON, &mut ctx);
    }
}

unsafe fn submit_weapon_acquisition(ped: ScrGuid, weapon: u32, ammo_quantity: u32) -> bool {
    let base = IMAGE_BASE.load(Ordering::Acquire);
    if base == 0 || ped.low == 0 {
        return false;
    }
    let invalid = unsafe { *((base + WEAPON_INVALID_TX_RVA) as *const u32) };
    let resolve_ped: unsafe extern "C" fn(*const ScrGuid) -> *mut std::ffi::c_void =
        unsafe { std::mem::transmute(base + WEAPON_RESOLVE_PED_RVA) };
    let get_inventory: unsafe extern "C" fn(u32) -> *mut std::ffi::c_void =
        unsafe { std::mem::transmute(base + WEAPON_GET_INVENTORY_RVA) };
    let submit: unsafe extern "C" fn(
        *mut std::ffi::c_void,
        *mut u32,
        *mut WeaponInventoryRequest,
        *mut std::ffi::c_void,
    ) = unsafe { std::mem::transmute(base + WEAPON_SUBMIT_RVA) };

    let entity = unsafe { resolve_ped(&ped as *const ScrGuid) } as usize;
    if entity == 0 {
        return false;
    }
    let entity_id = unsafe { *((entity + 0x9C) as *const u32) };
    let inventory = unsafe { get_inventory(entity_id) } as usize;
    if inventory == 0 {
        return false;
    }

    let mut request = WeaponInventoryRequest {
        reserved: [0u8; 0x28],
        inventory_slot_override: 0x0000_0001_0000_0001u64,
        context: [0u8; 0x34],
        weapon,
        source_context: 0,
        source_inventory: 0,
        reason: 0xE519_1663u32,
        ammo_quantity,
        slot_key: 0xA121_2100u32,
        reserved_after_slot: 0,
        flags: [0u8; 8],
    };
    let mut callback = [0u64; 16];
    let mut transaction = invalid;
    unsafe {
        submit(
            (inventory + 0x190) as *mut std::ffi::c_void,
            &mut transaction as *mut u32,
            &mut request as *mut WeaponInventoryRequest,
            callback.as_mut_ptr() as *mut std::ffi::c_void,
        );
    }
    transaction != invalid
}

unsafe extern "C" fn on_script_tick(_regs: *mut Regs) {
    if !READY.load(Ordering::Acquire) {
        return;
    }

    let has_actions = QUEUE.lock().map(|q| !q.is_empty()).unwrap_or(false);
    let has_spawn = PENDING_SPAWN.lock().map(|s| s.is_some()).unwrap_or(false);
    let has_weapon = PENDING_WEAPON.lock().map(|w| w.is_some()).unwrap_or(false);
    let tick = TICK_COUNTER.fetch_add(1, Ordering::Relaxed);
    let do_periodic = (tick % 12) == 0;
    let needs_restore = GOD_NEEDS_RESTORE.load(Ordering::Acquire)
        || NEVER_WANTED_NEEDS_RESTORE.load(Ordering::Acquire)
        || INFINITE_AMMO_NEEDS_RESTORE.load(Ordering::Acquire);
    let any_toggle = GOD_MODE.load(Ordering::Relaxed)
        || NEVER_WANTED.load(Ordering::Relaxed)
        || INFINITE_AMMO.load(Ordering::Relaxed)
        || VEH_GOD_MODE.load(Ordering::Relaxed);

    if !has_actions && !has_spawn && !has_weapon && !needs_restore && !(do_periodic && any_toggle) {
        return;
    }

    // SAFETY: executing inside the title's own `scrThread::UpdateAll` script thread.
    unsafe {
        let ped = get_player_ped();
        if !does_entity_exist(ped) {
            return;
        }

        // Drain queued one-shot actions
        while let Some(action) = QUEUE.lock().ok().and_then(|mut q| q.pop_front()) {
            run_action(action, ped);
        }

        // Advance pending weapon acquisition job (wait for inventory tx -> auto-equip + refill)
        if let Ok(mut guard) = PENDING_WEAPON.lock() {
            if let Some(job) = guard.as_mut() {
                job.ticks += 1;
                if owns_weapon(ped, job.hash) {
                    select_weapon(ped, job.hash);
                    let mut rctx = CallContext::new();
                    rctx.init_ptrs();
                    rctx.push_guid(ped);
                    let _ = invoke(N_REFILL_AMMO_CURRENT_WEAPON, &mut rctx);
                    let name = job.name;
                    *guard = None;
                    set_status(format!("Arma entregue e equipada: {name}!"));
                } else if job.ticks > 180 {
                    let name = job.name;
                    *guard = None;
                    set_status(format!("Arma solicitada ({name}) — verifique a roda de armas."));
                }
            }
        }

        // Advance pending vehicle spawn job (request model -> wait loaded -> submit)
        if let Ok(mut guard) = PENDING_SPAWN.lock() {
            if let Some(job) = guard.as_mut() {
                if !job.requested {
                    let target_ent = get_player_target(ped);
                    let pos = get_entity_coords(target_ent).unwrap_or_default();
                    let mut hctx = CallContext::new();
                    hctx.init_ptrs();
                    hctx.push_guid(target_ent);
                    let heading_deg = if invoke(N_GET_ENTITY_HEADING, &mut hctx) {
                        f32::from_bits(hctx.return_slots[0] as u32)
                    } else {
                        0.0
                    };
                    let rad = heading_deg.to_radians();
                    job.heading_rad = rad;
                    job.target = NativeVec3 {
                        x: pos.x - rad.sin() * 5.5,
                        y: pos.y + rad.cos() * 5.5,
                        z: pos.z + 0.5,
                        _pad: 0.0,
                    };
                    let mut rctx = CallContext::new();
                    rctx.init_ptrs();
                    rctx.push_u64(job.model);
                    let _ = invoke(N_MODEL_REQUEST, &mut rctx);
                    job.requested = true;
                } else {
                    job.ticks += 1;
                    let mut cctx = CallContext::new();
                    cctx.init_ptrs();
                    cctx.push_vec3(job.target);
                    let _ = invoke(N_COLLISION_REQUEST, &mut cctx);

                    let mut lctx = CallContext::new();
                    lctx.init_ptrs();
                    lctx.push_u64(job.model);
                    let loaded = invoke(N_MODEL_LOADED, &mut lctx) && lctx.ret_bool();
                    if loaded {
                        let base = IMAGE_BASE.load(Ordering::Acquire);
                        let mut req = VehicleSpawnRequest {
                            model: job.model,
                            random_type: 0,
                            reserved0: 0,
                            variation: std::ptr::null_mut(),
                            variation_hash: 0,
                            region: -1,
                            position: job.target,
                            heading: job.heading_rad,
                            ground_offset: 0.0,
                            flags: [0u8; 0x18],
                            tuning: 0.0,
                            placement_radius: 3.0,
                            reserved1: 0,
                            mod_capacity: 9,
                            mod_count: 0,
                            mods: std::ptr::null_mut(),
                            inline_mods: [0u32; 9],
                            reserved2: [0u32; 3],
                            rotation: NativeVec3::default(),
                            script_hash: 0,
                            source_index: -1,
                            extra_tuning: 0.0,
                            reserved3: 0,
                        };
                        req.mods = req.inline_mods.as_mut_ptr();
                        req.flags[0x3A - 0x38] = 1;
                        req.flags[0x45 - 0x38] = 1;
                        let callbacks = [0usize; 12];
                        let mut status: i32 = 0;
                        let submit_fn: unsafe extern "C" fn(
                            *mut VehicleSpawnRequest,
                            *const std::ffi::c_void,
                            *mut i32,
                        ) -> u32 = std::mem::transmute(base + VEHICLE_SPAWN_SUBMIT_RVA);
                        let id = submit_fn(
                            &mut req as *mut VehicleSpawnRequest,
                            callbacks.as_ptr() as *const std::ffi::c_void,
                            &mut status as *mut i32,
                        );
                        if status == 1 && id == u32::MAX && job.ticks < 300 {
                            // Pool busy; retry next ticks
                        } else {
                            let mut rel = CallContext::new();
                            rel.init_ptrs();
                            rel.push_u64(job.model);
                            let _ = invoke(N_MODEL_RELEASE, &mut rel);
                            let name = job.name;
                            *guard = None;
                            if id != u32::MAX {
                                set_status(format!("Veículo spawnado na sua frente: {name}!"));
                            } else {
                                set_status(format!("Spawn rejeitado (status={status}) — tente em área aberta."));
                            }
                        }
                    } else if job.ticks > 300 {
                        let mut rel = CallContext::new();
                        rel.init_ptrs();
                        rel.push_u64(job.model);
                        let _ = invoke(N_MODEL_RELEASE, &mut rel);
                        let name = job.name;
                        *guard = None;
                        set_status(format!("Timeout ao carregar modelo {name}."));
                    }
                }
            }
        }

        // Restore toggles that were just disabled
        if GOD_NEEDS_RESTORE.swap(false, Ordering::AcqRel) {
            let mut c1 = CallContext::new();
            c1.init_ptrs();
            c1.push_guid(ped);
            c1.push_bool(false);
            let _ = invoke(N_SET_ENTITY_INVINCIBLE, &mut c1);

            let mut c2 = CallContext::new();
            c2.init_ptrs();
            c2.push_guid(ped);
            c2.push_bool(true);
            let _ = invoke(N_SET_ENTITY_CAN_BE_DAMAGED, &mut c2);

            let mut c3 = CallContext::new();
            c3.init_ptrs();
            c3.push_guid(ped);
            c3.push_i32(0);
            c3.push_bool(false);
            let _ = invoke(N_SET_ENTITY_PROOFS, &mut c3);
        }

        if NEVER_WANTED_NEEDS_RESTORE.swap(false, Ordering::AcqRel) {
            let mut c = CallContext::new();
            c.init_ptrs();
            c.push_i32(5);
            let _ = invoke(N_SET_MAX_WANTED_LEVEL, &mut c);
        }

        if INFINITE_AMMO_NEEDS_RESTORE.swap(false, Ordering::AcqRel) {
            let mut c = CallContext::new();
            c.init_ptrs();
            c.push_guid(ped);
            c.push_bool(false);
            let _ = invoke(N_SET_INFINITE_AMMO, &mut c);
        }

        if do_periodic {
            if GOD_MODE.load(Ordering::Relaxed) {
                let mut c1 = CallContext::new();
                c1.init_ptrs();
                c1.push_guid(ped);
                c1.push_bool(true);
                let _ = invoke(N_SET_ENTITY_INVINCIBLE, &mut c1);

                let mut c2 = CallContext::new();
                c2.init_ptrs();
                c2.push_guid(ped);
                c2.push_bool(false);
                let _ = invoke(N_SET_ENTITY_CAN_BE_DAMAGED, &mut c2);

                let mut c3 = CallContext::new();
                c3.init_ptrs();
                c3.push_guid(ped);
                c3.push_i32(0xFF);
                c3.push_bool(false);
                let _ = invoke(N_SET_ENTITY_PROOFS, &mut c3);
            }

            if NEVER_WANTED.load(Ordering::Relaxed) {
                let mut m = CallContext::new();
                m.init_ptrs();
                m.push_i32(0);
                let _ = invoke(N_SET_MAX_WANTED_LEVEL, &mut m);

                let mut g = CallContext::new();
                g.init_ptrs();
                g.push_guid(ped);
                if invoke(N_GET_PLAYER_WANTED_LEVEL, &mut g) && g.ret_i32() > 0 {
                    let mut s = CallContext::new();
                    s.init_ptrs();
                    s.push_guid(ped);
                    s.push_i32(0);
                    let _ = invoke(N_SET_PLAYER_WANTED_LEVEL, &mut s);
                }
            }

            if INFINITE_AMMO.load(Ordering::Relaxed) {
                let mut inf = CallContext::new();
                inf.init_ptrs();
                inf.push_guid(ped);
                inf.push_bool(true);
                let _ = invoke(N_SET_INFINITE_AMMO, &mut inf);

                let mut a = CallContext::new();
                a.init_ptrs();
                a.push_guid(ped);
                let _ = invoke(N_REFILL_AMMO_CURRENT_WEAPON, &mut a);
            }

            if VEH_GOD_MODE.load(Ordering::Relaxed) {
                let mut vctx = CallContext::new();
                vctx.init_ptrs();
                vctx.push_guid(ped);
                vctx.push_bool(false);
                if invoke(N_GET_VEHICLE_PED_IS_IN, &mut vctx) {
                    let veh = vctx.ret_guid();
                    if does_entity_exist(veh) {
                        let mut c1 = CallContext::new();
                        c1.init_ptrs();
                        c1.push_guid(veh);
                        c1.push_bool(true);
                        let _ = invoke(N_SET_ENTITY_INVINCIBLE, &mut c1);

                        let mut c2 = CallContext::new();
                        c2.init_ptrs();
                        c2.push_guid(veh);
                        c2.push_bool(true);
                        let _ = invoke(N_SET_VEHICLE_STRONG, &mut c2);

                        let mut c3 = CallContext::new();
                        c3.init_ptrs();
                        c3.push_guid(veh);
                        c3.push_bool(false);
                        let _ = invoke(N_SET_VEHICLE_TYRES_CAN_BURST, &mut c3);
                    }
                }
            }
        }
    }
}

fn extract_stub_hash(
    func: &[u8],
    text_base: usize,
    text_slice: &[u8],
) -> Option<u64> {
    let scan_len = func.len().min(64);
    let text_end = text_base + text_slice.len();
    for i in 0..scan_len.saturating_sub(10) {
        if func[i] == 0x83 && func[i + 1] == 0x79 && func[i + 2] == 0x10 && func[i + 3] == 0x00 {
            let func_addr = func.as_ptr() as usize;
            let branch_end = scan_len.min(i + 16);
            let mut target_addr = 0usize;
            let mut j = i + 4;
            while j + 2 <= branch_end {
                if func[j] == 0x78 {
                    let disp = func[j + 1] as i8 as isize;
                    target_addr = (func_addr + j + 2).wrapping_add_signed(disp);
                    break;
                }
                if j + 6 <= scan_len && func[j] == 0x0F && func[j + 1] == 0x88 {
                    let disp = i32::from_le_bytes([
                        func[j + 2],
                        func[j + 3],
                        func[j + 4],
                        func[j + 5],
                    ]) as isize;
                    target_addr = (func_addr + j + 6).wrapping_add_signed(disp);
                    break;
                }
                j += 1;
            }
            if target_addr < text_base || target_addr + 16 > text_end {
                return None;
            }
            let off = target_addr - text_base;
            let branch = &text_slice[off..(off + 16).min(text_slice.len())];
            for k in 0..branch.len().saturating_sub(10) {
                if branch[k] == 0x48 && (0xB8..=0xBF).contains(&branch[k + 1]) {
                    let hash = u64::from_le_bytes([
                        branch[k + 2],
                        branch[k + 3],
                        branch[k + 4],
                        branch[k + 5],
                        branch[k + 6],
                        branch[k + 7],
                        branch[k + 8],
                        branch[k + 9],
                    ]);
                    if hash != 0 {
                        return Some(hash);
                    }
                }
            }
            return None;
        }
    }
    None
}

fn find_pattern(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    let first = needle[0];
    let mut i = 0usize;
    let limit = haystack.len() - needle.len();
    while i <= limit {
        if haystack[i] == first && &haystack[i..i + needle.len()] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Resolves all Scarlett 1.0.2.1 native handlers and hooks `scrThread::UpdateAll`.
///
/// # Safety
/// `image_base` must be the mapped title PE image base.
pub unsafe fn install(image_base: usize) {
    if image_base == 0 || READY.load(Ordering::Acquire) {
        return;
    }

    // SAFETY: `image_base` is the live mapped PE image of `game_scarlett_master.exe`.
    unsafe {
        let dos_magic = (image_base as *const u16).read_unaligned();
        if dos_magic != 0x5A4D {
            return;
        }
        let e_lfanew = ((image_base + 0x3C) as *const i32).read_unaligned() as usize;
        let nt = image_base + e_lfanew;
        if (nt as *const u32).read_unaligned() != 0x0000_4550 {
            return;
        }
        let num_sections = ((nt + 6) as *const u16).read_unaligned() as usize;
        let opt_hdr_size = ((nt + 20) as *const u16).read_unaligned() as usize;
        let opt_hdr = nt + 24;
        // DataDirectory[3] = IMAGE_DIRECTORY_ENTRY_EXCEPTION (offset 112 + 3*8 = 136 in PE32+)
        let exc_rva = ((opt_hdr + 136) as *const u32).read_unaligned() as usize;
        let exc_size = ((opt_hdr + 140) as *const u32).read_unaligned() as usize;

        let sections_ptr = opt_hdr + opt_hdr_size;
        let mut text_base = 0usize;
        let mut text_size = 0usize;
        for i in 0..num_sections {
            let sh = sections_ptr + i * 40;
            let name = std::slice::from_raw_parts(sh as *const u8, 8);
            if name.starts_with(b".text\0") {
                let vsize = ((sh + 8) as *const u32).read_unaligned() as usize;
                let vaddr = ((sh + 12) as *const u32).read_unaligned() as usize;
                let rsize = ((sh + 16) as *const u32).read_unaligned() as usize;
                text_base = image_base + vaddr;
                text_size = if vsize > 0 { vsize } else { rsize };
                break;
            }
        }
        if text_base == 0 || text_size == 0 || exc_rva == 0 || exc_size < 12 {
            tracing::warn!("xuma_natives: missing .text or exception directory");
            return;
        }

        let text_slice = std::slice::from_raw_parts(text_base as *const u8, text_size);
        let Some(update_off) = find_pattern(text_slice, &UPDATE_ALL_PATTERN) else {
            tracing::warn!("xuma_natives: scrThread::UpdateAll pattern not found");
            return;
        };
        let update_addr = text_base + update_off;

        let count = exc_size / 12;
        let pdata = image_base + exc_rva;
        let mut map = HashMap::with_capacity(7000);
        for i in 0..count {
            let entry = pdata + i * 12;
            let begin = (entry as *const u32).read_unaligned() as usize;
            let end = ((entry + 4) as *const u32).read_unaligned() as usize;
            if end <= begin {
                continue;
            }
            let addr = image_base + begin;
            let len = end - begin;
            if addr < text_base || addr + len > text_base + text_size {
                continue;
            }
            let func_slice = std::slice::from_raw_parts(addr as *const u8, len);
            if let Some(hash) = extract_stub_hash(func_slice, text_base, text_slice) {
                let handler: HandlerFn = std::mem::transmute(addr);
                map.entry(hash).or_insert(handler);
            }
        }

        let n = map.len();
        if n < 1000 {
            tracing::warn!("xuma_natives: resolved only {n} handlers, aborting hook");
            return;
        }
        let _ = HANDLERS.set(map);
        IMAGE_BASE.store(image_base, Ordering::Release);
        HANDLER_COUNT.store(n, Ordering::Relaxed);

        match callhook::hook_entry(update_addr, &UPDATE_ALL_PROLOGUE, on_script_tick) {
            Ok(()) => {
                READY.store(true, Ordering::Release);
                tracing::info!(
                    "xuma_natives: ready ({n} Scarlett 1.0.2.1 natives, UpdateAll @ title+{:#x})",
                    update_addr - image_base
                );
            }
            Err(e) => {
                tracing::warn!("xuma_natives: hook_entry failed on UpdateAll: {e}");
            }
        }
    }
}
