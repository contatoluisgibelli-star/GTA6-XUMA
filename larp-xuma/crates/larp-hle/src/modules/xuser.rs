//! XUser: multi-profile local Xbox accounts + native GTA6-XUMA Account Picker.
//!
//! - `XUserAddAsync` with `AddDefaultUserSilently` (bit 0) signs in the active
//!   profile immediately (reading `LARP_GAMERTAG`, `profiles.txt`, or the local
//!   Windows Xbox Gamertag).
//! - `XUserAddAsync` without `AddDefaultUserSilently` (triggered when the user
//!   presses `Y` — "SELETOR DE CONTA" on the title screen) opens the GTA6-XUMA
//!   Account Picker window so the player can switch accounts, create a new
//!   profile, delete a profile, or import their Windows Xbox App Gamertag.
//! - Each profile gets a unique XUID (`0x0009_0000_0000_000N`) and isolated
//!   save folder under `saves/<XUID>/` (`xgamesave`).
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::ffi::{c_char, c_void};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use super::xasync::{self, AsyncBlock, E_ABORT};
use super::xgameruntime::{
    Guid, HRESULT, Interface, Methods, Object, S_OK, add_ref, missing, put, put_string, text, token,
};

/// The user provider.
pub const PROVIDER: Guid = Guid {
    data1: 0x01ac_d177,
    data2: 0x91f9,
    data3: 0x4763,
    data4: [0xa3, 0x8e, 0xcc, 0xbb, 0x55, 0xce, 0x32, 0xe0],
};

/// Its main interface.
pub const IID: Guid = Guid {
    data1: 0xeb9b_f948,
    data2: 0x18dc,
    data3: 0x4d82,
    data4: [0xbb, 0xcc, 0x40, 0xe0, 0xa8, 0x09, 0xc4, 0xc0],
};

/// The interface titles ask for to read a gamertag.
pub const GAMERTAG_IID: Guid = Guid {
    data1: 0xcef4_fac0,
    data2: 0x7676,
    data3: 0x4a94,
    data4: [0xa1, 0x19, 0x4c, 0x43, 0xf9, 0xeb, 0x5b, 0x74],
};

/// The user's devices and audio endpoints.
pub const DEVICE_PROVIDER: Guid = Guid::new(
    0x7d82_4997,
    0x10dc,
    0x45ab,
    [0x86, 0xb7, 0x27, 0x37, 0x76, 0x7c, 0x0b, 0xf1],
);

/// The device interface as Minecraft (2022) asks for it.
pub const DEVICE_IID: Guid = Guid::new(
    0x0cc6_a956,
    0xe7e1,
    0x4fdf,
    [0x93, 0x41, 0x9d, 0x5d, 0xa6, 0x49, 0xeb, 0xc8],
);

/// The documented "no such user" error.
pub const USER_NOT_FOUND: HRESULT = 0x8924_5104_u32 as i32;

pub const XUID: u64 = 0x0009_0000_0000_0001;
pub const LOCAL_ID: u64 = 1;
const DEFAULT_GAMERTAG: &str = "Player";
const MAX_PROFILES: usize = 16;

/// Stable handle slot for a profile (its address is the XUserHandle).
#[repr(C)]
pub struct User {
    slot: usize,
}

static USERS: [User; MAX_PROFILES] = [
    User { slot: 0 },  User { slot: 1 },  User { slot: 2 },  User { slot: 3 },
    User { slot: 4 },  User { slot: 5 },  User { slot: 6 },  User { slot: 7 },
    User { slot: 8 },  User { slot: 9 },  User { slot: 10 }, User { slot: 11 },
    User { slot: 12 }, User { slot: 13 }, User { slot: 14 }, User { slot: 15 },
];

type Handle = *const User;

#[derive(Clone, Debug)]
struct Profile {
    xuid: u64,
    local_id: u64,
    gamertag: String,
}

struct ProfileStore {
    path: PathBuf,
    profiles: Vec<Profile>,
    active: usize,
}

