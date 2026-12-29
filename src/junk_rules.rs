//! What the junk cleaner knows about. Every folder is declared here; nothing is guessed.

use crate::junk::{Filter, ALL};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Base {
    Local,
    Roaming,
    Home,
    Windows,
    SystemDrive,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level {
    Basic,
    Deep,
    Advanced,
}

pub struct Target {
    pub base: Base,
    pub pattern: &'static str,
    pub filter: Filter,
}

#[derive(PartialEq, Clone, Copy)]
pub enum Special {
    RecycleBin,
    ComponentStore,
    WindowsOld,
    RestorePoints,
    Hibernation,
}

pub enum Kind {
    Files(&'static [Target]),
    Special(Special),
}

pub struct Item {
    /// An i18n key, or a product name shown as it is.
    pub name: &'static str,
    pub level: Level,
    pub admin: bool,
    /// An i18n key saying what cleaning it costs; empty when nothing noticeable.
    pub note: &'static str,
    /// Executables that hold these files while running.
    pub process: &'static [&'static str],
    pub kind: Kind,
}

const DAY: Duration = Duration::from_secs(24 * 3600);
const OLD: Filter = Filter { min_age: DAY, ..ALL };

const fn t(base: Base, pattern: &'static str) -> Target {
    Target { base, pattern, filter: ALL }
}
const fn old(base: Base, pattern: &'static str) -> Target {
    Target { base, pattern, filter: OLD }
}
const fn only(base: Base, pattern: &'static str, names: &'static [&'static str]) -> Target {
    Target { base, pattern, filter: Filter { names, recurse: false, ..ALL } }
}

const fn item(name: &'static str, level: Level, note: &'static str, process: &'static [&'static str], targets: &'static [Target]) -> Item {
    Item { name, level, admin: false, note, process, kind: Kind::Files(targets) }
}
const fn system(name: &'static str, level: Level, note: &'static str, targets: &'static [Target]) -> Item {
    Item { name, level, admin: true, note, process: &[], kind: Kind::Files(targets) }
}
const fn special(name: &'static str, level: Level, admin: bool, note: &'static str, what: Special) -> Item {
    Item { name, level, admin, note, process: &[], kind: Kind::Special(what) }
}

/// The folders a Chromium-based program rebuilds by itself, under `$dir`.
macro_rules! chromium {
    ($base:ident, $dir:literal) => {
        [
            t(Base::$base, concat!($dir, "/Cache")),
            t(Base::$base, concat!($dir, "/Code Cache")),
            t(Base::$base, concat!($dir, "/GPUCache")),
            t(Base::$base, concat!($dir, "/DawnCache")),
            t(Base::$base, concat!($dir, "/DawnGraphiteCache")),
            t(Base::$base, concat!($dir, "/DawnWebGPUCache")),
        ]
    };
}

macro_rules! browser {
    ($dir:literal) => {
        &[
            t(Base::Local, concat!($dir, "/*/Cache")),
            t(Base::Local, concat!($dir, "/*/Code Cache")),
            t(Base::Local, concat!($dir, "/*/GPUCache")),
            t(Base::Local, concat!($dir, "/*/DawnGraphiteCache")),
            t(Base::Local, concat!($dir, "/*/DawnWebGPUCache")),
            t(Base::Local, concat!($dir, "/ShaderCache")),
            t(Base::Local, concat!($dir, "/GrShaderCache")),
        ]
    };
}

/// Logs on top of the Chromium folders, for desktop apps built on it.
macro_rules! electron {
    ($base:ident, $dir:literal) => {{
        const C: [Target; 6] = chromium!($base, $dir);
        const L: Target = old(Base::$base, concat!($dir, "/logs"));
        &[C[0], C[1], C[2], C[3], C[4], C[5], L]
    }};
}

impl Clone for Target {
    fn clone(&self) -> Self {
        *self
    }
}
impl Copy for Target {}

use Level::{Advanced, Basic, Deep};

pub const ITEMS: &[Item] = &[
    // Basic
    item("junk user temp", Basic, "", &[], &[old(Base::Local, "Temp")]),
    item("Google Chrome", Basic, "", &["chrome.exe"], browser!("Google/Chrome/User Data")),
    item("Microsoft Edge", Basic, "", &["msedge.exe"], browser!("Microsoft/Edge/User Data")),
    item("Cốc Cốc", Basic, "", &["browser.exe"], browser!("CocCoc/Browser/User Data")),
    item("Brave", Basic, "", &["brave.exe"], browser!("BraveSoftware/Brave-Browser/User Data")),
    item("Firefox", Basic, "", &["firefox.exe"], &[t(Base::Local, "Mozilla/Firefox/Profiles/*/cache2")]),
    item("Opera", Basic, "", &["opera.exe"], &[t(Base::Local, "Opera Software/Opera Stable/Cache"), t(Base::Local, "Opera Software/Opera GX Stable/Cache")]),
    item("junk crash reports", Basic, "", &[], &[t(Base::Local, "CrashDumps"), t(Base::Local, "Microsoft/Windows/WER/ReportArchive"), t(Base::Local, "Microsoft/Windows/WER/ReportQueue")]),
    item("junk thumbnails", Basic, "", &[], &[only(Base::Local, "Microsoft/Windows/Explorer", &["thumbcache_*.db", "iconcache_*.db"])]),
    // AI applications
    item("Claude Desktop", Deep, "note keeps chats", &["claude.exe"], &[
        t(Base::Roaming, "Claude/Cache"),
        t(Base::Roaming, "Claude/Code Cache"),
        t(Base::Roaming, "Claude/GPUCache"),
        old(Base::Roaming, "Claude/logs"),
        t(Base::Local, "Claude-Data/*/Cache"),
        t(Base::Local, "Claude-Data/*/Code Cache"),
        t(Base::Local, "Claude-Data/*/GPUCache"),
        old(Base::Local, "Claude-Data/*/logs"),
        t(Base::Local, "Packages/Claude_*/LocalCache/Roaming/Claude/Cache"),
        t(Base::Local, "Packages/Claude_*/LocalCache/Roaming/Claude/Code Cache"),
    ]),
    item("ChatGPT Desktop", Deep, "note keeps chats", &["ChatGPT.exe"], &[
        t(Base::Local, "Packages/OpenAI.ChatGPT-Desktop_*/LocalCache/Roaming/ChatGPT/Cache"),
        t(Base::Local, "Packages/OpenAI.ChatGPT-Desktop_*/LocalCache/Roaming/ChatGPT/Code Cache"),
        t(Base::Local, "Packages/OpenAI.ChatGPT-Desktop_*/LocalCache/Roaming/ChatGPT/GPUCache"),
    ]),
    item("Claude Code", Deep, "note keeps chats", &[], &[old(Base::Home, ".claude/debug"), old(Base::Home, ".claude/shell-snapshots"), old(Base::Local, "claude-cli-nodejs/Cache")]),
    item("Codex CLI", Deep, "note keeps chats", &[], &[old(Base::Home, ".codex/log")]),
    item("Cursor", Deep, "note keeps settings", &["Cursor.exe"], electron!(Roaming, "Cursor")),
    item("Cursor (updates)", Deep, "note downloads again", &["Cursor.exe"], &[old(Base::Local, "cursor-updater")]),
    item("Windsurf", Deep, "note keeps settings", &["Windsurf.exe"], electron!(Roaming, "Windsurf")),
    item("Visual Studio Code", Deep, "note keeps settings", &["Code.exe"], &[
        t(Base::Roaming, "Code/Cache"),
        t(Base::Roaming, "Code/Code Cache"),
        t(Base::Roaming, "Code/GPUCache"),
        t(Base::Roaming, "Code/CachedData"),
        t(Base::Roaming, "Code/CachedExtensionVSIXs"),
        old(Base::Roaming, "Code/logs"),
    ]),
    item("Ollama (logs)", Deep, "", &[], &[Target { base: Base::Local, pattern: "Ollama", filter: Filter { names: &["*.log"], recurse: false, min_age: DAY } }]),
    item("LM Studio (logs)", Deep, "", &[], &[old(Base::Roaming, "LM Studio/logs")]),
    // Chat, media, games
    item("Zalo", Deep, "note old chat media", &["Zalo.exe"], &chromium!(Roaming, "ZaloData")),
    item("Telegram", Deep, "note downloads again", &["Telegram.exe"], &[t(Base::Roaming, "Telegram Desktop/tdata/user_data*/cache"), t(Base::Roaming, "Telegram Desktop/tdata/user_data*/media_cache")]),
    item("Discord", Deep, "note downloads again", &["Discord.exe"], &chromium!(Roaming, "discord")),
    item("Slack", Deep, "note downloads again", &["slack.exe"], electron!(Roaming, "Slack")),
    item("Microsoft Teams", Deep, "note downloads again", &["ms-teams.exe"], &[
        t(Base::Local, "Packages/MSTeams_*/LocalCache/Microsoft/MSTeams/EBWebView/*/Cache"),
        t(Base::Local, "Packages/MSTeams_*/LocalCache/Microsoft/MSTeams/EBWebView/*/Code Cache"),
    ]),
    item("Zoom (logs)", Deep, "", &[], &[old(Base::Roaming, "Zoom/logs")]),
    item("CapCut", Deep, "note downloads again", &["CapCut.exe"], &[t(Base::Local, "CapCut/User Data/Cache")]),
    item("Adobe Media Cache", Deep, "note rebuilt slowly", &["Adobe Premiere Pro.exe", "AfterFX.exe"], &[t(Base::Roaming, "Adobe/Common/Media Cache"), t(Base::Roaming, "Adobe/Common/Media Cache Files")]),
    item("Spotify", Deep, "note offline music", &["Spotify.exe"], &[t(Base::Local, "Spotify/Data"), t(Base::Local, "Spotify/Browser/Cache")]),
    item("Steam", Deep, "", &["steam.exe"], &[t(Base::Local, "Steam/htmlcache")]),
    item("Epic Games Launcher", Deep, "", &["EpicGamesLauncher.exe"], &[t(Base::Local, "EpicGamesLauncher/Saved/webcache*")]),
    // Developer caches
    item("npm", Deep, "note downloads again", &[], &[t(Base::Local, "npm-cache")]),
    item("pip", Deep, "note downloads again", &[], &[t(Base::Local, "pip/cache")]),
    item("uv", Deep, "note downloads again", &[], &[t(Base::Local, "uv/cache")]),
    item("NuGet", Deep, "note downloads again", &[], &[t(Base::Local, "NuGet/v3-cache")]),
    item("Cargo", Deep, "note downloads again", &["cargo.exe"], &[t(Base::Home, ".cargo/registry/cache")]),
    item("Gradle", Deep, "note downloads again", &["java.exe"], &[t(Base::Home, ".gradle/caches")]),
    item("JetBrains", Deep, "note rebuilt slowly", &["idea64.exe", "studio64.exe"], &[t(Base::Local, "JetBrains/*/caches")]),
    // Windows
    item("junk graphics cache", Deep, "note first launch slow", &[], &[
        t(Base::Local, "D3DSCache"),
        t(Base::Local, "NVIDIA/DXCache"),
        t(Base::Local, "NVIDIA/GLCache"),
        t(Base::Local, "AMD/DxCache"),
        t(Base::Local, "AMD/DxcCache"),
        t(Base::Local, "AMD/GLCache"),
    ]),
    item("junk internet cache", Deep, "", &[], &[t(Base::Local, "Microsoft/Windows/INetCache")]),
    special("junk recycle bin", Deep, false, "note no restore", Special::RecycleBin),
    system("junk windows temp", Deep, "", &[old(Base::Windows, "Temp")]),
    system("junk windows logs", Deep, "note less debugging", &[old(Base::Windows, "Logs/CBS"), old(Base::Windows, "Logs/DISM")]),
    system("junk memory dumps", Deep, "note less debugging", &[t(Base::Windows, "Minidump"), only(Base::SystemDrive, "Windows", &["MEMORY.DMP"])]),
    system("junk windows update", Deep, "note downloads again", &[t(Base::Windows, "SoftwareDistribution/Download")]),
    system("junk delivery optimization", Deep, "note downloads again", &[t(Base::Windows, "ServiceProfiles/NetworkService/AppData/Local/Microsoft/Windows/DeliveryOptimization/Cache")]),
    // Advanced
    item("junk ai models", Advanced, "note models again", &[], &[t(Base::Home, ".cache/huggingface/hub"), t(Base::Home, ".cache/huggingface/xet"), t(Base::Home, ".cache/torch/hub")]),
    system("junk prefetch", Advanced, "note slower start", &[only(Base::Windows, "Prefetch", &["*.pf"])]),
    special("junk component store", Advanced, true, "note takes long", Special::ComponentStore),
    special("junk windows old", Advanced, true, "note no rollback", Special::WindowsOld),
    special("junk restore points", Advanced, true, "note fewer restore points", Special::RestorePoints),
    special("junk hibernation", Advanced, true, "note no hibernation", Special::Hibernation),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn targets() -> impl Iterator<Item = (&'static Item, &'static Target)> {
        ITEMS.iter().flat_map(|i| match i.kind {
            Kind::Files(list) => list.iter().map(|t| (i, t)).collect::<Vec<_>>(),
            Kind::Special(_) => Vec::new(),
        })
    }

    #[test]
    fn system_folders_are_exactly_the_ones_needing_admin() {
        for (item, target) in targets() {
            let system = matches!(target.base, Base::Windows | Base::SystemDrive);
            assert_eq!(item.admin, system, "{}: {}", item.name, target.pattern);
        }
    }

    #[test]
    fn no_folder_that_holds_personal_data() {
        const PRECIOUS: [&str; 14] = ["History", "Cookies", "Login Data", "Local Storage", "IndexedDB", "Session Storage", "Network", "projects", "sessions", "models", "User", "workspaceStorage", "Default", "tdata"];
        for (item, target) in targets() {
            let last = target.pattern.rsplit('/').next().unwrap();
            assert!(!PRECIOUS.iter().any(|p| p.eq_ignore_ascii_case(last)), "{}: {}", item.name, target.pattern);
        }
    }

    #[test]
    fn every_pattern_is_a_plain_path_below_its_base() {
        for (item, target) in targets() {
            let ok = target.pattern.split('/').all(|p| !p.is_empty() && p != "." && p != "..");
            assert!(ok && !target.pattern.starts_with('*') && !target.pattern.contains(':'), "{}: {}", item.name, target.pattern);
        }
    }

    #[test]
    fn names_are_unique_and_every_key_is_translated() {
        let mut seen = std::collections::HashSet::new();
        for item in ITEMS {
            assert!(seen.insert(item.name), "{}", item.name);
            for key in [item.name, item.note] {
                if key.starts_with("junk ") || key.starts_with("note ") {
                    assert_ne!(crate::i18n::tr("vi", key), key);
                    assert_ne!(crate::i18n::tr("en", key), key);
                }
            }
        }
    }
}
