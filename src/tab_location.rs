//! Scan location tab: cosmic drive map, available folders tree, and folders to search.

use crate::icons::{self, Icon};
use crate::model::*;
use crate::motion;
use crate::theme;
use crate::{App, Pending};
use eframe::egui::{self, RichText};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveKind {
    Local,
    Removable,
    Network,
    Virtual,
    Optical,
}

impl DriveKind {
    pub fn i18n_key(self) -> &'static str {
        match self {
            DriveKind::Local => "local disk",
            DriveKind::Removable => "drive removable",
            DriveKind::Network => "drive network",
            DriveKind::Virtual => "drive virtual",
            DriveKind::Optical => "drive optical",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            DriveKind::Network => Icon::Network,
            DriveKind::Virtual => Icon::Orbit,
            _ => Icon::Drive,
        }
    }

    pub fn color(self, online: bool, p: &theme::Palette) -> egui::Color32 {
        match self {
            DriveKind::Virtual => p.accent2,
            DriveKind::Network => if online { p.success } else { p.removal },
            DriveKind::Removable => p.warning,
            DriveKind::Optical => p.text_light,
            DriveKind::Local => p.accent,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DriveInfo {
    pub mount: String,
    pub label: String,
    pub total: u64,
    pub free: u64,
    pub kind: DriveKind,
    pub target: Option<String>,
    pub online: bool,
}

#[derive(Default)]
pub struct LocationState {
    pub drives: Vec<DriveInfo>,
    pub loaded: bool,
    pub expanded: HashSet<String>,
    pub children: HashMap<String, Vec<String>>,
    pub selected: Option<String>,
    pub typed: String,
    pub list_sel: Option<usize>,
    pub ignore_open: bool,
    pub ignore_new: String,
    pub probe_rx: Option<Arc<Mutex<Option<Vec<DriveInfo>>>>>,
}

pub fn normalize_mount_key(mount: &str) -> String {
    let trimmed = mount.trim().trim_end_matches(['\\', '/']);
    trimmed.to_uppercase()
}

pub fn classify_dos_device(drive_type: u32, dos_target: Option<&str>) -> (DriveKind, Option<String>) {
    match drive_type {
        6 => (DriveKind::Virtual, dos_target.map(str::to_string)),
        4 => (DriveKind::Network, None),
        2 => (DriveKind::Removable, None),
        5 => (DriveKind::Optical, None),
        3 => {
            if let Some(target) = dos_target {
                let lower = target.to_ascii_lowercase();
                if target.starts_with("\\??\\") && !lower.starts_with("\\??\\volume{") {
                    let clean = target.trim_start_matches("\\??\\").trim_start_matches("UNC\\");
                    let formatted = if target.to_ascii_lowercase().starts_with("\\??\\unc\\") {
                        format!("\\\\{}", clean)
                    } else {
                        clean.to_string()
                    };
                    return (DriveKind::Virtual, Some(formatted));
                }
                if ["ramdisk", "imdisk", "veracrypt", "virtualdisk", "vhd", "vmdk"]
                    .iter()
                    .any(|kw| lower.contains(kw))
                {
                    return (DriveKind::Virtual, Some(target.to_string()));
                }
            }
            (DriveKind::Local, None)
        }
        _ => (DriveKind::Local, None),
    }
}

fn format_drive_display_label(d: &DriveInfo, type_fallback: &str) -> String {
    let short_mount = d.mount.trim_end_matches('\\');
    let name = if !d.label.is_empty() {
        d.label.as_str()
    } else if let Some(target) = &d.target {
        if normalize_mount_key(target) != normalize_mount_key(short_mount) {
            target.as_str()
        } else {
            type_fallback
        }
    } else {
        type_fallback
    };
    format!("{} ({})", name, short_mount)
}

pub fn deduplicate_drives(mut drives: Vec<DriveInfo>) -> Vec<DriveInfo> {
    let mut out: Vec<DriveInfo> = Vec::with_capacity(drives.len());
    let mut index_by_key: HashMap<String, usize> = HashMap::new();
    for d in drives.drain(..) {
        let key = normalize_mount_key(&d.mount);
        if key.is_empty() {
            continue;
        }
        if let Some(&idx) = index_by_key.get(&key) {
            let existing = &mut out[idx];
            if existing.label.is_empty() && !d.label.is_empty() {
                existing.label = d.label;
            }
            if existing.target.is_none() && d.target.is_some() {
                existing.target = d.target;
            }
            if existing.total == 0 && d.total > 0 {
                existing.total = d.total;
                existing.free = d.free;
            }
            existing.online = existing.online || d.online;
        } else {
            index_by_key.insert(key, out.len());
            out.push(d);
        }
    }
    out.sort_by(|a, b| {
        let a_unc = a.mount.starts_with("\\\\");
        let b_unc = b.mount.starts_with("\\\\");
        a_unc.cmp(&b_unc).then_with(|| normalize_mount_key(&a.mount).cmp(&normalize_mount_key(&b.mount)))
    });
    out
}

#[cfg(windows)]
mod win_drives {
    use super::{classify_dos_device, deduplicate_drives, normalize_mount_key, DriveInfo, DriveKind};
    use std::collections::HashMap;
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    const SEM_FAILCRITICALERRORS: u32 = 0x0001;
    const INVALID_FILE_ATTRIBUTES: u32 = 0xFFFF_FFFF;
    const NO_ERROR: u32 = 0;
    const ERROR_MORE_DATA: u32 = 234;
    const ERROR_NO_MORE_ITEMS: u32 = 259;
    const ERROR_CONNECTION_UNAVAILABLE: u32 = 1201;
    const RESOURCE_CONNECTED: u32 = 0x0000_0001;
    const RESOURCE_REMEMBERED: u32 = 0x0000_0003;
    const RESOURCETYPE_DISK: u32 = 0x0000_0001;

    #[repr(C)]
    struct NetResourceW {
        dw_scope: u32,
        dw_type: u32,
        dw_display_type: u32,
        dw_usage: u32,
        lp_local_name: *mut u16,
        lp_remote_name: *mut u16,
        lp_comment: *mut u16,
        lp_provider: *mut u16,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(lp_root_path_name: *const u16) -> u32;
        fn QueryDosDeviceW(lp_device_name: *const u16, lp_target_path: *mut u16, ucch_max: u32) -> u32;
        fn GetVolumeInformationW(
            lp_root_path_name: *const u16,
            lp_volume_name_buffer: *mut u16,
            n_volume_name_size: u32,
            lp_volume_serial_number: *mut u32,
            lp_maximum_component_length: *mut u32,
            lp_file_system_flags: *mut u32,
            lp_file_system_name_buffer: *mut u16,
            n_file_system_name_size: u32,
        ) -> i32;
        fn GetDiskFreeSpaceExW(
            lp_directory_name: *const u16,
            lp_free_bytes_available_to_caller: *mut u64,
            lp_total_number_of_bytes: *mut u64,
            lp_total_number_of_free_bytes: *mut u64,
        ) -> i32;
        fn GetFileAttributesW(lp_file_name: *const u16) -> u32;
        fn SetThreadErrorMode(dw_new_mode: u32, lp_old_mode: *mut u32) -> i32;
    }

    #[link(name = "mpr")]
    extern "system" {
        fn WNetGetConnectionW(lp_local_name: *const u16, lp_remote_name: *mut u16, lpn_length: *mut u32) -> u32;
        fn WNetOpenEnumW(
            dw_scope: u32,
            dw_type: u32,
            dw_usage: u32,
            lp_net_resource: *mut NetResourceW,
            lph_enum: *mut *mut core::ffi::c_void,
        ) -> u32;
        fn WNetEnumResourceW(
            h_enum: *mut core::ffi::c_void,
            lpc_count: *mut u32,
            lp_buffer: *mut u8,
            lp_buffer_size: *mut u32,
        ) -> u32;
        fn WNetCloseEnum(h_enum: *mut core::ffi::c_void) -> u32;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    fn from_wide_slice(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        OsString::from_wide(&buf[..len]).to_string_lossy().to_string()
    }

    unsafe fn from_wide_ptr(ptr: *const u16) -> String {
        if ptr.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
            if len > 4096 {
                break;
            }
        }
        OsString::from_wide(std::slice::from_raw_parts(ptr, len)).to_string_lossy().to_string()
    }

    struct FailCriticalErrorsGuard {
        prev: u32,
        active: bool,
    }

    impl FailCriticalErrorsGuard {
        fn enter() -> Self {
            let mut prev = 0u32;
            let ok = unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS, &mut prev) != 0 };
            Self { prev, active: ok }
        }
    }

    impl Drop for FailCriticalErrorsGuard {
        fn drop(&mut self) {
            if self.active {
                let mut unused = 0u32;
                unsafe {
                    SetThreadErrorMode(self.prev, &mut unused);
                }
            }
        }
    }

    fn query_volume_and_space(mount: &str) -> (String, u64, u64, bool) {
        let _guard = FailCriticalErrorsGuard::enter();
        let root = if mount.ends_with('\\') { mount.to_string() } else { format!("{}\\", mount) };
        let wide = to_wide(&root);
        let mut label_buf = [0u16; 260];
        let vol_ok = unsafe {
            GetVolumeInformationW(
                wide.as_ptr(),
                label_buf.as_mut_ptr(),
                label_buf.len() as u32,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            ) != 0
        };
        let label = if vol_ok { from_wide_slice(&label_buf) } else { String::new() };
        let mut free_avail = 0u64;
        let mut total = 0u64;
        let mut free_total = 0u64;
        let space_ok = unsafe {
            GetDiskFreeSpaceExW(wide.as_ptr(), &mut free_avail, &mut total, &mut free_total) != 0
        };
        let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
        let reachable = vol_ok || space_ok || attrs != INVALID_FILE_ATTRIBUTES;
        (label, total, if space_ok { free_avail } else { 0 }, reachable)
    }

    fn query_dos_device(letter: char) -> Option<String> {
        let dev = format!("{}:", letter);
        let dev_w = to_wide(&dev);
        let mut buf = [0u16; 512];
        let n = unsafe { QueryDosDeviceW(dev_w.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) };
        if n > 0 {
            let s = from_wide_slice(&buf);
            if !s.is_empty() {
                return Some(s);
            }
        }
        None
    }

    fn query_wnet_connection(letter: char) -> (Option<String>, bool) {
        let dev = format!("{}:", letter);
        let dev_w = to_wide(&dev);
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let rc = unsafe { WNetGetConnectionW(dev_w.as_ptr(), buf.as_mut_ptr(), &mut len) };
        if rc == NO_ERROR {
            let s = from_wide_slice(&buf);
            (if s.is_empty() { None } else { Some(s) }, true)
        } else if rc == ERROR_CONNECTION_UNAVAILABLE {
            let s = from_wide_slice(&buf);
            (if s.is_empty() { None } else { Some(s) }, false)
        } else {
            (None, true)
        }
    }

    fn enum_wnet_disk(scope: u32) -> Vec<(Option<String>, String)> {
        let mut items = Vec::new();
        let mut handle: *mut core::ffi::c_void = std::ptr::null_mut();
        let rc = unsafe { WNetOpenEnumW(scope, RESOURCETYPE_DISK, 0, std::ptr::null_mut(), &mut handle) };
        if rc != NO_ERROR || handle.is_null() {
            return items;
        }
        let mut buf: Vec<u64> = vec![0u64; 2048];
        loop {
            let mut count = u32::MAX;
            let mut buf_bytes = (buf.len() * std::mem::size_of::<u64>()) as u32;
            let res = unsafe { WNetEnumResourceW(handle, &mut count, buf.as_mut_ptr() as *mut u8, &mut buf_bytes) };
            if res == ERROR_MORE_DATA {
                let needed_u64 = (buf_bytes as usize).div_ceil(std::mem::size_of::<u64>()).max(buf.len() * 2);
                buf.resize(needed_u64, 0);
                continue;
            }
            if res != NO_ERROR || count == 0 {
                let _ = ERROR_NO_MORE_ITEMS;
                break;
            }
            let slice = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const NetResourceW, count as usize) };
            for nr in slice {
                let local = unsafe { from_wide_ptr(nr.lp_local_name) };
                let remote = unsafe { from_wide_ptr(nr.lp_remote_name) };
                let local_opt = if local.trim().is_empty() { None } else { Some(local.trim().to_string()) };
                if local_opt.is_some() || remote.starts_with("\\\\") {
                    items.push((local_opt, remote));
                }
            }
        }
        unsafe {
            WNetCloseEnum(handle);
        }
        items
    }

    pub fn fast_enumerate() -> (Vec<DriveInfo>, Vec<DriveInfo>) {
        let connected = enum_wnet_disk(RESOURCE_CONNECTED);
        let remembered = enum_wnet_disk(RESOURCE_REMEMBERED);

        let mut connected_map: HashMap<String, Option<String>> = HashMap::new();
        let mut connected_unc: Vec<String> = Vec::new();
        for (local, remote) in connected {
            if let Some(loc) = local {
                let key = normalize_mount_key(&loc);
                connected_map.insert(key, if remote.is_empty() { None } else { Some(remote) });
            } else if remote.starts_with("\\\\") {
                connected_unc.push(remote);
            }
        }

        let mut remembered_map: HashMap<String, String> = HashMap::new();
        for (local, remote) in remembered {
            if let Some(loc) = local {
                if !remote.is_empty() {
                    remembered_map.insert(normalize_mount_key(&loc), remote);
                }
            }
        }

        let mask = unsafe { GetLogicalDrives() };
        let mut drives = Vec::new();
        let mut net_to_probe = Vec::new();

        for i in 0..26u32 {
            if mask & (1u32 << i) == 0 {
                continue;
            }
            let letter = (b'A' + i as u8) as char;
            let mount = format!("{}:\\", letter);
            let mount_w = to_wide(&mount);
            let dtype = unsafe { GetDriveTypeW(mount_w.as_ptr()) };
            let dos_target = query_dos_device(letter);
            let (kind, target) = classify_dos_device(dtype, dos_target.as_deref());
            let key = normalize_mount_key(&mount);

            if kind == DriveKind::Network {
                let (conn_target, conn_ok) = query_wnet_connection(letter);
                let resolved_target = conn_target
                    .or_else(|| connected_map.get(&key).cloned().flatten())
                    .or_else(|| remembered_map.get(&key).cloned());
                let is_connected = conn_ok && (connected_map.is_empty() || connected_map.contains_key(&key));
                let info = DriveInfo {
                    mount,
                    label: String::new(),
                    total: 0,
                    free: 0,
                    kind: DriveKind::Network,
                    target: resolved_target,
                    online: is_connected,
                };
                net_to_probe.push(info.clone());
                drives.push(info);
            } else {
                let (label, total, free, reachable) = query_volume_and_space(&mount);
                let online = if kind == DriveKind::Optical { reachable || total > 0 } else { true };
                drives.push(DriveInfo {
                    mount,
                    label,
                    total,
                    free,
                    kind,
                    target,
                    online,
                });
            }
        }

        for (key, remote) in remembered_map {
            if key.len() == 2 && key.ends_with(':') {
                let mount = format!("{}\\", key);
                if !drives.iter().any(|d| normalize_mount_key(&d.mount) == key) {
                    let is_conn = connected_map.contains_key(&key);
                    let info = DriveInfo {
                        mount,
                        label: String::new(),
                        total: 0,
                        free: 0,
                        kind: DriveKind::Network,
                        target: Some(remote),
                        online: is_conn,
                    };
                    net_to_probe.push(info.clone());
                    drives.push(info);
                }
            }
        }

        for unc in connected_unc {
            let key = normalize_mount_key(&unc);
            if !drives.iter().any(|d| normalize_mount_key(&d.mount) == key) {
                let share_name = unc.trim_end_matches('\\').rsplit('\\').next().unwrap_or("").to_string();
                let info = DriveInfo {
                    mount: unc.trim_end_matches('\\').to_string(),
                    label: share_name,
                    total: 0,
                    free: 0,
                    kind: DriveKind::Network,
                    target: Some(unc),
                    online: true,
                };
                net_to_probe.push(info.clone());
                drives.push(info);
            }
        }

        (deduplicate_drives(drives), net_to_probe)
    }

    pub fn probe_network_drives(items: Vec<DriveInfo>) -> Vec<DriveInfo> {
        items
            .into_iter()
            .map(|mut d| {
                let (label, total, free, reachable) = query_volume_and_space(&d.mount);
                if !label.is_empty() {
                    d.label = label;
                }
                d.total = total;
                d.free = free;
                d.online = reachable;
                d
            })
            .collect()
    }
}