static STORE: OnceLock<Mutex<ProfileStore>> = OnceLock::new();

fn profiles_path() -> PathBuf {
    if let Ok(dir) = std::env::var("LARP_DATA_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("profiles.txt");
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("victory").join("larp-data").join("profiles.txt");
    }
    PathBuf::from("profiles.txt")
}

fn sanitize_gamertag(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !matches!(c, '|' | '\r' | '\n' | '\t' | '\0'))
        .take(24)
        .collect();
    if cleaned.is_empty() {
        DEFAULT_GAMERTAG.to_owned()
    } else {
        cleaned
    }
}

/// Attempts to read the signed-in Windows Xbox App Gamertag (read-only, best-effort).
fn detect_windows_xbox_gamertag() -> Option<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let ps = r#"
$gt = $null
foreach ($k in @(
  'HKCU:\Software\Microsoft\XboxLive',
  'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR'
)) {
  if (Test-Path $k) {
    $p = Get-ItemProperty $k -ErrorAction SilentlyContinue
    if ($p.Gamertag) { $gt = $p.Gamertag; break }
  }
}
if (-not $gt) {
  $pkg = Get-ChildItem "$env:LOCALAPPDATA\Packages" -Filter 'Microsoft.XboxIdentityProvider*' -Directory -ErrorAction SilentlyContinue | Select-Object -First 1
  if ($pkg) {
    $files = Get-ChildItem "$($pkg.FullName)\AC\TokenBroker\Accounts" -File -ErrorAction SilentlyContinue
    foreach ($f in $files) {
      $txt = [IO.File]::ReadAllText($f.FullName)
      if ($txt -match '"Gamertag"\s*:\s*"([^"]{2,24})"') { $gt = $Matches[1]; break }
    }
  }
}
if ($gt) { Write-Output $gt }
"#;
        if let Ok(out) = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", ps])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            if !s.is_empty() {
                return Some(sanitize_gamertag(&s));
            }
        }
    }
    None
}

impl ProfileStore {
    fn load() -> Self {
        let path = profiles_path();
        let mut profiles = Vec::new();
        let mut active_xuid: Option<u64> = None;

        if let Ok(raw) = std::fs::read_to_string(&path) {
            for line in raw.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some(rest) = line.strip_prefix("ACTIVE=") {
                    if let Ok(x) = u64::from_str_radix(rest.trim(), 16) {
                        active_xuid = Some(x);
                    }
                    continue;
                }
                let parts: Vec<&str> = line.splitn(3, '|').collect();
                if parts.len() == 3 {
                    if let (Ok(xuid), Ok(local_id)) = (
                        u64::from_str_radix(parts[0].trim(), 16),
                        parts[1].trim().parse::<u64>(),
                    ) {
                        if profiles.len() < MAX_PROFILES {
                            profiles.push(Profile {
                                xuid,
                                local_id,
                                gamertag: sanitize_gamertag(parts[2]),
                            });
                        }
                    }
                }
            }
        }

        let env_tag = std::env::var("LARP_GAMERTAG")
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .map(|s| sanitize_gamertag(&s));

        if profiles.is_empty() {
            let initial_tag = env_tag
                .clone()
                .unwrap_or_else(|| DEFAULT_GAMERTAG.to_owned());
            profiles.push(Profile {
                xuid: XUID,
                local_id: LOCAL_ID,
                gamertag: initial_tag,
            });
        } else if let Some(ref tag) = env_tag {
            // If launcher passed a gamertag matching an existing profile, select it;
            // if only the default "Player" exists, rename it to the launcher gamertag.
            if let Some(pos) = profiles.iter().position(|p| p.gamertag.eq_ignore_ascii_case(tag)) {
                active_xuid = Some(profiles[pos].xuid);
            } else if profiles.len() == 1 && profiles[0].gamertag == DEFAULT_GAMERTAG {
                profiles[0].gamertag = tag.clone();
            }
        }

