//! Duplicate files / Remaining files tabs: cosmic results matrix, filters,
//! shimmer thumbnails, and Selection Assistant side panel.

use crate::icons::{self, Icon};
use crate::model::*;
use crate::motion;
use crate::select::{self, GroupMode};
use crate::theme;
use crate::{App, ListView, MarkFilter, Pending};
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Col {
    Check,
    Preview,
    Name,
    Folder,
    Drive,
    Group,
    Size,
    Created,
    Modified,
    Type,
    Dims,
    Duration,
    Bitrate,
    Similarity,
    Title,
    Artist,
    Album,
    Hash,
}

impl Col {
    fn key(self) -> &'static str {
        match self {
            Col::Check => "",
            Col::Preview => "preview",
            Col::Name => "file name",
            Col::Folder => "folder",
            Col::Drive => "drive",
            Col::Group => "group",
            Col::Size => "size",
            Col::Created => "created",
            Col::Modified => "modified",
            Col::Type => "file type",
            Col::Dims => "dimensions",
            Col::Duration => "length",
            Col::Bitrate => "Bitrate",
            Col::Similarity => "Sim %",
            Col::Title => "title",
            Col::Artist => "artist",
            Col::Album => "album",
            Col::Hash => "hash",
        }
    }
    fn weight(self) -> f32 {
        match self {
            Col::Check => 0.0,
            Col::Preview => 0.0,
            Col::Name => 2.2,
            Col::Folder => 3.2,
            Col::Drive => 0.6,
            Col::Group => 0.55,
            Col::Size => 0.85,
            Col::Created => 1.3,
            Col::Modified => 1.3,
            Col::Type => 0.8,
            Col::Dims => 0.9,
            Col::Duration => 0.8,
            Col::Bitrate => 0.75,
            Col::Similarity => 0.6,
            Col::Title | Col::Artist | Col::Album => 1.2,
            Col::Hash => 1.6,
        }
    }
    fn text(self, f: &FileItem) -> String {
        match self {
            Col::Check | Col::Preview => String::new(),
            Col::Name => f.name.clone(),
            Col::Folder => f.folder.clone(),
            Col::Drive => f.drive.clone(),
            Col::Group => if f.group > 0 { f.group.to_string() } else { String::new() },
            Col::Size => format_size(f.size),
            Col::Created => format_time(f.created),
            Col::Modified => format_time(f.modified),
            Col::Type => f.file_type(),
            Col::Dims => if f.width > 0 { format!("{} x {}", f.width, f.height) } else { String::new() },
            Col::Duration => format_duration(f.duration),
            Col::Bitrate => if f.bitrate > 0 { format!("{} kbps", f.bitrate) } else { String::new() },
            Col::Similarity => if f.similarity > 0 { format!("{}%", f.similarity) } else { String::new() },
            Col::Title => f.title.clone(),
            Col::Artist => f.artist.clone(),
            Col::Album => f.album.clone(),
            Col::Hash => f.hash.clone(),
        }
    }
}

fn columns(app: &App, unique: bool) -> Vec<Col> {
    let mut v = vec![Col::Check];
    if app.saved.settings.preview_column {
        v.push(Col::Preview);
    }
    v.extend([Col::Name, Col::Folder, Col::Drive]);
    if !unique {
        v.push(Col::Group);
    }
    v.extend([Col::Size, Col::Created, Col::Modified, Col::Type]);
    let c = &app.saved.criteria;
    match c.mode {
        ScanMode::Image => {
            v.push(Col::Dims);
            if !unique {
                v.push(Col::Similarity);
            }
        }
        ScanMode::Audio => {
            v.extend([Col::Duration, Col::Bitrate, Col::Title, Col::Artist, Col::Album]);
        }
        ScanMode::Video => {
            v.extend([Col::Duration, Col::Bitrate, Col::Title]);
            if !unique && c.video_content == MediaContent::Similar {
                v.push(Col::Similarity);
            }
        }
        ScanMode::Regular => {
            if !unique && (c.reg_content == RegContent::Similar || c.similar_names) {
                v.push(Col::Similarity);
            }
            if c.reg_content == RegContent::Same && c.hash_type != HashType::ByteToByte && !unique {
                v.push(Col::Hash);
            }
        }
    }
    v
}

fn list(app: &App, unique: bool) -> &[FileItem] {
    match &app.result {
        Some(r) => if unique { &r.uniques } else { &r.dupes },
        None => &[],
    }
}

fn list_mut(app: &mut App, unique: bool) -> Option<&mut Vec<FileItem>> {
    app.result.as_mut().map(|r| if unique { &mut r.uniques } else { &mut r.dupes })
}

fn view(app: &mut App, unique: bool) -> &mut ListView {
    if unique { &mut app.uni_view } else { &mut app.dup_view }
}

fn group_stats(files: &[FileItem]) -> HashMap<u32, (usize, usize)> {
    let mut m: HashMap<u32, (usize, usize)> = HashMap::new();
    for f in files {
        let e = m.entry(f.group).or_insert((0, 0));
        e.0 += 1;
        if f.marked {
            e.1 += 1;
        }
    }
    m
}

fn passes(v: &ListView, f: &FileItem, gs: &HashMap<u32, (usize, usize)>) -> bool {
    let (n, m) = gs.get(&f.group).copied().unwrap_or((1, 0));
    let ok_mark = match v.mark_filter {
        MarkFilter::None => true,
        MarkFilter::Marked => f.marked,
        MarkFilter::NotMarked => !f.marked,
        MarkFilter::GroupHasMark => m > 0,
        MarkFilter::GroupNoMarks => m == 0,
        MarkFilter::GroupSomeMarks => m > 0 && m < n,
        MarkFilter::GroupAllMarked => m == n,
        MarkFilter::Protected => f.protected,
    };
    if !ok_mark {
        return false;
    }
    if let Some((col, t)) = &v.text_filter {
        let txt = select::column_text(f, *col).to_lowercase();
        if !txt.contains(&t.to_lowercase()) {
            return false;
        }
    }
    if let Some(pf) = &v.path_filter {
        let a = f.folder.to_lowercase();
        let b = pf.to_lowercase();
        if !(a == b || a.starts_with(&format!("{}\\", b.trim_end_matches('\\')))) {
            return false;
        }
    }
    if let Some(g) = v.group_filter {
        if f.group != g {
            return false;
        }
    }
    if let Some(t) = &v.type_filter {
        if &f.ext != t {
            return false;
        }
    }
    true
}

pub fn rebuild_order(app: &mut App, unique: bool) {
    let grouped = app.saved.settings.grouped_list && !unique;
    let cols = columns(app, unique);
    let files: &[FileItem] = match &app.result {
        Some(r) => if unique { &r.uniques } else { &r.dupes },
        None => &[],
    };
    let gs = group_stats(files);
    let v = if unique { &mut app.uni_view } else { &mut app.dup_view };
    let mut order: Vec<usize> = (0..files.len()).filter(|&i| passes(v, &files[i], &gs)).collect();
    if v.whole_group && v.filters_used() > 0 && !unique {
        let groups: HashSet<u32> = order.iter().map(|&i| files[i].group).collect();
        order = (0..files.len()).filter(|&i| groups.contains(&files[i].group)).collect();
    }
    let sort_col = v.sort_col.and_then(|c| cols.get(c).copied());
    let asc = v.sort_asc;
    sort_order(&mut order, files, grouped, sort_col, asc);
    let mut group_alt: HashMap<u32, bool> = HashMap::new();
    if !unique {
        let mut parity = false;
        for &idx in &order {
            let g = files[idx].group;
            group_alt.entry(g).or_insert_with(|| {
                let cur = parity;
                parity = !parity;
                cur
            });
        }
    }
    v.order = order;
    v.group_alt = group_alt;
    v.order_dirty = false;
}