impl LocationState {
    pub fn refresh(&mut self) {
        #[cfg(windows)]
        {
            let (drives, net_to_probe) = win_drives::fast_enumerate();
            self.drives = drives;
            if net_to_probe.is_empty() {
                self.probe_rx = None;
            } else {
                let slot = Arc::new(Mutex::new(None));
                let slot_bg = Arc::clone(&slot);
                self.probe_rx = Some(slot);
                std::thread::spawn(move || {
                    let probed = win_drives::probe_network_drives(net_to_probe);
                    if let Ok(mut guard) = slot_bg.lock() {
                        *guard = Some(probed);
                    }
                });
            }
        }
        #[cfg(not(windows))]
        {
            let disks = sysinfo::Disks::new_with_refreshed_list();
            let v: Vec<DriveInfo> = disks
                .list()
                .iter()
                .map(|d| {
                    let kind = match d.kind() {
                        sysinfo::DiskKind::HDD | sysinfo::DiskKind::SSD => DriveKind::Local,
                        _ => {
                            if d.is_removable() {
                                DriveKind::Removable
                            } else {
                                DriveKind::Local
                            }
                        }
                    };
                    DriveInfo {
                        mount: d.mount_point().to_string_lossy().to_string(),
                        label: d.name().to_string_lossy().to_string(),
                        total: d.total_space(),
                        free: d.available_space(),
                        kind,
                        target: None,
                        online: true,
                    }
                })
                .collect();
            self.drives = deduplicate_drives(v);
            self.probe_rx = None;
        }
        self.children.clear();
        self.loaded = true;
    }