        let active = active_xuid
            .and_then(|ax| profiles.iter().position(|p| p.xuid == ax))
            .unwrap_or(0);

        let store = ProfileStore {
            path,
            profiles,
            active,
        };
        store.save();
        store
    }

    fn save(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let active_xuid = self.profiles.get(self.active).map_or(XUID, |p| p.xuid);
        let mut out = format!("ACTIVE={active_xuid:016X}\n");
        for p in &self.profiles {
            out.push_str(&format!("{:016X}|{}|{}\n", p.xuid, p.local_id, p.gamertag));
        }
        let _ = std::fs::write(&self.path, out);
    }

    fn add_profile(&mut self, gamertag: &str) -> usize {
        let clean = sanitize_gamertag(gamertag);
        if let Some(pos) = self.profiles.iter().position(|p| p.gamertag.eq_ignore_ascii_case(&clean)) {
            self.active = pos;
            self.save();
            return pos;
        }
        if self.profiles.len() >= MAX_PROFILES {
            return self.active;
        }
        let next_xuid = self.profiles.iter().map(|p| p.xuid).max().unwrap_or(XUID) + 1;
        let next_local = self.profiles.iter().map(|p| p.local_id).max().unwrap_or(LOCAL_ID) + 1;
        self.profiles.push(Profile {
            xuid: next_xuid,
            local_id: next_local,
            gamertag: clean,
        });
        self.active = self.profiles.len() - 1;
        self.save();
        self.active
    }
}

fn store() -> &'static Mutex<ProfileStore> {
    STORE.get_or_init(|| Mutex::new(ProfileStore::load()))
}

fn slot_of(handle: Handle) -> Option<usize> {
    if handle.is_null() {
        return None;
    }
    let base = USERS.as_ptr() as usize;
    let addr = handle as usize;
    if addr >= base && (addr - base) % size_of::<User>() == 0 {
        let idx = (addr - base) / size_of::<User>();
        if idx < MAX_PROFILES {
            return Some(idx);
        }
    }
    None
}

fn handle_for_slot(slot: usize) -> Handle {
    &USERS[slot.min(MAX_PROFILES - 1)]
}

fn active_handle() -> Handle {
    let s = store().lock().unwrap_or_else(|e| e.into_inner());
    handle_for_slot(s.active)
}

/// Returns the XUID of the given XUser handle (or the currently active profile).
pub fn xuid_of(handle: *const c_void) -> u64 {
    let s = store().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(slot) = slot_of(handle.cast::<User>()) {
        if let Some(p) = s.profiles.get(slot) {
            return p.xuid;
        }
    }
    s.profiles.get(s.active).map_or(XUID, |p| p.xuid)
}

/// Returns the currently active profile's XUID.
pub fn active_xuid() -> u64 {
    let s = store().lock().unwrap_or_else(|e| e.into_inner());
    s.profiles.get(s.active).map_or(XUID, |p| p.xuid)
}

/// Opens the native GTA6-XUMA Xbox Account Picker modal (PowerShell WPF).
/// Returns `Some(slot)` if a profile was chosen/created, or `None` if cancelled.
fn run_account_picker() -> Option<usize> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let (items_arg, active_idx) = {
            let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
            // Reload from disk in case the Launcher added/switched profiles
            let fresh = ProfileStore::load();
            *s = fresh;
            let list: Vec<String> = s
                .profiles
                .iter()
                .map(|p| format!("{:016X}|{}", p.xuid, p.gamertag))
                .collect();
            (list.join("\n"), s.active)
        };
        let win_gt = detect_windows_xbox_gamertag().unwrap_or_default();

        let script = r##"
