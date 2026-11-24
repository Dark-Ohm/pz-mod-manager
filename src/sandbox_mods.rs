//! Какому моду принадлежит таблица SandboxVars: в `media/sandbox-options.txt` мода есть строки
//! `option <Таблица>.<Ключ>`. Нужно, чтобы показывать в песочнице названия модов, а не имена таблиц.
use crate::mods::Mod;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Owner {
    pub id: String,
    pub name: String,
}

/// Таблицы, которые мод объявляет в sandbox-options.txt
pub fn tables_in(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let l = line.trim();
        let Some(rest) = l.get(..7).filter(|p| p.eq_ignore_ascii_case("option ")).map(|_| l[7..].trim_start()) else { continue };
        let name: &str = rest.split(|c: char| c.is_whitespace() || c == '{').next().unwrap_or("");
        if let Some((table, key)) = name.split_once('.') {
            if !table.is_empty() && !key.is_empty() {
                out.insert(table.to_string());
            }
        }
    }
    out
}

/// Где у мода лежит sandbox-options.txt: рядом с mod.info, в `common` и в корне мода
fn option_files(m: &Mod) -> Vec<PathBuf> {
    let mut dirs = vec![m.path.clone()];
    if let Some(root) = m.path.parent() {
        dirs.push(root.join("common"));
        dirs.push(root.to_path_buf());
    }
    dirs.into_iter().map(|d| d.join("media").join("sandbox-options.txt")).filter(|p| p.is_file()).collect()
}

/// Таблица SandboxVars → моды, которые её объявляют
pub fn owners<'a>(mods: impl Iterator<Item = &'a Mod>) -> HashMap<String, Vec<Owner>> {
    let mut out: HashMap<String, Vec<Owner>> = HashMap::new();
    for m in mods {
        for file in option_files(m) {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            for table in tables_in(&text) {
                let list = out.entry(table).or_default();
                if !list.iter().any(|o| o.id == m.id) {
                    list.push(Owner { id: m.id.clone(), name: m.name.clone() });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::Source;

    #[test]
    fn finds_tables_in_sandbox_options() {
        let txt = "\u{feff}VERSION = 1,\n\noption ALife.Raid_Enabled\n{\n  type = boolean, default = true,\n}\n  Option ALife.Car_Ram{ type = integer }\noption Other.X {\n}\noption NoDot\n{\n}\noption .Bad\n{\n}\n-- option Commented.Key\n";
        assert_eq!(tables_in(txt).into_iter().collect::<Vec<_>>(), ["ALife", "Other"]);
    }

    #[test]
    fn owners_are_read_from_the_mod_folder_and_its_common_dir() {
        let root = std::env::temp_dir().join(format!("pzmm-owners-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // <Мод>/42/mod.info + <Мод>/common/media/sandbox-options.txt
        std::fs::create_dir_all(root.join("A/42")).unwrap();
        std::fs::create_dir_all(root.join("A/common/media")).unwrap();
        std::fs::write(root.join("A/common/media/sandbox-options.txt"), "option TableA.One\n{\n}\n").unwrap();
        // <Мод>/media/sandbox-options.txt рядом с mod.info
        std::fs::create_dir_all(root.join("B/media")).unwrap();
        std::fs::write(root.join("B/media/sandbox-options.txt"), "option TableB.One\n{\n}\noption TableA.Two\n{\n}\n").unwrap();
        let m = |id: &str, path: &str| Mod {
            id: id.into(),
            name: format!("Мод {id}"),
            description: String::new(),
            requires: vec![],
            workshop_id: None,
            url: None,
            path: root.join(path),
            source: Source::ServerLocal,
        };
        let mods = [m("a", "A/42"), m("b", "B"), m("c", "C")];
        let o = owners(mods.iter());
        assert_eq!(o["TableA"].iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["a", "b"], "таблицу могут объявлять несколько модов");
        assert_eq!(o["TableB"], [Owner { id: "b".into(), name: "Мод b".into() }]);
        assert!(!o.values().flatten().any(|x| x.id == "c"), "у мода без sandbox-options.txt таблиц нет");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Только чтение: PZ_SANDBOX_FILE=<…_SandboxVars.lua> PZ_MODS_DIRS=<dir>:<dir> cargo test real_owners -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_owners() {
        let text = std::fs::read_to_string(std::env::var("PZ_SANDBOX_FILE").unwrap()).unwrap();
        let mut all = vec![];
        for d in std::env::var("PZ_MODS_DIRS").unwrap().split(':') {
            all.extend(crate::mods::scan(std::path::Path::new(d), Source::ServerLocal));
        }
        let o = owners(all.iter());
        let fields = crate::sandbox::parse(&text);
        let tables: BTreeSet<&str> = fields.iter().filter(|f| f.section == crate::sandbox_groups::MODS && f.category != crate::sandbox::ROOT).map(|f| f.sub.as_str()).collect();
        let missing: Vec<&&str> = tables.iter().filter(|t| !o.contains_key(**t)).collect();
        println!("модов на диске: {}, таблиц в файле: {}, без владельца: {} {:?}", all.len(), tables.len(), missing.len(), missing);
        for t in tables.iter().take(12) {
            println!("  {t} → {:?}", o.get(*t).map(|v| v.iter().map(|x| x.name.as_str()).collect::<Vec<_>>()));
        }
    }
}