    pub fn poll(&mut self) {
        let finished = if let Some(slot) = &self.probe_rx {
            slot.lock().ok().and_then(|mut g| g.take())
        } else {
            None
        };
        if let Some(updated_net) = finished {
            for net_info in updated_net {
                if let Some(existing) = self
                    .drives
                    .iter_mut()
                    .find(|d| normalize_mount_key(&d.mount) == normalize_mount_key(&net_info.mount))
                {
                    if !net_info.label.is_empty() {
                        existing.label = net_info.label;
                    }
                    existing.total = net_info.total;
                    existing.free = net_info.free;
                    existing.online = net_info.online;
                    if existing.target.is_none() {
                        existing.target = net_info.target;
                    }
                }
            }
            self.probe_rx = None;
        }
    }

    pub fn probing(&self) -> bool {
        self.probe_rx.is_some()
    }

    pub fn ensure(&mut self) {
        if !self.loaded {
            self.refresh();
        }
    }

    /// "DATA (D:)" style label for a drive like "D:" or UNC "\\server\share".
    pub fn drive_label(&mut self, d: &str, fallback: &str) -> String {
        self.ensure();
        let key = normalize_mount_key(d);
        for di in &self.drives {
            if normalize_mount_key(&di.mount) == key {
                return format_drive_display_label(di, fallback);
            }
        }
        d.to_string()
    }