$ItemsRaw = [string]$env:XUMA_PICKER_ITEMS
$ActiveIdx = 0
[void][int]::TryParse($env:XUMA_PICKER_ACTIVE, [ref]$ActiveIdx)
$WinXboxTag = [string]$env:XUMA_PICKER_XBOX
Add-Type -AssemblyName PresentationFramework
[xml]$xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="GTA6-XUMA · Seletor de Conta Xbox" Width="560" Height="470"
        WindowStartupLocation="CenterScreen" ResizeMode="NoResize" Topmost="True"
        WindowStyle="None" AllowsTransparency="True" Background="Transparent"
        FontFamily="Segoe UI" Foreground="#F8FAFC">
  <Border Background="#0B101B" BorderBrush="#24324A" BorderThickness="1.5" CornerRadius="14">
    <Grid>
      <Border Height="4" VerticalAlignment="Top" Background="#38BDF8" CornerRadius="14,14,0,0"/>
      <Grid Margin="24,20,24,20">
        <Grid.RowDefinitions>
          <RowDefinition Height="Auto"/>
          <RowDefinition Height="Auto"/>
          <RowDefinition Height="*"/>
          <RowDefinition Height="Auto"/>
          <RowDefinition Height="Auto"/>
        </Grid.RowDefinitions>
        <DockPanel Grid.Row="0" Margin="0,0,0,6">
          <Button x:Name="BtnClose" DockPanel.Dock="Right" Content="✕" Width="28" Height="28"
                  Background="#1E293B" Foreground="#94A3B8" BorderThickness="0" Cursor="Hand"/>
          <StackPanel>
            <TextBlock Text="GTA6-XUMA · SELETOR DE CONTA" FontSize="11" FontWeight="Bold" Foreground="#38BDF8"/>
            <TextBlock Text="Quem está jogando?" FontSize="22" FontWeight="SemiBold" Margin="0,2,0,0"/>
          </StackPanel>
        </DockPanel>
        <TextBlock Grid.Row="1" Text="Cada perfil mantém seus próprios saves isolados (estilo Xbox)."
                   FontSize="12" Foreground="#94A3B8" Margin="0,0,0,12"/>
        <ListBox x:Name="ProfileList" Grid.Row="2" Background="#111722" BorderBrush="#24324A"
                 BorderThickness="1" Foreground="#F8FAFC" FontSize="14" Padding="6" Margin="0,0,0,12"/>
        <Grid Grid.Row="3" Margin="0,0,0,12">
          <Grid.ColumnDefinitions>
            <ColumnDefinition Width="*"/>
            <ColumnDefinition Width="10"/>
            <ColumnDefinition Width="Auto"/>
          </Grid.ColumnDefinitions>
          <TextBox x:Name="NewNameBox" Grid.Column="0" Height="34" Padding="10,6" FontSize="13"
                   Background="#111722" Foreground="#F8FAFC" BorderBrush="#334155" CaretBrush="#38BDF8"
                   VerticalContentAlignment="Center"/>
          <Button x:Name="BtnCreate" Grid.Column="2" Content="+ NOVA CONTA" Height="34" Padding="14,0"
                  Background="#162B47" Foreground="#38BDF8" FontWeight="SemiBold" FontSize="11.5"
                  BorderBrush="#38BDF8" BorderThickness="1" Cursor="Hand"/>
        </Grid>
        <DockPanel Grid.Row="4">
          <StackPanel DockPanel.Dock="Left" Orientation="Horizontal">
            <Button x:Name="BtnXbox" Content="IMPORTAR XBOX" Height="36" Padding="12,0" Margin="0,0,8,0"
                    Background="#143326" Foreground="#34D399" FontWeight="SemiBold" FontSize="11"
                    BorderThickness="0" Cursor="Hand"/>
            <Button x:Name="BtnDelete" Content="EXCLUIR" Height="36" Padding="12,0"
                    Background="#3B151A" Foreground="#FCA5A5" FontWeight="SemiBold" FontSize="11"
                    BorderThickness="0" Cursor="Hand"/>
          </StackPanel>
          <StackPanel Orientation="Horizontal" HorizontalAlignment="Right">
            <Button x:Name="BtnCancel" Content="CANCELAR" Height="36" Padding="14,0" Margin="0,0,8,0"
                    Background="#1E293B" Foreground="#CBD5E1" FontWeight="SemiBold" FontSize="11.5"
                    BorderThickness="0" Cursor="Hand"/>
            <Button x:Name="BtnSelect" Content="ENTRAR" Height="36" Padding="22,0"
                    Background="#0284C7" Foreground="White" FontWeight="Bold" FontSize="12"
                    BorderThickness="0" Cursor="Hand"/>
          </StackPanel>
        </DockPanel>
      </Grid>
    </Grid>
  </Border>