fn sort_order(order: &mut [usize], files: &[FileItem], grouped: bool, sort_col: Option<Col>, asc: bool) {
    if let Some(col @ (Col::Name | Col::Folder | Col::Drive | Col::Type | Col::Title | Col::Artist | Col::Album | Col::Hash)) = sort_col {
        let key = |i: usize| col.text(&files[i]).to_lowercase();
        let group = |i: usize| if grouped { files[i].group } else { 0 };
        if asc {
            order.sort_by_cached_key(|&i| (group(i), key(i), i));
        } else {
            order.sort_by_cached_key(|&i| (group(i), std::cmp::Reverse(key(i)), i));
        }
        return;
    }
    order.sort_by(|&a, &b| {
        let (fa, fb) = (&files[a], &files[b]);
        let mut o = std::cmp::Ordering::Equal;
        if grouped {
            o = fa.group.cmp(&fb.group);
        }
        if o == std::cmp::Ordering::Equal {
            if let Some(c) = sort_col {
                o = match c {
                    Col::Size => fa.size.cmp(&fb.size),
                    Col::Created => fa.created.cmp(&fb.created),
                    Col::Modified => fa.modified.cmp(&fb.modified),
                    Col::Group => fa.group.cmp(&fb.group),
                    Col::Duration => fa.duration.partial_cmp(&fb.duration).unwrap_or(std::cmp::Ordering::Equal),
                    Col::Bitrate => fa.bitrate.cmp(&fb.bitrate),
                    Col::Similarity => fa.similarity.cmp(&fb.similarity),
                    Col::Dims => (fa.width * fa.height).cmp(&(fb.width * fb.height)),
                    Col::Check => fa.marked.cmp(&fb.marked),
                    c => c.text(fa).to_lowercase().cmp(&c.text(fb).to_lowercase()),
                };
                if !asc {
                    o = o.reverse();
                }
            }
        }
        o.then(a.cmp(&b))
    });
}

enum Act {
    Toggle(usize),
    Select(usize, bool, bool),
    Open(usize),
    MarkSel(bool),
    MarkFolder(String, bool, bool),
    MarkType(String, bool),
    MarkDrive(String, bool),
    FilterFolder(String),
    FilterGroup(u32),
    FilterType(String),
    ClearFilters,
    ShowFolder(usize),
    CopyPath,
    DropSel,
    DropFolder(String),
    IgnoreSel,
    IgnoreFolder(String),
    ProtectFolder(String, bool),
    Sort(usize),
    SetLocFolder(String),
}

pub fn show(app: &mut App, ui: &mut egui::Ui, unique: bool) {
    let p = app.pal();
    if app.result.is_none() {
        ui.label(app.t("nothing scanned yet"));
        return;
    }
    if view(app, unique).order_dirty {
        rebuild_order(app, unique);
    }
    let full = ui.available_rect_before_wrap();
    let side_open = !unique && app.dup_view.sel_asst_open;
    let side_w = if side_open { (full.width() * 0.30).clamp(280.0, 348.0) } else { 0.0 };
    let main = egui::Rect::from_min_max(egui::pos2(full.left() + side_w + if side_open { 10.0 } else { 0.0 }, full.top()), full.max);
    if side_open {
        let side = egui::Rect::from_min_size(full.min, egui::vec2(side_w, full.height()));
        let mut su = ui.new_child(egui::UiBuilder::new().max_rect(side).layout(egui::Layout::top_down(egui::Align::Min)));
        selection_assistant(app, &mut su, &p);
    }
    let mut mu = ui.new_child(egui::UiBuilder::new().max_rect(main).layout(egui::Layout::top_down(egui::Align::Min)));
    let ui = &mut mu;
    let mut acts: Vec<Act> = vec![];
    top_bar(app, ui, unique, &p);
    if view(app, unique).find_open {
        find_bar(app, ui, unique, &p);
    }
    if unique {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
            icons::paint(ui.painter(), Icon::Warning, r, p.removal);
            ui.label(RichText::new(app.t("warning delete remaining")).color(p.removal));
        });
    }
    let status_h = 26.0;
    let table = egui::Rect::from_min_max(ui.cursor().min, egui::pos2(main.right(), (main.bottom() - status_h - 6.0).max(ui.cursor().min.y + 80.0)));
    ui.painter().rect_filled(table, CornerRadius::same(8), p.panel);
    ui.painter().rect_stroke(table, CornerRadius::same(8), Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
    let mut tu = ui.new_child(egui::UiBuilder::new().max_rect(table.shrink(2.0)).layout(egui::Layout::top_down(egui::Align::Min)));
    if app.saved.settings.thumbnails {
        thumb_view(app, &mut tu, unique, &p, &mut acts);
    } else {
        table_view(app, &mut tu, unique, &p, &mut acts);
    }
    let status = egui::Rect::from_min_max(egui::pos2(main.left(), main.bottom() - status_h), main.max);
    let mut stu = ui.new_child(egui::UiBuilder::new().max_rect(status).layout(egui::Layout::left_to_right(egui::Align::Center)));
    status_bar(app, &mut stu, unique, &p);
    apply_acts(app, unique, acts, ui.ctx());

    // Keyboard shortcuts
    let (cf, f3, space, ctrl_a, del) = ui.ctx().input(|i| {
        (
            i.modifiers.command && i.key_pressed(egui::Key::F),
            i.key_pressed(egui::Key::F3),
            i.key_pressed(egui::Key::Space),
            i.modifiers.command && i.key_pressed(egui::Key::A),
            i.key_pressed(egui::Key::Delete),
        )
    });
    let typing = ui.ctx().memory(|m| m.focused().is_some());
    if cf || (f3 && !view(app, unique).find_open) {
        view(app, unique).find_open = true;
    } else if f3 {
        find_next(app, unique);
    }
    if !typing {
        if space {
            mark_selected(app, unique, None);
        }
        if ctrl_a {
            let v = view(app, unique);
            v.selected = v.order.iter().copied().collect();
        }
        if del && app.saved.settings.direct_delete && !unique && !view(app, false).selected.is_empty() {
            mark_selected(app, unique, Some(true));
            let n = list(app, false).iter().filter(|f| f.marked).count();
            if n > 0 {
                app.confirm(app.t("about to delete n files").replace("{n}", &n.to_string()), Pending::Remove(crate::ops::Operation::Delete));
            }
        }
    }
}

fn mark_selected(app: &mut App, unique: bool, to: Option<bool>) {
    let sel: Vec<usize> = view(app, unique).selected.iter().copied().collect();
    if sel.is_empty() {
        return;
    }
    let snapshot: Vec<bool> = list(app, unique).iter().map(|f| f.marked).collect();
    if !unique {
        app.undo.push(snapshot);
    }
    if let Some(files) = list_mut(app, unique) {
        for i in sel {
            if let Some(f) = files.get_mut(i) {
                if f.protected || f.is_virtual {
                    continue;
                }
                f.marked = to.unwrap_or(!f.marked);
            }
        }
    }
}