    fn kids(&mut self, path: &str, hidden: bool) -> Vec<String> {
        if let Some(c) = self.children.get(path) {
            return c.clone();
        }
        if self
            .drives
            .iter()
            .any(|d| d.mount == path && d.kind == DriveKind::Network && !d.online)
        {
            self.children.insert(path.to_string(), Vec::new());
            return Vec::new();
        }
        let mut v = vec![];
        if let Ok(rd) = std::fs::read_dir(path) {
            for e in rd.flatten() {
                let Ok(md) = e.metadata() else { continue };
                if !md.is_dir() {
                    continue;
                }
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if !hidden && md.file_attributes() & 0x6 != 0 {
                        continue;
                    }
                }
                let _ = hidden;
                v.push(e.path().to_string_lossy().to_string());
            }
        }
        v.sort_by_key(|a| a.to_lowercase());
        self.children.insert(path.to_string(), v.clone());
        v
    }
}

pub fn add_folder(app: &mut App, path: &str) {
    let path = path.trim().trim_end_matches(['\\', '/']).to_string();
    let path = if path.len() == 2 && path.ends_with(':') { format!("{}\\", path) } else { path };
    if path.is_empty() {
        return;
    }
    if !std::path::Path::new(&path).exists() {
        app.info(&app.t("scan location"), app.t("this folder is missing or invalid"));
        return;
    }
    if app.saved.folders.iter().any(|f| f.path.eq_ignore_ascii_case(&path)) {
        app.info(&app.t("scan location"), app.t("this folder is already in the list"));
        return;
    }
    app.saved.folders.push(ScanFolder { path, ..Default::default() });
}

