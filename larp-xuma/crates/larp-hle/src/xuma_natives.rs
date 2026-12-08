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
const N_CHANGE_PLAYER_PED: u64 = 0x0AB7_68C9_0340_657C;
const N_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
const N_CREATE_PED: u64 = 0xC3A8_018F_37C8_3A00;
const N_DELETE_ENTITY: u64 = 0x18DF_83E9_A16B_15F6;
const N_SET_ENTITY_VELOCITY: u64 = 0x9169_2E90_E366_4484;
const N_SET_ENTITY_ALPHA: u64 = 0xE261_8458_F208_96D4;
const N_SET_ALL_RANDOM_PEDS_FLEE: u64 = 0xD0E2_14F5_2A3E_6759;
const N_SET_PED_DRUNKNESS: u64 = 0xA4FB_052C_BF93_30AA;
const N_GET_PED_VITAL_MAX: u64 = 0x9B2B_5774_6024_69A3;
const N_SET_PED_VITAL: u64 = 0xC335_7AF4_A6E5_DEC9;
const N_CLEAR_PED_BLOOD_DAMAGE: u64 = 0x5A5B_A7E8_701D_D98A;
const N_CLEAR_PED_WETNESS: u64 = 0x255B_C181_638D_F889;
const N_SET_PED_MOVE_RATE_OVERRIDE: u64 = 0x5AF5_C62E_F7A4_07F0;
const N_SET_PED_CAN_RAGDOLL: u64 = 0xA95A_B1D5_4ED7_C88F;
const N_SET_PED_MAX_TIME_UNDERWATER: u64 = 0xD726_1ADD_945B_D73A;
const N_RANK_SET: u64 = 0xC944_1974_E6FA_0BD7;
const N_STAT_SET: u64 = 0x6A19_A111_5B22_0A20;
// Outfit collection natives (Modmee Character Editor / Z-ROX, Scarlett 1.0.2.1)
const N_REQUEST_OUTFIT_COLLECTION: u64 = 0xF3C8_7E2F_9F2F_F6B1;
const N_COPY_PED_OUTFIT_TO_COLLECTION: u64 = 0xB50C_7619_AE6B_8700;
const N_INSERT_OUTFIT_COLLECTION_ITEM: u64 = 0x7022_29C7_0178_11F7;
const N_RELEASE_OUTFIT_COLLECTION: u64 = 0x8D7F_C247_5110_7432;
const N_GET_APPEARANCE_OF_OUTFIT_COLLECTION: u64 = 0xAFA0_9F8B_EEEE_7FB7;
const N_HAS_OUTFIT_REQUEST_LOADED: u64 = 0xFCB8_DFE9_6657_55DB;
const N_APPLY_INVENTORY_ITEM_TO_PED: u64 = 0x33E8_0177_B03D_A5B6;
const OUTFIT_LOOKUP_RVA: usize = 0x0277_2490;
const OUTFIT_LOCK_ENTER_RVA: usize = 0x0000_4B40;
const OUTFIT_LOCK_LEAVE_RVA: usize = 0x04D9_DAB0;
const OUTFIT_LOCK_RVA: usize = 0x0789_5AB8;
const OUTFIT_REQUEST_RVA: usize = 0x0279_93D0;
const ITEMDEF_FIND_RVA: usize = 0x00B1_ED80;
const ITEMDEF_REG_READ_RVA: usize = 0x0333_9ED9;
const ITEMDEF_REGISTRY_RVA: usize = 0x0ABB_75A0;
const VEHICLE_SPAWN_SUBMIT_RVA: usize = 0x04AB_E250;
const WEAPON_INVALID_TX_RVA: usize = 0x0AB3_CD80;
const WEAPON_RESOLVE_PED_RVA: usize = 0x0526_E340;
const WEAPON_GET_INVENTORY_RVA: usize = 0x004D_D470;
const WEAPON_SUBMIT_RVA: usize = 0x02EE_4C60;
const CASH_VTABLE_RVA: usize = 0x0670_ED20;
const CASH_INVENTORY_RVA: usize = 0x02ED_E700;
const CASH_GRANT_RVA: usize = 0x01BD_FAB0;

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

#[repr(C)]
struct CashReward {
    hash: u32,
    amount: f32,
    flags: u32,
}

#[repr(C)]
struct RewardRequest {
    vtable: usize,
    context: u64,
    kind: u32,
    flags: u32,
    reason: u32,
    reserved: u32,
    capacity: u32,
    count: u32,
    rewards: *const CashReward,
    extra_capacity: u32,
    extra_count: u32,
    extra: *const std::ffi::c_void,
}

#[repr(C)]
struct StatId {
    kind: u32,
    item: u32,
    scope: u32,
    index: i32,
}

const _: () = assert!(std::mem::size_of::<CashReward>() == 12);
const _: () = assert!(std::mem::size_of::<RewardRequest>() == 0x40);
const _: () = assert!(std::mem::offset_of!(RewardRequest, rewards) == 0x28);

const RUN_SPEED_PRESETS: [(&str, f32); 3] = [
    ("Normal (1.0x)", 1.0),
    ("Rápido (1.5x)", 1.5),
    ("Flash (2.0x)", 2.0),
];

const ALPHA_PRESETS: [(&str, i32); 3] = [
    ("Visível (100%)", 255),
    ("Fantasma (50%)", 128),
    ("Invisível (0%)", 0),
];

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum OutfitPhase {
    None,
    Strip,
    Off,
    Restore,
}

struct OutfitState {
    phase: OutfitPhase,
    ped: ScrGuid,
    saved: Vec<(u32, u32)>,
    coll: u32,
    req_id: (u64, u64),
    started: Option<std::time::Instant>,
}

static OUTFIT_STATE: LazyLock<Mutex<OutfitState>> = LazyLock::new(|| {
    Mutex::new(OutfitState {
        phase: OutfitPhase::None,
        ped: ScrGuid::ZERO,
        saved: Vec::new(),
        coll: u32::MAX,
        req_id: (0, 0),
        started: None,
    })
});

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
static NO_RAGDOLL: AtomicBool = AtomicBool::new(false);
static NO_RAGDOLL_NEEDS_RESTORE: AtomicBool = AtomicBool::new(false);
static INF_BREATH: AtomicBool = AtomicBool::new(false);
static INF_BREATH_NEEDS_RESTORE: AtomicBool = AtomicBool::new(false);
static DRUNK_MODE: AtomicBool = AtomicBool::new(false);
static DRUNK_NEEDS_RESTORE: AtomicBool = AtomicBool::new(false);
static PEDS_FLEE: AtomicBool = AtomicBool::new(false);
static RUN_SPEED_IDX: AtomicUsize = AtomicUsize::new(0);
static RUN_SPEED_NEEDS_RESTORE: AtomicBool = AtomicBool::new(false);
static ALPHA_IDX: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Debug)]
enum Action {
    Heal,
    RefillArmour,
    AddCash(f32),
    MaxAttributes,
    SuperJump,
    SetAlpha(i32, &'static str),
    CleanPed,
    StripOutfit,
    RestoreOutfit,
    SwapPartner,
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

pub fn request_strip_outfit() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::StripOutfit);
    "Removendo roupas do personagem...".to_owned()
}

pub fn request_restore_outfit() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::RestoreOutfit);
    "Restaurando outfit salvo (Jason & Lucia)...".to_owned()
}

pub fn request_refill_ammo() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::RefillAmmo);
    "Recarregando munição da arma atual...".to_owned()
}

pub fn request_refill_armour() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::RefillArmour);
    "Recarregando armadura (6 partes do corpo)...".to_owned()
}

pub fn request_add_cash(amount: f32) -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::AddCash(amount));
    format!("Enviando transação de +${:.0}...", amount)
}

pub fn request_max_attributes() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::MaxAttributes);
    "Maximizando atributos (Vida, Stamina, Combate, Foco = 100)...".to_owned()
}