fn top_bar(app: &mut App, ui: &mut egui::Ui, unique: bool, p: &theme::Palette) {
    ui.horizontal_wrapped(|ui| {
        if !unique {
            let open = app.dup_view.sel_asst_open;
            let resp = ui.add(egui::Button::new(RichText::new(format!("      {}", app.t("selection assistant"))).size(13.5)).selected(open).min_size(egui::vec2(0.0, 30.0)));
            icons::paint(ui.painter(), Icon::Wand, egui::Rect::from_center_size(egui::pos2(resp.rect.left() + 18.0, resp.rect.center().y), egui::vec2(17.0, 17.0)), p.accent2);
            if resp.clicked() {
                app.dup_view.sel_asst_open = !open;
            }
        }
        let title = if unique { app.t("a list of all files found in the scan") } else { app.t("a list of all duplicate files found in the scan") };
        ui.label(theme::bold(title, 14.5));
        ui.add_space(6.0);
        let lang = app.saved.settings.lang.clone();
        let tr = |k: &str| crate::i18n::tr(&lang, k);
        let mut dirty = false;
        let view_btn = ui.menu_button(format!("      {} ▾", tr("view")), |ui| {
            let s = &mut app.saved.settings;
            if ui.radio(!s.thumbnails, tr("details view")).clicked() {
                s.thumbnails = false;
                ui.close();
            }
            if ui.radio(s.thumbnails, tr("thumbnail view")).clicked() {
                s.thumbnails = true;
                ui.close();
            }
            ui.separator();
            ui.checkbox(&mut s.preview_column, tr("show preview column"));
            ui.checkbox(&mut s.alt_rows, tr("alternate row shading"));
            ui.checkbox(&mut s.alt_groups, tr("alternate group shading"));
            if ui.checkbox(&mut s.grouped_list, tr("always sort by group first")).changed() {
                dirty = true;
            }
        });
        icons::paint(
            ui.painter(),
            Icon::Eye,
            egui::Rect::from_center_size(egui::pos2(view_btn.response.rect.left() + 14.0, view_btn.response.rect.center().y), egui::vec2(15.0, 15.0)),
            p.accent,
        );

        let used = view(app, unique).filters_used();
        let label = if used > 0 { format!("{} ({}) ▾", tr("filters"), used) } else { format!("{} ▾", tr("filters")) };
        ui.menu_button(label, |ui| {
            let v = view(app, unique);
            let opts: Vec<(MarkFilter, &str)> = if unique {
                vec![(MarkFilter::None, "no filters"), (MarkFilter::Marked, "marked"), (MarkFilter::NotMarked, "not marked"), (MarkFilter::Protected, "protected")]
            } else {
                vec![
                    (MarkFilter::None, "no filters"),
                    (MarkFilter::Marked, "marked"),
                    (MarkFilter::NotMarked, "not marked"),
                    (MarkFilter::GroupHasMark, "group has mark"),
                    (MarkFilter::GroupNoMarks, "group has no marks"),
                    (MarkFilter::GroupSomeMarks, "group has some marks"),
                    (MarkFilter::GroupAllMarked, "group has all marked"),
                    (MarkFilter::Protected, "protected"),
                ]
            };
            for (f, k) in opts {
                if ui.radio(v.mark_filter == f, tr(k)).clicked() {
                    v.mark_filter = f;
                    dirty = true;
                    ui.close();
                }
            }
            ui.separator();
            if let Some(pf) = v.path_filter.clone() {
                if ui.button(format!("✕ {}: {}", tr("folder"), pf)).clicked() {
                    v.path_filter = None;
                    dirty = true;
                }
            }
            if let Some(g) = v.group_filter {
                if ui.button(format!("✕ {}: {}", tr("group"), g)).clicked() {
                    v.group_filter = None;
                    dirty = true;
                }
            }
            if let Some(t) = v.type_filter.clone() {
                if ui.button(format!("✕ {}: {}", tr("file type"), t)).clicked() {
                    v.type_filter = None;
                    dirty = true;
                }
            }
            if let Some((_, t)) = v.text_filter.clone() {
                if ui.button(format!("✕ {}: {}", tr("text"), t)).clicked() {
                    v.text_filter = None;
                    dirty = true;
                }
            }
            if !unique && ui.checkbox(&mut v.whole_group, tr("filters show whole group")).changed() {
                dirty = true;
            }
            ui.separator();
            if ui.button(tr("clear filters")).clicked() {
                v.clear_filters();
                dirty = true;
                ui.close();
            }
        });
        if ui.button(format!("⟳ {}", tr("refresh filters"))).clicked() {
            dirty = true;
        }
        let sel_indices: Vec<usize> = view(app, unique).selected.iter().copied().collect();
        let cmp_lbl = if lang == "vi" { "Xem / So sánh" } else { "Preview / Compare" };
        if ui.add_enabled(!sel_indices.is_empty(), egui::Button::new(format!("🔍 {}", cmp_lbl))).clicked() {
            app.open_preview(unique, sel_indices);
        }
        let html_lbl = if lang == "vi" { "Xuất HTML" } else { "Export HTML" };
        if !unique && ui.button(format!("📄 {}", html_lbl)).clicked() {
            if let Some(r) = &app.result {
                let html = crate::ops::export_html_report(r, &lang);
                if let Some(p) = crate::ops::save_text_dialog(html_lbl, "vt_duplicate_report.html", "html", &html) {
                    app.status = format!("{} {}", if lang == "vi" { "Đã lưu báo cáo:" } else { "Saved report:" }, p.display());
                    crate::ops::open_path(&p);
                }
            }
        }
        if used > 0 && ui.button(format!("✕ {}", tr("clear filters"))).clicked() {
            view(app, unique).clear_filters();
            dirty = true;
        }
        if theme::small_icon_button(ui, Icon::Search, p.accent, &tr("find in list")).clicked() {
            let v = view(app, unique);
            v.find_open = !v.find_open;
        }
        if dirty {
            view(app, unique).order_dirty = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let n = list(app, unique).iter().filter(|f| f.marked).count();
            let txt = if n == 0 { tr("no files marked") } else { tr("files marked").replace("{n}", &n.to_string()) };
            theme::badge_pill(
                ui,
                &txt,
                if n > 0 { p.removal } else { p.text_light },
                p.panel_alt,
                if n > 0 { p.removal.gamma_multiply(0.6) } else { p.border },
            );
        });
    });
    ui.add_space(4.0);
}

fn find_bar(app: &mut App, ui: &mut egui::Ui, unique: bool, p: &theme::Palette) {
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    let mut do_find = false;
    let mut use_filter = false;
    let mut close = false;
    theme::info_frame(p).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            let v = view(app, unique);
            ui.label(tr("find"));
            let r = ui.add(egui::TextEdit::singleline(&mut v.find_text).desired_width(220.0));
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                do_find = true;
            }
            egui::ComboBox::from_id_salt(("findcol", unique)).width(120.0).selected_text(tr(select::COLUMNS[v.find_col.min(8)])).show_ui(ui, |ui| {
                for (i, c) in select::COLUMNS.iter().enumerate() {
                    ui.selectable_value(&mut v.find_col, i, tr(c));
                }
            });
            ui.checkbox(&mut v.find_case, tr("case sensitive"));
            ui.checkbox(&mut v.find_whole, tr("match whole column"));
            if ui.button(tr("find next")).clicked() {
                do_find = true;
            }
            if ui.button(tr("use as filter")).clicked() {
                use_filter = true;
            }
            if ui.button("✕").clicked() {
                close = true;
            }
        });
    });
    if do_find {
        find_next(app, unique);
    }
    if use_filter {
        let v = view(app, unique);
        v.text_filter = if v.find_text.is_empty() { None } else { Some((v.find_col, v.find_text.clone())) };
        v.order_dirty = true;
    }
    if close {
        view(app, unique).find_open = false;
    }
}

