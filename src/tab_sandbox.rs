//! Вкладка «Песочница»: шаблоны серверов и редактор SandboxVars.lua.
use crate::i18n::t;
use crate::sandbox::{self, Kind};
use crate::{App, sandbox_groups, sandbox_mods, templates};
use eframe::egui::{self, Color32, RichText};
use std::collections::{HashMap, HashSet};

impl App {
    fn sb_load(&mut self) {
        let path = sandbox::path(self.store.settings.server());
        self.sb_fields = std::fs::read_to_string(&path).map(|t| sandbox::parse(&t)).unwrap_or_default();
        self.sb_edits.clear();
        self.sb_status = if path.exists() { tf!("{} полей · {}", self.sb_fields.len(), path.display()) } else { tf!("Нет файла {}", path.display()) };
        self.sb_for = path;
    }

    pub fn tab_sandbox(&mut self, ui: &mut egui::Ui) {
        let path = sandbox::path(self.store.settings.server());
        if self.sb_for != path {
            self.sb_load();
        }
        // чьи таблицы — по sandbox-options.txt установленных модов; пересчёт, когда набор модов изменился
        if self.sb_owners_n != self.installed.len() {
            self.sb_owners = sandbox_mods::owners(self.installed.values());
            self.sb_owners_n = self.installed.len();
        }
        let running = self.server_running();

        ui.heading(t("Шаблоны сервера"));
        ui.weak(t("Меняют только уже существующие ключи в ini и SandboxVars. Пароли, порты и имя сервера не трогаются. Перед записью делается копия .bak-<время>."));
        let tpls = templates::all();
        let mut apply: Option<usize> = None;
        ui.horizontal_wrapped(|ui| {
            for (i, t) in tpls.iter().enumerate() {
                let r = ui.add_enabled(!running, egui::Button::new(&t.name)).on_hover_text(format!("{}\n[{}]", t.description, t.tags.join(", ")));
                if r.clicked() {
                    self.tpl_confirm = Some(i);
                }
            }
        });
        if running {
            ui.colored_label(Color32::from_rgb(230, 180, 70), t("Сервер запущен — останови его, чтобы применять шаблоны и сохранять песочницу."));
        }
        if let Some(i) = self.tpl_confirm {
            let tpl = &tpls[i];
            egui::Frame::new().fill(Color32::from_rgb(40, 38, 28)).corner_radius(6).inner_margin(8).show(ui, |ui| {
                ui.label(RichText::new(tf!("Применить «{}» к серверу «{}»?", tpl.name, self.store.settings.server().name)).strong());
                ui.label(&tpl.description);
                ui.horizontal(|ui| {
                    if ui.button(t("Применить")).clicked() {
                        apply = Some(i);
                    }
                    if ui.button(t("Отмена")).clicked() {
                        self.tpl_confirm = None;
                    }
                });
            });
        }
        if let Some(i) = apply {
            self.tpl_confirm = None;
            let srv = self.store.settings.server().clone();
            self.status = match templates::apply(&srv, running, &tpls[i]) {
                Ok(r) => tf!("Шаблон «{}»: ini {} ключей, песочница {} из {}", tpls[i].name, r.ini_applied.len(), r.sandbox_applied, r.sandbox_total),
                Err(e) => tf!("Шаблон не применён: {}", e),
            };
            self.sb_load();
        }

        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.heading(t("Песочница"));
            ui.add(egui::TextEdit::singleline(&mut self.sb_filter).hint_text(t("🔍 поиск по ключу, описанию или моду")).desired_width(240.0));
            ui.checkbox(&mut self.sb_only_changed, t("только изменённые"));
            ui.checkbox(&mut self.sb_hide_disabled, t("скрыть выключенные моды")).on_hover_text(t("Скрыть настройки модов, которых нет в включённой сборке. Сами таблицы остаются в файле."));
            if ui.button(t("⟳ Перечитать")).clicked() {
                self.sb_load();
                self.sb_owners_n = usize::MAX;
            }
            let n = self.sb_edits.len();
            if ui.add_enabled(n > 0 && !running, egui::Button::new(tf!("💾 Сохранить ({})", n))).clicked() {
                let changes: Vec<(String, String, String)> = self.sb_edits.iter().map(|((c, k), v)| (c.clone(), k.clone(), v.clone())).collect();
                self.status = match std::fs::read_to_string(&path) {
                    Ok(text) => {
                        let (new, done) = sandbox::update(&text, &changes);
                        match crate::atomic::write(&path, new.as_bytes()) {
                            Ok(_) => tf!("SandboxVars сохранён: изменено {} из {}", done, n),
                            Err(e) => tf!("Ошибка записи: {}", format!("{e:#}")),
                        }
                    }
                    Err(e) => tf!("Ошибка чтения: {}", e),
                };
                self.sb_load();
            }
        });
        ui.weak(&self.sb_status);

        let q = self.sb_filter.to_lowercase();
        let only = self.sb_only_changed;
        let hide = self.sb_hide_disabled;
        let searching = !q.is_empty() || only;
        // поля на время рисования выносим из self: строки правят self.sb_edits
        let fields_all = std::mem::take(&mut self.sb_fields);
        let infos = self.sb_mod_infos(&fields_all);
        let edited = |edits: &HashMap<(String, String), String>, f: &sandbox::Field| !edits.is_empty() && edits.contains_key(&(f.category.clone(), f.key.clone()));
        let visible = |f: &&sandbox::Field| !(hide && f.section == sandbox_groups::MODS && infos.get(&f.sub).is_some_and(|i| i.enabled == Some(false)));
        // поиск находит и по названию мода, и по имени группы внутри мода
        let by_name = |f: &sandbox::Field| f.section == sandbox_groups::MODS && (f.group.to_lowercase().contains(&q) || infos.get(&f.sub).is_some_and(|i| i.search.contains(&q)));
        let all = sandbox_groups::group(fields_all.iter().filter(visible));
        let shown = sandbox_groups::group(
            fields_all
                .iter()
                .filter(visible)
                .filter(|f| q.is_empty() || f.key.to_lowercase().contains(&q) || f.desc.to_lowercase().contains(&q) || by_name(f))
                .filter(|f| !only || edited(&self.sb_edits, f)),
        );
        // (имя, всего, подходит под поиск, изменено) — для разделов
        let counts: Vec<(&str, usize, usize, usize)> = all
            .iter()
            .map(|s| {
                let changed = s.fields().filter(|f| edited(&self.sb_edits, f)).count();
                (s.name, s.len(), shown.iter().find(|x| x.name == s.name).map_or(0, |x| x.len()), changed)
            })
            .collect();
        // моды внутри раздела «Моды»: по названию, а не по имени таблицы
        let shown_mods = shown.iter().find(|s| s.name == sandbox_groups::MODS);
        let mut mod_rows: Vec<ModRow> = all
            .iter()
            .find(|s| s.name == sandbox_groups::MODS)
            .map(|s| {
                s.subs
                    .iter()
                    .filter_map(|b| {
                        let i = infos.get(b.name)?;
                        Some(ModRow {
                            table: b.name,
                            info: i,
                            total: b.len(),
                            n: shown_mods.and_then(|m| m.subs.iter().find(|x| x.name == b.name)).map_or(0, |x| x.len()),
                            changed: b.fields().filter(|f| edited(&self.sb_edits, f)).count(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        mod_rows.sort_by_cached_key(|r| r.info.label.to_lowercase());
        if !self.sb_section.is_empty() && !counts.iter().any(|c| c.0 == self.sb_section) {
            self.sb_section.clear();
        }
        if self.sb_section != sandbox_groups::MODS || !mod_rows.iter().any(|r| r.table == self.sb_mod) {
            self.sb_mod.clear();
        }
        let shown_total: usize = counts.iter().map(|c| c.2).sum();
        // результаты поиска раскрываем сами, только если их немного: тысячи строк разом тормозят кадр
        let expand = searching && shown_total <= EXPAND_MAX;
        let side_label = |name: String, total: usize, n: usize, changed: usize| {
            let mut label = format!("{} · {}", name, if searching { n } else { total });
            if changed > 0 {
                label += &format!("  ✎ {changed}");
            }
            if searching && n == 0 { RichText::new(label).weak() } else { RichText::new(label) }
        };

        let mut reset: HashSet<(String, String)> = HashSet::new();
        egui::Panel::left("sb_sections").resizable(false).exact_size(232.0).show_inside(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                if ui.selectable_label(self.sb_section.is_empty(), format!("{} · {}", t("Все разделы"), shown_total)).clicked() {
                    self.sb_section.clear();
                    self.sb_mod.clear();
                }
                ui.separator();
                for (name, total, n, changed) in &counts {
                    let is_mods = *name == sandbox_groups::MODS;
                    let selected = self.sb_section == *name && (!is_mods || self.sb_mod.is_empty());
                    if ui.selectable_label(selected, side_label(t(name), *total, *n, *changed)).clicked() {
                        self.sb_section = name.to_string();
                        self.sb_mod.clear();
                    }
                    // каждый мод — своя запись с настоящим названием; список виден, пока выбран раздел «Моды»
                    if is_mods && self.sb_section == *name {
                        ui.indent("sb_mods", |ui| {
                            ui.add(egui::TextEdit::singleline(&mut self.sb_mod_filter).hint_text(t("🔍 найти мод")).desired_width(f32::INFINITY));
                            let mf = self.sb_mod_filter.to_lowercase();
                            for r in mod_rows.iter().filter(|r| mf.is_empty() || r.info.search.contains(&mf)) {
                                let mut text = side_label(r.info.label.clone(), r.total, r.n, r.changed);
                                if r.info.enabled == Some(false) {
                                    text = text.weak();
                                }
                                let resp = ui.selectable_label(self.sb_mod == r.table, text).on_hover_text(format!("{}\n{}\n{}", r.info.label, tf!("таблица {}", r.table), sb_mod_status(r.info.enabled)));
                                if resp.clicked() {
                                    self.sb_mod = r.table.to_string();
                                }
                            }
                        });
                    }
                }
            });
        });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            let picked = self.sb_section.clone();
            let mod_sel = self.sb_mod.clone();
            let one = !picked.is_empty();
            let one_mod = one && !mod_sel.is_empty();
            let nothing = !shown.iter().any(|s| (!one || s.name == picked) && (!one_mod || s.subs.iter().any(|b| b.name == mod_sel)));
            if let Some(i) = infos.get(mod_sel.as_str()).filter(|_| one_mod) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&i.label).strong());
                    ui.weak(tf!("таблица {}", mod_sel));
                    ui.weak(sb_mod_status(i.enabled));
                });
                ui.separator();
            }
            egui::ScrollArea::vertical().id_salt(("sb_scroll", &picked, &mod_sel)).auto_shrink([false; 2]).show(ui, |ui| {
                if nothing {
                    ui.weak(t("Ничего не найдено"));
                }
                for sec in shown.iter().filter(|s| !one || s.name == picked) {
                    if one {
                        self.sb_subs(ui, sec, expand, true, one_mod.then_some(mod_sel.as_str()), &mut reset);
                        continue;
                    }
                    // обзор: каждый раздел сворачивается целиком
                    let changed = sec.fields().filter(|f| edited(&self.sb_edits, f)).count();
                    let hdr = egui::CollapsingHeader::new(RichText::new(sb_title(&t(sec.name), sec.len(), changed)).strong())
                        .id_salt(("sb_sec", sec.name, expand))
                        .default_open(expand)
                        .show(ui, |ui| self.sb_subs(ui, sec, expand, false, None, &mut reset));
                    hdr.header_response.context_menu(|ui| sb_reset_menu(ui, sec.fields().copied(), &mut reset));
                }
            });
        });
        self.sb_fields = fields_all;
        if !reset.is_empty() {
            self.sb_edits.retain(|k, _| !reset.contains(k));
        }
    }

    /// Название мода по таблице SandboxVars; владелец не найден — имя таблицы
    fn sb_mod_label(&self, table: &str) -> String {
        self.sb_owners.get(table).and_then(|o| o.first()).map_or_else(|| table.to_string(), |o| o.name.clone())
    }

    /// Название, строка поиска и «включён ли в сборке» для каждого мода из файла песочницы
    fn sb_mod_infos(&self, fields: &[sandbox::Field]) -> HashMap<String, ModInfo> {
        let on: HashSet<&str> = self.store.profile().enabled.iter().map(String::as_str).collect();
        let mut out: HashMap<String, ModInfo> = HashMap::new();
        for f in fields.iter().filter(|f| f.section == sandbox_groups::MODS) {
            if out.contains_key(&f.sub) {
                continue;
            }
            let owners = self.sb_owners.get(&f.sub);
            let label = owners.and_then(|o| o.first()).map_or_else(|| f.sub.clone(), |o| o.name.clone());
            let ids = owners.map(|o| o.iter().map(|x| x.id.as_str()).collect::<Vec<_>>().join(" ")).unwrap_or_default();
            let enabled = owners.map(|o| o.iter().any(|x| on.contains(x.id.as_str())));
            out.insert(f.sub.clone(), ModInfo { search: format!("{label} {} {ids}", f.sub).to_lowercase(), label, enabled });
        }
        out
    }

    /// Подразделы раздела (у «Моды» — сами моды): сворачиваемые блоки. С `only_mod` показан один
    /// мод без своего заголовка — его уже выбрали слева.
    fn sb_subs(&mut self, ui: &mut egui::Ui, sec: &sandbox_groups::Section, expand: bool, top: bool, only_mod: Option<&str>, reset: &mut HashSet<(String, String)>) {
        let mut subs: Vec<&sandbox_groups::Sub> = sec.subs.iter().filter(|b| only_mod.is_none_or(|m| b.name == m)).collect();
        if sec.name == sandbox_groups::MODS {
            subs.sort_by_cached_key(|b| self.sb_mod_label(b.name).to_lowercase());
        }
        for sub in subs {
            if only_mod.is_some() {
                self.sb_groups(ui, sec.name, sub, expand, reset);
                continue;
            }
            let changed = sub.fields().filter(|f| self.sb_edits.contains_key(&(f.category.clone(), f.key.clone()))).count();
            let name = if sec.name == sandbox_groups::MODS { self.sb_mod_label(sub.name) } else { t(sub.name) };
            let title = sb_title(&name, sub.len(), changed);
            let title = if top { RichText::new(title).strong() } else { RichText::new(title) };
            // модов много — свёрнуты, пока ничего не ищем
            let open = expand || sec.name != sandbox_groups::MODS;
            let hdr = egui::CollapsingHeader::new(title)
                .id_salt(("sb_sub", sec.name, sub.name, expand))
                .default_open(open)
                .show(ui, |ui| self.sb_groups(ui, sec.name, sub, expand, reset));
            hdr.header_response.context_menu(|ui| sb_reset_menu(ui, sub.fields().copied(), reset));
        }
    }

    /// Группы одного подраздела; без разбивки (`name == ""`) настройки идут сразу
    fn sb_groups(&mut self, ui: &mut egui::Ui, section: &str, sub: &sandbox_groups::Sub, expand: bool, reset: &mut HashSet<(String, String)>) {
        for g in &sub.groups {
            if g.name.is_empty() {
                self.sb_rows(ui, &g.fields);
                continue;
            }
            let changed = g.fields.iter().filter(|f| self.sb_edits.contains_key(&(f.category.clone(), f.key.clone()))).count();
            let hdr = egui::CollapsingHeader::new(sb_title(&t(g.name), g.fields.len(), changed))
                .id_salt(("sb_grp", section, sub.name, g.name, expand))
                .default_open(expand)
                .show(ui, |ui| self.sb_rows(ui, &g.fields));
            hdr.header_response.context_menu(|ui| sb_reset_menu(ui, g.fields.iter().copied(), reset));
        }
    }

    fn sb_rows(&mut self, ui: &mut egui::Ui, fields: &[&sandbox::Field]) {
        for f in fields {
            self.sb_row(ui, f);
            ui.add_space(2.0);
        }
    }

    /// Одна настройка: подпись, подходящий регулятор, сброс; правый клик — меню
    fn sb_row(&mut self, ui: &mut egui::Ui, f: &sandbox::Field) {
        let id = (f.category.clone(), f.key.clone());
        let changed = self.sb_edits.contains_key(&id);
        let mut cur = self.sb_edits.get(&id).cloned().unwrap_or_else(|| f.value.clone());
        let before = cur.clone();
        let warn = Color32::from_rgb(230, 180, 70);
        let resp = egui::Frame::new()
            .fill(if changed { Color32::from_rgb(44, 40, 28) } else { Color32::from_rgb(30, 33, 30) })
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let lab = ui.add(egui::Label::new(if changed { RichText::new(&f.key).strong().color(warn) } else { RichText::new(&f.key).strong() }).sense(egui::Sense::click()));
                    if !f.desc.is_empty() {
                        lab.on_hover_text(&f.desc);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let reset = ui.add_enabled(changed, egui::Button::new("↺").small()).on_hover_text(t("Вернуть как в файле"));
                        if reset.clicked() {
                            cur = f.value.clone();
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| sb_control(ui, f, &mut cur));
                    });
                });
                if !f.desc.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&f.desc).small().weak()).wrap());
                }
            })
            .response;
        resp.context_menu(|ui| {
            if ui.add_enabled(changed, egui::Button::new(t("↺ Вернуть как в файле"))).clicked() {
                cur = f.value.clone();
                ui.close();
            }
            if let Some(d) = &f.default {
                let label = f.options.iter().find(|(n, _)| n == d).map(|(_, l)| format!("{d} — {l}")).unwrap_or_else(|| d.clone());
                if ui.button(tf!("⟲ По умолчанию: {}", label)).clicked() {
                    cur = d.clone();
                    ui.close();
                }
            }
            if f.kind == Kind::Bool && ui.button(t("⇄ Переключить")).clicked() {
                cur = (cur != "true").to_string();
                ui.close();
            }
            ui.separator();
            if ui.button(t("📋 Копировать ключ")).clicked() {
                ui.ctx().copy_text(f.key.clone());
                ui.close();
            }
            if ui.button(t("📋 Копировать значение")).clicked() {
                ui.ctx().copy_text(cur.clone());
                ui.close();
            }
            if !f.desc.is_empty() && ui.button(t("📋 Копировать описание")).clicked() {
                ui.ctx().copy_text(f.desc.clone());
                ui.close();
            }
        });
        if cur != before {
            if cur == f.value {
                self.sb_edits.remove(&id);
            } else {
                self.sb_edits.insert(id, cur);
            }
        }
    }
}