pub fn request_super_jump() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::SuperJump);
    "Impulso vertical aplicado!".to_owned()
}

pub fn request_clean_ped() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::CleanPed);
    "Limpando sangue e umidade do personagem...".to_owned()
}

pub fn request_swap_partner() -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    enqueue(Action::SwapPartner);
    "Alternando personagem (Jason <-> Lucia)...".to_owned()
}

pub fn no_ragdoll_on() -> bool {
    NO_RAGDOLL.load(Ordering::Acquire)
}

pub fn set_no_ragdoll(on: bool) -> String {
    NO_RAGDOLL.store(on, Ordering::Release);
    if !on {
        NO_RAGDOLL_NEEDS_RESTORE.store(true, Ordering::Release);
        "Sem Ragdoll DESATIVADO.".to_owned()
    } else {
        "Sem Ragdoll ATIVADO (nunca cai/tropeça).".to_owned()
    }
}

pub fn inf_breath_on() -> bool {
    INF_BREATH.load(Ordering::Acquire)
}

pub fn set_inf_breath(on: bool) -> String {
    INF_BREATH.store(on, Ordering::Release);
    if !on {
        INF_BREATH_NEEDS_RESTORE.store(true, Ordering::Release);
        "Respiração Infinita DESATIVADA.".to_owned()
    } else {
        "Respiração Infinita ATIVADA (fôlego ilimitado na água).".to_owned()
    }
}

pub fn drunk_mode_on() -> bool {
    DRUNK_MODE.load(Ordering::Acquire)
}

pub fn set_drunk_mode(on: bool) -> String {
    DRUNK_MODE.store(on, Ordering::Release);
    if !on {
        DRUNK_NEEDS_RESTORE.store(true, Ordering::Release);
        "Modo Bêbado DESATIVADO.".to_owned()
    } else {
        "Modo Bêbado ATIVADO!".to_owned()
    }
}

pub fn peds_flee_on() -> bool {
    PEDS_FLEE.load(Ordering::Acquire)
}

pub fn set_peds_flee(on: bool) -> String {
    PEDS_FLEE.store(on, Ordering::Release);
    if on {
        "Pânico Geral ATIVADO (todos os NPCs fogem de você!).".to_owned()
    } else {
        "Pânico Geral DESATIVADO.".to_owned()
    }
}

pub fn run_speed_label() -> &'static str {
    RUN_SPEED_PRESETS[RUN_SPEED_IDX.load(Ordering::Relaxed) % RUN_SPEED_PRESETS.len()].0
}

pub fn cycle_run_speed() -> String {
    let next = (RUN_SPEED_IDX.load(Ordering::Relaxed) + 1) % RUN_SPEED_PRESETS.len();
    RUN_SPEED_IDX.store(next, Ordering::Relaxed);
    if next == 0 {
        RUN_SPEED_NEEDS_RESTORE.store(true, Ordering::Release);
    }
    let (label, _) = RUN_SPEED_PRESETS[next];
    format!("Velocidade de Corrida: {label}")
}

pub fn alpha_label() -> &'static str {
    ALPHA_PRESETS[ALPHA_IDX.load(Ordering::Relaxed) % ALPHA_PRESETS.len()].0
}