fn find_next(app: &mut App, unique: bool) {
    let files: &[FileItem] = match &app.result {
        Some(r) => if unique { &r.uniques } else { &r.dupes },
        None => &[],
    };
    let v = if unique { &mut app.uni_view } else { &mut app.dup_view };
    if v.order.is_empty() || v.find_text.is_empty() {
        return;
    }
    let needle = if v.find_case { v.find_text.clone() } else { v.find_text.to_lowercase() };
    let n = v.order.len();
    for k in 1..=n {
        let pos = (v.find_pos + k) % n;
        let f = &files[v.order[pos]];
        let t = select::column_text(f, v.find_col);
        let t = if v.find_case { t } else { t.to_lowercase() };
        let hit = if v.find_whole { t == needle } else { t.contains(&needle) };
        if hit {
            v.find_pos = pos;
            v.selected.clear();
            v.selected.insert(v.order[pos]);
            v.scroll_to = Some(pos);
            return;
        }
    }
}

fn table_view(app: &mut App, ui: &mut egui::Ui, unique: bool, p: &theme::Palette, acts: &mut Vec<Act>) {
    let cols = columns(app, unique);
    let preview = app.saved.settings.preview_column;
    let row_h = if preview { 64.0 } else { 27.0 };
    let full_w = ui.available_width();
    let fixed: f32 = 30.0 + if preview { 70.0 } else { 0.0 };
    let total_w: f32 = cols.iter().map(|c| c.weight()).sum();
    let unit = ((full_w - fixed - 14.0) / total_w).max(30.0);
    let widths: Vec<f32> = cols
        .iter()
        .map(|c| match c {
            Col::Check => 30.0,
            Col::Preview => 70.0,
            c => c.weight() * unit,
        })
        .collect();

    // Header
    let (hr, _) = ui.allocate_exact_size(egui::vec2(full_w, 28.0), egui::Sense::hover());
    ui.painter().rect_filled(hr, 0.0, p.panel_alt);
    ui.painter().line_segment([hr.left_bottom(), hr.right_bottom()], Stroke::new(1.0, p.border));
    let mut x = hr.left();
    let (sort_col, sort_asc) = {
        let v = view(app, unique);
        (v.sort_col, v.sort_asc)
    };
    for (i, c) in cols.iter().enumerate() {
        let r = egui::Rect::from_min_size(egui::pos2(x, hr.top()), egui::vec2(widths[i], hr.height()));
        let resp = ui.interact(r, ui.scope_id().with(("hdr", unique, i)), egui::Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, 0.0, ui.visuals().widgets.hovered.weak_bg_fill);
        }
        let mut t = app.t(c.key());
        if sort_col == Some(i) {
            t += if sort_asc { " ▲" } else { " ▼" };
        }
        ui.painter().with_clip_rect(r).text(egui::pos2(r.left() + 6.0, r.center().y), egui::Align2::LEFT_CENTER, t, egui::FontId::new(13.0, theme::bold_family()), p.text);
        ui.painter().line_segment([r.right_top(), r.right_bottom()], Stroke::new(1.0, p.border));
        if resp.clicked() && *c != Col::Preview {
            acts.push(Act::Sort(i));
        }
        x += widths[i];
    }

    let lang = app.saved.settings.lang.clone();
    let (alt_rows, alt_groups, grouped_list, reduced) = (
        app.saved.settings.alt_rows,
        app.saved.settings.alt_groups,
        app.saved.settings.grouped_list,
        app.saved.settings.motion_reduced,
    );
    let clock = app.motion.clock;
    let scroll_to = view(app, unique).scroll_to.take();
    let mut need_thumbs: Vec<String> = Vec::new();
    {
        let files: &[FileItem] = match &app.result {
            Some(r) => if unique { &r.uniques } else { &r.dupes },
            None => &[],
        };
        let v = if unique { &app.uni_view } else { &app.dup_view };
        let order = &v.order;
        if order.is_empty() {
            ui.add_space(32.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(crate::i18n::tr(&lang, "nothing found")).size(16.0).color(p.text_light));
                if !files.is_empty() && ui.link(crate::i18n::tr(&lang, "clear filters")).clicked() {
                    acts.push(Act::ClearFilters);
                }
            });
            return;
        }
        let group_alt_map = &v.group_alt;
        let selected = &v.selected;
        let thumbs = &app.thumbs;
        let mut sa = egui::ScrollArea::vertical().id_salt(("rows", unique)).auto_shrink([false, false]);
        if let Some(pos) = scroll_to {
            sa = sa.vertical_scroll_offset((pos as f32 * row_h - 100.0).max(0.0));
        }

        sa.show_rows(ui, row_h, order.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for pos in range {
                let i = order[pos];
                let f = &files[i];
                let (r, resp) = ui.allocate_exact_size(egui::vec2(full_w, row_h), egui::Sense::click());
                let is_alt_group = group_alt_map.get(&f.group).copied().unwrap_or(false);
                let mut bg = p.panel;
                if alt_groups && !unique && is_alt_group {
                    bg = p.alt_group;
                } else if alt_rows && !pos.is_multiple_of(2) {
                    bg = p.alt_row;
                }
                if selected.contains(&i) {
                    bg = if is_alt_group { p.select_alt } else { p.select };
                }
                ui.painter().rect_filled(r, 0.0, bg);
                let new_group = pos == 0 || files[order[pos - 1]].group != f.group;
                if new_group && !unique && grouped_list {
                    ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.0, p.border_laser.gamma_multiply(0.55)));
                }
                let text_col = if f.protected { p.accent2 } else if f.is_virtual { p.text_light } else { p.text };
                let mut x = r.left();
                for (ci, c) in cols.iter().enumerate() {
                    let cr = egui::Rect::from_min_size(egui::pos2(x, r.top()), egui::vec2(widths[ci], row_h));
                    match c {
                        Col::Check => {
                            let b = egui::Rect::from_center_size(cr.center(), egui::vec2(15.0, 15.0));
                            let cresp = ui.interact(cr, ui.scope_id().with(("chk", unique, i)), egui::Sense::click());
                            ui.painter().rect_filled(b, 3.0, p.card);
                            ui.painter().rect_stroke(b, 3.0, Stroke::new(1.0, if cresp.hovered() { p.accent } else { p.text_light }), egui::StrokeKind::Inside);
                            if f.marked {
                                icons::paint(ui.painter(), Icon::Cancel, b.shrink(3.0), p.removal);
                            }
                            if f.protected {
                                icons::paint(ui.painter(), Icon::Lock, b.shrink(2.0), p.accent2);
                            }
                            if cresp.clicked() && !f.protected && !f.is_virtual {
                                acts.push(Act::Toggle(i));
                            }
                        }
                        Col::Preview => {
                            if let Some(Some(tex)) = thumbs.get(&f.path) {
                                let sz = tex.size_vec2();
                                let s = (cr.height() - 6.0) / sz.y.max(sz.x).max(1.0);
                                let ir = egui::Rect::from_center_size(cr.center(), sz * s);
                                ui.painter().image(tex.id(), ir, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                            } else {
                                if !thumbs.contains_key(&f.path) {
                                    need_thumbs.push(f.path.clone());
                                }
                                let sr = egui::Rect::from_center_size(cr.center(), egui::vec2(48.0, 48.0));
                                motion::shimmer_rect(ui.painter(), sr, CornerRadius::same(6), p, clock, reduced);
                            }
                        }
                        c => {
                            let t = if *c == Col::Type {
                                if f.ext.is_empty() {
                                    crate::i18n::tr(&lang, "file")
                                } else {
                                    crate::i18n::tr(&lang, "file with extension").replace("{ext}", &f.ext.to_uppercase())
                                }
                            } else {
                                c.text(f)
                            };
                            let painter = ui.painter().with_clip_rect(cr.shrink2(egui::vec2(4.0, 0.0)));
                            let font = egui::FontId::proportional(13.0);
                            let g = painter.layout_no_wrap(t, font, text_col);
                            let tw = g.size().x;
                            let pos = egui::pos2(cr.left() + 6.0, cr.center().y - g.size().y / 2.0);
                            painter.galley(pos, g, text_col);
                            if f.marked {
                                let y = cr.center().y;
                                painter.line_segment([egui::pos2(cr.left() + 6.0, y), egui::pos2(cr.left() + 6.0 + tw.min(cr.width() - 10.0), y)], Stroke::new(1.0, text_col));
                            }
                        }
                    }
                    x += widths[ci];
                }
                if resp.clicked() {
                    let m = ui.input(|i| i.modifiers);
                    acts.push(Act::Select(i, m.command, m.shift));
                }
                if resp.double_clicked() {
                    acts.push(Act::Open(i));
                }
                if resp.secondary_clicked() && !selected.contains(&i) {
                    acts.push(Act::Select(i, false, false));
                }
                row_menu(&lang, &resp, i, f, unique, acts);
            }
        });
    }
    for path in need_thumbs {
        app.request_thumb(path);
    }
}