</Window>
'@
$w = [Windows.Markup.XamlReader]::Load((New-Object Xml.XmlNodeReader $xaml))
$list = $w.FindName('ProfileList')
$newBox = $w.FindName('NewNameBox')
$btnCreate = $w.FindName('BtnCreate')
$btnSelect = $w.FindName('BtnSelect')
$btnDelete = $w.FindName('BtnDelete')
$btnCancel = $w.FindName('BtnCancel')
$btnClose = $w.FindName('BtnClose')
$btnXbox = $w.FindName('BtnXbox')

$lines = @($ItemsRaw -split "`r?`n" | Where-Object { $_.Trim().Length -gt 0 })
for ($i = 0; $i -lt $lines.Count; $i++) {
    $parts = $lines[$i].Split('|', 2)
    $star = if ($i -eq $ActiveIdx) { '  [ATIVA]' } else { '' }
    $label = if ($parts.Count -eq 2) { "$($parts[1])$star   [$($parts[0])]" } else { $lines[$i] }
    [void]$list.Items.Add($label)
}
if ($ActiveIdx -ge 0 -and $ActiveIdx -lt $list.Items.Count) { $list.SelectedIndex = $ActiveIdx }
elseif ($list.Items.Count -gt 0) { $list.SelectedIndex = 0 }
if ($list.Items.Count -le 1) { $btnDelete.IsEnabled = $false; $btnDelete.Opacity = 0.4 }

if ([string]::IsNullOrWhiteSpace($WinXboxTag)) {
    $btnXbox.Visibility = 'Collapsed'
} else {
    $btnXbox.Content = "XBOX: $WinXboxTag"
}

$script:result = ''
$btnClose.Add_Click({ $w.Close() })
$btnCancel.Add_Click({ $w.Close() })
$btnSelect.Add_Click({
    if ($list.SelectedIndex -ge 0) {
        $script:result = "SELECT:$($list.SelectedIndex)"
        $w.Close()
    }
})
$list.Add_MouseDoubleClick({
    if ($list.SelectedIndex -ge 0) {
        $script:result = "SELECT:$($list.SelectedIndex)"
        $w.Close()
    }
})
$btnCreate.Add_Click({
    $name = $newBox.Text.Trim()
    if ($name.Length -gt 0) {
        $script:result = "CREATE:$name"
        $w.Close()
    }
})
$btnDelete.Add_Click({
    if ($list.SelectedIndex -ge 0 -and $list.Items.Count -gt 1) {
        $script:result = "DELETE:$($list.SelectedIndex)"
        $w.Close()
    }
})
$btnXbox.Add_Click({
    if (-not [string]::IsNullOrWhiteSpace($WinXboxTag)) {
        $script:result = "CREATE:$WinXboxTag"
        $w.Close()
    }
})
$w.Add_KeyDown({
    if ($_.Key -eq 'Escape') { $w.Close() }
    elseif ($_.Key -eq 'Return' -and -not $newBox.IsFocused -and $list.SelectedIndex -ge 0) {
        $script:result = "SELECT:$($list.SelectedIndex)"
        $w.Close()
    }
})
[void]$w.ShowDialog()
if ($script:result) { Write-Output $script:result }
"##;

        let out = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-Command", script])
            .env("XUMA_PICKER_ITEMS", &items_arg)
            .env("XUMA_PICKER_ACTIVE", active_idx.to_string())
            .env("XUMA_PICKER_XBOX", &win_gt)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;

        let reply = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if let Some(idx_str) = reply.strip_prefix("SELECT:") {
            if let Ok(idx) = idx_str.trim().parse::<usize>() {
                let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
                if idx < s.profiles.len() {
                    s.active = idx;
                    s.save();
                    tracing::info!(
                        gamertag = s.profiles[idx].gamertag,
                        xuid = format_args!("{:016X}", s.profiles[idx].xuid),
                        "XUser account picker: switched profile"
                    );
                    return Some(idx);
                }
            }
        } else if let Some(name) = reply.strip_prefix("CREATE:") {
            let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
            let idx = s.add_profile(name);
            tracing::info!(
                gamertag = s.profiles[idx].gamertag,
                xuid = format_args!("{:016X}", s.profiles[idx].xuid),
                "XUser account picker: created/selected profile"
            );
            return Some(idx);
        } else if let Some(idx_str) = reply.strip_prefix("DELETE:") {
            if let Ok(idx) = idx_str.trim().parse::<usize>() {
                let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
                if s.profiles.len() > 1 && idx < s.profiles.len() {
                    let removed = s.profiles.remove(idx);
                    if s.active >= s.profiles.len() {
                        s.active = s.profiles.len() - 1;
                    }
                    s.save();
                    tracing::info!(gamertag = removed.gamertag, "XUser account picker: deleted profile");
                    return Some(s.active);
                }
            }
        }
    }
    None
}

