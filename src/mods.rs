use crate::i18n::t;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    ServerLocal,
    ClientLocal,
    ClientWorkshop,
    ServerWorkshop,
    Cache,
}

impl Source {
    pub fn label(self) -> String {
        match self {
            Source::ServerLocal => t("сервер (локально)"),
            Source::ClientLocal => t("клиент (локально)"),
            Source::ClientWorkshop => t("клиент (Steam)"),
            Source::ServerWorkshop => t("сервер"),
            Source::Cache => t("загружено"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Mod {
    pub id: String,
    pub name: String,
    pub description: String,
    pub requires: Vec<String>,
    pub workshop_id: Option<String>,
    /// `url=` из mod.info (часто ссылка на воркшоп)
    pub url: Option<String>,
    pub path: PathBuf,
    pub source: Source,
}

fn parse_mod_info(path: &Path, source: Source) -> Option<Mod> {
    let text = std::fs::read_to_string(path).ok()?;
    let text = text.trim_start_matches('\u{feff}');
    let (mut id, mut name, mut desc, mut req, mut url) = (None, None, String::new(), vec![], None);
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let v = v.trim();
        match k.trim().to_lowercase().as_str() {
            "id" => id = Some(v.to_string()),
            "name" => name = Some(v.to_string()),
            "description" => {
                if !desc.is_empty() {
                    desc.push(' ');
                }
                desc.push_str(v)
            }
            "url" if !v.is_empty() => url = Some(v.to_string()),
            "require" => {
                req = v
                    .split(',')
                    .map(|s| s.trim().trim_start_matches('\\').to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            }
            _ => {}
        }
    }
    let id = id.filter(|s| !s.is_empty())?;
    // .../108600/<workshop_id>/...
    let comps: Vec<String> = path.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let workshop_id = comps
        .windows(2)
        .find(|w| w[0] == "108600" && !w[1].is_empty() && w[1].chars().all(|c| c.is_ascii_digit()))
        .map(|w| w[1].clone());
    Some(Mod {
        name: name.unwrap_or_else(|| id.clone()),
        id,
        description: desc,
        requires: req,
        workshop_id,
        url,
        path: path.parent()?.to_path_buf(),
        source,
    })
}

// This manager build targets the installed PZ 42.22 release. PZ selects
// version folders by major and minor, with common as the metadata fallback.
const SUPPORTED_MOD_VERSION: (u32, u32) = (42, 22);

fn metadata_rank(path: &Path) -> Option<(u32, u32, u32)> {
    let folder = path.parent()?.file_name()?.to_str()?;
    if folder == "common" {
        return Some((1, 0, 0));
    }
    let mut parts = folder.split('.');
    let Some(major) = parts.next().and_then(|part| part.parse::<u32>().ok()) else {
        return Some((0, 0, 0));
    };
    let minor = parts.next().map_or(Some(0), |part| part.parse::<u32>().ok())?;
    ((42, 0)..=SUPPORTED_MOD_VERSION).contains(&(major, minor)).then_some((2, major, minor))
}

pub fn scan(root: &Path, source: Source) -> Vec<Mod> {
    let mut seen = HashMap::new();
    let mut out = Vec::new();
    for entry in WalkDir::new(root).max_depth(6).into_iter().filter_map(Result::ok) {
        if entry.file_name() != "mod.info" {
            continue;
        }
        let Some(rank) = metadata_rank(entry.path()) else { continue };
        let Some(mod_info) = parse_mod_info(entry.path(), source) else { continue };
        let key = (mod_info.id.clone(), mod_info.workshop_id.clone());
        let index = out.len();
        let (best_rank, slot) = seen.entry(key).or_insert((rank, index));
        if *slot == index {
            out.push(mod_info);
        } else if rank > *best_rank {
            *best_rank = rank;
            out[*slot] = mod_info;
        }
    }
    out
}

#[cfg(test)]
#[test]
fn build_42_prefers_newest_compatible_metadata() {
    let rank = |dir: &str| metadata_rank(&Path::new(dir).join("mod.info"));
    assert!(rank("42.13") > rank("42.12"));
    assert!(rank("42.0") > rank("common"));
    assert!(rank("common") > rank("Tomb Body"));
    assert_eq!(rank("42.23"), None);
    assert_eq!(rank("41"), None);
}

/// Все моды, видимые окружению: локальные сервера и клиента, воркшоп клиента и сервера
pub struct EnvScan {
    pub all: Vec<Mod>,
    /// первый найденный мод с каждым id
    pub installed: HashMap<String, Mod>,
    /// id мода → воркшоп-элементы, которые его заявляют (больше одного — конфликт)
    pub dups: HashMap<String, Vec<String>>,
}

/// Конфликт id: один `id` лежит в двух и более РАЗНЫХ воркшоп-элементах.
/// Локальная копия рядом с воркшопным оригиналом (после «установить») — это один и тот же мод.
pub fn find_dups(all: &[Mod]) -> HashMap<String, Vec<String>> {
    let mut keys: HashMap<&str, std::collections::BTreeSet<&str>> = HashMap::new();
    for m in all {
        let e = keys.entry(m.id.as_str()).or_default();
        if let Some(w) = &m.workshop_id {
            e.insert(w.as_str());
        }
    }
    keys.into_iter().filter(|(_, w)| w.len() > 1).map(|(id, w)| (id.to_string(), w.into_iter().map(String::from).collect())).collect()
}

/// Steam updates the app manifest during downloads and changes the content directory
/// when items appear or are removed. Observe both without walking the whole library.
pub fn workshop_stamp(content: &Path) -> [Option<std::time::SystemTime>; 2] {
    let modified = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let manifest = content.parent().and_then(Path::parent)
        .and_then(|root| modified(&root.join("appworkshop_108600.acf")));
    [modified(content), manifest]
}

pub fn missing_workshop_items(list: &str, available: &HashSet<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    list.split(';')
        .map(str::trim)
        .filter(|id| !id.is_empty() && !available.contains(*id) && seen.insert(*id))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
#[test]
fn workshop_missing_items_keep_ini_order_and_are_deduplicated() {
    let available = HashSet::from(["12".to_owned()]);
    assert_eq!(missing_workshop_items("13;12; 14 ;13;", &available), ["13", "14"]);
}

pub fn scan_env(s: &crate::config::Settings, srv: &crate::config::ServerCfg) -> EnvScan {
    let user_dir = crate::platform::zomboid_user_dir();
    let steam_default = !srv.nosteam && (srv.cache_dir == user_dir
        || srv.cache_dir.canonicalize().ok().zip(user_dir.canonicalize().ok()).is_some_and(|(a, b)| a == b));
    let mut all = Vec::new();
    if !steam_default {
        all.extend(scan(&srv.mods_dir(), Source::ServerLocal));
        all.extend(scan(&srv.client_mods_dir(s), Source::ClientLocal));
    }
    all.extend(scan(&s.client_workshop_dir, Source::ClientWorkshop));
    if !steam_default {
        all.extend(scan(&srv.workshop_dir, Source::ServerWorkshop));
    }
    let mut installed = HashMap::new();
    for m in &all {
        installed.entry(m.id.clone()).or_insert_with(|| m.clone());
    }
    let dups = find_dups(&all);
    EnvScan { all, installed, dups }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warn,
}

#[derive(Clone)]
pub struct Issue {
    pub sev: Severity,
    pub msg: String,
}

/// Проверка порядка и зависимостей; результат по id мода
pub fn check(order: &[String], installed: &HashMap<String, Mod>, dups: &HashMap<String, Vec<String>>) -> HashMap<String, Vec<Issue>> {
    let pos: HashMap<&str, usize> = order.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    let mut out: HashMap<String, Vec<Issue>> = HashMap::new();
    let mut add = |id: &str, sev, msg: String| out.entry(id.to_string()).or_default().push(Issue { sev, msg });
    for (i, id) in order.iter().enumerate() {
        let Some(m) = installed.get(id) else {
            add(id, Severity::Error, t("мод не найден на диске").into());
            continue;
        };
        if let Some(ws) = dups.get(id) {
            add(id, Severity::Warn, tf!("id занят несколькими воркшоп-модами: {}", ws.join(", ")));
        }
        for r in &m.requires {
            if !installed.contains_key(r) {
                add(id, Severity::Error, tf!("не установлена зависимость «{}»", r));
            } else if let Some(&p) = pos.get(r.as_str()) {
                if p > i {
                    add(id, Severity::Warn, tf!("«{}» должен стоять выше в списке", r));
                }
            } else {
                add(id, Severity::Error, tf!("зависимость «{}» выключена", r));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: &str, ws: Option<&str>, source: Source) -> Mod {
        Mod { id: id.into(), name: id.into(), description: String::new(), requires: vec![], workshop_id: ws.map(String::from), url: None, path: PathBuf::new(), source }
    }

    #[test]
    fn local_copy_of_a_workshop_mod_is_not_a_conflict() {
        // ZombieBuddy: копия в mods/ сервера и клиента + оригинал в Steam Workshop
        let all = [m("ZB", None, Source::ServerLocal), m("ZB", None, Source::ClientLocal), m("ZB", Some("111"), Source::ClientWorkshop)];
        assert!(find_dups(&all).is_empty());
    }

    #[test]
    fn two_workshop_items_with_one_id_conflict() {
        let all = [m("X", Some("222"), Source::ClientWorkshop), m("X", Some("111"), Source::ServerWorkshop), m("X", None, Source::ServerLocal), m("Y", Some("5"), Source::Cache)];
        let d = find_dups(&all);
        assert_eq!(d.len(), 1);
        assert_eq!(d["X"], ["111", "222"]);
        let installed: HashMap<String, Mod> = all.iter().map(|m| (m.id.clone(), m.clone())).collect();
        let issues = check(&["X".into()], &installed, &d);
        assert_eq!(issues["X"].len(), 1);
        assert!(issues["X"][0].msg.contains("111, 222"));
    }
}