fn row_menu(lang: &str, resp: &egui::Response, row_idx: usize, f: &FileItem, unique: bool, acts: &mut Vec<Act>) {
    let tr = |k: &str| crate::i18n::tr(lang, k);
    let folder = f.folder.clone();
    let ext = f.ext.clone();
    let drive = f.drive.clone();
    let group = f.group;
    resp.context_menu(|ui| {
        if ui.button(tr("mark all selected")).clicked() {
            acts.push(Act::MarkSel(true));
            ui.close();
        }
        if ui.button(tr("unmark all selected")).clicked() {
            acts.push(Act::MarkSel(false));
            ui.close();
        }
        ui.menu_button(tr("mark"), |ui| {
            if ui.button(tr("mark all files found in this folder")).clicked() {
                acts.push(Act::MarkFolder(folder.clone(), false, true));
                ui.close();
            }
            if ui.button(tr("mark all files found in this folder tree")).clicked() {
                acts.push(Act::MarkFolder(folder.clone(), true, true));
                ui.close();
            }
            if ui.button(tr("mark all files of this type")).clicked() {
                acts.push(Act::MarkType(ext.clone(), true));
                ui.close();
            }
            if ui.button(tr("mark all files found on this drive")).clicked() {
                acts.push(Act::MarkDrive(drive.clone(), true));
                ui.close();
            }
        });
        ui.menu_button(tr("unmark"), |ui| {
            if ui.button(tr("unmark all files in this folder")).clicked() {
                acts.push(Act::MarkFolder(folder.clone(), false, false));
                ui.close();
            }
            if ui.button(tr("unmark all files in this folder tree")).clicked() {
                acts.push(Act::MarkFolder(folder.clone(), true, false));
                ui.close();
            }
            if ui.button(tr("unmark all files of this type")).clicked() {
                acts.push(Act::MarkType(ext.clone(), false));
                ui.close();
            }
            if ui.button(tr("unmark all files found on this drive")).clicked() {
                acts.push(Act::MarkDrive(drive.clone(), false));
                ui.close();
            }
        });
        if !unique && ui.button(tr("mark by location")).clicked() {
            acts.push(Act::SetLocFolder(folder.clone()));
            ui.close();
        }
        ui.separator();
        ui.menu_button(tr("filter this"), |ui| {
            if ui.button(format!("{}: {}", tr("folder"), folder)).clicked() {
                acts.push(Act::FilterFolder(folder.clone()));
                ui.close();
            }
            if !unique && ui.button(format!("{}: {}", tr("group"), group)).clicked() {
                acts.push(Act::FilterGroup(group));
                ui.close();
            }
            if ui.button(format!("{}: {}", tr("file type"), ext)).clicked() {
                acts.push(Act::FilterType(ext.clone()));
                ui.close();
            }
        });
        if ui.button(tr("clear filters")).clicked() {
            acts.push(Act::ClearFilters);
            ui.close();
        }
        ui.separator();
        if ui.button(tr("open")).clicked() {
            acts.push(Act::Open(row_idx));
            ui.close();
        }
        if ui.button(tr("show folder in windows explorer")).clicked() {
            acts.push(Act::ShowFolder(row_idx));
            ui.close();
        }
        if ui.button(tr("copy to clipboard")).clicked() {
            acts.push(Act::CopyPath);
            ui.close();
        }
        ui.separator();
        if ui.button(tr("drop selected from list")).clicked() {
            acts.push(Act::DropSel);
            ui.close();
        }
        if ui.button(tr("drop this folder tree from list")).clicked() {
            acts.push(Act::DropFolder(folder.clone()));
            ui.close();
        }
        if ui.button(tr("add selected files to ignore list")).clicked() {
            acts.push(Act::IgnoreSel);
            ui.close();
        }
        if ui.button(tr("add this folder to ignore list")).clicked() {
            acts.push(Act::IgnoreFolder(folder.clone()));
            ui.close();
        }
        ui.separator();
        if ui.button(tr("protect folder")).clicked() {
            acts.push(Act::ProtectFolder(folder.clone(), true));
            ui.close();
        }
        if ui.button(tr("unprotect folder")).clicked() {
            acts.push(Act::ProtectFolder(folder.clone(), false));
            ui.close();
        }
    });
}