fn tree_node(app: &mut App, ui: &mut egui::Ui, path: &str, label: String, depth: usize, out_add: &mut Option<String>) {
    let p = app.pal();
    let expanded = app.loc.expanded.contains(path);
    let selected = app.loc.selected.as_deref() == Some(path);
    let drive_meta = if depth == 0 {
        app.loc.drives.iter().find(|d| d.mount == path).cloned()
    } else {
        None
    };
    let row_h = 24.0;
    let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), egui::Sense::click());
    if selected {
        ui.painter().rect_filled(r, 4.0, p.select);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let x = r.left() + 6.0 + depth as f32 * 16.0;
    let arrow = egui::Rect::from_min_size(egui::pos2(x, r.center().y - 6.0), egui::vec2(12.0, 12.0));
    icons::paint(ui.painter(), if expanded { Icon::ArrowDown } else { Icon::ArrowRight }, arrow, p.text_light);
    let ic = egui::Rect::from_min_size(egui::pos2(x + 16.0, r.center().y - 9.0), egui::vec2(18.0, 18.0));
    let (icon, icon_col, text_col) = if let Some(dm) = &drive_meta {
        let col = dm.kind.color(dm.online, &p);
        let tcol = if dm.online { p.text } else { p.text_light };
        (dm.kind.icon(), col, tcol)
    } else {
        (Icon::Folder, egui::Color32::from_rgb(0xF5, 0x9E, 0x0B), p.text)
    };
    icons::paint(ui.painter(), icon, ic, icon_col);
    ui.painter().with_clip_rect(r).text(egui::pos2(x + 40.0, r.center().y), egui::Align2::LEFT_CENTER, &label, egui::FontId::proportional(13.0), text_col);
    let resp = if let Some(dm) = &drive_meta {
        if dm.target.is_some() || !dm.online || dm.kind != DriveKind::Local {
            let mut tip = app.t(dm.kind.i18n_key());
            if let Some(t) = &dm.target {
                tip.push_str(&format!("\n-> {}", t));
            }
            if !dm.online {
                tip.push_str(&format!("\n[{}]", app.t("drive offline")));
            }
            resp.on_hover_text(tip)
        } else {
            resp
        }
    } else {
        resp
    };
    if resp.clicked() {
        app.loc.selected = Some(path.to_string());
        app.loc.typed = path.to_string();
        if resp.interact_pointer_pos().map(|pp| pp.x < x + 16.0).unwrap_or(false) {
            if expanded {
                app.loc.expanded.remove(path);
            } else {
                app.loc.expanded.insert(path.to_string());
            }
        }
    }
    if resp.double_clicked() {
        *out_add = Some(path.to_string());
    }
    let path_owned = path.to_string();
    resp.context_menu(|ui| {
        if ui.button(app.t("add folder")).clicked() {
            *out_add = Some(path_owned.clone());
            ui.close();
        }
        if ui.button(app.t("expand")).clicked() {
            app.loc.expanded.insert(path_owned.clone());
            ui.close();
        }
        if ui.button(app.t("show folder in windows explorer")).clicked() {
            crate::ops::open_path(std::path::Path::new(&path_owned));
            ui.close();
        }
        if ui.button(app.t("remove empty folders")).clicked() {
            app.tools.empty_root = path_owned.clone();
            app.tools_tab = 0;
            app.tab = crate::MainTab::Tools;
            ui.close();
        }
    });
    if expanded {
        let hidden = app.saved.location.show_hidden;
        let kids = app.loc.kids(path, hidden);
        for k in kids {
            let name = std::path::Path::new(&k).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| k.clone());
            tree_node(app, ui, &k, name, depth + 1, out_add);
        }
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    app.loc.ensure();
    app.loc.poll();
    let full = ui.available_rect_before_wrap();
    let lw = (full.width() * 0.34).clamp(260.0, 390.0);
    let rw = (full.width() - lw - 12.0).max(320.0);
    let enabled = !app.is_busy();

    ui.add_enabled_ui(enabled, |ui| {
        ui.horizontal_top(|ui| {
            // ----- Left: Available folders -----
            ui.vertical(|ui| {
                ui.set_width(lw);
                theme::panel_frame(&p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    theme::section_title(ui, &p, &app.t("available folders"));
                    let mut typed = app.loc.typed.clone();
                    let mut add: Option<String> = None;
                    ui.horizontal(|ui| {
                        let r = ui.add(egui::TextEdit::singleline(&mut typed).desired_width((ui.available_width() - 36.0).max(120.0)).hint_text(app.t("unc path hint")));
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            add = Some(typed.clone());
                        }
                        if theme::small_icon_button(ui, Icon::ArrowRight, p.accent, &app.t("add folder")).clicked() {
                            add = Some(typed.clone());
                        }
                    });
                    app.loc.typed = typed;
                    ui.add_space(4.0);
                    let tree_h = (full.height() - 165.0).max(180.0);
                    theme::info_frame(&p).show(ui, |ui| {
                        egui::ScrollArea::vertical().id_salt("tree").max_height(tree_h).auto_shrink([false, false]).show(ui, |ui| {
                            let drives = app.loc.drives.clone();
                            for d in drives {
                                let label = format_drive_display_label(&d, &app.t(d.kind.i18n_key()));
                                tree_node(app, ui, &d.mount, label, 0, &mut add);
                            }
                            let mut vnames: Vec<String> = app.virtuals.keys().cloned().collect();
                            vnames.sort();
                            for v in vnames {
                                let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::click());
                                if resp.hovered() {
                                    ui.painter().rect_filled(r, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
                                }
                                icons::paint(ui.painter(), Icon::Orbit, egui::Rect::from_min_size(egui::pos2(r.left() + 22.0, r.top() + 3.0), egui::vec2(18.0, 18.0)), p.accent2);
                                ui.painter().with_clip_rect(r).text(
                                    egui::pos2(r.left() + 46.0, r.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    format!("[{}] · {}", v, app.t("virtual folder badge")),
                                    egui::FontId::proportional(13.0),
                                    p.accent2,
                                );
                                if resp.double_clicked() && !app.saved.folders.iter().any(|f| f.virtual_name.as_deref() == Some(v.as_str())) {
                                    app.saved.folders.push(ScanFolder { path: format!("[{}]", v), virtual_name: Some(v.clone()), ..Default::default() });
                                }
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        let l = app.t("show hidden");
                        if ui.checkbox(&mut app.saved.location.show_hidden, l).changed() {
                            app.loc.children.clear();
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if app.loc.probing() {
                                ui.spinner();
                            }
                            if ui.small_button(app.t("refresh list")).clicked() {
                                app.loc.refresh();
                            }
                        });
                    });
                    ui.horizontal_wrapped(|ui| {
                        if theme::icon_button(ui, Icon::Plus, &app.t("add folder"), p.accent, true).clicked() {
                            if let Some(s) = app.loc.selected.clone() {
                                add = Some(s);
                            } else if let Some(d) = rfd::FileDialog::new().set_title(app.t("select folder")).pick_folder() {
                                add = Some(d.to_string_lossy().to_string());
                            }
                        }
                        if theme::icon_button(ui, Icon::Drive, &app.t("create virtual folder"), p.accent2, true).clicked() {
                            app.tab = crate::MainTab::Home;
                        }
                        if theme::icon_button(ui, Icon::Refresh, &app.t("refresh folders"), p.accent, true).clicked() {
                            app.loc.refresh();
                        }
                    });
                    if let Some(a) = add {
                        add_folder(app, &a);
                    }
                });
            });

            ui.add_space(12.0);

            // ----- Right: Folders to search + Advanced options -----
            ui.vertical(|ui| {
                ui.set_width(rw);
                egui::ScrollArea::vertical().id_salt("locright").auto_shrink([false, false]).show(ui, |ui| {
                    theme::panel_frame(&p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        theme::section_title(ui, &p, &app.t("folders to search"));
                        ui.horizontal_wrapped(|ui| {
                            if theme::icon_button(ui, Icon::Minus, &app.t("remove this folder from list"), p.removal, app.loc.list_sel.is_some()).clicked() {
                                if let Some(i) = app.loc.list_sel.take() {
                                    if i < app.saved.folders.len() {
                                        app.saved.folders.remove(i);
                                    }
                                }
                            }
                            if theme::icon_button(ui, Icon::Cancel, &app.t("clear list"), p.removal, !app.saved.folders.is_empty()).clicked() {
                                app.confirm(app.t("remove all folders from search list"), Pending::ClearPaths);
                            }
                            if theme::icon_button(ui, Icon::Refresh, &app.t("refresh list"), p.accent, true).clicked() {
                                app.saved.folders.retain(|f| f.virtual_name.is_some() || std::path::Path::new(&f.path).exists());
                                app.loc.list_sel = None;
                            }
                            let l = app.t("group drives");
                            ui.checkbox(&mut app.saved.location.group_drives, l);
                        });
                        ui.add_space(6.0);
                        folders_table(app, ui, &p);
                    });

                    ui.add_space(10.0);

                    theme::panel_frame(&p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        theme::section_title(ui, &p, &app.t("advanced search options"));
                        let l = &mut app.saved.location;
                        let lang = app.saved.settings.lang.clone();
                        let tr = |k: &str| crate::i18n::tr(&lang, k);
                        egui::Grid::new("adv").num_columns(2).spacing([28.0, 6.0]).show(ui, |ui| {
                            ui.checkbox(&mut l.skip_system, tr("skip system folders"));
                            ui.checkbox(&mut l.skip_hidden, tr("skip hidden folders"));
                            ui.end_row();
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut l.use_ignore_list, tr("use ignorelist"));
                                if ui.small_button(tr("ignore list")).clicked() {
                                    app.loc.ignore_open = !app.loc.ignore_open;
                                }
                            });
                            ui.checkbox(&mut l.dont_follow_links, tr("dont follow ntfs mountpoints and junctions"));
                            ui.end_row();
                            l.scan_zips = false;
                            ui.add_enabled(false, egui::Checkbox::new(&mut l.scan_zips, tr("scan in zips")))
                                .on_disabled_hover_text(tr("zip not opened note"));
                            ui.end_row();
                        });
                        if app.loc.ignore_open {
                            theme::laser_divider(ui, &p);
                            ui.label(theme::bold(tr("ignore list"), 14.0));
                            let mut remove = None;
                            for (i, s) in app.saved.settings.ignore_list.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    if ui.small_button("✕").clicked() {
                                        remove = Some(i);
                                    }
                                    ui.label(s);
                                });
                            }
                            if let Some(i) = remove {
                                app.saved.settings.ignore_list.remove(i);
                            }
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut app.loc.ignore_new).desired_width(280.0).hint_text(tr("enter or paste a folder name")));
                                if ui.button(tr("add")).clicked() && !app.loc.ignore_new.trim().is_empty() {
                                    let v = app.loc.ignore_new.trim().to_string();
                                    app.saved.settings.ignore_list.push(v);
                                    app.loc.ignore_new.clear();
                                }
                            });
                        }
                    });
                });
            });
        });
    });
}