pub static OBJECT: Object = Object::new("user", &VTABLE);
pub static GAMERTAG_OBJECT: Object = Object::new("user gamertag", &GAMERTAG_VTABLE);
pub static DEVICE_OBJECT: Object = Object::new("user devices", &DEVICE_VTABLE);

pub const INTERFACES: &[Interface] = &[
    (PROVIDER, IID, &OBJECT),
    // The title (2026) asks with the provider's id; its thunks call
    // the same slots with the same arguments (0x108/0x110 change events).
    (PROVIDER, PROVIDER, &OBJECT),
    (PROVIDER, GAMERTAG_IID, &GAMERTAG_OBJECT),
    (DEVICE_PROVIDER, DEVICE_IID, &DEVICE_OBJECT),
];

type This = *const Object;
extern "system" fn duplicate(_: This, user: Handle, out: *mut Handle) -> HRESULT {
    let h = if slot_of(user).is_some() { user } else { active_handle() };
    put(out, h)
}
extern "system" fn close(_: This, _: Handle) {}
extern "system" fn compare(_: This, a: Handle, b: Handle) -> i32 {
    i32::from(a != b)
}

/// Tells our add calls apart from other async calls on the same block.
static ADD: u8 = 0;

/// `XUserAddOptions::AddDefaultUserSilently` (0x1): sign in silently with active profile.
/// Otherwise (e.g. `options == 0`, "SELETOR DE CONTA [Y]"): open the GTA6-XUMA Account Picker.
extern "system" fn add_async(_: This, options: u32, block: *mut AsyncBlock) -> HRESULT {
    const ADD_DEFAULT_SILENTLY: u32 = 0x1;
    let silent = (options & ADD_DEFAULT_SILENTLY) != 0
        || std::env::var("LARP_PRELOAD").ok().as_deref().map(str::trim) == Some("1");
    if silent {
        let h = active_handle();
        tracing::debug!(options, "XUserAddAsync: silent sign-in with active profile");
        return xasync::finished_with(block, (&raw const ADD).cast(), Ok(xasync::bytes(h)));
    }
    tracing::info!(options, "XUserAddAsync: opening GTA6-XUMA Account Picker");
    xasync::pending_with(block, (&raw const ADD).cast(), move || {
        match run_account_picker() {
            Some(slot) => Ok(xasync::bytes(handle_for_slot(slot))),
            None => Err(E_ABORT),
        }
    })
}

extern "system" fn add_result(_: This, block: *mut AsyncBlock, out: *mut Handle) -> HRESULT {
    xasync::result(block, (&raw const ADD).cast(), out)
}