fn thumb_view(app: &mut App, ui: &mut egui::Ui, unique: bool, p: &theme::Palette, acts: &mut Vec<Act>) {
    let lang = app.saved.settings.lang.clone();
    let clock = app.motion.clock;
    let reduced = app.saved.settings.motion_reduced;
    let cell = egui::vec2(170.0, 198.0);
    let per_row = ((ui.available_width() - 20.0) / (cell.x + 8.0)).floor().max(1.0) as usize;
    let mut need_thumbs: Vec<String> = Vec::new();
    {
        let files: &[FileItem] = match &app.result {
            Some(r) => if unique { &r.uniques } else { &r.dupes },
            None => &[],
        };
        let v = if unique { &app.uni_view } else { &app.dup_view };
        let order = &v.order;
        let selected = &v.selected;
        let thumbs = &app.thumbs;
        let mut rows: Vec<Vec<usize>> = vec![];
        let mut cur: Vec<usize> = vec![];
        let mut last_group = None;
        for &i in order {
            let g = files[i].group;
            if (last_group.is_some() && last_group != Some(g) && !unique) || cur.len() == per_row {
                rows.push(std::mem::take(&mut cur));
            }
            cur.push(i);
            last_group = Some(g);
        }
        if !cur.is_empty() {
            rows.push(cur);
        }
        egui::ScrollArea::vertical().id_salt(("thumbs", unique)).auto_shrink([false, false]).show_rows(ui, cell.y + 8.0, rows.len(), |ui, range| {
            for ri in range {
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    for &i in &rows[ri] {
                        let f = &files[i];
                        let (r, resp) = ui.allocate_exact_size(cell, egui::Sense::click());
                        let is_sel = selected.contains(&i);
                        let bg = if is_sel {
                            p.select
                        } else if f.group.is_multiple_of(2) && !unique {
                            p.alt_group
                        } else {
                            p.panel_alt
                        };
                        ui.painter().rect_filled(r, CornerRadius::same(8), bg);
                        ui.painter().rect_stroke(r, CornerRadius::same(8), Stroke::new(if is_sel { 1.3 } else { 1.0 }, if is_sel { p.border_laser } else { p.border }), egui::StrokeKind::Inside);
                        let ir = egui::Rect::from_min_size(r.min + egui::vec2(5.0, 5.0), egui::vec2(160.0, 140.0));
                        if let Some(Some(tex)) = thumbs.get(&f.path) {
                            let sz = tex.size_vec2();
                            let s = (ir.width() / sz.x).min(ir.height() / sz.y);
                            ui.painter().image(tex.id(), egui::Rect::from_center_size(ir.center(), sz * s), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                        } else {
                            if !thumbs.contains_key(&f.path) {
                                need_thumbs.push(f.path.clone());
                            }
                            motion::shimmer_rect(ui.painter(), ir, CornerRadius::same(6), p, clock, reduced);
                            icons::paint(ui.painter(), Icon::File, ir.shrink(48.0), p.text_light.gamma_multiply(0.6));
                        }
                        let b = egui::Rect::from_min_size(r.min + egui::vec2(8.0, 8.0), egui::vec2(16.0, 16.0));
                        ui.painter().rect_filled(b, 3.0, p.card);
                        ui.painter().rect_stroke(b, 3.0, Stroke::new(1.0, p.text_light), egui::StrokeKind::Inside);
                        if f.marked {
                            icons::paint(ui.painter(), Icon::Cancel, b.shrink(3.0), p.removal);
                        }
                        let painter = ui.painter().with_clip_rect(r.shrink(4.0));
                        painter.text(egui::pos2(r.left() + 6.0, r.bottom() - 44.0), egui::Align2::LEFT_TOP, &f.name, egui::FontId::proportional(12.0), p.text);
                        let info = if f.width > 0 { format!("{} · {}x{}", format_size(f.size), f.width, f.height) } else { format_size(f.size) };
                        painter.text(egui::pos2(r.left() + 6.0, r.bottom() - 26.0), egui::Align2::LEFT_TOP, info, egui::FontId::proportional(11.0), p.text_light);
                        if !unique {
                            painter.text(egui::pos2(r.right() - 6.0, r.top() + 8.0), egui::Align2::RIGHT_TOP, format!("#{}", f.group), egui::FontId::proportional(11.0), p.accent);
                        }
                        let br = ui.interact(b.expand(4.0), ui.scope_id().with(("tchk", unique, i)), egui::Sense::click());
                        if br.clicked() && !f.protected && !f.is_virtual {
                            acts.push(Act::Toggle(i));
                        } else if resp.clicked() {
                            let m = ui.input(|i| i.modifiers);
                            acts.push(Act::Select(i, m.command, m.shift));
                        }
                        if resp.double_clicked() {
                            acts.push(Act::Open(i));
                        }
                        row_menu(&lang, &resp, i, f, unique, acts);
                    }
                });
                ui.add_space(8.0);
            }
        });
    }
    for path in need_thumbs {
        app.request_thumb(path);
    }
}

fn status_bar(app: &mut App, ui: &mut egui::Ui, unique: bool, p: &theme::Palette) {
    let shown = view(app, unique).order.len();
    let files = list(app, unique);
    let total = files.len();
    let summary = app.result.as_ref().unwrap().summary();
    let size = if unique { summary.unique_bytes } else { summary.duplicate_bytes };
    let date = app.result.as_ref().map(|r| r.date.clone()).unwrap_or_default();
    let nsel = view(app, unique).selected.len();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    ui.label(RichText::new(format!("{}: {}", tr("scanned"), date)).small().color(p.text_light));
    ui.separator();
    ui.label(RichText::new(format!("{} / {} {}", shown, total, tr("files"))).small());
    ui.separator();
    ui.label(RichText::new(format_size(size)).small().monospace());
    ui.separator();
    ui.label(RichText::new(tr("n selected").replace("{n}", &nsel.to_string())).small());
    let f = view(app, unique).filters_used();
    if f > 0 {
        ui.separator();
        ui.label(RichText::new(tr("filtered").replace("{n}", &(total - shown).to_string())).small().color(p.removal));
    }
}

fn apply_acts(app: &mut App, unique: bool, acts: Vec<Act>, ctx: &egui::Context) {
    if acts.is_empty() {
        return;
    }
    for a in acts {
        let snapshot: Vec<bool> = list(app, unique).iter().map(|f| f.marked).collect();
        match a {
            Act::Toggle(i) => {
                if !unique {
                    app.undo.push(snapshot);
                }
                let sel = view(app, unique).selected.clone();
                let targets: Vec<usize> = if sel.contains(&i) && sel.len() > 1 { sel.into_iter().collect() } else { vec![i] };
                if let Some(files) = list_mut(app, unique) {
                    let to = !files[i].marked;
                    for t in targets {
                        if !files[t].protected && !files[t].is_virtual {
                            files[t].marked = to;
                        }
                    }
                }
            }
            Act::Select(i, ctrl, shift) => {
                let v = view(app, unique);
                if shift {
                    if let Some(last) = v.last_clicked {
                        let a = v.order.iter().position(|&x| x == last);
                        let b = v.order.iter().position(|&x| x == i);
                        if let (Some(a), Some(b)) = (a, b) {
                            let (lo, hi) = (a.min(b), a.max(b));
                            if !ctrl {
                                v.selected.clear();
                            }
                            for k in lo..=hi {
                                v.selected.insert(v.order[k]);
                            }
                        }
                    }
                } else if ctrl {
                    if !v.selected.remove(&i) {
                        v.selected.insert(i);
                    }
                    v.last_clicked = Some(i);
                } else {
                    v.selected.clear();
                    v.selected.insert(i);
                    v.last_clicked = Some(i);
                }
            }
            Act::Open(i) => {
                if app.saved.settings.internal_viewers {
                    app.open_preview(unique, vec![i]);
                } else if let Some(f) = list(app, unique).get(i) {
                    crate::ops::open_path(std::path::Path::new(&f.path));
                }
            }
            Act::ShowFolder(i) => {
                if let Some(f) = list(app, unique).get(i) {
                    crate::ops::show_in_explorer(&f.path);
                }
            }
            Act::CopyPath => {
                let files = list(app, unique);
                let txt: Vec<String> = view_ref(app, unique).selected.iter().filter_map(|&i| files.get(i).map(|f| f.path.clone())).collect();
                ctx.copy_text(txt.join("\r\n"));
            }
            Act::MarkSel(m) => mark_selected(app, unique, Some(m)),
            Act::MarkFolder(folder, tree, m) => {
                if !unique {
                    app.undo.push(snapshot);
                }
                let fl = folder.to_lowercase();
                if let Some(files) = list_mut(app, unique) {
                    for f in files.iter_mut() {
                        let a = f.folder.to_lowercase();
                        if (a == fl || (tree && a.starts_with(&format!("{}\\", fl.trim_end_matches('\\'))))) && !f.protected && !f.is_virtual {
                            f.marked = m;
                        }
                    }
                }
            }
            Act::MarkType(ext, m) => {
                if !unique {
                    app.undo.push(snapshot);
                }
                if let Some(files) = list_mut(app, unique) {
                    for f in files.iter_mut().filter(|f| f.ext == ext && !f.protected && !f.is_virtual) {
                        f.marked = m;
                    }
                }
            }
            Act::MarkDrive(d, m) => {
                if !unique {
                    app.undo.push(snapshot);
                }
                if let Some(files) = list_mut(app, unique) {
                    for f in files.iter_mut().filter(|f| f.drive == d && !f.protected && !f.is_virtual) {
                        f.marked = m;
                    }
                }
            }
            Act::FilterFolder(f) => {
                let v = view(app, unique);
                v.path_filter = Some(f);
                v.order_dirty = true;
            }
            Act::FilterGroup(g) => {
                let v = view(app, unique);
                v.group_filter = Some(g);
                v.order_dirty = true;
            }
            Act::FilterType(t) => {
                let v = view(app, unique);
                v.type_filter = Some(t);
                v.order_dirty = true;
            }
            Act::ClearFilters => view(app, unique).clear_filters(),
            Act::DropSel => {
                let sel = view(app, unique).selected.clone();
                if let Some(files) = list_mut(app, unique) {
                    let mut k = 0;
                    files.retain(|_| {
                        let keep = !sel.contains(&k);
                        k += 1;
                        keep
                    });
                }
                let v = view(app, unique);
                v.selected.clear();
                v.order_dirty = true;
                app.undo.clear();
            }
            Act::DropFolder(folder) => {
                let fl = folder.to_lowercase();
                if let Some(files) = list_mut(app, unique) {
                    files.retain(|f| {
                        let a = f.folder.to_lowercase();
                        !(a == fl || a.starts_with(&format!("{}\\", fl.trim_end_matches('\\'))))
                    });
                }
                let v = view(app, unique);
                v.selected.clear();
                v.order_dirty = true;
                app.undo.clear();
            }
            Act::IgnoreSel => {
                let files = list(app, unique).to_vec();
                let sel: Vec<usize> = view(app, unique).selected.iter().copied().collect();
                for i in sel {
                    if let Some(f) = files.get(i) {
                        app.saved.settings.ignore_list.push(f.path.clone());
                    }
                }
            }
            Act::IgnoreFolder(f) => app.saved.settings.ignore_list.push(f),
            Act::ProtectFolder(folder, on) => {
                let fl = folder.to_lowercase();
                if let Some(files) = list_mut(app, unique) {
                    for f in files.iter_mut() {
                        let a = f.folder.to_lowercase();
                        if a == fl || a.starts_with(&format!("{}\\", fl.trim_end_matches('\\'))) {
                            f.protected = on;
                            if on {
                                f.marked = false;
                            }
                        }
                    }
                }
            }
            Act::Sort(c) => {
                let v = view(app, unique);
                if v.sort_col == Some(c) {
                    if v.sort_asc {
                        v.sort_asc = false;
                    } else {
                        v.sort_col = None;
                    }
                } else {
                    v.sort_col = Some(c);
                    v.sort_asc = true;
                }
                v.order_dirty = true;
            }
            Act::SetLocFolder(f) => {
                app.sel.loc_folder = f;
                app.sel.open_location = true;
                app.dup_view.sel_asst_open = true;
            }
        }
    }
    if app.saved.settings.auto_hide_single && !unique {
        if let Some(files) = list_mut(app, false) {
            let mut c: HashMap<u32, usize> = HashMap::new();
            for f in files.iter() {
                *c.entry(f.group).or_insert(0) += 1;
            }
            let before = files.len();
            files.retain(|f| c.get(&f.group).copied().unwrap_or(0) > 1);
            if files.len() != before {
                app.dup_view.order_dirty = true;
                app.dup_view.selected.clear();
                app.undo.clear();
            }
        }
    }
    let v = view(app, unique);
    if v.mark_filter != MarkFilter::None {
        v.order_dirty = true;
    }
}