/// Больше найденных настроек — заголовки остаются свёрнутыми
const EXPAND_MAX: usize = 300;

struct ModInfo {
    label: String,
    /// название, имя таблицы и id мода в нижнем регистре — для поиска
    search: String,
    /// включён ли мод в сборке; `None` — владельца таблицы не нашли
    enabled: Option<bool>,
}

struct ModRow<'a> {
    table: &'a str,
    info: &'a ModInfo,
    total: usize,
    n: usize,
    changed: usize,
}

fn sb_mod_status(enabled: Option<bool>) -> String {
    match enabled {
        Some(true) => t("включён в сборке"),
        Some(false) => t("выключен в сборке"),
        None => t("мод не определён"),
    }
}

/// «Название (число) · ✎ изменено»
fn sb_title(name: &str, n: usize, changed: usize) -> String {
    if changed > 0 { format!("{name} ({n}) · ✎ {changed}") } else { format!("{name} ({n})") }
}

/// Пункт меню заголовка: вернуть все правки в этом блоке
fn sb_reset_menu<'a>(ui: &mut egui::Ui, fields: impl Iterator<Item = &'a sandbox::Field>, reset: &mut HashSet<(String, String)>) {
    if ui.button(t("↺ Сбросить изменения в разделе")).clicked() {
        reset.extend(fields.map(|f| (f.category.clone(), f.key.clone())));
        ui.close();
    }
}