extern "system" fn get_local_id(_: This, user: Handle, out: *mut u64) -> HRESULT {
    let s = store().lock().unwrap_or_else(|e| e.into_inner());
    let slot = slot_of(user).unwrap_or(s.active);
    let id = s.profiles.get(slot).map_or(LOCAL_ID, |p| p.local_id);
    put(out, id)
}

extern "system" fn find_by_local_id(_: This, id: u64, out: *mut Handle) -> HRESULT {
    let s = store().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(pos) = s.profiles.iter().position(|p| p.local_id == id) {
        put(out, handle_for_slot(pos))
    } else {
        USER_NOT_FOUND
    }
}

extern "system" fn get_id(_: This, user: Handle, out: *mut u64) -> HRESULT {
    let s = store().lock().unwrap_or_else(|e| e.into_inner());
    let slot = slot_of(user).unwrap_or(s.active);
    let xuid = s.profiles.get(slot).map_or(XUID, |p| p.xuid);
    put(out, xuid)
}

extern "system" fn find_by_id(_: This, id: u64, out: *mut Handle) -> HRESULT {
    let s = store().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(pos) = s.profiles.iter().position(|p| p.xuid == id) {
        put(out, handle_for_slot(pos))
    } else {
        USER_NOT_FOUND
    }
}

extern "system" fn get_is_guest(_: This, _: Handle, out: *mut bool) -> HRESULT {
    put(out, false)
}

/// 0: signed in.
extern "system" fn get_state(_: This, _: Handle, out: *mut u32) -> HRESULT {
    put(out, 0)
}

/// The user's gamertag as the component asked for (`XUserGamertagComponent`):
/// it has no suffix, so the modern suffix is empty and every other component
/// (classic, modern, unique modern) is the name itself.
extern "system" fn get_gamertag(
    _: This,
    user: Handle,
    component: u32,
    size: usize,
    buffer: *mut u8,
    used: *mut usize,
) -> HRESULT {
    const MODERN_SUFFIX: u32 = 2;
    if component == MODERN_SUFFIX {
        return put_string("", size, buffer, used);
    }
    let tag = {
        let s = store().lock().unwrap_or_else(|e| e.into_inner());
        let slot = slot_of(user).unwrap_or(s.active);
        s.profiles
            .get(slot)
            .map_or_else(|| DEFAULT_GAMERTAG.to_owned(), |p| p.gamertag.clone())
    };
    put_string(&tag, size, buffer, used)
}

/// Granted; deny reason 0 (none).
extern "system" fn check_privilege(
    _: This,
    _: Handle,
    _options: u32,
    _privilege: u32,
    has: *mut bool,
    reason: *mut u32,
) -> HRESULT {
    if !reason.is_null() {
        // SAFETY: checked non-null.
        unsafe { reason.write(0) };
    }
    put(has, true)
}

/// 3: adult.
extern "system" fn get_age_group(_: This, _: Handle, out: *mut u32) -> HRESULT {
    put(out, 3)
}

static RESOLVE: u8 = 0;
static TOKEN: u8 = 0;

/// Every privilege is granted, so there is nothing to resolve.
extern "system" fn resolve_privilege_async(
    _: This,
    _: Handle,
    _options: u32,
    _privilege: u32,
    block: *mut AsyncBlock,
) -> HRESULT {
    xasync::finished(block, (&raw const RESOLVE).cast(), S_OK)
}
extern "system" fn resolve_privilege_result(_: This, block: *mut AsyncBlock) -> HRESULT {
    let none = std::ptr::null_mut();
    xasync::XAsyncGetResult(block, (&raw const RESOLVE).cast(), 0, none, none.cast())
}

/// The documented "failed to get token": tokens come from the service.
pub const FAILED_TO_GET_TOKEN: HRESULT = 0x8924_5111_u32 as i32;

