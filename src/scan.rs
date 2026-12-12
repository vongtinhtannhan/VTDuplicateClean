//! The scanning engine: discover files, apply filters, match duplicates, build groups.

use crate::hashing;
use crate::media;
use crate::model::*;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type BatchHashEntry = (usize, Option<(String, bool)>);

const MAX_CACHE_ENTRIES: usize = 50_000;

fn cpu_worker_count() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(2, 16)
}

fn io_worker_count() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(2, 4)
}

#[derive(Default, Clone)]
pub struct Progress {
    pub stage: &'static str,
    pub files_found: usize,
    pub folders_found: usize,
    pub hashes: usize,
    pub quick_hashes: usize,
    pub metrics: usize,
    pub to_process: usize,
    pub processed: usize,
    pub bytes_found: u64,
    pub bytes_processed: u64,
    pub files_per_sec: f64,
    pub bytes_per_sec: f64,
    pub peak_files_per_sec: f64,
    pub peak_bytes_per_sec: f64,
    pub eta_secs: Option<f64>,
    pub rate_history: Vec<f32>,
    pub io_history: Vec<f32>,
    pub current: String,
    pub finished: bool,
    pub cancelled: bool,
    pub result: Option<ScanResult>,
    pub log: Vec<String>,
    pub type_counts: HashMap<String, usize>,
}

#[derive(Default, Clone)]
pub struct ProgressSnapshot {
    pub stage: &'static str,
    pub files_found: usize,
    pub folders_found: usize,
    pub hashes: usize,
    pub quick_hashes: usize,
    pub metrics: usize,
    pub to_process: usize,
    pub processed: usize,
    pub bytes_found: u64,
    pub bytes_processed: u64,
    pub files_per_sec: f64,
    pub bytes_per_sec: f64,
    pub peak_files_per_sec: f64,
    pub peak_bytes_per_sec: f64,
    pub eta_secs: Option<f64>,
    pub rate_history: Vec<f32>,
    pub io_history: Vec<f32>,
    pub current: String,
}

impl Progress {
    pub fn snapshot(&self) -> ProgressSnapshot {
        ProgressSnapshot {
            stage: self.stage,
            files_found: self.files_found,
            folders_found: self.folders_found,
            hashes: self.hashes,
            quick_hashes: self.quick_hashes,
            metrics: self.metrics,
            to_process: self.to_process,
            processed: self.processed,
            bytes_found: self.bytes_found,
            bytes_processed: self.bytes_processed,
            files_per_sec: self.files_per_sec,
            bytes_per_sec: self.bytes_per_sec,
            peak_files_per_sec: self.peak_files_per_sec,
            peak_bytes_per_sec: self.peak_bytes_per_sec,
            eta_secs: self.eta_secs,
            rate_history: self.rate_history.clone(),
            io_history: self.io_history.clone(),
            current: self.current.clone(),
        }
    }
}

pub struct ScanJob {
    pub progress: Arc<Mutex<Progress>>,
    pub cancel: Arc<AtomicBool>,
    pub pause: Arc<AtomicBool>,
    pub started: Instant,
    pub paused_total: Duration,
    pub paused_at: Option<Instant>,
}

impl ScanJob {
    pub fn elapsed(&self) -> Duration {
        let mut e = self.started.elapsed().saturating_sub(self.paused_total);
        if let Some(p) = self.paused_at {
            e = e.saturating_sub(p.elapsed());
        }
        e
    }
}

pub struct ScanInput {
    pub lang: String,
    pub criteria: Criteria,
    pub folders: Vec<ScanFolder>,
    pub location: LocationOptions,
    pub ignore_list: Vec<String>,
    pub virtuals: HashMap<String, VirtualFolder>,
    pub find_dup_folders: bool,
    pub hash_cache: Option<PathBuf>,
}

pub fn start(input: ScanInput, ctx: eframe::egui::Context) -> ScanJob {
    let progress = Arc::new(Mutex::new(Progress { stage: "discovering files", ..Default::default() }));
    let cancel = Arc::new(AtomicBool::new(false));
    let pause = Arc::new(AtomicBool::new(false));
    let (p, c, pa) = (progress.clone(), cancel.clone(), pause.clone());
    std::thread::spawn(move || {
        let t0 = Instant::now();
        let mut eng = Engine {
            input,
            p: p.clone(),
            cancel: c.clone(),
            pause: pa,
            ctx: ctx.clone(),
            cache: HashMap::new(),
            cache_used: HashSet::new(),
            cache_dirty: false,
            paused_ms: AtomicU64::new(0),
            speed: Mutex::new(SpeedTracker::new(t0)),
        };
        eng.load_cache();
        let res = eng.run();
        if res.is_some() {
            eng.save_cache();
        }
        let active_secs = t0
            .elapsed()
            .saturating_sub(Duration::from_millis(eng.paused_ms.load(Ordering::Relaxed)))
            .as_secs_f64();
        let mut g = p.lock().unwrap();
        match res {
            Some(mut r) => {
                r.seconds = active_secs;
                r.bytes_processed = g.bytes_processed;
                g.result = Some(r);
            }
            None => g.cancelled = true,
        }
        g.finished = true;
        drop(g);
        ctx.request_repaint();
    });
    ScanJob { progress, cancel, pause, started: Instant::now(), paused_total: Duration::ZERO, paused_at: None }
}