pub fn cycle_alpha() -> String {
    let next = (ALPHA_IDX.load(Ordering::Relaxed) + 1) % ALPHA_PRESETS.len();
    ALPHA_IDX.store(next, Ordering::Relaxed);
    let (label, alpha) = ALPHA_PRESETS[next];
    enqueue(Action::SetAlpha(alpha, label));
    format!("Visibilidade do Personagem: {label}")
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
        Action::RefillArmour => {
            let mut applied = 0usize;
            for part in 0..6i32 {
                let mut mctx = CallContext::new();
                mctx.init_ptrs();
                mctx.push_guid(ped);
                mctx.push_i32(part);
                if unsafe { invoke(N_GET_PED_VITAL_MAX, &mut mctx) } {
                    let max_val = f32::from_bits(mctx.return_slots[0] as u32);
                    if max_val.is_finite() && max_val > 0.0 {
                        let mut sctx = CallContext::new();
                        sctx.init_ptrs();
                        sctx.push_guid(ped);
                        sctx.push_f32(max_val);
                        sctx.push_i32(part);
                        unsafe {
                            let _ = invoke(N_SET_PED_VITAL, &mut sctx);
                        }
                        applied += 1;
                    }
                }
            }
            set_status(if applied > 0 {
                format!("Armadura/Vitais recarregados em {applied} parte(s)!")
            } else {
                "Sem capacidade de armadura equipada no momento.".to_owned()
            });
        }
        Action::AddCash(amount) => {
            let base = IMAGE_BASE.load(Ordering::Acquire);
            if base == 0 {
                set_status("Base da engine indisponível.".to_owned());
                return;
            }
            let get_inv: unsafe extern "C" fn() -> *mut std::ffi::c_void =
                unsafe { std::mem::transmute(base + CASH_INVENTORY_RVA) };
            let grant_fn: unsafe extern "C" fn(*mut std::ffi::c_void, *mut u32, *const RewardRequest, u8) =
                unsafe { std::mem::transmute(base + CASH_GRANT_RVA) };
            let owner = unsafe { get_inv() };
            if owner.is_null() {
                set_status("Inventário de dinheiro indisponível agora.".to_owned());
                return;
            }
            let invalid = unsafe { *((base + WEAPON_INVALID_TX_RVA) as *const u32) };
            let mut rem = amount;
            let mut ok_count = 0u32;
            while rem > 0.5 && ok_count < 10 {
                let batch = rem.min(100_000.0);
                let reward = CashReward {
                    hash: 0x64C3_5A35,
                    amount: batch,
                    flags: 0,
                };
                let req = RewardRequest {
                    vtable: base + CASH_VTABLE_RVA,
                    context: 0,
                    kind: 0xBC94_03C8,
                    flags: 0,
                    reason: 0xE945_8527,
                    reserved: 0,
                    capacity: 1,
                    count: 1,
                    rewards: &reward as *const CashReward,
                    extra_capacity: 0,
                    extra_count: 0,
                    extra: std::ptr::null(),
                };
                let mut tx = invalid;
                unsafe {
                    grant_fn(owner, &mut tx as *mut u32, &req as *const RewardRequest, 2);
                }
                if tx == invalid {
                    break;
                }
                rem -= batch;
                ok_count += 1;
            }
            if ok_count > 0 {
                set_status(format!("+${:.0} enviados via transação de inventário!", amount - rem));
            } else {
                set_status("Transação de dinheiro recusada neste momento.".to_owned());
            }
        }
        Action::MaxAttributes => {
            const CHARACTERS: [u32; 2] = [0x2FE5_AF54, 0x257E_5BAC];
            const SCOPES: [u32; 2] = [0xB363_4B85, 0x2535_0E5C];
            const ITEMS: [u32; 4] = [0x9DCA_FF51, 0xBCE5_4899, 0x5370_CE85, 0x3FCF_821A];
            const KINDS: [u32; 2] = [0xE118_B47E, 0x87F4_1B44];
            for ch in 0..2 {
                for attr in 0..4i32 {
                    for off in [0i32, 30i32] {
                        let mut rctx = CallContext::new();
                        rctx.init_ptrs();
                        rctx.push_u64(CHARACTERS[ch] as u64);
                        rctx.push_i32(attr + off);
                        rctx.push_i32(100);
                        unsafe {
                            let _ = invoke(N_RANK_SET, &mut rctx);
                        }
                    }
                    for &kind in &KINDS {
                        let mut sid = StatId {
                            kind,
                            item: ITEMS[attr as usize],
                            scope: SCOPES[ch],
                            index: -1,
                        };
                        let mut sctx = CallContext::new();
                        sctx.init_ptrs();
                        sctx.push_u64((&mut sid as *mut StatId) as usize as u64);
                        sctx.push_i32(100);
                        unsafe {
                            let _ = invoke(N_STAT_SET, &mut sctx);
                        }
                    }
                }
            }
            set_status("Atributos 100% aplicados para Jason & Lucia (Vida/Stamina/Combate/Foco)!".to_owned());
        }
        Action::SuperJump => {
            let mut vctx = CallContext::new();
            vctx.init_ptrs();
            vctx.push_guid(ped);
            vctx.push_vec3(NativeVec3 {
                x: 0.0,
                y: 0.0,
                z: 18.0,
                _pad: 0.0,
            });
            unsafe {
                let _ = invoke(N_SET_ENTITY_VELOCITY, &mut vctx);
            }
            set_status("Super Pulo (+18 m/s) executado!".to_owned());
        }
        Action::SetAlpha(alpha, label) => {
            let mut actx = CallContext::new();
            actx.init_ptrs();
            actx.push_guid(ped);
            actx.push_i32(alpha);
            actx.push_bool(false);
            unsafe {
                let _ = invoke(N_SET_ENTITY_ALPHA, &mut actx);
            }
            set_status(format!("Visibilidade alterada: {label}!"));
        }
        Action::StripOutfit => {
            unsafe { outfit_start_strip(ped) };
        }
        Action::RestoreOutfit => {
            unsafe { outfit_start_restore(ped) };
        }
        Action::CleanPed => {
            let mut bctx = CallContext::new();
            bctx.init_ptrs();
            bctx.push_guid(ped);
            let mut wctx = CallContext::new();
            wctx.init_ptrs();
            wctx.push_guid(ped);
            unsafe {
                let _ = invoke(N_CLEAR_PED_BLOOD_DAMAGE, &mut bctx);
                let _ = invoke(N_CLEAR_PED_WETNESS, &mut wctx);
            }
            set_status("Sangue e umidade do personagem limpos!".to_owned());
        }
        Action::SwapPartner => {
            let mut pctx = CallContext::new();
            pctx.init_ptrs();
            if unsafe { invoke(N_GET_SECONDARY_PLAYER_PED, &mut pctx) } {
                let partner = pctx.ret_guid();
                if unsafe { does_entity_exist(partner) } {
                    let mut cctx = CallContext::new();
                    cctx.init_ptrs();
                    cctx.push_i32(0);
                    cctx.push_guid(partner);
                    cctx.push_bool(true);
                    cctx.push_bool(false);
                    cctx.push_bool(false);
                    if unsafe { invoke(N_CHANGE_PLAYER_PED, &mut cctx) } && cctx.ret_bool() {
                        set_status("Personagem alternado (Jason <-> Lucia)!".to_owned());
                        return;
                    }
                }
            }
            set_status("Parceiro não está carregado perto para alternar agora.".to_owned());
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
    let has_outfit = OUTFIT_STATE
        .lock()
        .map(|o| o.phase == OutfitPhase::Strip || o.phase == OutfitPhase::Restore)
        .unwrap_or(false);
    let tick = TICK_COUNTER.fetch_add(1, Ordering::Relaxed);
    let do_periodic = (tick % 12) == 0;
    let has_body = BODY_ACTIVE.load(Ordering::Acquire);
    let do_body = (tick % 4) == 0;
    let needs_restore = GOD_NEEDS_RESTORE.load(Ordering::Acquire)
        || NEVER_WANTED_NEEDS_RESTORE.load(Ordering::Acquire)
        || INFINITE_AMMO_NEEDS_RESTORE.load(Ordering::Acquire)
        || NO_RAGDOLL_NEEDS_RESTORE.load(Ordering::Acquire)
        || INF_BREATH_NEEDS_RESTORE.load(Ordering::Acquire)
        || DRUNK_NEEDS_RESTORE.load(Ordering::Acquire)
        || RUN_SPEED_NEEDS_RESTORE.load(Ordering::Acquire);
    let peds_flee = PEDS_FLEE.load(Ordering::Relaxed);
    let run_speed_idx = RUN_SPEED_IDX.load(Ordering::Relaxed);
    let any_toggle = GOD_MODE.load(Ordering::Relaxed)
        || NEVER_WANTED.load(Ordering::Relaxed)
        || INFINITE_AMMO.load(Ordering::Relaxed)
        || VEH_GOD_MODE.load(Ordering::Relaxed)
        || NO_RAGDOLL.load(Ordering::Relaxed)
        || INF_BREATH.load(Ordering::Relaxed)
        || DRUNK_MODE.load(Ordering::Relaxed);

    if !has_actions && !has_spawn && !has_weapon && !has_outfit && !(has_body && do_body) && !needs_restore && !peds_flee && run_speed_idx == 0 && !(do_periodic && any_toggle) {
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

        // Advance pending outfit strip / restore request
        tick_outfit();

        // Body-shape sliders (CORPO tab)
        if has_body && do_body {
            tick_body(ped);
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

        if NO_RAGDOLL_NEEDS_RESTORE.swap(false, Ordering::AcqRel) {
            let mut c = CallContext::new();
            c.init_ptrs();
            c.push_guid(ped);
            c.push_bool(true);
            let _ = invoke(N_SET_PED_CAN_RAGDOLL, &mut c);
        }

        if INF_BREATH_NEEDS_RESTORE.swap(false, Ordering::AcqRel) {
            let mut c = CallContext::new();
            c.init_ptrs();
            c.push_guid(ped);
            c.push_f32(-1.0);
            let _ = invoke(N_SET_PED_MAX_TIME_UNDERWATER, &mut c);
        }

        if DRUNK_NEEDS_RESTORE.swap(false, Ordering::AcqRel) {
            let mut c = CallContext::new();
            c.init_ptrs();
            c.push_guid(ped);
            c.push_bool(false);
            c.push_f32(1.0);
            let _ = invoke(N_SET_PED_DRUNKNESS, &mut c);
        }

        if RUN_SPEED_NEEDS_RESTORE.swap(false, Ordering::AcqRel) {
            let mut c = CallContext::new();
            c.init_ptrs();
            c.push_guid(ped);
            c.push_f32(1.0);
            let _ = invoke(N_SET_PED_MOVE_RATE_OVERRIDE, &mut c);
        }

        // Per-frame effects
        if peds_flee {
            let mut fctx = CallContext::new();
            fctx.init_ptrs();
            fctx.push_guid(ped);
            let _ = invoke(N_SET_ALL_RANDOM_PEDS_FLEE, &mut fctx);
        }

        if run_speed_idx > 0 {
            let (_, rate) = RUN_SPEED_PRESETS[run_speed_idx % RUN_SPEED_PRESETS.len()];
            let mut rctx = CallContext::new();
            rctx.init_ptrs();
            rctx.push_guid(ped);
            rctx.push_f32(rate);
            let _ = invoke(N_SET_PED_MOVE_RATE_OVERRIDE, &mut rctx);
        }

        if do_periodic {
            if NO_RAGDOLL.load(Ordering::Relaxed) {
                let mut c = CallContext::new();
                c.init_ptrs();
                c.push_guid(ped);
                c.push_bool(false);
                let _ = invoke(N_SET_PED_CAN_RAGDOLL, &mut c);
            }

            if INF_BREATH.load(Ordering::Relaxed) {
                let mut c = CallContext::new();
                c.init_ptrs();
                c.push_guid(ped);
                c.push_f32(100_000.0);
                let _ = invoke(N_SET_PED_MAX_TIME_UNDERWATER, &mut c);
            }

            if DRUNK_MODE.load(Ordering::Relaxed) {
                let mut c = CallContext::new();
                c.init_ptrs();
                c.push_guid(ped);
                c.push_bool(true);
                c.push_f32(1.0);
                let _ = invoke(N_SET_PED_DRUNKNESS, &mut c);
            }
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

// ------------------------------------------------------------------------------------------------
// Outfit Strip / Restore (ported from Modmee Character Editor / Z-ROX, GPL-3.0-or-later)
// Credit: KLVS, Z-ROX, and Modmee.
// ------------------------------------------------------------------------------------------------

unsafe fn site_matches(base: usize, rva: usize, expected: &[u8]) -> bool {
    if base == 0 {
        return false;
    }
    let slice = unsafe { std::slice::from_raw_parts((base + rva) as *const u8, expected.len()) };
    slice == expected
}

unsafe fn outfit_sites_ok(base: usize) -> bool {
    const LOOKUP_BYTES: [u8; 16] = [
        0x0F, 0xB7, 0xC1, 0x3B, 0x05, 0x3B, 0x10, 0x13, 0x05, 0x73, 0x21, 0xC1, 0xE0, 0x07, 0x48,
        0x8D,
    ];
    const LOCK_ENTER_BYTES: [u8; 16] = [
        0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x69, 0x1C,
        0x48,
    ];
    const LOCK_LEAVE_BYTES: [u8; 16] = [
        0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A, 0x49, 0xB8, 0x00, 0x00, 0x00, 0x00, 0xFF,
        0xFF,
    ];
    const REQ_BYTES: [u8; 16] = [
        0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x98, 0x00, 0x00, 0x00, 0x89, 0xCE, 0x48,
        0x8D,
    ];
    unsafe {
        site_matches(base, OUTFIT_LOOKUP_RVA, &LOOKUP_BYTES)
            && site_matches(base, OUTFIT_LOCK_ENTER_RVA, &LOCK_ENTER_BYTES)
            && site_matches(base, OUTFIT_LOCK_LEAVE_RVA, &LOCK_LEAVE_BYTES)
            && site_matches(base, OUTFIT_REQUEST_RVA, &REQ_BYTES)
    }
}

unsafe fn itemdef_sites_ok(base: usize) -> bool {
    const FIND_BYTES: [u8; 16] = [
        0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x89, 0xD6, 0x48, 0x89, 0xCF, 0xE8, 0x80, 0xFB, 0xE1,
        0xFF,
    ];
    const REG_BYTES: [u8; 7] = [0x48, 0x8B, 0x05, 0xC0, 0xD6, 0x87, 0x07];
    unsafe {
        site_matches(base, ITEMDEF_FIND_RVA, &FIND_BYTES)
            && site_matches(base, ITEMDEF_REG_READ_RVA, &REG_BYTES)
    }
}

#[inline]
fn coll_valid(c: u32) -> bool {
    (c & 0xFFFF) != 0xFFFF
}

unsafe fn coll_new() -> u32 {
    let mut ctx = CallContext::new();
    ctx.init_ptrs();
    if unsafe { invoke(N_REQUEST_OUTFIT_COLLECTION, &mut ctx) } {
        ctx.return_slots[0] as u32
    } else {
        u32::MAX
    }
}

unsafe fn coll_release(c: u32) {
    if !coll_valid(c) {
        return;
    }
    let mut ctx = CallContext::new();
    ctx.init_ptrs();
    ctx.push_u64(c as u64);
    unsafe {
        let _ = invoke(N_RELEASE_OUTFIT_COLLECTION, &mut ctx);
    }
}

unsafe fn coll_capture(c: u32, ped: ScrGuid) -> bool {
    let mut ctx = CallContext::new();
    ctx.init_ptrs();
    ctx.push_guid(ped);
    ctx.push_u64(c as u64);
    unsafe { invoke(N_COPY_PED_OUTFIT_TO_COLLECTION, &mut ctx) && ctx.ret_bool() }
}

unsafe fn coll_insert(c: u32, h: u32, v: u32) -> bool {
    let mut ctx = CallContext::new();
    ctx.init_ptrs();
    ctx.push_u64(c as u64);
    ctx.push_u64(((v as u64) << 32) | (h as u64));
    unsafe { invoke(N_INSERT_OUTFIT_COLLECTION_ITEM, &mut ctx) && ctx.ret_bool() }
}

unsafe fn coll_items(base: usize, c: u32) -> Vec<(u32, u32)> {
    const OUTFIT_ITEM_COUNT: usize = 76;
    const OUTFIT_ITEMS: usize = 80;
    const OUTFIT_MAX_ITEMS: usize = 255;

    let mut out = Vec::new();
    if !coll_valid(c) {
        return out;
    }
    let enter: unsafe extern "C" fn(usize) = unsafe { std::mem::transmute(base + OUTFIT_LOCK_ENTER_RVA) };
    let leave: unsafe extern "C" fn(usize) = unsafe { std::mem::transmute(base + OUTFIT_LOCK_LEAVE_RVA) };
    let lookup: unsafe extern "C" fn(u32) -> usize = unsafe { std::mem::transmute(base + OUTFIT_LOOKUP_RVA) };
    let lock = base + OUTFIT_LOCK_RVA;
    unsafe {
        enter(lock);
        let entry = lookup(c);
        if entry > 0x10000 {
            let n = ((entry + OUTFIT_ITEM_COUNT) as *const u32).read_unaligned() as usize;
            let p = ((entry + OUTFIT_ITEMS) as *const usize).read_unaligned();
            if p > 0x10000 && n > 0 {
                let count = n.min(OUTFIT_MAX_ITEMS);
                out.reserve(count);
                for i in 0..count {
                    let ptr = (p + i * 8) as *const u32;
                    let h = ptr.read_unaligned();
                    let v = ptr.add(1).read_unaligned();
                    out.push((h, v));
                }
            }
        }
        leave(lock);
    }
    out
}

unsafe fn coll_internal_request(base: usize, c: u32) -> bool {
    const OWNER_SCRIPT: i32 = 6;
    let done = [0u64; 4];
    let failed = [0u64; 4];
    let f: unsafe extern "C" fn(u32, i32, *const u64, *const u64) -> bool =
        unsafe { std::mem::transmute(base + OUTFIT_REQUEST_RVA) };
    unsafe { f(c, OWNER_SCRIPT, done.as_ptr(), failed.as_ptr()) }
}

unsafe fn coll_request_id(c: u32) -> (u64, u64) {
    let mut ctx = CallContext::new();
    ctx.init_ptrs();
    ctx.push_u64(c as u64);
    if unsafe { invoke(N_GET_APPEARANCE_OF_OUTFIT_COLLECTION, &mut ctx) } {
        (ctx.return_slots[0], ctx.return_slots[1] & 0xFFFF_FFFF)
    } else {
        (0, 0)
    }
}

unsafe fn outfit_request_loaded(id: (u64, u64)) -> bool {
    let mut ctx = CallContext::new();
    ctx.init_ptrs();
    ctx.push_u64(id.0);
    ctx.push_u64(id.1);
    unsafe { invoke(N_HAS_OUTFIT_REQUEST_LOADED, &mut ctx) && ctx.ret_bool() }
}

unsafe fn outfit_apply_request(ped: ScrGuid, id: (u64, u64)) -> bool {
    let mut ctx = CallContext::new();
    ctx.init_ptrs();
    ctx.push_guid(ped);
    ctx.push_u64(id.0);
    ctx.push_u64(id.1);
    ctx.push_bool(false);
    unsafe { invoke(N_APPLY_INVENTORY_ITEM_TO_PED, &mut ctx) && ctx.ret_bool() }
}

unsafe fn capture_ped_outfit(base: usize, ped: ScrGuid) -> Vec<(u32, u32)> {
    let c = unsafe { coll_new() };
    if !coll_valid(c) {
        return Vec::new();
    }
    let items = if unsafe { coll_capture(c, ped) } {
        unsafe { coll_items(base, c) }
    } else {
        Vec::new()
    };
    unsafe { coll_release(c) };
    items
}

#[inline]
fn table_has(table: &[u32], h: u32) -> bool {
    table.binary_search(&h).is_ok()
}

unsafe fn itemdef_type(base: usize, itemdef_ok: bool, h: u32) -> u32 {
    if !itemdef_ok {
        return 0;
    }
    let reg = unsafe { *((base + ITEMDEF_REGISTRY_RVA) as *const usize) };
    if reg < 0x10000 {
        return 0;
    }
    let find: unsafe extern "C" fn(usize, u32) -> usize =
        unsafe { std::mem::transmute(base + ITEMDEF_FIND_RVA) };
    let rec = unsafe { find(reg, h) };
    if rec < 0x10000 {
        return 0;
    }
    let ty = rd::<u32>(rec + 0x10).unwrap_or(0);
    if ty == 0 { 1 } else { ty }
}

static STRIP_PUBIC: AtomicBool = AtomicBool::new(false);

pub fn strip_pubic_on() -> bool {
    STRIP_PUBIC.load(Ordering::Relaxed)
}

pub fn toggle_strip_pubic() -> String {
    let next = !STRIP_PUBIC.load(Ordering::Relaxed);
    STRIP_PUBIC.store(next, Ordering::Relaxed);
    if next {
        "Pelos pubianos serão REMOVIDOS ao tirar roupas.".to_owned()
    } else {
        "Pelos pubianos serão MANTIDOS ao tirar roupas.".to_owned()
    }
}

unsafe fn is_defined_clothing(base: usize, itemdef_ok: bool, h: u32) -> bool {
    const NK_TYPE_WEAPON: u32 = 0xE68A_4A98;
    const NK_KIND_HAIR: u32 = 0xB9B4_0A57;
    const NK_JASON_LAYER: u32 = 0x7D49_E472;

    if h == NK_JASON_LAYER {
        return false;
    }
    if table_has(crate::xuma_outfit_tables::PUBIC, h) {
        return STRIP_PUBIC.load(Ordering::Relaxed);
    }
    let ty = unsafe { itemdef_type(base, itemdef_ok, h) };
    ty != 0 && ty != NK_TYPE_WEAPON && ty != NK_KIND_HAIR
}

unsafe fn outfit_start_strip(ped: ScrGuid) {
    let base = IMAGE_BASE.load(Ordering::Acquire);
    if !unsafe { outfit_sites_ok(base) } {
        set_status("Build do jogo incompatível com remoção de roupas.".to_owned());
        return;
    }
    let Ok(mut st) = OUTFIT_STATE.lock() else {
        return;
    };
    if st.phase != OutfitPhase::None {
        match st.phase {
            OutfitPhase::Restore => set_status("Ainda restaurando outfit — aguarde um instante.".to_owned()),
            OutfitPhase::Strip => set_status("Removendo roupas — aguarde um instante.".to_owned()),
            OutfitPhase::Off => set_status("Roupas já estão removidas (use Restaurar Outfit).".to_owned()),
            OutfitPhase::None => {}
        }
        return;
    }

    let worn = unsafe { capture_ped_outfit(base, ped) };
    if worn.is_empty() {
        set_status("Não foi possível ler o outfit atual do personagem.".to_owned());
        return;
    }
    let itemdef_ok = unsafe { itemdef_sites_ok(base) };
    let strip_pubic = STRIP_PUBIC.load(Ordering::Relaxed);
    let mut bare = Vec::with_capacity(worn.len());
    let mut has_child = false;
    for &(h, v) in &worn {
        if table_has(crate::xuma_outfit_tables::CHILD_ITEMS, h) {
            has_child = true;
            break;
        }
        if strip_pubic && table_has(crate::xuma_outfit_tables::PUBIC, h) {
            continue;
        }
        let known_clothing = table_has(crate::xuma_outfit_tables::CLOTHING, h)
            || table_has(crate::xuma_outfit_tables::WARDROBE, h)
            || h == 0x016A_3A89
            || h == 0xD4E2_C10D
            || h == 0x0800_6A1C;
        let is_body = table_has(crate::xuma_outfit_tables::HEADS, h)
            || table_has(crate::xuma_outfit_tables::BODY_UPPER, h)
            || table_has(crate::xuma_outfit_tables::BODY_LOWER, h)
            || table_has(crate::xuma_outfit_tables::APPEAR, h);
        let strip_item = known_clothing || (!is_body && unsafe { is_defined_clothing(base, itemdef_ok, h) });
        if !strip_item {
            bare.push((h, v));
        }
    }
    if has_child || bare.is_empty() || bare.len() == worn.len() {
        set_status(format!(
            "Nenhuma peça de roupa pôde ser removida ({} itens).",
            worn.len()
        ));
        return;
    }

    let coll = unsafe { coll_new() };
    if !coll_valid(coll) {
        set_status("Sem slot livre de outfit — tente novamente.".to_owned());
        return;
    }
    let mut refused = 0usize;
    for &(h, v) in &bare {
        if !unsafe { coll_insert(coll, h, v) } {
            refused += 1;
        }
    }
    if refused > 0 {
        unsafe { coll_release(coll) };
        set_status(format!("Jogo recusou {refused} item(ns) do corpo — cancelado."));
        return;
    }

    let _ = unsafe { coll_internal_request(base, coll) };
    let req_id = unsafe { coll_request_id(coll) };
    let removed = worn.len() - bare.len();
    st.ped = ped;
    st.saved = worn;
    st.coll = coll;
    st.req_id = req_id;
    st.phase = OutfitPhase::Strip;
    st.started = Some(std::time::Instant::now());
    set_status(format!("Removendo {removed} peça(s) de roupa..."));
}

unsafe fn outfit_start_restore(ped: ScrGuid) {
    let base = IMAGE_BASE.load(Ordering::Acquire);
    if !unsafe { outfit_sites_ok(base) } {
        return;
    }
    let Ok(mut st) = OUTFIT_STATE.lock() else {
        return;
    };
    if st.phase != OutfitPhase::Off || st.saved.is_empty() {
        match st.phase {
            OutfitPhase::Strip => set_status("Ainda removendo roupas — aguarde um instante.".to_owned()),
            OutfitPhase::Restore => set_status("Já está restaurando o outfit...".to_owned()),
            _ => set_status("Nenhum outfit salvo para restaurar.".to_owned()),
        }
        return;
    }
    let coll = unsafe { coll_new() };
    if !coll_valid(coll) {
        set_status("Sem slot livre de outfit — tente novamente.".to_owned());
        return;
    }
    for &(h, v) in &st.saved {
        let _ = unsafe { coll_insert(coll, h, v) };
    }
    let _ = unsafe { coll_internal_request(base, coll) };
    let req_id = unsafe { coll_request_id(coll) };
    st.ped = ped;
    st.coll = coll;
    st.req_id = req_id;
    st.phase = OutfitPhase::Restore;
    st.started = Some(std::time::Instant::now());
    set_status("Restaurando roupas salvas...".to_owned());
}

unsafe fn tick_outfit() {
    let Ok(mut st) = OUTFIT_STATE.lock() else {
        return;
    };
    if st.phase == OutfitPhase::None {
        return;
    }
    if !unsafe { does_entity_exist(st.ped) } {
        unsafe { coll_release(st.coll) };
        st.coll = u32::MAX;
        st.phase = OutfitPhase::None;
        st.saved.clear();
        st.started = None;
        return;
    }
    if st.phase != OutfitPhase::Strip && st.phase != OutfitPhase::Restore {
        return;
    }
    let strip = st.phase == OutfitPhase::Strip;
    if !unsafe { outfit_request_loaded(st.req_id) } {
        let elapsed_ms = st.started.map(|t| t.elapsed().as_millis()).unwrap_or(0);
        let timeout_ms = if strip { 8_000 } else { 30_000 };
        if elapsed_ms > timeout_ms {
            unsafe { coll_release(st.coll) };
            st.coll = u32::MAX;
            st.phase = OutfitPhase::None;
            st.started = None;
            set_status(if strip {
                "Timeout ao carregar remoção de roupas.".to_owned()
            } else {
                "Timeout ao restaurar outfit salvo.".to_owned()
            });
        }
        return;
    }
    let ok = unsafe { outfit_apply_request(st.ped, st.req_id) };
    unsafe { coll_release(st.coll) };
    st.coll = u32::MAX;
    st.started = None;
    if strip && ok {
        st.phase = OutfitPhase::Off;
        set_status("Roupas removidas com sucesso!".to_owned());
    } else if !strip && ok {
        st.phase = OutfitPhase::None;
        st.saved.clear();
        set_status("Outfit restaurado com sucesso!".to_owned());
    } else {
        st.phase = OutfitPhase::None;
        set_status("Falha ao aplicar outfit no personagem.".to_owned());
    }
}

// ------------------------------------------------------------------------------------------------
// CORPO tab: body-shape sliders driven through the ped's own body-control store.
// Chain: CPed (+0x9C entity id) -> entity component table -> body-control store, then the
// title's float-parameter setter writes each control. Every raw read is range-checked first.
// ------------------------------------------------------------------------------------------------

const BODY_ENTITY_FROM_ID_RVA: usize = 0x04D9_FA40;
const BODY_SET_FLOAT_PARAM_RVA: usize = 0x04F9_5310;
const BODY_TYPE3_RVA: usize = 0x0ABC_3B18;
const BODY_TYPE1_RVA: usize = 0x099A_9FE8;
const BODY_TYPE2_RVA: usize = 0x0A95_DF30;
const BODY_CONTROL_KIND: u32 = 0x2DEE_FADD;
const BODY_CTL_MIN: f32 = -0.5;
const BODY_CTL_MAX: f32 = 1.5;
const BODY_OFFSET_MIN: f32 = -1.0;
const BODY_OFFSET_MAX: f32 = 1.0;
pub const BODY_STEP: f32 = 0.1;

/// One CORPO row: label, "more" control, optional "less" control (0 = none), group.
pub struct BodySlider {
    pub label: &'static str,
    pub more: u32,
    pub less: u32,
    pub group: u8, // 0 = gordura, 1 = músculo, 2 = forma
}

pub const BODY_SLIDERS: &[BodySlider] = &[
    // Gordura (pares mais/menos)
    BodySlider { label: "Gordura: Barriga", more: 0xEFC8_58C0, less: 0x74A5_940E, group: 0 },
    BodySlider { label: "Gordura: Cintura (Pneuzinho)", more: 0xB0C8_1E7F, less: 0x9FFE_C641, group: 0 },
    BodySlider { label: "Gordura: Peito", more: 0xFBC1_8785, less: 0x4716_4EB7, group: 0 },
    BodySlider { label: "Gordura: Costas", more: 0x722B_3991, less: 0xE794_22CF, group: 0 },
    BodySlider { label: "Gordura: Bumbum", more: 0xB65F_7951, less: 0x1D70_BFC2, group: 0 },
    BodySlider { label: "Gordura: Quadril", more: 0x0978_BF99, less: 0x596B_89F1, group: 0 },
    BodySlider { label: "Gordura: Coxas", more: 0x525A_6395, less: 0x7636_CA63, group: 0 },
    BodySlider { label: "Gordura: Panturrilhas", more: 0x4C92_B04A, less: 0xB392_5C52, group: 0 },
    BodySlider { label: "Gordura: Ombros", more: 0x6D82_64CA, less: 0xFB03_9566, group: 0 },
    BodySlider { label: "Gordura: Braços", more: 0xC8A4_1369, less: 0x5A70_29E5, group: 0 },
    BodySlider { label: "Gordura: Antebraços", more: 0x7E5F_130B, less: 0x49C5_AC98, group: 0 },
    BodySlider { label: "Gordura: Pescoço", more: 0x3346_33C1, less: 0xEFC4_DBFF, group: 0 },
    // Músculo
    BodySlider { label: "Músculo: Peitoral", more: 0xF8CA_1901, less: 0, group: 1 },
    BodySlider { label: "Músculo: Abdômen", more: 0x860A_629A, less: 0, group: 1 },
    BodySlider { label: "Músculo: Costas", more: 0x083E_8443, less: 0, group: 1 },
    BodySlider { label: "Músculo: Ombros", more: 0xAB82_DA7B, less: 0, group: 1 },
    BodySlider { label: "Músculo: Bíceps", more: 0xC0FD_5915, less: 0, group: 1 },
    BodySlider { label: "Músculo: Tríceps", more: 0xA981_E727, less: 0, group: 1 },
    BodySlider { label: "Músculo: Braços", more: 0x3765_7A6B, less: 0, group: 1 },
    BodySlider { label: "Músculo: Antebraços", more: 0x33C4_E1EA, less: 0, group: 1 },
    BodySlider { label: "Músculo: Cintura", more: 0x3F08_8CD7, less: 0, group: 1 },
    BodySlider { label: "Músculo: Bumbum", more: 0x2267_FEEB, less: 0, group: 1 },
    BodySlider { label: "Músculo: Quadril", more: 0xFC1A_AED3, less: 0, group: 1 },
    BodySlider { label: "Músculo: Coxas", more: 0x9E37_DC2E, less: 0, group: 1 },
    BodySlider { label: "Músculo: Panturrilhas", more: 0x798A_A11F, less: 0, group: 1 },
    BodySlider { label: "Músculo: Pescoço", more: 0x97D1_11CF, less: 0, group: 1 },
    // Forma
    BodySlider { label: "Forma: Tamanho do Bumbum", more: 0x5A50_2AE2, less: 0, group: 2 },
    BodySlider { label: "Forma: Largura do Quadril", more: 0x6C83_D62B, less: 0, group: 2 },
    BodySlider { label: "Forma: Altura do Quadril", more: 0xA64A_2B22, less: 0xEE16_A69C, group: 2 },
    BodySlider { label: "Forma: Barriga Arredondada", more: 0xA1AE_DE2A, less: 0, group: 2 },
    BodySlider { label: "Forma: Altura do Peito", more: 0xA064_C82B, less: 0x9B89_A2B0, group: 2 },
    BodySlider { label: "Forma: Tamanho dos Seios", more: 0x377B_0101, less: 0x48F9_0678, group: 2 },
    BodySlider { label: "Forma: Altura dos Seios", more: 0xF9BC_636E, less: 0x12B6_DD5F, group: 2 },
    BodySlider { label: "Forma: Afastamento dos Seios", more: 0xB3E7_142F, less: 0x36C8_00C8, group: 2 },
    BodySlider { label: "Forma: Seios Arredondados", more: 0x8A7D_0C78, less: 0xB2EF_CB7F, group: 2 },
    BodySlider { label: "Forma: Decote", more: 0xF9DC_7B4C, less: 0xC771_7EDF, group: 2 },
];

struct BodyState {
    offsets: Vec<f32>,
    base: HashMap<u32, f32>,
    present: Vec<bool>,
    base_ped: (u64, u64),
    settle_passes: u32,
}

static BODY: LazyLock<Mutex<BodyState>> = LazyLock::new(|| {
    Mutex::new(BodyState {
        offsets: vec![0.0; BODY_SLIDERS.len()],
        base: HashMap::new(),
        present: vec![true; BODY_SLIDERS.len()],
        base_ped: (0, 0),
        settle_passes: 0,
    })
});
static BODY_ACTIVE: AtomicBool = AtomicBool::new(false);

#[repr(C)]
struct MemInfo {
    base_address: usize,
    allocation_base: usize,
    allocation_protect: u32,
    partition_id: u16,
    _pad0: u16,
    region_size: usize,
    state: u32,
    protect: u32,
    type_: u32,
    _pad1: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "VirtualQuery"]
    fn body_virtual_query(addr: *const std::ffi::c_void, buf: *mut MemInfo, len: usize) -> usize;
}

fn mem_readable(addr: usize, len: usize) -> bool {
    if addr < 0x10000 || addr > 0x0000_7FFF_FFFF_0000 || len == 0 {
        return false;
    }
    let mut mi = MemInfo {
        base_address: 0,
        allocation_base: 0,
        allocation_protect: 0,
        partition_id: 0,
        _pad0: 0,
        region_size: 0,
        state: 0,
        protect: 0,
        type_: 0,
        _pad1: 0,
    };
    // SAFETY: VirtualQuery only inspects the address space; `mi` is a valid out-buffer.
    let n = unsafe { body_virtual_query(addr as *const _, &mut mi, std::mem::size_of::<MemInfo>()) };
    if n == 0 || mi.state != 0x1000 || (mi.protect & 0x101) != 0 {
        return false;
    }
    let readable = (mi.protect & (0x02 | 0x04 | 0x08 | 0x20 | 0x40 | 0x80)) != 0;
    readable && addr.saturating_add(len) <= mi.base_address.saturating_add(mi.region_size)
}

fn rd<T: Copy>(addr: usize) -> Option<T> {
    if !mem_readable(addr, std::mem::size_of::<T>()) {
        return None;
    }
    // SAFETY: the range was just verified committed and readable.
    Some(unsafe { (addr as *const T).read_unaligned() })
}

unsafe fn body_sites_ok(base: usize) -> bool {
    const FROM_ID: [u8; 16] = [
        0x48, 0x83, 0xEC, 0x28, 0xE8, 0x17, 0x00, 0x00, 0x00, 0x48, 0x85, 0xC0, 0x74, 0x09, 0x48,
        0x8B,
    ];
    const SET_FLOAT: [u8; 16] = [
        0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC,
        0x58,
    ];
    unsafe {
        site_matches(base, BODY_ENTITY_FROM_ID_RVA, &FROM_ID)
            && site_matches(base, BODY_SET_FLOAT_PARAM_RVA, &SET_FLOAT)
    }
}

/// Component slot lookup: six candidate bytes per type, 0x1E = empty, then a pointer table at +0xA0.
fn component_slot(obj: usize, ty: usize) -> Option<usize> {
    for k in 0..6 {
        let s: u8 = rd(obj + 0x18 + ty * 6 + k)?;
        if s != 0x1E {
            let v: usize = rd(obj + 0xA0 + (s as usize) * 8)?;
            return (v > 0x10000).then_some(v);
        }
    }
    None
}

unsafe fn body_store(base: usize, ped: ScrGuid) -> Option<usize> {
    let resolve_ped: unsafe extern "C" fn(*const ScrGuid) -> *mut std::ffi::c_void =
        unsafe { std::mem::transmute(base + WEAPON_RESOLVE_PED_RVA) };
    let cped = unsafe { resolve_ped(&ped as *const ScrGuid) } as usize;
    if cped < 0x10000 {
        return None;
    }
    let eid: u32 = rd(cped + 0x9C)?;
    let from_id: unsafe extern "C" fn(u32) -> usize =
        unsafe { std::mem::transmute(base + BODY_ENTITY_FROM_ID_RVA) };
    let ent = unsafe { from_id(eid) };
    if ent < 0x10000 {
        return None;
    }
    let t3: u8 = rd(base + BODY_TYPE3_RVA)?;
    let t1: u8 = rd(base + BODY_TYPE1_RVA)?;
    let t2: u8 = rd(base + BODY_TYPE2_RVA)?;
    let x = component_slot(ent, t3 as usize)?;
    let obj: usize = rd(x + 8)?;
    if obj < 0x10000 {
        return None;
    }
    let a = component_slot(obj, t1 as usize)?;
    let c: usize = rd(a + 0x18)?;
    if c < 0x10000 {
        return None;
    }
    let i: u8 = rd(c + 0xC0 + t2 as usize)?;
    if i == 0xFF {
        return None;
    }
    let store: usize = rd(c + 0x10 + (i as usize) * 8)?;
    (store > 0x10000).then_some(store)
}

/// Reads every body control (id -> current value) from the store.
fn body_controls(store: usize) -> HashMap<u32, f32> {
    let mut out = HashMap::new();
    let (Some(list), Some(n)) = (rd::<usize>(store + 0x20), rd::<u32>(store + 0x50)) else {
        return out;
    };
    let n = n as usize;
    if n == 0 || n > 50_000 || !mem_readable(list, n * 12) {
        return out;
    }
    let frame: usize = rd(store + 0x68).unwrap_or(0);
    for k in 0..n {
        let rec = list + k * 12;
        // SAFETY: the whole record array was range-checked above.
        let (id, kind, slot) = unsafe {
            (
                (rec as *const u32).read_unaligned(),
                ((rec + 4) as *const u32).read_unaligned(),
                ((rec + 0xA) as *const u16).read_unaligned(),
            )
        };
        if kind != BODY_CONTROL_KIND {
            continue;
        }
        let v = if frame > 0x10000 {
            rd::<f32>(frame + slot as usize * 4).filter(|f| f.is_finite()).unwrap_or(0.0)
        } else {
            0.0
        };
        out.insert(id, v);
    }
    out
}

unsafe fn body_write(base: usize, store: usize, id: u32, v: f32) {
    let f: unsafe extern "C" fn(usize, u32, f32) =
        unsafe { std::mem::transmute(base + BODY_SET_FLOAT_PARAM_RVA) };
    unsafe { f(store, id, v) };
}

/// Target values for one slider given its offset and the character's own base values.
fn body_targets(sl: &BodySlider, off: f32, base: &HashMap<u32, f32>) -> [(u32, f32); 2] {
    let bm = base.get(&sl.more).copied().unwrap_or(0.0);
    if sl.less == 0 {
        return [((sl.more), (bm + off).clamp(BODY_CTL_MIN, BODY_CTL_MAX)), (0, 0.0)];
    }
    let bl = base.get(&sl.less).copied().unwrap_or(0.0);
    [
        (sl.more, (bm + off.max(0.0)).clamp(BODY_CTL_MIN, BODY_CTL_MAX)),
        (sl.less, (bl + (-off).max(0.0)).clamp(BODY_CTL_MIN, BODY_CTL_MAX)),
    ]
}

unsafe fn tick_body(ped: ScrGuid) {
    let base = IMAGE_BASE.load(Ordering::Acquire);
    if !unsafe { body_sites_ok(base) } {
        BODY_ACTIVE.store(false, Ordering::Release);
        set_status("Build do jogo incompatível com o editor de corpo.".to_owned());
        return;
    }
    let Some(store) = (unsafe { body_store(base, ped) }) else {
        return;
    };
    let cur = body_controls(store);
    if cur.is_empty() {
        return;
    }
    let Ok(mut st) = BODY.lock() else {
        return;
    };
    let key = (ped.low, ped.high);
    if st.base_ped != key {
        // New character (or first use): remember its own body before anything is written.
        st.base_ped = key;
        st.base = cur.clone();
    }
    let mut present = Vec::with_capacity(BODY_SLIDERS.len());
    let mut writes = 0u32;
    for (i, sl) in BODY_SLIDERS.iter().enumerate() {
        let has = cur.contains_key(&sl.more);
        present.push(has);
        if !has {
            continue;
        }
        let off = st.offsets[i];
        for (id, target) in body_targets(sl, off, &st.base) {
            if id == 0 {
                continue;
            }
            if let Some(&now) = cur.get(&id) {
                if (now - target).abs() > 1e-4 {
                    unsafe { body_write(base, store, id, target) };
                    writes += 1;
                }
            }
        }
    }
    st.present = present;
    let all_zero = st.offsets.iter().all(|o| o.abs() < 1e-4);
    if all_zero {
        // Back to the character's own body: stop once a pass writes nothing.
        if writes == 0 {
            st.settle_passes += 1;
            if st.settle_passes >= 2 {
                BODY_ACTIVE.store(false, Ordering::Release);
                st.settle_passes = 0;
            }
        } else {
            st.settle_passes = 0;
        }
    }
}

// ---- public API for the CORPO tab ----

pub fn body_offset(idx: usize) -> f32 {
    BODY.lock().ok().and_then(|s| s.offsets.get(idx).copied()).unwrap_or(0.0)
}

pub fn body_present(idx: usize) -> bool {
    BODY.lock().ok().and_then(|s| s.present.get(idx).copied()).unwrap_or(true)
}

pub fn body_adjust(idx: usize, delta: f32) -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    let Some(sl) = BODY_SLIDERS.get(idx) else {
        return String::new();
    };
    let Ok(mut st) = BODY.lock() else {
        return String::new();
    };
    let v = ((st.offsets[idx] + delta) * 100.0).round() / 100.0;
    st.offsets[idx] = v.clamp(BODY_OFFSET_MIN, BODY_OFFSET_MAX);
    st.settle_passes = 0;
    BODY_ACTIVE.store(true, Ordering::Release);
    format!("{}: {:+.1}", sl.label, st.offsets[idx])
}

/// Moves every slider of a group (0 gordura, 1 músculo) together.
pub fn body_adjust_group(group: u8, delta: f32) -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    let Ok(mut st) = BODY.lock() else {
        return String::new();
    };
    for (i, sl) in BODY_SLIDERS.iter().enumerate() {
        if sl.group == group {
            let v = ((st.offsets[i] + delta) * 100.0).round() / 100.0;
            st.offsets[i] = v.clamp(BODY_OFFSET_MIN, BODY_OFFSET_MAX);
        }
    }
    st.settle_passes = 0;
    BODY_ACTIVE.store(true, Ordering::Release);
    let label = if group == 0 { "Gordura geral" } else { "Músculo geral" };
    format!("{label}: {:+.1}", body_group_value(&st, group))
}

fn body_group_value(st: &BodyState, group: u8) -> f32 {
    let (mut sum, mut n) = (0.0f32, 0u32);
    for (i, sl) in BODY_SLIDERS.iter().enumerate() {
        if sl.group == group {
            sum += st.offsets[i];
            n += 1;
        }
    }
    if n == 0 { 0.0 } else { sum / n as f32 }
}

pub fn body_group_offset(group: u8) -> f32 {
    BODY.lock().map(|s| body_group_value(&s, group)).unwrap_or(0.0)
}

pub fn body_reset_one(idx: usize) -> String {
    let Ok(mut st) = BODY.lock() else {
        return String::new();
    };
    if let Some(o) = st.offsets.get_mut(idx) {
        *o = 0.0;
    }
    st.settle_passes = 0;
    BODY_ACTIVE.store(true, Ordering::Release);
    format!("{}: original", BODY_SLIDERS.get(idx).map_or("", |s| s.label))
}

pub fn body_reset_group(group: u8) -> String {
    let Ok(mut st) = BODY.lock() else {
        return String::new();
    };
    for (i, sl) in BODY_SLIDERS.iter().enumerate() {
        if sl.group == group {
            st.offsets[i] = 0.0;
        }
    }
    st.settle_passes = 0;
    BODY_ACTIVE.store(true, Ordering::Release);
    let label = if group == 0 { "Gordura geral" } else { "Músculo geral" };
    format!("{label}: original")
}

pub fn body_apply_preset(preset: usize) -> String {
    if !is_ready() {
        return "Native Invoker ainda inicializando.".to_owned();
    }
    let Ok(mut st) = BODY.lock() else {
        return String::new();
    };
    st.offsets.iter_mut().for_each(|o| *o = 0.0);
    let set_by_more = |offs: &mut [f32], more: u32, val: f32| {
        if let Some(idx) = BODY_SLIDERS.iter().position(|s| s.more == more) {
            offs[idx] = val.clamp(BODY_OFFSET_MIN, BODY_OFFSET_MAX);
        }
    };
    let name = match preset {
        0 => {
            // Atlético / Forte
            for (i, sl) in BODY_SLIDERS.iter().enumerate() {
                if sl.group == 0 {
                    st.offsets[i] = -0.3;
                } else if sl.group == 1 {
                    st.offsets[i] = 0.6;
                }
            }
            "Atlético / Forte"
        }
        1 => {
            // Fisiculturista / Monstro
            for (i, sl) in BODY_SLIDERS.iter().enumerate() {
                if sl.group == 0 {
                    st.offsets[i] = -0.5;
                } else if sl.group == 1 {
                    st.offsets[i] = 1.0;
                }
            }
            "Fisiculturista / Monstro"
        }
        2 => {
            // Mais Gordo
            for (i, sl) in BODY_SLIDERS.iter().enumerate() {
                if sl.group == 0 {
                    st.offsets[i] = 0.8;
                }
            }
            set_by_more(&mut st.offsets, 0xA1AE_DE2A, 0.7); // Barriga Arredondada
            "Mais Gordo"
        }
        3 => {
            // Mais Magro
            for (i, sl) in BODY_SLIDERS.iter().enumerate() {
                if sl.group == 0 {
                    st.offsets[i] = -0.8;
                } else if sl.group == 1 {
                    st.offsets[i] = -0.2;
                }
            }
            "Mais Magro"
        }
        _ => {
            // Curvilínea / Volumosa (ideal para Lucia)
            set_by_more(&mut st.offsets, 0xEFC8_58C0, -0.4); // Barriga -
            set_by_more(&mut st.offsets, 0xB0C8_1E7F, -0.5); // Cintura -
            set_by_more(&mut st.offsets, 0x5A50_2AE2, 0.9);  // Bumbum +
            set_by_more(&mut st.offsets, 0xB65F_7951, 0.6);  // Gordura Bumbum +
            set_by_more(&mut st.offsets, 0x6C83_D62B, 0.7);  // Largura Quadril +
            set_by_more(&mut st.offsets, 0x377B_0101, 0.9);  // Tamanho Seios +
            set_by_more(&mut st.offsets, 0x8A7D_0C78, 0.6);  // Seios Arredondados +
            set_by_more(&mut st.offsets, 0xF9DC_7B4C, 0.5);  // Decote +
            set_by_more(&mut st.offsets, 0x525A_6395, 0.4);  // Coxas +
            "Curvilínea / Volumosa"
        }
    };
    st.settle_passes = 0;
    BODY_ACTIVE.store(true, Ordering::Release);
    format!("Preset aplicado: {name}!")
}

pub fn live_player_pos() -> Option<[f32; 3]> {
    let base = IMAGE_BASE.load(Ordering::Acquire);
    if base == 0 {
        return None;
    }
    let ped_ptr: usize = rd(base + 0x0AB5_6E38)?;
    if ped_ptr < 0x10000 {
        return None;
    }
    let px: f32 = rd(ped_ptr + 0x70)?;
    let py: f32 = rd(ped_ptr + 0x74)?;
    let pz: f32 = rd(ped_ptr + 0x78)?;
    if px.is_finite()
        && py.is_finite()
        && pz.is_finite()
        && px.abs() < 50_000.0
        && py.abs() < 50_000.0
        && pz.abs() < 10_000.0
        && (px != 0.0 || py != 0.0 || pz != 0.0)
    {
        Some([px, py, pz])
    } else {
        None
    }
}

pub fn body_reset_all() -> String {
    let Ok(mut st) = BODY.lock() else {
        return String::new();
    };
    st.offsets.iter_mut().for_each(|o| *o = 0.0);
    st.settle_passes = 0;
    BODY_ACTIVE.store(true, Ordering::Release);
    "Corpo restaurado ao original.".to_owned()
}