#[allow(clippy::too_many_arguments)]
extern "system" fn token_async(
    _: This,
    _: Handle,
    _options: u32,
    _method: *const c_char,
    url: *const c_char,
    _header_count: usize,
    _headers: *const c_void,
    _body_size: usize,
    _body: *const c_void,
    block: *mut AsyncBlock,
) -> HRESULT {
    tracing::debug!(
        url = text(url).unwrap_or_default(),
        "token and signature: offline"
    );
    xasync::finished(block, (&raw const TOKEN).cast(), FAILED_TO_GET_TOKEN)
}
extern "system" fn token_size(_: This, block: *mut AsyncBlock, out: *mut usize) -> HRESULT {
    xasync::XAsyncGetResultSize(block, out)
}
extern "system" fn token_result(
    _: This,
    block: *mut AsyncBlock,
    size: usize,
    buffer: *mut c_void,
    _data: *mut *const c_void,
    used: *mut usize,
) -> HRESULT {
    xasync::XAsyncGetResult(block, (&raw const TOKEN).cast(), size, buffer, used)
}

extern "system" fn register(
    _: This,
    _queue: *const c_void,
    _context: *mut c_void,
    _callback: *const c_void,
    out: *mut u64,
) -> HRESULT {
    put(out, token())
}
extern "system" fn unregister(_: This, _token: u64, _wait: bool) -> bool {
    true
}

/// No input device belongs to a user.
extern "system" fn find_for_device(_: This, _device: *const c_void, _: *mut Handle) -> HRESULT {
    USER_NOT_FOUND
}

// Unset slots (no title seen calls them): maximum users, gamer pictures,
// the UTF-16 token calls, issue resolution.
static VTABLE: Methods<35> = Methods([
    missing::<0> as *const (),             // 0x00 QueryInterface
    add_ref as *const (),                  // 0x08 AddRef
    add_ref as *const (),                  // 0x10 Release: the object is static
    duplicate as *const (),                // 0x18
    close as *const (),                    // 0x20
    compare as *const (),                  // 0x28
    missing::<6> as *const (),             // 0x30 maximum users
    add_async as *const (),                // 0x38
    add_result as *const (),               // 0x40
    get_local_id as *const (),             // 0x48
    find_by_local_id as *const (),         // 0x50
    get_id as *const (),                   // 0x58
    find_by_id as *const (),               // 0x60
    get_is_guest as *const (),             // 0x68
    get_state as *const (),                // 0x70
    get_gamertag as *const (),             // 0x78 older gamertag slot
    missing::<16> as *const (),            // 0x80 gamer picture: begin
    missing::<17> as *const (),            // 0x88 result size
    missing::<18> as *const (),            // 0x90 result
    get_age_group as *const (),            // 0x98
    check_privilege as *const (),          // 0xa0
    resolve_privilege_async as *const (),  // 0xa8 with UI
    resolve_privilege_result as *const (), // 0xb0
    token_async as *const (),              // 0xb8 token and signature
    token_size as *const (),               // 0xc0
    token_result as *const (),             // 0xc8
    missing::<26> as *const (),            // 0xd0 the same, UTF-16: begin
    missing::<27> as *const (),            // 0xd8 result size
    missing::<28> as *const (),            // 0xe0 result
    missing::<29> as *const (),            // 0xe8 resolve issue with UI: begin
    missing::<30> as *const (),            // 0xf0 result
    missing::<31> as *const (),            // 0xf8 the same, UTF-16: begin
    missing::<32> as *const (),            // 0x100 result
    register as *const (),                 // 0x108 change event
    unregister as *const (),               // 0x110
]);

static GAMERTAG_VTABLE: Methods<4> = Methods([
    missing::<0> as *const (),
    add_ref as *const (),
    add_ref as *const (),
    get_gamertag as *const (), // 0x18
]);

static DEVICE_VTABLE: Methods<6> = Methods([
    missing::<0> as *const (),
    add_ref as *const (),
    add_ref as *const (),
    find_for_device as *const (), // 0x18
    register as *const (),        // 0x20 device association changed
    unregister as *const (),      // 0x28
]);