/// Run a scan synchronously without a GUI window (used by CLI `--scan`).
pub fn run_headless(input: ScanInput) -> Option<ScanResult> {
    let ctx = eframe::egui::Context::default();
    let job = start(input, ctx);
    loop {
        if job.progress.lock().unwrap().finished {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let res = job.progress.lock().unwrap().result.clone();
    res
}

/// Simple wildcard match (`*` and `?`), case-insensitive.
pub fn wildcard(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

pub fn split_patterns(s: &str) -> Vec<String> {
    s.split([';', ','])
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

/// Remove "Copy" suffixes such as " - Copy", " - Copy (2)", " (1)".
pub fn strip_copy_suffix(stem: &str) -> String {
    static SUFFIX: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static PREFIX: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let suffix = SUFFIX.get_or_init(|| {
        regex::Regex::new(r"(?i)(\s*-\s*copy(\s*\(\d+\))?|\s*\(\d+\)|\s+copy(\s+\d+)?|^copy of\s+)+$").unwrap()
    });
    let prefix = PREFIX.get_or_init(|| regex::Regex::new(r"(?i)^copy( \(\d+\))? of ").unwrap());
    let stem = suffix.replace(stem, "");
    prefix.replace(&stem, "").trim().to_string()
}

pub fn text_similar(a: &str, b: &str, tolerance: u32) -> bool {
    if a == b {
        return true;
    }
    let len = a.chars().count().max(b.chars().count()).max(1);
    let allowed = edit_limit(len, tolerance);
    strsim::levenshtein(a, b) as u32 <= allowed
}

fn edit_limit(len: usize, tolerance: u32) -> u32 {
    (len.div_ceil(10).min(u32::MAX as usize) as u32).saturating_mul(tolerance)
}

const LONG_NAME_THRESHOLD: usize = 512;
const SHORT_EDIT_BUDGET: usize = 8;

struct NameKey {
    chars: Vec<char>,
    bigrams: [u64; 4],
    dominant: Option<(char, usize)>,
}

impl NameKey {
    fn new(name: &str) -> Self {
        let chars: Vec<char> = name.chars().collect();
        let mut bigrams = [0; 4];
        for pair in chars.windows(2) {
            let pair_key = (pair[0] as u32).wrapping_mul(0x9e3779b9) ^ (pair[1] as u32).wrapping_mul(0x85ebca6b);
            let bin = (pair_key.wrapping_mul(0xc2b2ae35) >> 24) as usize;
            bigrams[bin / 64] |= 1 << (bin % 64);
        }
        let dominant = if chars.len() > LONG_NAME_THRESHOLD {
            let mut counts = HashMap::new();
            for &ch in &chars {
                *counts.entry(ch).or_insert(0) += 1;
            }
            counts.into_iter().max_by_key(|&(ch, count)| (count, ch))
        } else {
            None
        };
        Self { chars, bigrams, dominant }
    }

    fn similar(&self, other: &Self, tolerance: u32, scratch: &mut EditRows) -> bool {
        let a = &self.chars;
        let b = &other.chars;
        let max_len = a.len().max(b.len());
        let limit = edit_limit(max_len.max(1), tolerance) as usize;
        if a.len().abs_diff(b.len()) > limit {
            return false;
        }
        if limit >= max_len || a == b {
            return true;
        }
        if limit == 0 {
            return false;
        }

        // One edit can remove at most two distinct adjacent pairs, and can add at
        // most two. Hash collisions only reduce the number of bits that differ.
        let missing = |left: &[u64; 4], right: &[u64; 4]| {
            left.iter().zip(right).map(|(&l, &r)| (l & !r).count_ones()).sum::<u32>() as usize
        };
        let max_missing = limit.saturating_mul(2);
        if missing(&self.bigrams, &other.bigrams) > max_missing
            || missing(&other.bigrams, &self.bigrams) > max_missing
        {
            return false;
        }
        // An edit removes or adds at most one occurrence of a given character.
        if let (Some((left, left_count)), Some((right, right_count))) = (self.dominant, other.dominant) {
            if left == right {
                if left_count.abs_diff(right_count) > limit {
                    return false;
                }
            } else if (left_count > limit && b.iter().filter(|&&ch| ch == left).count() < left_count - limit)
                || (right_count > limit && a.iter().filter(|&&ch| ch == right).count() < right_count - limit)
            {
                return false;
            }
        }
        // Shared ends cannot change the edit distance. Keep the tolerance
        // computed from the original names while narrowing the comparison.
        let prefix = a.iter().zip(b).take_while(|(left, right)| left == right).count();
        let a = &a[prefix..];
        let b = &b[prefix..];
        let suffix = a.iter().rev().zip(b.iter().rev())
            .take_while(|(left, right)| left == right).count();
        let a = &a[..a.len() - suffix];
        let b = &b[..b.len() - suffix];
        if a.len().max(b.len()) <= limit {
            return true;
        }

        // Aligned substitutions plus any tail edits give a valid edit script.
        // If that upper bound exceeds the limit, insertions or deletions can
        // still make the pair match, so fall through to the exact calculation.
        let substitutions = limit - a.len().abs_diff(b.len());
        let too_many = a.iter().zip(b).filter(|(left, right)| left != right)
            .nth(substitutions).is_some();
        if !too_many || (a.len().min(b.len()) > LONG_NAME_THRESHOLD
            && (within_aligned_edit_budget(a, b, limit)
                || within_short_edit_budget(a, b, limit.min(SHORT_EDIT_BUDGET))))
        {
            return true;
        }
        let (pattern, text) = if a.len() <= b.len() { (a, b) } else { (b, a) };
        bit_edit_within_limit(pattern, text, limit)
            .or_else(|| scratch.wide_bit_edit_within_limit(pattern, text, limit))
            .unwrap_or_else(|| scratch.within_limit(a, b, limit))
    }
}

/// Try a valid edit script by realigning on short runs of equal characters.
/// A successful script proves a match; a failed attempt says nothing about
/// the optimal distance, so the caller still tries the exact paths.
fn within_aligned_edit_budget(mut a: &[char], mut b: &[char], mut budget: usize) -> bool {
    const ANCHOR_LENGTH: usize = 6;
    const MAX_SHIFT: usize = 3;
    loop {
        if a.len().abs_diff(b.len()) > budget {
            return false;
        }
        let matched = a.iter().zip(b).take_while(|(left, right)| left == right).count();
        a = &a[matched..];
        b = &b[matched..];
        if a.is_empty() || b.is_empty() {
            return a.len().max(b.len()) <= budget;
        }
        if budget == 0 {
            return false;
        }
        let anchor_a = a.get(..ANCHOR_LENGTH);
        let anchor_b = b.get(..ANCHOR_LENGTH);
        let shift = (1..=MAX_SHIFT.min(budget)).find_map(|skip| {
            if anchor_b.is_some_and(|anchor| a.get(skip..skip + ANCHOR_LENGTH) == Some(anchor)) {
                Some((skip, 0))
            } else if anchor_a.is_some_and(|anchor| b.get(skip..skip + ANCHOR_LENGTH) == Some(anchor)) {
                Some((0, skip))
            } else {
                None
            }
        });
        if let Some((deleted, inserted)) = shift {
            a = &a[deleted..];
            b = &b[inserted..];
            budget -= deleted + inserted;
        } else {
            a = &a[1..];
            b = &b[1..];
            budget -= 1;
        }
    }
}

/// Try to reach the end using a small number of edits. Each diagonal keeps
/// the furthest reachable position on the left, then consumes equal characters.
/// The caller uses the full distance check if this bounded search cannot match.
fn within_short_edit_budget(a: &[char], b: &[char], budget: usize) -> bool {
    if a.len().abs_diff(b.len()) > budget {
        return false;
    }
    const CENTER: usize = SHORT_EDIT_BUDGET + 1;
    const WIDTH: usize = 2 * CENTER + 1;
    let mut previous = [None; WIDTH];
    let mut current = [None; WIDTH];
    let prefix = a.iter().zip(b).take_while(|(left, right)| left == right).count();
    if prefix == a.len() && prefix == b.len() {
        return true;
    }
    previous[CENTER] = Some(prefix);
    for cost in 1..=budget {
        current.fill(None);
        for slot in CENTER - cost..=CENTER + cost {
            let diagonal = slot as isize - CENTER as isize;
            let mut furthest = previous[slot]
                .filter(|&i| i < a.len() && i.checked_add_signed(diagonal).is_some_and(|j| j < b.len()))
                .map(|i| i + 1);
            if let Some(i) = previous[slot + 1].filter(|&i| i < a.len()) {
                furthest = furthest.max(Some(i + 1)); // delete from the left
            }
            if let Some(i) = previous[slot - 1]
                .filter(|&i| i.checked_add_signed(diagonal - 1).is_some_and(|j| j < b.len()))
            {
                furthest = furthest.max(Some(i)); // insert into the left
            }
            let Some(i) = furthest else { continue };
            let Some(j) = i.checked_add_signed(diagonal) else { continue };
            debug_assert!(i <= a.len() && j <= b.len());
            let matched = a[i..].iter().zip(&b[j..]).take_while(|(left, right)| left == right).count();
            if i + matched == a.len() && j + matched == b.len() {
                return true;
            }
            current[slot] = Some(i + matched);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    false
}

/// Both word sizes use Myers' exact bit-vector Levenshtein recurrence.
macro_rules! bit_edit_recurrence {
    ($name:ident, $word:ty) => {
        fn $name(pattern_len: usize, text: &[char], limit: usize, mask: impl Fn(char) -> $word) -> bool {
            let high_bit: $word = 1 << (pattern_len - 1);
            let mut positive = <$word>::MAX;
            let mut negative = 0;
            let mut distance = pattern_len;
            for (index, &ch) in text.iter().enumerate() {
                let equal = mask(ch);
                let vertical = equal | negative;
                let horizontal = ((equal & positive).wrapping_add(positive) ^ positive) | equal;
                let pos_horizontal = negative | !(horizontal | positive);
                let neg_horizontal = positive & horizontal;
                if pos_horizontal & high_bit != 0 {
                    distance += 1;
                } else if neg_horizontal & high_bit != 0 {
                    distance -= 1;
                }
                let pos_horizontal = (pos_horizontal << 1) | 1;
                let neg_horizontal = neg_horizontal << 1;
                positive = neg_horizontal | !(vertical | pos_horizontal);
                negative = pos_horizontal & vertical;

                // Appending a character can reduce the distance by at most one.
                if distance.saturating_sub(text.len() - index - 1) > limit {
                    return false;
                }
            }
            distance <= limit
        }
    };
}
bit_edit_recurrence!(bit_distance_u64, u64);
bit_edit_recurrence!(bit_distance_u128, u128);

// Propagate carries between words as if the recurrence used a single bit
// vector. The last occupied bit alone determines the total distance.
#[inline]
fn bit_distance_words<'a>(
    pattern_len: usize,
    text: &[char],
    limit: usize,
    positive: &mut [u128],
    negative: &mut [u128],
    mask: impl Fn(char) -> Option<&'a [u128]>,
) -> bool {
    let last_word = (pattern_len - 1) / u128::BITS as usize;
    let high_bit = 1u128 << ((pattern_len - 1) % u128::BITS as usize);
    positive.fill(u128::MAX);
    negative.fill(0);
    let mut distance = pattern_len;
    for (index, &ch) in text.iter().enumerate() {
        let equal = mask(ch);
        let mut add_carry = false;
        let mut pos_shift_carry = 1;
        let mut neg_shift_carry = 0;
        for word in 0..positive.len() {
            let eq = equal.map_or(0, |mask| mask[word]);
            let pos = positive[word];
            let neg = negative[word];
            let vertical = eq | neg;
            let (sum, overflow) = (eq & pos).overflowing_add(pos);
            let (sum, carry_overflow) = sum.overflowing_add(u128::from(add_carry));
            add_carry = overflow || carry_overflow;
            let horizontal = (sum ^ pos) | eq;
            let pos_horizontal = neg | !(horizontal | pos);
            let neg_horizontal = pos & horizontal;
            if word == last_word {
                if pos_horizontal & high_bit != 0 {
                    distance += 1;
                } else if neg_horizontal & high_bit != 0 {
                    distance -= 1;
                }
            }
            let pos_shifted = (pos_horizontal << 1) | pos_shift_carry;
            let neg_shifted = (neg_horizontal << 1) | neg_shift_carry;
            pos_shift_carry = pos_horizontal >> 127;
            neg_shift_carry = neg_horizontal >> 127;
            positive[word] = neg_shifted | !(vertical | pos_shifted);
            negative[word] = pos_shifted & vertical;
        }
        if distance.saturating_sub(text.len() - index - 1) > limit {
            return false;
        }
    }
    distance <= limit
}

fn bit_edit_within_limit(pattern: &[char], text: &[char], limit: usize) -> Option<bool> {
    if pattern.is_empty() {
        return Some(text.len() <= limit);
    }
    if pattern.len() > u64::BITS as usize {
        return None;
    }
    let mut masks = [0u64; 128];
    for (index, &ch) in pattern.iter().enumerate() {
        *masks.get_mut(ch as usize)? |= 1 << index;
    }
    Some(bit_distance_u64(pattern.len(), text, limit, |ch| {
        masks.get(ch as usize).copied().unwrap_or(0)
    }))
}

// Latin, combining diacritics and Latin Extended Additional. Distinct
// characters have distinct slots, including precomposed Vietnamese letters.
const LATIN_MASK_SLOTS: usize = 0x370;
fn latin_mask_slot(ch: char) -> Option<usize> {
    let code = ch as usize;
    match code {
        0..=0x1ff => Some(code),
        0x300..=0x36f => Some(code - 0x100),
        0x1e00..=0x1eff => Some(code - 0x1b90),
        _ => None,
    }
}

#[derive(Default)]
struct EditRows {
    previous: Vec<usize>,
    current: Vec<usize>,
    wide_masks: Option<Box<[[u128; 2]; LATIN_MASK_SLOTS]>>,
    long_masks: Vec<u128>,
    long_positive: Vec<u128>,
    long_negative: Vec<u128>,
}

impl EditRows {
    fn wide_bit_edit_within_limit(&mut self, pattern: &[char], text: &[char], limit: usize) -> Option<bool> {
        if pattern.is_empty() {
            return Some(text.len() <= limit);
        }
        const WORD_BITS: usize = u128::BITS as usize;
        const MAX_LENGTH: usize = 2 * WORD_BITS;
        if pattern.len() > MAX_LENGTH {
            return self.long_bit_edit_within_limit(pattern, text, limit);
        }
        let masks = self.wide_masks.get_or_insert_with(|| Box::new([[0; 2]; LATIN_MASK_SLOTS]));
        let mut touched = [0; MAX_LENGTH];
        for (index, &ch) in pattern.iter().enumerate() {
            let Some(slot) = latin_mask_slot(ch) else {
                for &slot in &touched[..index] {
                    masks[slot] = [0; 2];
                }
                return None;
            };
            masks[slot][index / WORD_BITS] |= 1 << (index % WORD_BITS);
            touched[index] = slot;
        }
        let result = if pattern.len() <= WORD_BITS {
            bit_distance_u128(pattern.len(), text, limit, |ch| {
                latin_mask_slot(ch).map_or(0, |slot| masks[slot][0])
            })
        } else {
            bit_distance_words(pattern.len(), text, limit, &mut [0; 2], &mut [0; 2], |ch| {
                latin_mask_slot(ch).map(|slot| masks[slot].as_slice())
            })
        };
        for &slot in &touched[..pattern.len()] {
            masks[slot] = [0; 2];
        }
        Some(result)
    }

    fn long_bit_edit_within_limit(&mut self, pattern: &[char], text: &[char], limit: usize) -> Option<bool> {
        const WORD_BITS: usize = u128::BITS as usize;
        let words = pattern.len().div_ceil(WORD_BITS);
        self.long_masks.resize(LATIN_MASK_SLOTS * words, 0);
        self.long_positive.resize(words, 0);
        self.long_negative.resize(words, 0);
        let mut supported = true;
        for (index, &ch) in pattern.iter().enumerate() {
            let Some(slot) = latin_mask_slot(ch) else {
                supported = false;
                break;
            };
            self.long_masks[slot * words + index / WORD_BITS] |= 1 << (index % WORD_BITS);
        }

        let result = supported.then(|| {
            let masks = &self.long_masks;
            bit_distance_words(pattern.len(), text, limit, &mut self.long_positive, &mut self.long_negative, |ch| {
                latin_mask_slot(ch).map(|slot| &masks[slot * words..(slot + 1) * words])
            })
        });

        // Clear only slots used by the pattern so buffers can be reused, even
        // after an unsupported character or an early exit from the comparison.
        for (index, &ch) in pattern.iter().enumerate() {
            let Some(slot) = latin_mask_slot(ch) else { break };
            self.long_masks[slot * words + index / WORD_BITS] = 0;
        }
        result
    }

    fn within_limit(&mut self, a: &[char], b: &[char], limit: usize) -> bool {
        let beyond = limit + 1;
        self.previous.resize(b.len() + 1, beyond);
        self.current.resize(b.len() + 1, beyond);
        let initial_end = b.len().min(limit);
        for j in 0..=initial_end {
            self.previous[j] = j;
        }
        if initial_end < b.len() {
            self.previous[initial_end + 1] = beyond;
        }
        for (row, &ch) in a.iter().enumerate() {
            let i = row + 1;
            let start = i.saturating_sub(limit).max(1);
            let end = i.saturating_add(limit).min(b.len());
            self.current[start - 1] = if start == 1 { i.min(beyond) } else { beyond };
            let mut min_cost = self.current[start - 1];
            for j in start..=end {
                let cost = (self.previous[j] + 1)
                    .min(self.current[j - 1] + 1)
                    .min(self.previous[j - 1] + usize::from(ch != b[j - 1]));
                self.current[j] = cost;
                min_cost = min_cost.min(cost);
            }
            if min_cost > limit {
                return false;
            }
            if end < b.len() {
                self.current[end + 1] = beyond;
            }
            std::mem::swap(&mut self.previous, &mut self.current);
        }
        self.previous[b.len()] <= limit
    }
}

pub fn parse_date(s: &str) -> Option<i64> {
    let d = chrono::NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d")
        .or_else(|_| chrono::NaiveDate::parse_from_str(s.trim(), "%d/%m/%Y"))
        .ok()?;
    Some(d.and_hms_opt(0, 0, 0)?.and_utc().timestamp())
}

#[cfg(windows)]
pub mod win {
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    #[derive(Default)]
    #[allow(non_snake_case)]
    struct Info {
        attrs: u32,
        c: [u32; 2],
        a: [u32; 2],
        w: [u32; 2],
        vol: u32,
        size_hi: u32,
        size_lo: u32,
        links: u32,
        idx_hi: u32,
        idx_lo: u32,
    }
    extern "system" {
        fn GetFileInformationByHandle(h: *mut core::ffi::c_void, info: *mut Info) -> i32;
    }
    pub fn hardlinks(path: &std::path::Path) -> u32 {
        let Ok(f) = std::fs::File::open(path) else { return 1 };
        let mut info = Info::default();
        let ok = unsafe { GetFileInformationByHandle(f.as_raw_handle() as *mut _, &mut info) };
        if ok != 0 { info.links } else { 1 }
    }
}
#[cfg(not(windows))]
pub mod win {
    pub fn hardlinks(_p: &std::path::Path) -> u32 {
        1
    }
}

fn attrs(md: &std::fs::Metadata) -> u32 {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        md.file_attributes()
    }
    #[cfg(not(windows))]
    {
        let _ = md;
        0
    }
}

const ATTR_HIDDEN: u32 = 0x2;
const ATTR_SYSTEM: u32 = 0x4;
const ATTR_REPARSE: u32 = 0x400;

pub fn is_system_folder(path: &str) -> bool {
    let p = path.to_lowercase().replace('/', "\\");
    let sys_drive = std::env::var("SystemDrive")
        .unwrap_or_else(|_| "C:".into())
        .trim_end_matches(['\\', '/'])
        .to_lowercase();
    let windir = std::env::var("WINDIR")
        .unwrap_or_else(|_| format!("{}\\windows", sys_drive))
        .trim_end_matches(['\\', '/'])
        .to_lowercase();
    let pf = std::env::var("ProgramFiles")
        .unwrap_or_else(|_| format!("{}\\program files", sys_drive))
        .trim_end_matches(['\\', '/'])
        .to_lowercase();
    let pf86 = std::env::var("ProgramFiles(x86)")
        .unwrap_or_else(|_| format!("{}\\program files (x86)", sys_drive))
        .trim_end_matches(['\\', '/'])
        .to_lowercase();
    let pdata = std::env::var("ProgramData")
        .unwrap_or_else(|_| format!("{}\\programdata", sys_drive))
        .trim_end_matches(['\\', '/'])
        .to_lowercase();
    let mut list = vec![windir, pf, pf86, pdata];
    if let Some(h) = dirs::home_dir() {
        let h = h.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
        list.push(format!("{}\\appdata", h));
    }
    list.iter().any(|s| p == *s || p.starts_with(&format!("{}\\", s)))
        || p.ends_with("\\$recycle.bin")
        || p.contains("\\$recycle.bin\\")
        || p.ends_with("\\system volume information")
        || p.contains("\\system volume information\\")
}

pub fn drive_of(path: &str) -> String {
    let p = path.replace('/', "\\");
    if p.starts_with("\\\\") {
        let parts: Vec<&str> = p.trim_start_matches('\\').split('\\').collect();
        if parts.len() >= 2 {
            return format!("\\\\{}\\{}", parts[0], parts[1]);
        }
    }
    p.chars().take(2).collect()
}

fn time_of(t: std::io::Result<std::time::SystemTime>) -> i64 {
    t.ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn make_item(path: &Path, md: &std::fs::Metadata, root: usize) -> FileItem {
    let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let folder = path.parent().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = path.extension().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let p = path.to_string_lossy().to_string();
    FileItem {
        drive: drive_of(&p),
        path: p,
        stamp: FileStamp::from_metadata(md),
        name,
        folder,
        ext,
        size: md.len(),
        created: time_of(md.created()),
        modified: time_of(md.modified()),
        root,
        hardlinks: 1,
        ..Default::default()
    }
}

struct SpeedTracker {
    last_sample: Instant,
    last_repaint: Instant,
    last_items: usize,
    last_bytes: u64,
    last_stage: &'static str,
    stage_started: Instant,
    stage_items_at_start: usize,
}

impl SpeedTracker {
    fn new(now: Instant) -> Self {
        Self {
            last_sample: now,
            last_repaint: now,
            last_items: 0,
            last_bytes: 0,
            last_stage: "discovering files",
            stage_started: now,
            stage_items_at_start: 0,
        }
    }
}

struct Engine {
    input: ScanInput,
    p: Arc<Mutex<Progress>>,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    ctx: eframe::egui::Context,
    cache: HashMap<String, String>,
    cache_used: HashSet<String>,
    cache_dirty: bool,
    paused_ms: AtomicU64,
    speed: Mutex<SpeedTracker>,
}

struct Extra {
    name: Option<NameKey>,
    image: Option<media::ImageInfo>,
    blocks: Option<Vec<u64>>,
    video_hash: Option<u64>,
}

impl Engine {
    fn ctrl(&self) -> hashing::CancelPause<'_> {
        hashing::CancelPause {
            cancel: &self.cancel,
            pause: Some(&self.pause),
            paused_ms: Some(&self.paused_ms),
        }
    }

    fn cancelled(&self) -> bool {
        if self.pause.load(Ordering::Relaxed) && !self.cancel.load(Ordering::Relaxed) {
            let p_start = Instant::now();
            while self.pause.load(Ordering::Relaxed) && !self.cancel.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(25));
            }
            let delta = p_start.elapsed().as_millis() as u64;
            self.paused_ms.fetch_add(delta, Ordering::Relaxed);
            if let Ok(mut st) = self.speed.lock() {
                let now = Instant::now();
                st.last_sample = now;
                st.stage_started += Duration::from_millis(delta);
            }
        }
        self.cancel.load(Ordering::Relaxed)
    }

    fn upd(&self, f: impl FnOnce(&mut Progress)) {
        let mut g = self.p.lock().unwrap();
        f(&mut g);
        let now = Instant::now();
        let mut should_repaint = false;
        if let Ok(mut st) = self.speed.lock() {
            if g.stage != st.last_stage {
                st.last_stage = g.stage;
                st.stage_started = now;
                st.stage_items_at_start = g.processed;
                st.last_sample = now;
                st.last_items = if g.stage == "discovering files" {
                    g.files_found
                } else {
                    g.files_found + g.quick_hashes + g.hashes + g.metrics + g.processed
                };
                st.last_bytes = g.bytes_processed;
                g.eta_secs = None;
                should_repaint = true;
            }
            let elapsed = now.duration_since(st.last_sample).as_secs_f64();
            if elapsed >= 0.25 {
                let cur_items = if g.stage == "discovering files" {
                    g.files_found
                } else {
                    g.files_found + g.quick_hashes + g.hashes + g.metrics + g.processed
                };
                let di = cur_items.saturating_sub(st.last_items);
                let db = g.bytes_processed.saturating_sub(st.last_bytes);
                let inst_files = di as f64 / elapsed;
                let inst_bytes = db as f64 / elapsed;
                g.files_per_sec = if g.files_per_sec <= 0.0 {
                    inst_files
                } else {
                    g.files_per_sec * 0.45 + inst_files * 0.55
                };
                g.bytes_per_sec = if g.bytes_per_sec <= 0.0 {
                    inst_bytes
                } else {
                    g.bytes_per_sec * 0.45 + inst_bytes * 0.55
                };
                if g.files_per_sec > g.peak_files_per_sec {
                    g.peak_files_per_sec = g.files_per_sec;
                }
                if g.bytes_per_sec > g.peak_bytes_per_sec {
                    g.peak_bytes_per_sec = g.bytes_per_sec;
                }
                let rate_sample = g.files_per_sec as f32;
                if g.rate_history.len() >= 36 {
                    g.rate_history.remove(0);
                }
                g.rate_history.push(rate_sample);
                if g.bytes_processed > 0 {
                    let io_sample = (g.bytes_per_sec / (1024.0 * 1024.0)) as f32;
                    if g.io_history.len() >= 36 {
                        g.io_history.remove(0);
                    }
                    g.io_history.push(io_sample);
                }
                if g.to_process > 0 && g.processed > st.stage_items_at_start {
                    let stage_dt = now.duration_since(st.stage_started).as_secs_f64().max(0.05);
                    let done_in_stage = g.processed.saturating_sub(st.stage_items_at_start);
                    let rate = done_in_stage as f64 / stage_dt;
                    let rem = g.to_process.saturating_sub(g.processed);
                    g.eta_secs = if rate > 0.01 && rem > 0 { Some(rem as f64 / rate) } else { None };
                }
                st.last_sample = now;
                st.last_items = cur_items;
                st.last_bytes = g.bytes_processed;
            }
            if now.duration_since(st.last_repaint) >= Duration::from_millis(33) {
                st.last_repaint = now;
                should_repaint = true;
            }
        }
        drop(g);
        if should_repaint {
            self.ctx.request_repaint();
        }
    }

    fn load_cache(&mut self) {
        if let Some(p) = &self.input.hash_cache {
            if let Ok(s) = std::fs::read_to_string(p) {
                self.cache = serde_json::from_str(&s).unwrap_or_default();
            }
        }
    }

    fn save_cache(&mut self) {
        if !self.cache_dirty {
            return;
        }
        if self.cache.len() > MAX_CACHE_ENTRIES {
            let mut pruned = HashMap::with_capacity(MAX_CACHE_ENTRIES);
            for k in &self.cache_used {
                if let Some((k, v)) = self.cache.remove_entry(k) {
                    pruned.insert(k, v);
                    if pruned.len() >= MAX_CACHE_ENTRIES {
                        break;
                    }
                }
            }
            if pruned.len() < MAX_CACHE_ENTRIES {
                for (k, v) in self.cache.drain() {
                    pruned.insert(k, v);
                    if pruned.len() >= MAX_CACHE_ENTRIES {
                        break;
                    }
                }
            }
            self.cache = pruned;
        }
        if let Some(p) = &self.input.hash_cache {
            if let Ok(s) = serde_json::to_string(&self.cache) {
                use std::io::Write;
                if let Some(dir) = p.parent() {
                    if let Ok(mut file) = tempfile::NamedTempFile::new_in(dir) {
                        if file.write_all(s.as_bytes()).is_ok() {
                            let _ = file.persist(p);
                        }
                    }
                }
            }
        }
    }

    /// Execute `f` over `slice` in parallel using up to `max_workers` scoped threads.
    /// Returns `None` if cancelled before completion.
    fn par_map<T: Sync, R: Send, F: Fn(&T) -> R + Sync>(
        &self,
        slice: &[T],
        max_workers: usize,
        f: F,
    ) -> Option<Vec<R>> {
        if slice.is_empty() {
            return Some(Vec::new());
        }
        let workers = max_workers.min(slice.len()).max(1);
        if workers == 1 {
            let mut out = Vec::with_capacity(slice.len());
            for item in slice {
                if self.cancelled() {
                    return None;
                }
                out.push(f(item));
            }
            return if self.cancel.load(Ordering::Relaxed) { None } else { Some(out) };
        }
        let next = AtomicUsize::new(0);
        let parts: Vec<Vec<(usize, R)>> = std::thread::scope(|s| {
            let mut handles = Vec::with_capacity(workers);
            for _ in 0..workers {
                let next_ref = &next;
                let f_ref = &f;
                handles.push(s.spawn(move || {
                    let mut local = Vec::new();
                    loop {
                        if self.cancelled() {
                            break;
                        }
                        let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                        if idx >= slice.len() {
                            break;
                        }
                        local.push((idx, f_ref(&slice[idx])));
                    }
                    local
                }));
            }
            handles.into_iter().map(|h| h.join().unwrap_or_default()).collect()
        });
        if self.cancel.load(Ordering::Relaxed) {
            return None;
        }
        let mut slots: Vec<Option<R>> = (0..slice.len()).map(|_| None).collect();
        for chunk in parts {
            for (idx, val) in chunk {
                slots[idx] = Some(val);
            }
        }
        slots.into_iter().collect()
    }

    fn cache_key(it: &FileItem, stamp: &FileStamp, t: HashType, limit: Option<u64>) -> String {
        format!("v2|{:?}|{:?}|{:?}|{:?}", it.path, stamp, t, limit)
    }

    /// Hash a batch of items using the hash cache first, then computing cache misses in parallel.
    fn hash_batch(
        &mut self,
        indices: &[usize],
        items: &[FileItem],
        t: HashType,
        limit: Option<u64>,
        is_quick: bool,
    ) -> Option<Vec<BatchHashEntry>> {
        let mut results: Vec<BatchHashEntry> = Vec::with_capacity(indices.len());
        let mut to_compute: Vec<(usize, usize, FileStamp, String)> = Vec::new();
        let use_cache = self.input.hash_cache.is_some();

        for &i in indices {
            if self.cancelled() {
                return None;
            }
            let path = Path::new(&items[i].path);
            let Some(stamp) = FileStamp::read(path) else {
                results.push((i, None));
                continue;
            };
            if !items[i].is_virtual && items[i].stamp.as_ref() != Some(&stamp) {
                results.push((i, None));
                continue;
            }
            let key = Self::cache_key(&items[i], &stamp, t, limit);
            if use_cache {
                if let Some(h) = self.cache.get(&key) {
                    self.cache_used.insert(key);
                    results.push((i, Some((h.clone(), false))));
                    self.upd(|g| {
                        if is_quick {
                            g.quick_hashes += 1;
                        } else {
                            g.hashes += 1;
                            g.processed += 1;
                        }
                    });
                    continue;
                }
            }
            let pos = results.len();
            results.push((i, None));
            to_compute.push((pos, i, stamp, key));
        }

        if !to_compute.is_empty() {
            let computed = self.par_map(&to_compute, io_worker_count(), |&(_pos, i, ref stamp, _)| {
                let path_str = &items[i].path;
                if !is_quick {
                    let p = path_str.clone();
                    self.upd(|g| g.current = p);
                }
                let path = Path::new(path_str);
                let h = hashing::hash_file_ctrl(path, t, limit, self.ctrl())?;
                if FileStamp::read(path).as_ref() != Some(stamp) {
                    return None;
                }
                let read_bytes = limit.unwrap_or(items[i].size).min(items[i].size);
                self.upd(|g| {
                    if is_quick {
                        g.quick_hashes += 1;
                    } else {
                        g.hashes += 1;
                        g.processed += 1;
                    }
                    g.bytes_processed = g.bytes_processed.saturating_add(read_bytes);
                });
                Some(h)
            })?;

            for ((pos, _i, _stamp, key), h_opt) in to_compute.into_iter().zip(computed) {
                if let Some(h) = h_opt {
                    if use_cache {
                        self.cache.insert(key.clone(), h.clone());
                        self.cache_used.insert(key);
                        self.cache_dirty = true;
                    }
                    results[pos].1 = Some((h, true));
                }
            }
        }
        Some(results)
    }

    fn verification_hash(&self, item: &FileItem) -> Option<String> {
        let path = Path::new(&item.path);
        let stamp = FileStamp::read(path)?;
        if !item.is_virtual && item.stamp.as_ref() != Some(&stamp) {
            return None;
        }
        let hash = hashing::hash_file_ctrl(path, HashType::Sha256, None, self.ctrl())?;
        (FileStamp::read(path).as_ref() == Some(&stamp)).then_some(hash)
    }

    fn mode_exts(&self) -> Option<HashSet<&'static str>> {
        let c = &self.input.criteria;
        match c.mode {
            ScanMode::Regular => None,
            ScanMode::Image => {
                let mut s: HashSet<&str> = media::IMAGE_EXTS.iter().copied().collect();
                if c.raw_support {
                    s.extend(media::RAW_EXTS.iter().copied());
                }
                Some(s)
            }
            ScanMode::Audio => Some(media::AUDIO_EXTS.iter().copied().collect()),
            ScanMode::Video => Some(media::VIDEO_EXTS.iter().copied().collect()),
        }
    }

    fn passes_filters(&self, it: &FileItem, exts: &Option<HashSet<&'static str>>, inc: &[String], exc: &[String]) -> bool {
        let c = &self.input.criteria;
        if let Some(e) = exts {
            if !e.contains(it.ext.as_str()) {
                return false;
            }
        }
        if !c.all_files && !inc.is_empty() && !inc.iter().any(|p| wildcard(p, &it.name)) {
            return false;
        }
        if exc.iter().any(|p| wildcard(p, &it.name)) {
            return false;
        }
        if c.ignore_zero && it.size == 0 {
            return false;
        }
        if !c.any_size {
            let min = c.min_size.saturating_mul(c.min_unit.factor());
            let max = c.max_size.saturating_mul(c.max_unit.factor());
            if it.size < min || (max > 0 && it.size > max) {
                return false;
            }
        }
        if !c.any_date {
            let t = if c.date_created { it.created } else { it.modified };
            if let Some(a) = parse_date(&c.date_min) {
                if t < a {
                    return false;
                }
            }
            if let Some(b) = parse_date(&c.date_max) {
                if t >= b + 86400 {
                    return false;
                }
            }
        }
        true
    }

    fn discover(&mut self) -> Option<Vec<FileItem>> {
        let folders = self.input.folders.clone();
        let loc = self.input.location.clone();
        let c = self.input.criteria.clone();
        let exts = self.mode_exts();
        let inc = if c.all_files { vec![] } else { split_patterns(&c.include) };
        let exc = split_patterns(&c.exclude);
        let norm = |s: &str| s.trim_end_matches(['\\', '/']).to_lowercase().replace('/', "\\");
        let excluded: Vec<String> = folders.iter().filter(|f| !f.included && f.virtual_name.is_none()).map(|f| norm(&f.path)).collect();
        let roots: Vec<String> = folders.iter().map(|f| norm(&f.path)).collect();
        let ignore: Vec<String> = if loc.use_ignore_list { self.input.ignore_list.iter().map(|s| norm(s)).collect() } else { vec![] };
        let mut out = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for (ri, f) in folders.iter().enumerate() {
            if !f.included {
                continue;
            }
            if let Some(vn) = &f.virtual_name {
                if let Some(v) = self.input.virtuals.get(vn) {
                    for it in &v.files {
                        let mut it = it.clone();
                        it.root = ri;
                        it.is_virtual = true;
                        if self.passes_filters(&it, &exts, &inc, &exc) {
                            out.push(it);
                        }
                    }
                }
                continue;
            }
            let mut stack = vec![PathBuf::from(&f.path)];
            while let Some(dir) = stack.pop() {
                if self.cancelled() {
                    return None;
                }
                let dn = norm(&dir.to_string_lossy());
                if !seen.insert(dn.clone()) {
                    continue;
                }
                self.upd(|g| {
                    g.folders_found += 1;
                    g.current = dir.to_string_lossy().to_string();
                });
                let Ok(rd) = std::fs::read_dir(&dir) else {
                    self.upd(|g| g.log.push(crate::i18n::tr(&self.input.lang, "scan no access").replace("{path}", &dir.to_string_lossy())));
                    continue;
                };
                let mut batch_files = 0usize;
                let mut batch_bytes = 0u64;
                let mut batch_exts: HashMap<String, usize> = HashMap::new();
                for e in rd.flatten() {
                    if self.cancelled() {
                        return None;
                    }
                    let path = e.path();
                    let Ok(md) = std::fs::symlink_metadata(&path) else { continue };
                    let a = attrs(&md);
                    if md.is_dir() {
                        if !f.subfolders {
                            continue;
                        }
                        let pn = norm(&path.to_string_lossy());
                        if excluded.iter().any(|x| pn == *x || pn.starts_with(&format!("{}\\", x))) {
                            continue;
                        }
                        if roots.iter().enumerate().any(|(j, r)| j != ri && *r == pn) {
                            continue; // scanned under its own settings
                        }
                        if loc.skip_hidden && a & ATTR_HIDDEN != 0 {
                            continue;
                        }
                        if loc.skip_system && (a & ATTR_SYSTEM != 0 || is_system_folder(&pn)) {
                            continue;
                        }
                        if loc.dont_follow_links && (a & ATTR_REPARSE != 0 || md.file_type().is_symlink()) {
                            continue;
                        }
                        if ignore.iter().any(|x| pn == *x || pn.starts_with(&format!("{}\\", x))) {
                            continue;
                        }
                        if c.exclude_folders {
                            let n = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                            if exc.iter().any(|p| wildcard(p, &n)) {
                                continue;
                            }
                        }
                        stack.push(path);
                    } else if md.is_file() {
                        if loc.skip_hidden && a & ATTR_HIDDEN != 0 {
                            continue;
                        }
                        if loc.skip_system && a & ATTR_SYSTEM != 0 {
                            continue;
                        }
                        let pn = norm(&path.to_string_lossy());
                        if ignore.contains(&pn) {
                            continue;
                        }
                        let mut it = make_item(&path, &md, ri);
                        it.protected = f.protected;
                        if !self.passes_filters(&it, &exts, &inc, &exc) {
                            continue;
                        }
                        if c.count_hardlinks {
                            it.hardlinks = win::hardlinks(&path);
                            if c.exclude_hardlinked && it.hardlinks > 1 {
                                continue;
                            }
                        }
                        let ext = if it.ext.is_empty() { "(none)".to_string() } else { it.ext.clone() };
                        batch_files += 1;
                        batch_bytes = batch_bytes.saturating_add(it.size);
                        *batch_exts.entry(ext).or_insert(0) += 1;
                        if batch_files >= 32 {
                            let exts_flush = std::mem::take(&mut batch_exts);
                            let bf = batch_files;
                            let bb = batch_bytes;
                            batch_files = 0;
                            batch_bytes = 0;
                            self.upd(|g| {
                                g.files_found += bf;
                                g.bytes_found = g.bytes_found.saturating_add(bb);
                                for (k, v) in exts_flush {
                                    *g.type_counts.entry(k).or_insert(0) += v;
                                }
                            });
                        }
                        out.push(it);
                    }
                }
                if batch_files > 0 {
                    self.upd(|g| {
                        g.files_found += batch_files;
                        g.bytes_found = g.bytes_found.saturating_add(batch_bytes);
                        for (k, v) in batch_exts {
                            *g.type_counts.entry(k).or_insert(0) += v;
                        }
                    });
                }
            }
        }
        Some(out)
    }

    fn text(&self, s: &str) -> String {
        if self.input.criteria.case_sensitive { s.to_string() } else { s.to_lowercase() }
    }

    fn name_key(&self, it: &FileItem) -> String {
        let stem = Path::new(&it.name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let stem = if self.input.criteria.ignore_copy_suffix { strip_copy_suffix(&stem) } else { stem };
        self.text(&stem)
    }

    fn folder_key(&self, it: &FileItem) -> String {
        let c = &self.input.criteria;
        let f = it.folder.replace('/', "\\");
        let no_drive: String = {
            let d = drive_of(&f);
            f[d.len().min(f.len())..].to_string()
        };
        let k = match c.folder_match {
            FolderMatch::Full => no_drive,
            FolderMatch::Depth => {
                let parts: Vec<&str> = no_drive.split('\\').filter(|s| !s.is_empty()).collect();
                let n = c.folder_depth.max(1) as usize;
                parts[parts.len().saturating_sub(n)..].join("\\")
            }
            FolderMatch::FromRoot => {
                let root = self.input.folders.get(it.root).map(|r| r.path.trim_end_matches(['\\', '/']).replace('/', "\\")).unwrap_or_default();
                let f_parts: Vec<&str> = f.split('\\').filter(|s| !s.is_empty()).collect();
                let r_parts: Vec<&str> = root.split('\\').filter(|s| !s.is_empty()).collect();
                if !r_parts.is_empty()
                    && f_parts.len() >= r_parts.len()
                    && f_parts[..r_parts.len()].iter().zip(&r_parts).all(|(a, b)| a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase())
                {
                    if f_parts.len() == r_parts.len() {
                        String::new()
                    } else {
                        format!("\\{}", f_parts[r_parts.len()..].join("\\"))
                    }
                } else {
                    no_drive
                }
            }
        };
        self.text(&k)
    }

    fn exact_key(&self, it: &FileItem) -> String {
        let c = &self.input.criteria;
        let mut k = String::new();
        let exact_media = match c.mode {
            ScanMode::Audio => c.audio_content == MediaContent::Exact,
            ScanMode::Video => c.video_content == MediaContent::Exact,
            _ => false,
        };
        let content_same = (c.mode == ScanMode::Regular && c.reg_content == RegContent::Same) || exact_media;
        if content_same || (c.same_size && c.size_tol == 0) {
            k += &format!("s{}|", it.size);
        }
        if c.same_name && !c.similar_names {
            k += &format!("n{}|", self.name_key(it));
        }
        if c.same_ext {
            k += &format!("e{}|", it.ext);
        }
        if c.same_created && c.created_tol_secs == 0 {
            k += &format!("c{}|", if c.created_date_only { it.created.div_euclid(86400) } else { it.created });
        }
        if c.same_modified && c.modified_tol_secs == 0 {
            k += &format!("m{}|", if c.modified_date_only { it.modified.div_euclid(86400) } else { it.modified });
        }
        if c.same_drive {
            k += &format!("d{}|", it.drive.to_lowercase());
        }
        if c.same_folder {
            k += &format!("f{}|", self.folder_key(it));
        }
        k
    }

    fn tag_ok(&self, m: TagMatch, a: &str, b: &str) -> bool {
        let (a, b) = (self.text(a.trim()), self.text(b.trim()));
        match m {
            TagMatch::Off | TagMatch::DisplayOnly => true,
            TagMatch::Exact => !a.is_empty() && a == b,
            TagMatch::ExactWithBlanks => a == b,
            TagMatch::Similar => !a.is_empty() && !b.is_empty() && text_similar(&a, &b, self.input.criteria.text_tolerance),
        }
    }

    fn pair_ok(&self, a: &FileItem, b: &FileItem, xa: &Extra, xb: &Extra, edit_rows: &mut EditRows) -> bool {
        let c = &self.input.criteria;
        let fa = self.input.folders.get(a.root).map(|f| f.find).unwrap_or_default();
        let fb = self.input.folders.get(b.root).map(|f| f.find).unwrap_or_default();
        if (fa == FindDupes::Internal || fb == FindDupes::Internal) && a.root != b.root {
            return false;
        }
        if (fa.is_external() || fb.is_external()) && a.root == b.root {
            return false;
        }
        if c.same_size && c.size_tol > 0 {
            let diff = a.size.abs_diff(b.size) as u128;
            let ok = if c.size_tol_unit == SizeUnit::Percent {
                diff * 100 <= (a.size.max(b.size) as u128) * (c.size_tol.min(100) as u128)
            } else {
                diff <= (c.size_tol as u128) * (c.size_tol_unit.factor() as u128)
            };
            if !ok {
                return false;
            }
        }
        if c.same_created && c.created_tol_secs > 0 && a.created.abs_diff(b.created) > c.created_tol_secs {
            return false;
        }
        if c.same_modified && c.modified_tol_secs > 0 && a.modified.abs_diff(b.modified) > c.modified_tol_secs {
            return false;
        }
        if let (Some(a), Some(b)) = (&xa.name, &xb.name) {
            if !a.similar(b, c.text_tolerance, edit_rows) {
                return false;
            }
        }
        match c.mode {
            ScanMode::Regular => {
                if c.reg_content == RegContent::Similar {
                    match (&xa.blocks, &xb.blocks) {
                        (Some(x), Some(y)) => {
                            if hashing::block_similarity(x, y) < c.similar_percent {
                                return false;
                            }
                        }
                        _ => return false,
                    }
                }
            }
            ScanMode::Image => {
                let (Some(ia), Some(ib)) = (&xa.image, &xb.image) else {
                    return c.image_sim == ImageSim::Ignore && self.image_attr_ok(a, b);
                };
                if c.same_dimensions {
                    let t = c.dim_tolerance;
                    let direct = ia.width.abs_diff(ib.width) <= t && ia.height.abs_diff(ib.height) <= t;
                    let swapped = c.find_rotated && ia.width.abs_diff(ib.height) <= t && ia.height.abs_diff(ib.width) <= t;
                    if !direct && !swapped {
                        return false;
                    }
                }
                if c.same_aspect && ia.height > 0 && ib.height > 0 {
                    let ra = ia.width as f32 / ia.height as f32;
                    let rb = ib.width as f32 / ib.height as f32;
                    let ok = (ra - rb).abs() < 0.02 || (c.find_rotated && (ra - 1.0 / rb).abs() < 0.02);
                    if !ok {
                        return false;
                    }
                }
                if !self.image_attr_ok(a, b) {
                    return false;
                }
                match c.image_sim {
                    ImageSim::Ignore => {}
                    ImageSim::Exact => {
                        if !(ia.pixel_hash == ib.pixel_hash && ia.width == ib.width && ia.height == ib.height) {
                            let mut ok = false;
                            for v in 1..6 {
                                if (c.find_rotated && v <= 3) || (c.find_flipped && v >= 4) {
                                    ok |= ia.hashes[0] == ib.hashes[v] && ia.width * ia.height == ib.width * ib.height;
                                }
                            }
                            if !ok {
                                return false;
                            }
                        }
                    }
                    s => {
                        let maxd = s.max_distance(c.image_custom);
                        let mut best = media::hamming(ia.hashes[0], ib.hashes[0]);
                        for v in 1..6 {
                            if (c.find_rotated && v <= 3) || (c.find_flipped && v >= 4) {
                                best = best
                                    .min(media::hamming(ia.hashes[0], ib.hashes[v]))
                                    .min(media::hamming(ia.hashes[v], ib.hashes[0]));
                            }
                        }
                        if best > maxd {
                            return false;
                        }
                        if c.match_histogram && media::histogram_similarity(&ia.histogram, &ib.histogram) < 85 {
                            return false;
                        }
                    }
                }
            }
            ScanMode::Audio => {
                if c.audio_content != MediaContent::Exact && c.audio_match_length
                    && ((a.duration - b.duration).abs() > c.audio_length_tol as f64 || a.duration <= 0.0)
                {
                    return false;
                }
                if !(self.tag_ok(c.tag_title, &a.title, &b.title) && self.tag_ok(c.tag_artist, &a.artist, &b.artist) && self.tag_ok(c.tag_album, &a.album, &b.album)) {
                    return false;
                }
            }
            ScanMode::Video => {
                if c.video_content != MediaContent::Exact && c.video_match_length
                    && ((a.duration - b.duration).abs() > c.video_length_tol as f64 || a.duration <= 0.0)
                {
                    return false;
                }
                if c.video_content == MediaContent::Similar {
                    if let (Some(ha), Some(hb)) = (xa.video_hash, xb.video_hash) {
                        if media::hamming(ha, hb) > 12 {
                            return false;
                        }
                    }
                }
                if !self.tag_ok(c.vtag_title, &a.title, &b.title) {
                    return false;
                }
            }
        }
        true
    }

    fn image_attr_ok(&self, a: &FileItem, b: &FileItem) -> bool {
        let c = &self.input.criteria;
        if c.group_time_taken && (a.taken == 0 || b.taken == 0 || a.taken.abs_diff(b.taken) > c.time_taken_tol) {
            return false;
        }
        true
    }

    /// Estimated similarity percentage (0..=100) between two matched items in the same group.
    fn pair_similarity(&self, a: &FileItem, b: &FileItem, xa: &Extra, xb: &Extra) -> u8 {
        let c = &self.input.criteria;
        match c.mode {
            ScanMode::Image => {
                if c.image_sim == ImageSim::Exact {
                    return 100;
                }
                if let (Some(ia), Some(ib)) = (&xa.image, &xb.image) {
                    let mut best = media::hamming(ia.hashes[0], ib.hashes[0]);
                    for v in 1..6 {
                        if (c.find_rotated && v <= 3) || (c.find_flipped && v >= 4) {
                            best = best
                                .min(media::hamming(ia.hashes[0], ib.hashes[v]))
                                .min(media::hamming(ia.hashes[v], ib.hashes[0]));
                        }
                    }
                    return (((64u32.saturating_sub(best)) * 100) / 64) as u8;
                }
                100
            }
            ScanMode::Regular => {
                if c.reg_content == RegContent::Similar {
                    if let (Some(x), Some(y)) = (&xa.blocks, &xb.blocks) {
                        return hashing::block_similarity(x, y).min(100) as u8;
                    }
                }
                if c.similar_names {
                    let na = self.name_key(a);
                    let nb = self.name_key(b);
                    let max_len = na.chars().count().max(nb.chars().count()).max(1);
                    let dist = strsim::levenshtein(&na, &nb).min(max_len);
                    return (((max_len - dist) * 100) / max_len) as u8;
                }
                100
            }
            ScanMode::Video => {
                if c.video_content == MediaContent::Similar {
                    if let (Some(ha), Some(hb)) = (xa.video_hash, xb.video_hash) {
                        let d = media::hamming(ha, hb);
                        return (((64u32.saturating_sub(d)) * 100) / 64) as u8;
                    }
                }
                100
            }
            ScanMode::Audio => 100,
        }
    }

    /// A file can join a group only when it matches every member.
    /// Uses Multi-Index Hashing for Image dHash/pixel_hash and duration bucketing
    /// for Audio/Video to avoid O(N^2) pairwise checks while preserving exact semantics.
    fn cluster(&self, idx: &[usize], items: &[FileItem], extra: &[Extra]) -> Option<Vec<Vec<usize>>> {
        let mut ordered = idx.to_vec();
        ordered.sort_unstable_by(|&a, &b| items[a].path.cmp(&items[b].path));
        let c = &self.input.criteria;

        // Specialized candidate index to narrow group lookups without any false negatives.
        enum CandidateIndex {
            None,
            ImageExact {
                by_pixel: HashMap<u64, Vec<usize>>,
                by_dhash: HashMap<u64, Vec<usize>>,
                rotated: bool,
                flipped: bool,
            },
            ImageMih4 {
                tables: [HashMap<u16, Vec<usize>>; 4],
                rotated: bool,
                flipped: bool,
            },
            ImageMih8 {
                tables: [HashMap<u8, Vec<usize>>; 8],
                rotated: bool,
                flipped: bool,
            },
            Duration {
                step: f64,
                buckets: HashMap<i64, Vec<usize>>,
            },
        }

        let mut index = match c.mode {
            ScanMode::Image if c.image_sim != ImageSim::Ignore => {
                let maxd = c.image_sim.max_distance(c.image_custom);
                if c.image_sim == ImageSim::Exact {
                    CandidateIndex::ImageExact {
                        by_pixel: HashMap::new(),
                        by_dhash: HashMap::new(),
                        rotated: c.find_rotated,
                        flipped: c.find_flipped,
                    }
                } else if maxd <= 3 {
                    CandidateIndex::ImageMih4 {
                        tables: std::array::from_fn(|_| HashMap::new()),
                        rotated: c.find_rotated,
                        flipped: c.find_flipped,
                    }
                } else if maxd <= 7 {
                    CandidateIndex::ImageMih8 {
                        tables: std::array::from_fn(|_| HashMap::new()),
                        rotated: c.find_rotated,
                        flipped: c.find_flipped,
                    }
                } else {
                    CandidateIndex::None
                }
            }
            ScanMode::Audio if c.audio_content != MediaContent::Exact && c.audio_match_length => {
                CandidateIndex::Duration {
                    step: (c.audio_length_tol as f64).max(1.0),
                    buckets: HashMap::new(),
                }
            }
            ScanMode::Video if c.video_content != MediaContent::Exact && c.video_match_length => {
                CandidateIndex::Duration {
                    step: (c.video_length_tol as f64).max(1.0),
                    buckets: HashMap::new(),
                }
            }
            _ => CandidateIndex::None,
        };

        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut comparisons = 0usize;
        let mut edit_rows = EditRows::default();
        let mut candidates: Vec<usize> = Vec::new();

        for i in ordered {
            if self.cancelled() {
                return None;
            }
            let use_index = !matches!(index, CandidateIndex::None);
            if use_index {
                candidates.clear();
                match &index {
                    CandidateIndex::ImageExact { by_pixel, by_dhash, rotated, flipped } => {
                        if let Some(img) = &extra[i].image {
                            if let Some(v) = by_pixel.get(&img.pixel_hash) {
                                candidates.extend_from_slice(v);
                            }
                            if *rotated || *flipped {
                                for v in 0..6 {
                                    if v == 0 || (*rotated && v <= 3) || (*flipped && v >= 4) {
                                        if let Some(g) = by_dhash.get(&img.hashes[v]) {
                                            candidates.extend_from_slice(g);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    CandidateIndex::ImageMih4 { tables, rotated, flipped } => {
                        if let Some(img) = &extra[i].image {
                            for v in 0..6 {
                                if v == 0 || (*rotated && v <= 3) || (*flipped && v >= 4) {
                                    let h = img.hashes[v];
                                    for (t, table) in tables.iter().enumerate() {
                                        let key = ((h >> (t * 16)) & 0xFFFF) as u16;
                                        if let Some(g) = table.get(&key) {
                                            candidates.extend_from_slice(g);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    CandidateIndex::ImageMih8 { tables, rotated, flipped } => {
                        if let Some(img) = &extra[i].image {
                            for v in 0..6 {
                                if v == 0 || (*rotated && v <= 3) || (*flipped && v >= 4) {
                                    let h = img.hashes[v];
                                    for (t, table) in tables.iter().enumerate() {
                                        let key = ((h >> (t * 8)) & 0xFF) as u8;
                                        if let Some(g) = table.get(&key) {
                                            candidates.extend_from_slice(g);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    CandidateIndex::Duration { step, buckets } => {
                        if items[i].duration > 0.0 {
                            let b = (items[i].duration / step).floor() as i64;
                            for db in (b - 1)..=(b + 1) {
                                if let Some(g) = buckets.get(&db) {
                                    candidates.extend_from_slice(g);
                                }
                            }
                        }
                    }
                    CandidateIndex::None => {}
                }
                candidates.sort_unstable();
                candidates.dedup();
            }

            let mut matched_idx = None;
            let iter_groups: Box<dyn Iterator<Item = usize> + '_> = if use_index {
                Box::new(candidates.iter().copied())
            } else {
                Box::new(0..groups.len())
            };
            for g_idx in iter_groups {
                let group = &groups[g_idx];
                let mut compatible = true;
                for &j in group.iter() {
                    comparisons += 1;
                    if comparisons.is_multiple_of(256) && self.cancelled() {
                        return None;
                    }
                    if !self.pair_ok(&items[i], &items[j], &extra[i], &extra[j], &mut edit_rows) {
                        compatible = false;
                        break;
                    }
                }
                if compatible {
                    matched_idx = Some(g_idx);
                    break;
                }
            }
            if let Some(g_idx) = matched_idx {
                groups[g_idx].push(i);
            } else {
                let g_idx = groups.len();
                groups.push(vec![i]);
                match &mut index {
                    CandidateIndex::ImageExact { by_pixel, by_dhash, rotated, flipped } => {
                        if let Some(img) = &extra[i].image {
                            by_pixel.entry(img.pixel_hash).or_default().push(g_idx);
                            if *rotated || *flipped {
                                by_dhash.entry(img.hashes[0]).or_default().push(g_idx);
                            }
                        }
                    }
                    CandidateIndex::ImageMih4 { tables, .. } => {
                        if let Some(img) = &extra[i].image {
                            let h = img.hashes[0];
                            for (t, table) in tables.iter_mut().enumerate() {
                                let key = ((h >> (t * 16)) & 0xFFFF) as u16;
                                table.entry(key).or_default().push(g_idx);
                            }
                        }
                    }
                    CandidateIndex::ImageMih8 { tables, .. } => {
                        if let Some(img) = &extra[i].image {
                            let h = img.hashes[0];
                            for (t, table) in tables.iter_mut().enumerate() {
                                let key = ((h >> (t * 8)) & 0xFF) as u8;
                                table.entry(key).or_default().push(g_idx);
                            }
                        }
                    }
                    CandidateIndex::Duration { step, buckets } => {
                        if items[i].duration > 0.0 {
                            let b = (items[i].duration / *step).floor() as i64;
                            buckets.entry(b).or_default().push(g_idx);
                        }
                    }
                    CandidateIndex::None => {}
                }
            }
        }
        groups.retain(|group| group.len() > 1);
        Some(groups)
    }

    fn needs_pairwise(&self) -> bool {
        let c = &self.input.criteria;
        let fs = &self.input.folders;
        (c.same_size && c.size_tol > 0)
            || (c.same_created && c.created_tol_secs > 0)
            || (c.same_modified && c.modified_tol_secs > 0)
            || c.similar_names
            || c.mode != ScanMode::Regular
            || c.reg_content == RegContent::Similar
            || fs.iter().any(|f| f.find == FindDupes::Internal || f.find.is_external())
    }

    fn run(&mut self) -> Option<ScanResult> {
        let c = self.input.criteria.clone();
        let mut items = self.discover()?;
        let folders_scanned = self.p.lock().unwrap().folders_found;
        let files_scanned = items.len();
        let total_bytes_scanned: u64 = items.iter().map(|it| it.size).sum();
        // Files whose folder says "Find duplicates: No" never match.
        let candidates: Vec<usize> = (0..items.len())
            .filter(|&i| self.input.folders.get(items[i].root).map(|f| f.find != FindDupes::No).unwrap_or(false))
            .collect();

        // Bucket by exact attributes.
        let mut buckets: HashMap<String, Vec<usize>> = HashMap::new();
        for &i in &candidates {
            buckets.entry(self.exact_key(&items[i])).or_default().push(i);
        }
        let mut buckets: Vec<Vec<usize>> = buckets.into_values().filter(|b| b.len() > 1).collect();

        // Content by hash (Regular / same content, or exact media data).
        let exact_media = match c.mode {
            ScanMode::Audio => c.audio_content == MediaContent::Exact,
            ScanMode::Video => c.video_content == MediaContent::Exact,
            _ => false,
        };
        let same_content = c.mode == ScanMode::Regular && c.reg_content == RegContent::Same;
        if same_content || exact_media {
            let ht = if exact_media { HashType::Sha256 } else { c.hash_type };
            let total: usize = buckets.iter().map(|b| b.len()).sum();
            self.upd(|g| {
                g.stage = "calculating hashes";
                g.to_process = total;
                g.processed = 0;
            });
            let ht_q = if ht == HashType::ByteToByte { HashType::Md5 } else { ht };
            let mut need_quick: Vec<usize> = Vec::new();
            for b in &buckets {
                for &i in b {
                    if items[i].size > hashing::QUICK_HASH_LEN {
                        need_quick.push(i);
                    }
                }
            }
            let quick_map: HashMap<usize, Option<String>> = self
                .hash_batch(&need_quick, &items, ht_q, Some(hashing::QUICK_HASH_LEN), true)?
                .into_iter()
                .map(|(i, r)| (i, r.map(|(h, _)| h)))
                .collect();

            let mut quick_buckets: Vec<Vec<usize>> = Vec::new();
            for b in buckets {
                let mut quick: HashMap<String, Vec<usize>> = HashMap::new();
                for i in b {
                    let q = if items[i].size > hashing::QUICK_HASH_LEN {
                        quick_map.get(&i).cloned().flatten()
                    } else {
                        Some(String::new())
                    };
                    if let Some(q) = q {
                        quick.entry(q).or_default().push(i);
                    } else {
                        self.upd(|g| g.log.push(crate::i18n::tr(&self.input.lang, "scan unreadable file").replace("{path}", &items[i].path)));
                    }
                }
                quick_buckets.extend(quick.into_values().filter(|v| v.len() > 1));
            }

            let mut next = Vec::new();
            if ht == HashType::ByteToByte {
                for qb in quick_buckets {
                    let mut groups: Vec<Vec<usize>> = Vec::new();
                    for i in qb {
                        if self.cancelled() {
                            return None;
                        }
                        let mut placed = false;
                        for g in groups.iter_mut() {
                            if hashing::files_equal_ctrl(Path::new(&items[g[0]].path), Path::new(&items[i].path), self.ctrl()) {
                                g.push(i);
                                placed = true;
                                break;
                            }
                        }
                        if self.cancelled() {
                            return None;
                        }
                        if !placed {
                            groups.push(vec![i]);
                        }
                        self.upd(|g| {
                            g.processed += 1;
                            g.bytes_processed = g.bytes_processed.saturating_add(items[i].size);
                            g.current = items[i].path.clone();
                        });
                    }
                    for g in &groups {
                        for &i in g {
                            items[i].hash = format!("b{}", g[0]);
                        }
                    }
                    next.extend(groups.into_iter().filter(|g| g.len() > 1));
                }
            } else {
                let all_full: Vec<usize> = quick_buckets.iter().flatten().copied().collect();
                let full_map: HashMap<usize, Option<(String, bool)>> = self
                    .hash_batch(&all_full, &items, ht, None, false)?
                    .into_iter()
                    .collect();
                for qb in quick_buckets {
                    let mut full: HashMap<String, Vec<usize>> = HashMap::new();
                    for i in qb {
                        if let Some(Some((h, from_disk))) = full_map.get(&i) {
                            items[i].hash = h.clone();
                            if *from_disk && ht == HashType::Sha256 {
                                items[i].verification_hash = Some(h.clone());
                            }
                            full.entry(h.clone()).or_default().push(i);
                        }
                    }
                    next.extend(full.into_values().filter(|v| v.len() > 1));
                }
            }
            buckets = next;
        }

        // Revalidate candidates with fresh full-content reads before exposing exact groups.
        // Files already hashed from disk with SHA-256 during this scan only recheck FileStamp.
        if same_content || exact_media {
            let to_verify: Vec<usize> = buckets
                .iter()
                .flatten()
                .copied()
                .filter(|&i| items[i].verification_hash.is_none())
                .collect();
            if !to_verify.is_empty() {
                self.upd(|g| {
                    g.stage = "verifying file content";
                    g.to_process = to_verify.len();
                    g.processed = 0;
                });
                let computed = self.par_map(&to_verify, io_worker_count(), |&i| {
                    let hash = self.verification_hash(&items[i]);
                    let sz = items[i].size;
                    self.upd(|g| {
                        g.processed += 1;
                        if hash.is_some() {
                            g.bytes_processed = g.bytes_processed.saturating_add(sz);
                        }
                    });
                    hash
                })?;
                for (i, hash) in to_verify.into_iter().zip(computed) {
                    if let Some(h) = hash {
                        items[i].verification_hash = Some(h);
                    }
                }
            }
            let mut verified = Vec::new();
            for bucket in buckets {
                let mut by_content: HashMap<String, Vec<usize>> = HashMap::new();
                for i in bucket {
                    if self.cancelled() {
                        return None;
                    }
                    if let Some(existing) = items[i].verification_hash.clone() {
                        if items[i].is_virtual
                            || FileStamp::read(Path::new(&items[i].path)) == items[i].stamp
                        {
                            by_content.entry(existing).or_default().push(i);
                        }
                    }
                }
                verified.extend(by_content.into_values().filter(|group| group.len() > 1));
            }
            buckets = verified;
        }

        // Extra information needed for pairwise checks.
        let mut extra: Vec<Extra> = (0..items.len()).map(|_| Extra { name: None, image: None, blocks: None, video_hash: None }).collect();
        let needed: Vec<usize> = buckets.iter().flatten().copied().collect();
        if c.similar_names {
            for &i in &needed {
                if self.cancelled() {
                    return None;
                }
                extra[i].name = Some(NameKey::new(&self.name_key(&items[i])));
            }
        }
        match c.mode {
            ScanMode::Image => {
                self.upd(|g| {
                    g.stage = "calculating image metrics";
                    g.to_process = needed.len();
                    g.processed = 0;
                });
                let features = media::ImageFeatures {
                    d_hash: !matches!(c.image_sim, ImageSim::Ignore | ImageSim::Exact) ||
                        (c.image_sim == ImageSim::Exact && (c.find_rotated || c.find_flipped)),
                    rotated: c.find_rotated,
                    flipped: c.find_flipped,
                    pixel_hash: c.image_sim == ImageSim::Exact,
                    histogram: c.match_histogram && !matches!(c.image_sim, ImageSim::Ignore | ImageSim::Exact),
                };
                let need_img = c.image_sim != ImageSim::Ignore || c.same_dimensions || c.same_aspect || !c.any_dimensions;
                let need_taken = c.group_time_taken;
                let computed = self.par_map(&needed, cpu_worker_count(), |&i| {
                    let path = &items[i].path;
                    let p_clone = path.clone();
                    self.upd(|g| g.current = p_clone);
                    let info = if need_img {
                        let res = media::image_info(Path::new(path), features);
                        if res.is_none() {
                            self.upd(|g| g.log.push(crate::i18n::tr(&self.input.lang, "scan unreadable image").replace("{path}", path)));
                        }
                        res
                    } else {
                        None
                    };
                    let taken = if need_taken {
                        media::photo_taken(Path::new(path)).unwrap_or(0)
                    } else {
                        0
                    };
                    let sz = items[i].size;
                    self.upd(|g| {
                        g.metrics += 1;
                        g.processed += 1;
                        g.bytes_processed = g.bytes_processed.saturating_add(sz);
                    });
                    (info, taken)
                })?;
                for (i, (info, taken)) in needed.iter().copied().zip(computed) {
                    if let Some(info) = info {
                        items[i].width = info.width;
                        items[i].height = info.height;
                        if c.any_dimensions || (info.width >= c.dim_min_w && info.height >= c.dim_min_h && (c.dim_max_w == 0 || info.width <= c.dim_max_w) && (c.dim_max_h == 0 || info.height <= c.dim_max_h)) {
                            extra[i].image = Some(info);
                        }
                    }
                    if need_taken {
                        items[i].taken = taken;
                    }
                }
            }
            ScanMode::Audio | ScanMode::Video => {
                self.upd(|g| {
                    g.stage = "reading metadata";
                    g.to_process = needed.len();
                    g.processed = 0;
                });
                let extract_vhash = c.mode == ScanMode::Video && c.video_content == MediaContent::Similar;
                let computed = self.par_map(&needed, io_worker_count(), |&i| {
                    let path = &items[i].path;
                    let p_clone = path.clone();
                    self.upd(|g| g.current = p_clone);
                    let m = media::media_info(Path::new(path));
                    let vhash = if extract_vhash {
                        let dur = m.as_ref().map(|x| x.duration).unwrap_or(0.0);
                        media::video_frame_dhash(Path::new(path), dur)
                    } else {
                        None
                    };
                    let sz = items[i].size;
                    self.upd(|g| {
                        g.processed += 1;
                        g.bytes_processed = g.bytes_processed.saturating_add(sz);
                    });
                    (m, vhash)
                })?;
                for (i, (m, vhash)) in needed.iter().copied().zip(computed) {
                    if let Some(m) = m {
                        items[i].duration = m.duration;
                        items[i].bitrate = m.bitrate;
                        items[i].title = m.title;
                        items[i].artist = m.artist;
                        items[i].album = m.album;
                    }
                    extra[i].video_hash = vhash;
                }
            }
            ScanMode::Regular => {
                if c.reg_content == RegContent::Similar {
                    self.upd(|g| {
                        g.stage = "calculating hashes";
                        g.to_process = needed.len();
                        g.processed = 0;
                    });
                    let computed = self.par_map(&needed, io_worker_count(), |&i| {
                        let sig = hashing::block_signature_ctrl(Path::new(&items[i].path), self.ctrl());
                        let sz = items[i].size;
                        self.upd(|g| {
                            g.processed += 1;
                            g.hashes += 1;
                            g.bytes_processed = g.bytes_processed.saturating_add(sz);
                        });
                        sig
                    })?;
                    for (i, sig) in needed.iter().copied().zip(computed) {
                        extra[i].blocks = sig;
                    }
                }
            }
        }

        // Filter out images that failed dimension bounds before clustering.
        if c.mode == ScanMode::Image && !c.any_dimensions {
            for b in &mut buckets {
                b.retain(|&i| extra[i].image.is_some());
            }
            buckets.retain(|b| b.len() > 1);
        }

        // Pairwise checks (parallelized across independent buckets).
        let total_buckets = buckets.len();
        self.upd(|g| {
            g.stage = "performing duplicate checks";
            g.to_process = total_buckets.max(1);
            g.processed = 0;
        });
        let mut groups: Vec<Vec<usize>> = Vec::new();
        if self.needs_pairwise() {
            let clustered = self.par_map(&buckets, cpu_worker_count(), |b| {
                let res = self.cluster(b, &items, &extra);
                self.upd(|g| g.processed += 1);
                res
            })?;
            for res in clustered {
                groups.extend(res?);
            }
        } else {
            groups = buckets;
            self.upd(|g| g.processed = total_buckets.max(1));
        }

        // Master folders: keep groups with at least one master file.
        let has_master = self.input.folders.iter().any(|f| f.included && f.find.is_master());
        if has_master {
            groups.retain(|g| g.iter().any(|&i| self.input.folders.get(items[i].root).map(|f| f.find.is_master()).unwrap_or(false)));
        }
        if c.ignore_same_folder {
            groups.retain(|g| {
                let f0 = items[g[0]].folder.to_lowercase();
                g.iter().any(|&i| items[i].folder.to_lowercase() != f0)
            });
        }
        if self.cancelled() {
            return None;
        }

        // Order groups: largest wasted space first.
        groups.sort_by(|a, b| {
            let sa: u64 = a.iter().map(|&i| items[i].size).sum();
            let sb: u64 = b.iter().map(|&i| items[i].size).sum();
            sb.cmp(&sa).then(items[a[0]].path.cmp(&items[b[0]].path))
        });
        let need_verify: Vec<usize> = groups
            .iter()
            .flatten()
            .copied()
            .filter(|&i| !items[i].is_virtual && items[i].verification_hash.is_none())
            .collect();
        if !need_verify.is_empty() {
            self.upd(|g| {
                g.stage = "verifying file content";
                g.to_process = need_verify.len();
                g.processed = 0;
            });
            let computed = self.par_map(&need_verify, io_worker_count(), |&i| {
                let path = items[i].path.clone();
                self.upd(|g| g.current = path);
                let h = self.verification_hash(&items[i]);
                let sz = items[i].size;
                self.upd(|g| {
                    g.processed += 1;
                    if h.is_some() {
                        g.bytes_processed = g.bytes_processed.saturating_add(sz);
                    }
                });
                h
            })?;
            for (i, h) in need_verify.into_iter().zip(computed) {
                items[i].verification_hash = h;
            }
        }
        let mut dupes = Vec::new();
        let mut in_group = vec![false; items.len()];
        for (gi, g) in groups.iter().enumerate() {
            let mut g = g.clone();
            g.sort_by(|a, b| items[*a].path.to_lowercase().cmp(&items[*b].path.to_lowercase()));
            let rep = g[0];
            for i in g {
                in_group[i] = true;
                let mut it = items[i].clone();
                it.group = gi as u32 + 1;
                it.similarity = if i == rep {
                    100
                } else {
                    self.pair_similarity(&items[rep], &items[i], &extra[rep], &extra[i])
                };
                dupes.push(it);
            }
        }
        let uniques: Vec<FileItem> = (0..items.len())
            .filter(|&i| !in_group[i] && self.input.folders.get(items[i].root).map(|f| f.show_remaining).unwrap_or(false))
            .map(|i| items[i].clone())
            .collect();

        let folders = if self.input.find_dup_folders {
            self.upd(|g| g.stage = "find duplicate folders");
            duplicate_folders(&items, &dupes)
        } else {
            vec![]
        };
        if self.cancelled() {
            return None;
        }

        let mut type_counts: Vec<(String, usize)> = self.p.lock().unwrap().type_counts.clone().into_iter().collect();
        type_counts.sort_by_key(|a| std::cmp::Reverse(a.1));
        let skipped = self.p.lock().unwrap().log.len();
        Some(ScanResult {
            group_count: groups.len() as u32,
            dupes,
            uniques,
            folders,
            files_scanned,
            folders_scanned,
            date: chrono::Local::now().format("%d/%m/%Y %H:%M").to_string(),
            seconds: 0.0,
            mode_text: String::new(),
            type_counts,
            skipped,
            total_bytes_scanned,
            bytes_processed: 0,
        })
    }
}

/// Folders whose files are all duplicates of the files of another folder.
pub fn duplicate_folders(all: &[FileItem], dupes: &[FileItem]) -> Vec<FolderGroup> {
    let mut total: HashMap<String, usize> = HashMap::new();
    for it in all {
        *total.entry(it.folder.clone()).or_insert(0) += 1;
    }
    let mut sig: HashMap<String, (Vec<u32>, u64)> = HashMap::new();
    for it in dupes {
        let e = sig.entry(it.folder.clone()).or_insert((vec![], 0));
        e.0.push(it.group);
        e.1 += it.size;
    }
    let mut by_sig: HashMap<Vec<u32>, Vec<DupFolder>> = HashMap::new();
    for (folder, (mut groups, size)) in sig {
        let n = groups.len();
        if total.get(&folder).copied().unwrap_or(0) != n || n == 0 {
            continue;
        }
        groups.sort();
        by_sig.entry(groups).or_default().push(DupFolder { path: folder, files: n, size, marked: false });
    }
    let mut out: Vec<FolderGroup> = by_sig
        .into_values()
        .filter(|v| v.len() > 1)
        .map(|mut v| {
            v.sort_by(|a, b| a.path.cmp(&b.path));
            FolderGroup { group: 0, folders: v }
        })
        .collect();
    out.sort_by(|a, b| b.folders[0].size.cmp(&a.folders[0].size));
    for (i, g) in out.iter_mut().enumerate() {
        g.group = i as u32 + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_scan(c: Criteria, dirs: &[&std::path::Path]) -> ScanResult {
        let input = ScanInput {
            lang: crate::i18n::DEFAULT_LANGUAGE.into(),
            criteria: c,
            folders: dirs.iter().map(|d| ScanFolder { path: d.to_string_lossy().to_string(), show_remaining: true, ..Default::default() }).collect(),
            location: LocationOptions { skip_system: false, ..Default::default() },
            ignore_list: vec![],
            virtuals: HashMap::new(),
            find_dup_folders: true,
            hash_cache: None,
        };
        let job = start(input, eframe::egui::Context::default());
        loop {
            if job.progress.lock().unwrap().finished {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let r = job.progress.lock().unwrap().result.clone().unwrap();
        r
    }

    fn setup(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("dftest_{}_{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("a")).unwrap();
        std::fs::create_dir_all(base.join("b")).unwrap();
        let big: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(base.join("a/one.txt"), b"hello world").unwrap();
        std::fs::write(base.join("b/one - Copy.txt"), b"hello world").unwrap();
        std::fs::write(base.join("a/big.bin"), &big).unwrap();
        std::fs::write(base.join("b/big2.bin"), &big).unwrap();
        let mut big3 = big.clone();
        big3[150_000] ^= 1;
        std::fs::write(base.join("b/big3.bin"), &big3).unwrap();
        std::fs::write(base.join("a/unique.txt"), b"only me").unwrap();
        base
    }

    #[test]
    fn same_content_all_hashes() {
        let base = setup("hashes");
        for h in HashType::ALL {
            if h == HashType::Crc32 {
                continue;
            }
            let c = Criteria { hash_type: h, ..Default::default() };
            let r = run_scan(c, &[&base]);
            assert_eq!(r.group_count, 2, "hash {:?}", h);
            assert_eq!(r.dupes.len(), 4, "hash {:?}", h);
            assert!(r.dupes.iter().all(|f| !f.name.contains("big3")));
            assert_eq!(r.files_scanned, 6);
        }
    }

    #[test]
    fn name_and_copy_suffix() {
        let base = setup("names");
        let c = Criteria { reg_content: RegContent::Ignore, same_name: true, ignore_copy_suffix: true, ..Default::default() };
        let r = run_scan(c, &[&base]);
        assert_eq!(r.group_count, 1);
        assert!(r.dupes.iter().any(|f| f.name == "one - Copy.txt"));
    }

    #[test]
    fn similar_content() {
        let base = setup("similar");
        let c = Criteria { reg_content: RegContent::Similar, similar_percent: 90, ..Default::default() };
        let r = run_scan(c, &[&base]);
        let bigs = r.dupes.iter().filter(|f| f.name.starts_with("big")).count();
        assert_eq!(bigs, 3);
    }

    #[test]
    fn external_only() {
        let base = setup("external");
        std::fs::write(base.join("a/x1.dat"), b"same-in-a").unwrap();
        std::fs::write(base.join("a/x2.dat"), b"same-in-a").unwrap();
        let input_a = base.join("a");
        let input_b = base.join("b");
        let input = ScanInput {
            lang: crate::i18n::DEFAULT_LANGUAGE.into(),
            criteria: Criteria::default(),
            folders: vec![
                ScanFolder { path: input_a.to_string_lossy().to_string(), find: FindDupes::External, ..Default::default() },
                ScanFolder { path: input_b.to_string_lossy().to_string(), ..Default::default() },
            ],
            location: LocationOptions { skip_system: false, ..Default::default() },
            ignore_list: vec![],
            virtuals: HashMap::new(),
            find_dup_folders: false,
            hash_cache: None,
        };
        let job = start(input, eframe::egui::Context::default());
        while !job.progress.lock().unwrap().finished {
            std::thread::sleep(Duration::from_millis(20));
        }
        let r = job.progress.lock().unwrap().result.clone().unwrap();
        assert!(r.dupes.iter().all(|f| !f.name.starts_with("x")));
        assert_eq!(r.group_count, 2);
    }

    #[test]
    fn fast_name_filter_matches_full_unicode_edit_distance() {
        let mut names = vec![String::new()];
        for _ in 0..4 {
            let next: Vec<_> = names.iter().flat_map(|name| {
                ['a', 'é', '猫'].into_iter().map(move |suffix| format!("{name}{suffix}"))
            }).collect();
            names.extend(next);
        }
        names.extend([
            "abcdefghijklmnopqrstuvwx".into(),
            "abcdefghijklmnopqrstuvxy".into(),
            "abcaefghiXklmnopqrstuvwx".into(),
            "abcdefghijklmnopqrs".into(),
            "bien-ban-ho-so-thang-11_a1-lan-2b-da-duyet".into(),
            "bien-ban-ho-so-thang-11_c3-lan-4da-da-duyet".into(),
            "bien-ban-ho-so-thang-11_é猫a1-lan-2b-da-duyet".into(),
            "bien-ban-ho-so-thang-11_a1-lan-2bé猫-da-duyet".into(),
            "bien-ban-ho-so-thang-11_é猫a1-lan-2bc3-da-duyet".into(),
        ]);
        names.sort_unstable();
        names.dedup();
        let keys: Vec<_> = names.iter().map(|name| NameKey::new(name)).collect();
        let mut rows = EditRows::default();
        for (i, a) in names.iter().enumerate() {
            for (j, b) in names.iter().enumerate() {
                for tolerance in [0, 1, 2, 4] {
                    assert_eq!(keys[i].similar(&keys[j], tolerance, &mut rows),
                        text_similar(a, b, tolerance), "{a:?}, {b:?}, {tolerance}");
                }
            }
        }
    }

    #[test]
    fn bit_edit_distance_matches_reference_at_word_boundary() {
        let base = "hosa37k9vr2mj4cz0tn5q6up8xfeh1bs".repeat(3);
        for len in [1, 31, 63, 64, 65] {
            let pattern = &base[..len];
            let pattern_chars: Vec<_> = pattern.chars().collect();
            for text in [String::new(), pattern.into(), format!("é{pattern}"), base[2..len.max(2)].into(),
                format!("{}猫{}", &pattern[..len / 2], &pattern[len / 2..])] {
                let text_chars: Vec<_> = text.chars().collect();
                for limit in [0, 1, 2, 5, 32, 65] {
                    let expected = (len <= 64).then(|| strsim::levenshtein(pattern, &text) <= limit);
                    assert_eq!(bit_edit_within_limit(&pattern_chars, &text_chars, limit), expected);
                }
            }
        }
        assert_eq!(bit_edit_within_limit(&['猫'], &['a'], 1), None);
    }

    #[test]
    fn wide_bit_edit_matches_vietnamese_reference_and_clears_reused_masks() {
        let base: Vec<_> = "biên-bản-xác-nhận-điều-chỉnh-hồ-sơ-đã-phê-duyệt-ê\u{302}ễệịữựứ".repeat(11).chars().collect();
        let mut rows = EditRows::default();
        for len in [1, 63, 64, 65, 127, 128, 129, 179, 255, 256, 257, 370, 383, 384, 385, 513, 257, 128] {
            let pattern = &base[..len];
            let mut shifted = pattern.to_vec();
            shifted.remove(len / 3);
            shifted.insert(shifted.len() * 2 / 3, 'ậ');
            let mut unsupported = pattern.to_vec();
            unsupported[len / 2] = '猫';
            assert_eq!(rows.wide_bit_edit_within_limit(&unsupported, pattern, 1), None);
            let original: String = pattern.iter().collect();
            for text in [base[..len].to_vec(), shifted, unsupported, Vec::new()] {
                let target: String = text.iter().collect();
                let reference = strsim::levenshtein(&original, &target);
                for limit in [0, 1, 2, 11, 128] {
                    assert_eq!(rows.wide_bit_edit_within_limit(pattern, &text, limit),
                        Some(reference <= limit));
                }
            }
        }
    }

    #[test]
    fn aligned_edit_script_accepts_multiple_indels_without_relaxing_the_limit() {
        let base = "biên-bản-xác-nhận-hồ-sơ-điều-chỉnh-ngân-sách-triển-khai-".repeat(14);
        let original: Vec<_> = base.chars().collect();
        let mut shifted = original.clone();
        for i in 0..8 {
            shifted.remove(i * 80 + 2);
            shifted.insert(i * 80 + 65, 'ễ');
        }
        let shifted_text: String = shifted.iter().collect();
        let distance = strsim::levenshtein(&base, &shifted_text);
        assert!(distance > 8);
        assert!(within_aligned_edit_budget(&original, &shifted, 32));
        for budget in 0..distance {
            assert!(!within_aligned_edit_budget(&original, &shifted, budget));
        }
        let keys = [NameKey::new(&base), NameKey::new(&shifted_text)];
        assert!(keys[0].similar(&keys[1], 1, &mut EditRows::default()));
    }

    #[test]
    fn long_name_short_edit_search_and_rejection_match_reference() {
        let base = "biên-bản-xác-nhận-hồ-sơ-điều-chỉnh-ngân-sách-và-kế-hoạch-".repeat(12);
        let chars: Vec<_> = base.chars().collect();
        let mut left = chars.clone();
        left.remove(12);
        left.insert(570, 'ễ');
        let mut right = chars.clone();
        right.remove(580);
        right.insert(19, 'ậ');
        let mut many = chars.clone();
        for index in (4..600).step_by(25) { many[index] = 'ỵ'; }
        let marked_left: Vec<_> = ['ễ'; 88].into_iter().chain(left.iter().copied()).collect();
        let marked_right: Vec<_> = ['ẫ'; 88].into_iter().chain(right.iter().copied()).collect();
        let values = [chars, left, right, many, marked_left, marked_right];
        let mut scratch = EditRows::default();
        for a in &values {
            let a_text: String = a.iter().collect();
            let a_key = NameKey::new(&a_text);
            for b in &values {
                let b_text: String = b.iter().collect();
                let distance = strsim::levenshtein(&a_text, &b_text);
                for budget in [0, 1, 2, 4, SHORT_EDIT_BUDGET] {
                    assert_eq!(within_short_edit_budget(a, b, budget), distance <= budget);
                }
                for tolerance in [0, 1, 2] {
                    let limit = edit_limit(a.len().max(b.len()), tolerance) as usize;
                    assert_eq!(a_key.similar(&NameKey::new(&b_text), tolerance, &mut scratch), distance <= limit);
                }
            }
        }
    }

    #[test]
    fn similar_group_requires_every_pair_to_match() {
        let base = tempfile::tempdir().unwrap();
        for name in ["aaaaaaaaaa", "baaaaaaaaa", "bbaaaaaaaa"] {
            std::fs::write(base.path().join(format!("{name}.txt")), name).unwrap();
        }
        let criteria = Criteria {
            reg_content: RegContent::Ignore,
            similar_names: true,
            text_tolerance: 1,
            ..Default::default()
        };
        let result = run_scan(criteria, &[base.path()]);
        assert_eq!(result.group_count, 1);
        assert_eq!(result.dupes.len(), 2);
    }

    #[test]
    fn wildcard_and_suffix() {
        assert!(wildcard("*.jpg", "Photo.JPG"));
        assert!(!wildcard("*.jpg", "photo.jpeg"));
        assert!(wildcard("a?c*", "abcdef"));
        assert_eq!(strip_copy_suffix("File - Copy (2)"), "File");
        assert_eq!(strip_copy_suffix("File (1)"), "File");
    }

    #[test]
    fn pause_and_cancel_interrupt_scan_promptly() {
        let base = tempfile::tempdir().unwrap();
        let payload = vec![7u8; 512 * 1024];
        for i in 0..24 {
            std::fs::write(base.path().join(format!("f_{i}.bin")), &payload).unwrap();
        }
        let input = ScanInput {
            lang: crate::i18n::DEFAULT_LANGUAGE.into(),
            criteria: Criteria::default(),
            folders: vec![ScanFolder { path: base.path().to_string_lossy().to_string(), ..Default::default() }],
            location: LocationOptions { skip_system: false, ..Default::default() },
            ignore_list: vec![],
            virtuals: HashMap::new(),
            find_dup_folders: false,
            hash_cache: None,
        };
        let job = start(input, eframe::egui::Context::default());
        job.pause.store(true, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(80));
        assert!(!job.progress.lock().unwrap().finished);
        job.pause.store(false, Ordering::Relaxed);
        job.cancel.store(true, Ordering::Relaxed);
        let deadline = Instant::now() + Duration::from_secs(3);
        while !job.progress.lock().unwrap().finished {
            assert!(Instant::now() < deadline, "scan did not cancel promptly");
            std::thread::sleep(Duration::from_millis(10));
        }
        let g = job.progress.lock().unwrap();
        assert!(g.cancelled);
        assert!(g.result.is_none());
    }

    #[test]
    fn exact_media_buckets_by_size() {
        let base = tempfile::tempdir().unwrap();
        std::fs::write(base.path().join("a.mp3"), vec![1u8; 4096]).unwrap();
        std::fs::write(base.path().join("b.mp3"), vec![1u8; 4096]).unwrap();
        std::fs::write(base.path().join("c.mp3"), vec![2u8; 100_000]).unwrap();
        let c = Criteria {
            mode: ScanMode::Audio,
            audio_content: MediaContent::Exact,
            same_size: false,
            ..Default::default()
        };
        let r = run_scan(c, &[base.path()]);
        assert_eq!(r.group_count, 1);
        assert_eq!(r.dupes.len(), 2);
        // c.mp3 (100_000 bytes) must be eliminated by size bucketing without hashing,
        // and a.mp3/b.mp3 only incur SHA-256 + metadata reads (2 * 2 * 4096).
        assert_eq!(r.bytes_processed, 4096 * 4);
    }

    #[test]
    fn sha256_reuses_fresh_disk_hash_without_double_read() {
        let base = tempfile::tempdir().unwrap();
        let data = vec![42u8; 100_000];
        std::fs::write(base.path().join("x.bin"), &data).unwrap();
        std::fs::write(base.path().join("y.bin"), &data).unwrap();
        let c = Criteria {
            hash_type: HashType::Sha256,
            ..Default::default()
        };
        let r = run_scan(c, &[base.path()]);
        assert_eq!(r.group_count, 1);
        assert_eq!(r.dupes.len(), 2);
        assert!(r.dupes.iter().all(|f| f.verification_hash.as_deref() == Some(f.hash.as_str())));
        // 2 quick hashes (64 KiB each) + 2 full SHA-256 reads (100_000 each), no extra verify read.
        let expected_max = 2 * hashing::QUICK_HASH_LEN + 2 * data.len() as u64;
        assert_eq!(r.bytes_processed, expected_max);
    }

    #[test]
    fn system_folder_detects_recycle_bin_and_subpaths_on_any_drive() {
        assert!(is_system_folder(r"D:\$Recycle.Bin"));
        assert!(is_system_folder(r"D:\$Recycle.Bin\S-1-5-21-123"));
        assert!(is_system_folder(r"E:\System Volume Information\tracking.log"));
        assert!(!is_system_folder(r"D:\Projects\MyData"));
    }

    #[test]
    fn image_mih_clustering_finds_near_duplicates_and_rotations() {
        let base = tempfile::tempdir().unwrap();
        // Low-frequency asymmetric scene (bright top-left quadrant + diagonal ramp).
        let mut img = image::RgbImage::new(64, 64);
        for (x, y, px) in img.enumerate_pixels_mut() {
            let v = if x < 32 && y < 32 {
                240u8
            } else if x >= 32 && y >= 40 {
                200u8
            } else {
                ((x * 2 + y) % 120) as u8
            };
            *px = image::Rgb([v, v / 2, 255 - v]);
        }
        img.save(base.path().join("orig.png")).unwrap();
        // Slightly tweaked pixel -> near duplicate (Hamming <= 3)
        let mut near = img.clone();
        near.put_pixel(10, 10, image::Rgb([238, 118, 16]));
        near.save(base.path().join("near.png")).unwrap();
        // Rotated 90 degrees
        image::imageops::rotate90(&img).save(base.path().join("rot90.png")).unwrap();
        // Completely different low-frequency vertical bars
        let mut other = image::RgbImage::new(64, 64);
        for (x, y, px) in other.enumerate_pixels_mut() {
            let v = if (x / 16) % 2 == 0 { 250u8 } else { 15u8 };
            let g = if y < 32 { v } else { 255 - v };
            *px = image::Rgb([g, g, g]);
        }
        other.save(base.path().join("other.png")).unwrap();

        for sim in [ImageSim::VeryClose, ImageSim::Close] {
            let c = Criteria {
                mode: ScanMode::Image,
                image_sim: sim,
                find_rotated: true,
                find_flipped: false,
                same_aspect: true,
                ..Default::default()
            };
            let r = run_scan(c, &[base.path()]);
            let names: Vec<_> = r.dupes.iter().map(|f| f.name.as_str()).collect();
            assert_eq!(r.group_count, 1, "sim {:?}, dupes={:?}", sim, names);
            assert_eq!(r.dupes.len(), 3, "sim {:?}, dupes={:?}", sim, names);
            assert!(r.dupes.iter().all(|f| f.name != "other.png"), "dupes={:?}", names);
        }
    }
}