fn view_ref(app: &App, unique: bool) -> &ListView {
    if unique { &app.uni_view } else { &app.dup_view }
}

fn expander(ui: &mut egui::Ui, p: &theme::Palette, open: &mut bool, title: &str, icon: Icon) {
    let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
    ui.painter().rect_filled(r, CornerRadius::same(6), if *open { p.tab_selected } else { p.panel_alt });
    ui.painter().rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0, if *open { p.border_laser } else { p.border }), egui::StrokeKind::Inside);
    icons::paint(ui.painter(), icon, egui::Rect::from_min_size(egui::pos2(r.left() + 8.0, r.top() + 7.0), egui::vec2(18.0, 18.0)), if *open { p.accent } else { p.accent2 });
    ui.painter().text(egui::pos2(r.left() + 34.0, r.center().y), egui::Align2::LEFT_CENTER, title, egui::FontId::new(13.5, theme::bold_family()), p.text);
    icons::paint(ui.painter(), if *open { Icon::ArrowUp } else { Icon::ArrowDown }, egui::Rect::from_min_size(egui::pos2(r.right() - 22.0, r.top() + 10.0), egui::vec2(12.0, 12.0)), p.text_light);
    if resp.clicked() {
        *open = !*open;
    }
}

fn scope(app: &App) -> Vec<usize> {
    if app.dup_view.filters_used() > 0 {
        app.dup_view.order.clone()
    } else {
        (0..list(app, false).len()).collect()
    }
}

fn pref_relevant(kind: select::PrefKind, mode: ScanMode) -> bool {
    match kind {
        select::PrefKind::LargestDims | select::PrefKind::SmallestDims => mode == ScanMode::Image,
        select::PrefKind::LongestDuration | select::PrefKind::ShortestDuration => matches!(mode, ScanMode::Audio | ScanMode::Video),
        _ => true,
    }
}