fn folders_table(app: &mut App, ui: &mut egui::Ui, p: &theme::Palette) {
    egui::ScrollArea::horizontal().id_salt("scan-folder-columns").show(ui, |ui| {
        folder_columns(app, ui, p);
    });
}

fn folder_columns(app: &mut App, ui: &mut egui::Ui, p: &theme::Palette) {
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    let cols = [tr("folder name"), tr("status"), tr("protected"), tr("scan subfolders"), tr("find duplicates"), tr("find uniques")];
    let mut widths = [0.0f32, 96.0, 80.0, 110.0, 160.0, 110.0];
    let font = egui::FontId::new(13.0, theme::bold_family());
    for (width, caption) in widths[1..].iter_mut().zip(&cols[1..]) {
        let text_width = ui.painter().layout_no_wrap(caption.clone(), font.clone(), p.text).size().x;
        *width = width.max(text_width + 16.0);
    }
    let fixed: f32 = widths.iter().sum();
    let w0 = (ui.available_width() - fixed - 10.0).max(160.0);
    let table_width = w0 + fixed + 10.0;
    ui.set_min_width(table_width);

    let (hr, _) = ui.allocate_exact_size(egui::vec2(table_width, 28.0), egui::Sense::hover());
    ui.painter().rect_filled(hr, 4.0, p.panel_alt);
    let mut x = hr.left() + 6.0;
    for (i, c) in cols.iter().enumerate() {
        let w = if i == 0 { w0 } else { widths[i] };
        ui.painter().text(egui::pos2(x, hr.center().y), egui::Align2::LEFT_CENTER, c, font.clone(), p.text);
        x += w;
    }

    let drive_key = |f: &ScanFolder| {
        if let Some(vn) = &f.virtual_name {
            format!("V:{}", vn.to_uppercase())
        } else {
            crate::scan::drive_of(&f.path).to_uppercase()
        }
    };
    let mut order: Vec<usize> = (0..app.saved.folders.len()).collect();
    if app.saved.location.group_drives {
        order.sort_by_key(|&i| drive_key(&app.saved.folders[i]));
    }

    egui::ScrollArea::vertical().id_salt("ftable").max_height(260.0).auto_shrink([false, true]).show(ui, |ui| {
        if app.saved.folders.is_empty() {
            ui.add_space(28.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(tr("add folders to search here")).size(14.5).color(p.text_light));
            });
            ui.add_space(28.0);
            return;
        }
        let mut last_drive = String::new();
        for i in order {
            let dk = drive_key(&app.saved.folders[i]);
            if app.saved.location.group_drives && dk != last_drive {
                last_drive = dk.clone();
                if let Some(vn) = &app.saved.folders[i].virtual_name {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                        icons::paint(ui.painter(), Icon::Orbit, r, p.accent2);
                        ui.label(theme::bold(format!("[{}]", vn), 13.0).color(p.accent2));
                        theme::badge_pill(ui, &tr("virtual folder badge"), p.accent2, p.accent2.linear_multiply(0.16), p.accent2);
                    });
                } else {
                    let drive = crate::scan::drive_of(&app.saved.folders[i].path);
                    let info = app.loc.drives.iter().find(|d| normalize_mount_key(&d.mount) == normalize_mount_key(&drive)).cloned();
                    let fallback = app.t("local disk");
                    let label = app.loc.drive_label(&drive, &fallback);
                    ui.horizontal(|ui| {
                        let icon = info.as_ref().map(|d| d.kind.icon()).unwrap_or(Icon::Drive);
                        let icon_col = info.as_ref().map(|d| d.kind.color(d.online, p)).unwrap_or(p.accent);
                        let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                        icons::paint(ui.painter(), icon, r, icon_col);
                        ui.label(theme::bold(label, 13.0));
                        if let Some(d) = info {
                            if d.kind != DriveKind::Local {
                                theme::badge_pill(ui, &tr(d.kind.i18n_key()), icon_col, icon_col.linear_multiply(0.16), icon_col);
                            }
                            if !d.online {
                                theme::badge_pill(ui, &tr("drive offline"), p.removal, p.removal.linear_multiply(0.16), p.removal);
                            }
                            if d.total > 0 {
                                let used_frac = d.total.saturating_sub(d.free) as f32 / d.total as f32;
                                let bar_col = if used_frac > 0.9 { p.removal } else if used_frac > 0.75 { p.warning } else { icon_col };
                                motion::orbital_bar(ui, p, used_frac, 90.0, 7.0, bar_col);
                                ui.label(RichText::new(format!("{} {}", tr("free space"), format_size(d.free))).small().color(p.text_light));
                            }
                        }
                    });
                }
            }
            let f = app.saved.folders[i].clone();
            let sel = app.loc.list_sel == Some(i);
            let (r, resp) = ui.allocate_exact_size(egui::vec2(table_width, 28.0), egui::Sense::click());
            if sel {
                ui.painter().rect_filled(r, 4.0, p.select);
            }
            if resp.clicked() {
                app.loc.list_sel = Some(i);
            }
            let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
            cui.add_space(6.0);
            let name_col = if !f.included { p.text_light } else { p.text };
            let txt = if f.find.is_master() { theme::bold(&f.path, 13.0).color(name_col) } else { RichText::new(&f.path).color(name_col) };
            let icon = if f.virtual_name.is_some() { Icon::Orbit } else { Icon::Folder };
            let (ir, _) = cui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
            icons::paint(cui.painter(), icon, ir, if f.virtual_name.is_some() { p.accent2 } else { egui::Color32::from_rgb(0xF5, 0x9E, 0x0B) });
            cui.add_sized(egui::vec2(w0 - 30.0, 20.0), egui::Label::new(txt).truncate());
            let ff = &mut app.saved.folders[i];
            egui::ComboBox::from_id_salt(("st", i)).width(widths[1] - 12.0).selected_text(if ff.included { tr("included") } else { tr("excluded") }).show_ui(&mut cui, |ui| {
                ui.selectable_value(&mut ff.included, true, tr("included"));
                ui.selectable_value(&mut ff.included, false, tr("excluded"));
            });
            cui.add_space(26.0);
            cui.add_sized(egui::vec2(widths[2] - 26.0, 20.0), egui::Checkbox::without_text(&mut ff.protected));
            cui.add_space(34.0);
            cui.add_sized(egui::vec2(widths[3] - 34.0, 20.0), egui::Checkbox::without_text(&mut ff.subfolders));
            egui::ComboBox::from_id_salt(("fd", i)).width(widths[4] - 12.0).selected_text(tr(ff.find.key())).show_ui(&mut cui, |ui| {
                for v in FindDupes::ALL {
                    ui.selectable_value(&mut ff.find, v, tr(v.key()));
                }
            });
            cui.add_space(28.0);
            cui.add(egui::Checkbox::without_text(&mut ff.show_remaining));
            resp.context_menu(|ui| {
                let ff = &mut app.saved.folders[i];
                if ui.button(if ff.find.is_master() { tr("not a master folder") } else { tr("set as master folder") }).clicked() {
                    ff.find = if ff.find.is_master() { FindDupes::Yes } else { FindDupes::Master };
                    ui.close();
                }
                if ui.button(if ff.protected { tr("unprotect folder") } else { tr("protect folder") }).clicked() {
                    ff.protected = !ff.protected;
                    ui.close();
                }
                if ui.button(if ff.included { tr("exclude folder") } else { tr("include selected folder") }).clicked() {
                    ff.included = !ff.included;
                    ui.close();
                }
                if ui.button(tr("show folder in windows explorer")).clicked() {
                    crate::ops::open_path(std::path::Path::new(&ff.path));
                    ui.close();
                }
            });
        }
    });

    let paths: Vec<String> = app.saved.folders.iter().filter(|f| f.virtual_name.is_none()).map(|f| f.path.to_lowercase().trim_end_matches('\\').to_string()).collect();
    let nested = paths.iter().enumerate().any(|(i, a)| paths.iter().enumerate().any(|(j, b)| i != j && b.starts_with(&format!("{}\\", a))));
    if nested {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
            icons::paint(ui.painter(), Icon::Info, r, p.accent);
            ui.label(RichText::new(tr("nested folder note")).small().color(p.text_light));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_subst_and_unc_virtual_drives() {
        assert_eq!(
            classify_dos_device(3, Some(r"\??\D:\Projects\Work")),
            (DriveKind::Virtual, Some(r"D:\Projects\Work".to_string()))
        );
        assert_eq!(
            classify_dos_device(3, Some(r"\??\UNC\nas01\backups")),
            (DriveKind::Virtual, Some(r"\\nas01\backups".to_string()))
        );
        assert_eq!(
            classify_dos_device(3, Some(r"\??\Volume{1234-5678}")),
            (DriveKind::Local, None)
        );
        assert_eq!(
            classify_dos_device(3, Some(r"\Device\HarddiskVolume3")),
            (DriveKind::Local, None)
        );
    }

    #[test]
    fn classify_ramdisk_network_removable_optical() {
        assert_eq!(
            classify_dos_device(6, Some(r"\Device\Ramdisk0")),
            (DriveKind::Virtual, Some(r"\Device\Ramdisk0".to_string()))
        );
        assert_eq!(
            classify_dos_device(3, Some(r"\Device\ImDisk0")),
            (DriveKind::Virtual, Some(r"\Device\ImDisk0".to_string()))
        );
        assert_eq!(classify_dos_device(4, None), (DriveKind::Network, None));
        assert_eq!(classify_dos_device(2, None), (DriveKind::Removable, None));
        assert_eq!(classify_dos_device(5, None), (DriveKind::Optical, None));
    }

    #[test]
    fn deduplicate_merges_and_sorts_unc_last() {
        let input = vec![
            DriveInfo {
                mount: r"\\nas\media\".to_string(),
                label: "media".to_string(),
                total: 0,
                free: 0,
                kind: DriveKind::Network,
                target: Some(r"\\nas\media".to_string()),
                online: true,
            },
            DriveInfo {
                mount: r"Z:\".to_string(),
                label: String::new(),
                total: 0,
                free: 0,
                kind: DriveKind::Network,
                target: None,
                online: false,
            },
            DriveInfo {
                mount: "z:".to_string(),
                label: "OfficeShare".to_string(),
                total: 1000,
                free: 400,
                kind: DriveKind::Network,
                target: Some(r"\\srv\office".to_string()),
                online: true,
            },
            DriveInfo {
                mount: r"C:\".to_string(),
                label: "Windows".to_string(),
                total: 500,
                free: 100,
                kind: DriveKind::Local,
                target: None,
                online: true,
            },
        ];
        let out = deduplicate_drives(input);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].mount, r"C:\");
        assert_eq!(out[1].mount, r"Z:\");
        assert_eq!(out[1].label, "OfficeShare");
        assert_eq!(out[1].target.as_deref(), Some(r"\\srv\office"));
        assert_eq!(out[1].total, 1000);
        assert!(out[1].online);
        assert_eq!(out[2].mount, r"\\nas\media\");
    }
}