/// Регулятор под тип настройки: переключатель, список вариантов, ползунок или поле
fn sb_control(ui: &mut egui::Ui, f: &sandbox::Field, cur: &mut String) {
    match f.kind {
        Kind::Bool => {
            let mut b = cur == "true";
            if toggle(ui, &mut b).changed() {
                *cur = b.to_string();
            }
            ui.label(if b { t("включено") } else { t("выключено") });
        }
        _ if !f.options.is_empty() => {
            let shown = f.options.iter().find(|(n, _)| n == cur).map(|(n, l)| format!("{n} — {l}")).unwrap_or_else(|| cur.clone());
            egui::ComboBox::from_id_salt((&f.category, &f.key)).width(260.0).selected_text(shown).show_ui(ui, |ui| {
                for (n, l) in &f.options {
                    ui.selectable_value(cur, n.clone(), format!("{n} — {l}"));
                }
            });
        }
        Kind::Number => {
            let is_float = cur.contains('.') || f.min.is_some_and(|m| m.fract() != 0.0) || f.max.is_some_and(|m| m.fract() != 0.0);
            let mut v: f64 = cur.parse().unwrap_or(0.0);
            let (lo, hi) = match (f.min, f.max) {
                (Some(a), Some(b)) if b > a => (a.min(v), b.max(v)),
                _ => (v.min(0.0), (v.abs() * 4.0).max(10.0)),
            };
            let wide = hi - lo > 1.0e6;
            let r = if wide {
                ui.add(egui::DragValue::new(&mut v).speed(((hi - lo) / 1000.0).max(1.0)))
            } else {
                ui.add_sized([260.0, 18.0], egui::Slider::new(&mut v, lo..=hi).clamping(egui::SliderClamping::Never))
            };
            if r.changed() {
                *cur = if is_float { format_float(v) } else { format!("{}", v.round() as i64) };
            }
            if let Some(d) = &f.default {
                ui.weak(tf!("по умолч. {}", d));
            }
        }
        Kind::Text => {
            ui.add(egui::TextEdit::singleline(cur).desired_width(260.0));
        }
    }
}