fn selection_assistant(app: &mut App, ui: &mut egui::Ui, p: &theme::Palette) {
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    theme::panel_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height((ui.available_height() - 24.0).max(200.0));
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
            icons::paint(ui.painter(), Icon::Wand, r, p.accent2);
            ui.label(theme::bold(tr("selection assistant"), 16.0).color(p.accent2));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("✕").clicked() {
                    app.dup_view.sel_asst_open = false;
                }
            });
        });
        if app.dup_view.filters_used() > 0 {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(15.0, 15.0), egui::Sense::hover());
                icons::paint(ui.painter(), Icon::Filter, r, p.removal);
                ui.label(RichText::new(tr("within filtered files")).small().color(p.removal));
            });
        }
        ui.add_space(4.0);
        let mut run_group = false;
        let mut run_text: Option<bool> = None;
        let mut run_loc = false;
        egui::ScrollArea::vertical().id_salt("selasst").max_height((ui.available_height() - 92.0).max(120.0)).auto_shrink([false, false]).show(ui, |ui| {
            let mut open = app.sel.open_group;
            expander(ui, p, &mut open, &tr("mark by group"), Icon::Duplicate);
            app.sel.open_group = open;
            if open {
                ui.add_space(4.0);
                egui::ComboBox::from_id_salt("gmode").width(ui.available_width() - 8.0).selected_text(tr(app.sel.group_mode.key())).show_ui(ui, |ui| {
                    for m in GroupMode::ALL {
                        ui.selectable_value(&mut app.sel.group_mode, m, tr(m.key()));
                    }
                });
                ui.label(RichText::new(tr("preferring to mark")).small().color(p.text_light));
                let mode = app.saved.criteria.mode;
                let visible_idx: Vec<usize> = (0..app.sel.prefs.len()).filter(|&k| pref_relevant(app.sel.prefs[k].kind, mode)).collect();
                let mut swap: Option<(usize, usize)> = None;
                for (vi, &k) in visible_idx.iter().enumerate() {
                    let kind = app.sel.prefs[k].kind;
                    ui.horizontal(|ui| {
                        let pr = &mut app.sel.prefs[k];
                        ui.checkbox(&mut pr.on, "");
                        if kind.uses_text() {
                            egui::ComboBox::from_id_salt(("pc", k)).width(76.0).selected_text(tr(select::COLUMNS[pr.column.min(8)])).show_ui(ui, |ui| {
                                for (ci, c) in select::COLUMNS.iter().enumerate() {
                                    ui.selectable_value(&mut pr.column, ci, tr(c));
                                }
                            });
                            ui.label(RichText::new(tr(kind.key())).small());
                            if matches!(kind, select::PrefKind::ColumnContains | select::PrefKind::ColumnNotContains | select::PrefKind::ColumnStartsWith) {
                                ui.add(egui::TextEdit::singleline(&mut pr.text).desired_width(56.0));
                            }
                        } else {
                            let label = tr(kind.key());
                            let width = (ui.available_width() - 68.0).max(40.0);
                            ui.add_sized([width, 20.0], egui::Label::new(RichText::new(&label).size(12.5)).wrap()).on_hover_text(label);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("▼").clicked() && vi + 1 < visible_idx.len() {
                                swap = Some((k, visible_idx[vi + 1]));
                            }
                            if ui.small_button("▲").clicked() && vi > 0 {
                                swap = Some((visible_idx[vi - 1], k));
                            }
                        });
                    });
                }
                if let Some((a, b)) = swap {
                    app.sel.prefs.swap(a, b);
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("reset")).clicked() {
                        let keep = app.sel.group_mode;
                        app.sel = select::Assistant::default();
                        app.sel.group_mode = keep;
                    }
                    ui.checkbox(&mut app.sel.leave_existing, tr("leave existing marks unchanged"));
                });
                if ui.add(egui::Button::new(theme::bold(format!("✔ {}", tr("mark by group")), 13.5)).min_size(egui::vec2(ui.available_width(), 30.0))).clicked() {
                    run_group = true;
                }
                ui.add_space(6.0);
            }
            let mut open = app.sel.open_text;
            expander(ui, p, &mut open, &tr("mark by text pattern"), Icon::Text);
            app.sel.open_text = open;
            if open {
                ui.add_space(4.0);
                egui::Grid::new("tp").num_columns(2).show(ui, |ui| {
                    ui.label(tr("column name"));
                    egui::ComboBox::from_id_salt("tpc").selected_text(tr(select::COLUMNS[app.sel.text_column.min(8)])).show_ui(ui, |ui| {
                        for (ci, c) in select::COLUMNS.iter().enumerate() {
                            ui.selectable_value(&mut app.sel.text_column, ci, tr(c));
                        }
                    });
                    ui.end_row();
                    ui.label(tr("text"));
                    ui.add(egui::TextEdit::singleline(&mut app.sel.text_pattern).desired_width(160.0));
                    ui.end_row();
                });
                ui.checkbox(&mut app.sel.text_whole, tr("match whole column"));
                ui.checkbox(&mut app.sel.text_case, tr("case sensitive"));
                ui.checkbox(&mut app.sel.text_regex, tr("use regular expressions"));
                ui.checkbox(&mut app.sel.text_leave, tr("leave existing marks unchanged"));
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(tr("mark")).min_size(egui::vec2(92.0, 26.0))).clicked() {
                        run_text = Some(true);
                    }
                    if ui.add(egui::Button::new(tr("unmark")).min_size(egui::vec2(92.0, 26.0))).clicked() {
                        run_text = Some(false);
                    }
                });
                ui.add_space(6.0);
            }
            let mut open = app.sel.open_location;
            expander(ui, p, &mut open, &tr("mark by location"), Icon::Folder);
            app.sel.open_location = open;
            if open {
                ui.add_space(4.0);
                ui.label(tr("folder name"));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut app.sel.loc_folder).desired_width(ui.available_width() - 36.0));
                    if ui.small_button("…").clicked() {
                        if let Some(d) = rfd::FileDialog::new().set_title(tr("select folder")).pick_folder() {
                            app.sel.loc_folder = d.to_string_lossy().to_string();
                        }
                    }
                });
                ui.checkbox(&mut app.sel.loc_subfolders, tr("including subfolders"));
                ui.radio_value(&mut app.sel.loc_mode, 0, tr("mark all files that duplicate this folder elsewhere"));
                ui.radio_value(&mut app.sel.loc_mode, 1, tr("mark the files in this folder that have duplicates elsewhere"));
                ui.checkbox(&mut app.sel.loc_preserve, if app.sel.loc_mode == 0 { tr("also preserve files in this folder") } else { tr("also preserve files elsewhere") });
                if ui.add(egui::Button::new(tr("mark")).min_size(egui::vec2(96.0, 26.0))).clicked() {
                    run_loc = true;
                }
            }
        });
        let sc = scope(app);
        if run_group || run_text.is_some() || run_loc {
            let snapshot: Vec<bool> = list(app, false).iter().map(|f| f.marked).collect();
            app.undo.push(snapshot);
            let sel = std::mem::take(&mut app.sel);
            let msg = if let Some(files) = list_mut(app, false) {
                if run_group {
                    let n = select::mark_by_group(files, &sc, &sel);
                    format!("{} ({})", crate::i18n::tr(&lang, "files marked").replace("{n}", &files.iter().filter(|f| f.marked).count().to_string()), n)
                } else if let Some(m) = run_text {
                    match select::mark_by_text(files, &sc, &sel, m) {
                        Ok(n) => crate::i18n::tr(&lang, "processed n files").replace("{n}", &n.to_string()),
                        Err(_) => tr("invalid regex"),
                    }
                } else {
                    let n = select::mark_by_location(files, &sc, &sel);
                    crate::i18n::tr(&lang, "processed n files").replace("{n}", &n.to_string())
                }
            } else {
                String::new()
            };
            app.sel = sel;
            app.sel.last_message = msg;
            app.dup_view.order_dirty = true;
        }
        if !app.sel.last_message.is_empty() {
            ui.label(RichText::new(&app.sel.last_message).small().color(p.accent2));
        }
        theme::laser_divider(ui, p);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!app.undo.is_empty(), egui::Button::new(format!("↶ {}", tr("undo last select operation")))).clicked() {
                if let Some(s) = app.undo.pop() {
                    if let Some(files) = list_mut(app, false) {
                        for (f, m) in files.iter_mut().zip(s) {
                            f.marked = m;
                        }
                    }
                    app.dup_view.order_dirty = true;
                }
            }
            if ui.button(tr("unmark all")).clicked() {
                let snapshot: Vec<bool> = list(app, false).iter().map(|f| f.marked).collect();
                app.undo.push(snapshot);
                if let Some(files) = list_mut(app, false) {
                    for i in sc.clone() {
                        files[i].marked = false;
                    }
                }
                app.dup_view.order_dirty = true;
            }
            if ui.button(tr("invert marked files")).clicked() {
                let snapshot: Vec<bool> = list(app, false).iter().map(|f| f.marked).collect();
                app.undo.push(snapshot);
                if let Some(files) = list_mut(app, false) {
                    for i in sc.clone() {
                        if !files[i].protected && !files[i].is_virtual {
                            files[i].marked = !files[i].marked;
                        }
                    }
                }
                app.dup_view.order_dirty = true;
            }
        });
    });
}

#[cfg(test)]
mod sort_tests {
    use super::*;

    #[test]
    fn cached_text_sort_preserves_groups_direction_and_original_ties() {
        let files: Vec<_> = [(2, "Atlas"), (1, "Zoo"), (1, "Ä"), (1, "ä"), (2, "Bee")]
            .into_iter().map(|(group, name)| FileItem { group, name: name.into(), ..Default::default() }).collect();
        for (grouped, asc, expected) in [
            (true, true, [1, 2, 3, 0, 4]), (true, false, [2, 3, 1, 4, 0]),
            (false, true, [0, 4, 1, 2, 3]), (false, false, [2, 3, 1, 4, 0]),
        ] {
            let mut order = [4, 3, 2, 1, 0];
            sort_order(&mut order, &files, grouped, Some(Col::Name), asc);
            assert_eq!(order, expected);
        }
    }
}