fn format_float(v: f64) -> String {
    let s = format!("{:.4}", v);
    let s = s.trim_end_matches('0');
    if s.ends_with('.') { format!("{s}0") } else { s.to_string() }
}

/// Переключатель «рычаг»
fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let size = egui::vec2(38.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let bg = if *on { Color32::from_rgb(70, 140, 80) } else { Color32::from_rgb(70, 70, 70) };
    let r = rect.height() / 2.0;
    ui.painter().rect_filled(rect, r, bg);
    let cx = egui::lerp((rect.left() + r)..=(rect.right() - r), t);
    ui.painter().circle_filled(egui::pos2(cx, rect.center().y), r - 3.0, Color32::WHITE);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

#[cfg(test)]
mod tests {
    use crate::{App, config::Store, sandbox};
    use eframe::egui;

    /// Ванильные поля, малый мод `SomeMod` и крупный `BigMod`, который делится на группы по префиксу
    fn file() -> String {
        let mut s = String::from("SandboxVars = {\n    VERSION = 6,\n    -- Zombies count. Default = Normal\n    -- 1 = Insane\n    -- 4 = Normal\n    Zombies = 4,\n    FoodLootNew = 0.8,\n    CarSpawnRate = 3,\n");
        s += "    ZombieLore = {\n        Speed = 2,\n    },\n    SomeMod = {\n        Level = 1,\n    },\n    BigMod = {\n";
        for p in ["Raid", "Car", "Talk"] {
            for i in 0..12 {
                s += &format!("        {p}_Opt{i} = {i},\n");
            }
        }
        s + "    },\n}\n"
    }
    const TOTAL: usize = 6 + 36;

    fn frame(ctx: &egui::Context, a: &mut App) {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1100.0, 700.0)));
        let mut out = ctx.run_ui(raw, |ui| a.tab_sandbox(ui));
        out.textures_delta.clear();
    }

    /// Вкладка рисуется при любом выборе раздела и мода, поиске и «только изменённые»; поля после кадра на месте
    #[test]
    fn sandbox_tab_renders_in_every_mode() {
        let dir = std::env::temp_dir().join(format!("pzmm-sbtab-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut a = App::new();
        a.store = Store::default();
        a.store.settings.server_mut().cache_dir = dir.clone();
        a.store.settings.server_mut().name = "tab".into();
        std::fs::create_dir_all(dir.join("Server")).unwrap();
        std::fs::write(sandbox::path(a.store.settings.server()), file()).unwrap();
        // BigMod принадлежит установленному моду «Big Mod Deluxe»; в сборку он пока не включён
        let mod_dir = dir.join("mods/bigmod");
        std::fs::create_dir_all(mod_dir.join("media")).unwrap();
        std::fs::write(mod_dir.join("media/sandbox-options.txt"), "option BigMod.Raid_Opt0\n{\n}\n").unwrap();
        let big = crate::mods::Mod {
            id: "bigmod".into(),
            name: "Big Mod Deluxe".into(),
            description: String::new(),
            requires: vec![],
            workshop_id: None,
            url: None,
            path: mod_dir,
            source: crate::mods::Source::ServerLocal,
        };
        a.installed.insert(big.id.clone(), big);
        let ctx = egui::Context::default();

        frame(&ctx, &mut a);
        assert_eq!(a.sb_fields.len(), TOTAL, "поля прочитаны и возвращены после кадра");
        assert_eq!(a.sb_owners["BigMod"][0].name, "Big Mod Deluxe", "владелец таблицы найден по sandbox-options.txt");
        assert_eq!(a.sb_mod_label("BigMod"), "Big Mod Deluxe");
        assert_eq!(a.sb_mod_label("SomeMod"), "SomeMod", "без владельца — имя таблицы");
        a.sb_edits.insert((sandbox::ROOT.into(), "Zombies".into()), "2".into());
        a.sb_edits.insert(("BigMod".into(), "Car_Opt3".into()), "9".into());
        for (section, module) in [("", ""), ("Зомби", ""), ("Мир и время", ""), ("Лут", ""), ("Моды", ""), ("Моды", "BigMod"), ("Моды", "SomeMod"), ("Моды", "нет такого мода"), ("Прочее", ""), ("нет такого раздела", "")] {
            a.sb_section = section.into();
            a.sb_mod = module.into();
            for (filter, only, hide) in [("", false, false), ("zom", false, false), ("opt", false, false), ("deluxe", false, false), ("raid", false, false), ("", true, false), ("нет совпадений", false, false), ("", false, true)] {
                a.sb_filter = filter.into();
                a.sb_only_changed = only;
                a.sb_hide_disabled = hide;
                a.sb_mod_filter = if hide { "big".into() } else { String::new() };
                frame(&ctx, &mut a);
                frame(&ctx, &mut a);
                assert_eq!(a.sb_fields.len(), TOTAL, "раздел «{section}», мод «{module}», поиск «{filter}», скрытие {hide}");
            }
        }
        assert_eq!(a.sb_section, "", "выбор несуществующего раздела сбрасывается на «Все разделы»");
        assert_eq!(a.sb_mod, "");
        // мод не в сборке: при скрытии его нет в списке, а выбор сбрасывается
        a.sb_hide_disabled = true;
        a.sb_filter.clear();
        a.sb_only_changed = false;
        a.sb_section = "Моды".into();
        a.sb_mod = "BigMod".into();
        frame(&ctx, &mut a);
        assert_eq!(a.sb_mod, "", "скрытый мод нельзя оставить выбранным");
        a.store.profile_mut().enabled.push("bigmod".into());
        a.sb_mod = "BigMod".into();
        frame(&ctx, &mut a);
        assert_eq!(a.sb_mod, "BigMod", "включённый в сборку мод остаётся при скрытии выключенных");
        assert_eq!(a.sb_edits.len(), 2, "рисование не теряет правки");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Время кадра на реальном файле: PZ_SANDBOX_FILE=<…_SandboxVars.lua> cargo test --release sandbox_tab_frame_time -- --ignored --nocapture
    #[test]
    #[ignore]
    fn sandbox_tab_frame_time() {
        let file = std::path::PathBuf::from(std::env::var("PZ_SANDBOX_FILE").unwrap());
        let mut a = App::new();
        a.store = Store::default();
        let srv = a.store.settings.server_mut();
        srv.cache_dir = file.parent().unwrap().parent().unwrap().to_path_buf();
        srv.name = file.file_name().unwrap().to_string_lossy().trim_end_matches("_SandboxVars.lua").to_string();
        let ctx = egui::Context::default();
        let time = |a: &mut App, what: &str| {
            frame(&ctx, a);
            let t0 = std::time::Instant::now();
            for _ in 0..5 {
                frame(&ctx, a);
            }
            println!("{what}: {:.1} мс/кадр, полей {}", t0.elapsed().as_secs_f64() * 200.0, a.sb_fields.len());
        };
        time(&mut a, "все разделы");
        a.sb_section = "Моды".into();
        time(&mut a, "раздел «Моды»");
        a.sb_filter = "e".into();
        time(&mut a, "«Моды», поиск «e» (всё раскрыто)");
        a.sb_section.clear();
        time(&mut a, "все разделы, поиск «e» (всё раскрыто)");
    }
}
