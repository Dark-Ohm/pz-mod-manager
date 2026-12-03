//! Автопорядок модов: зависимости (`require=`) идут раньше зависящих от них.
//! Переставляются только те моды, что стоят не так: остальные остаются на своих местах.
use crate::mods::Mod;
use std::collections::{HashMap, HashSet, VecDeque};

/// Ставит зависимости выше зависящих от них модов, трогая только неправильно стоящие.
/// Моды без зависимостей и уже правильные пары не двигаются.
/// Возвращает (новый порядок, предупреждения, сколько модов переставлено).
pub fn smart_sort(order: &[String], installed: &HashMap<String, Mod>) -> (Vec<String>, Vec<String>, usize) {
    let cyclic = cycle_members(order, installed);
    let mut out = order.to_vec();
    let mut moved = 0;
    // Одна перестановка может открыть следующую (A требует B, B требует C),
    // поэтому проходим заново, пока есть что переставлять.
    for _ in 0..out.len().max(1) {
        let mut changed = false;
        let mut i = 0;
        while i < out.len() {
            let deps = installed.get(&out[i]).map(|m| m.requires.clone()).unwrap_or_default();
            let mut placed = 0;
            for dep in deps {
                // Моды из цикла зависимостей не трогаем: у них нет правильного места.
                if cyclic.contains(&dep) {
                    continue;
                }
                let Some(j) = out.iter().position(|x| *x == dep) else { continue };
                if j > i {
                    let item = out.remove(j);
                    out.insert(i, item);
                    placed += 1;
                    moved += 1;
                    changed = true;
                }
            }
            i += 1 + placed;
        }
        if !changed {
            break;
        }
    }
    let mut warnings = vec![];
    if !cyclic.is_empty() {
        let rest: Vec<&str> = order.iter().filter(|id| cyclic.contains(*id)).map(String::as_str).collect();
        warnings.push(tf!("цикл зависимостей, оставлены как стоят: {}", rest.join(", ")));
    }
    (out, warnings, moved)
}

/// Моды, участвующие в цикле зависимостей (или зависящие от него): их порядок не определить.
fn cycle_members(order: &[String], installed: &HashMap<String, Mod>) -> HashSet<String> {
    let index: HashMap<&str, usize> = order.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    let n = order.len();
    let mut indeg = vec![0usize; n];
    let mut users: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, id) in order.iter().enumerate() {
        let Some(m) = installed.get(id) else { continue };
        for dep in &m.requires {
            if let Some(&j) = index.get(dep.as_str()) {
                if j != i && !users[j].contains(&i) {
                    indeg[i] += 1;
                    users[j].push(i);
                }
            }
        }
    }
    let mut ready: VecDeque<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    let mut done = 0usize;
    while let Some(i) = ready.pop_front() {
        done += 1;
        for &u in &users[i] {
            indeg[u] -= 1;
            if indeg[u] == 0 {
                ready.push_back(u);
            }
        }
    }
    if done == n {
        return HashSet::new();
    }
    order.iter().enumerate().filter(|(i, _)| indeg[*i] > 0).map(|(_, id)| id.clone()).collect()
}

/// Группа зависимостей: мод и всё, что он требует, а также моды, требующие его.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepGroup {
    /// вершина группы — мод, от которого зависят остальные; `None` — моды без зависимостей
    pub root: Option<String>,
    /// позиции в порядке загрузки
    pub members: Vec<usize>,
}

/// Группы по `require=`: связанные моды рядом, одиночные — одной общей группой в конце.
pub fn dependency_groups(order: &[String], installed: &HashMap<String, Mod>) -> Vec<DepGroup> {
    let n = order.len();
    let index: HashMap<&str, usize> = order.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    let mut parent: Vec<usize> = (0..n).collect();
    for (i, id) in order.iter().enumerate() {
        let Some(m) = installed.get(id) else { continue };
        for dep in &m.requires {
            if let Some(&j) = index.get(dep.as_str()) {
                let a = find(&mut parent, i);
                let b = find(&mut parent, j);
                if a != b {
                    parent[a] = b;
                }
            }
        }
    }
    let mut comps: std::collections::BTreeMap<usize, Vec<usize>> = std::collections::BTreeMap::new();
    for i in 0..n {
        let root = find(&mut parent, i);
        comps.entry(root).or_default().push(i);
    }
    let mut groups = vec![];
    let mut singles = vec![];
    for (_, members) in comps {
        if members.len() == 1 {
            singles.push(members[0]);
            continue;
        }
        // вершина — мод, от которого зависят остальные (его самого никто в группе не требует)
        let root = members
            .iter()
            .copied()
            .find(|&i| members.iter().all(|&k| k == i || installed.get(&order[k]).is_none_or(|m| !m.requires.iter().any(|r| r == &order[i]))))
            // весь набор в цикле — показываем от первого мода
            .unwrap_or(members[0]);
        groups.push(DepGroup { root: Some(order[root].clone()), members });
    }
    groups.sort_by_key(|g| g.members[0]);
    if !singles.is_empty() {
        groups.push(DepGroup { root: None, members: singles });
    }
    groups
}

fn find(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn m(id: &str, req: &[&str]) -> Mod {
        Mod {
            id: id.into(),
            name: id.into(),
            description: String::new(),
            requires: req.iter().map(|s| s.to_string()).collect(),
            workshop_id: None,
            url: None,
            path: PathBuf::new(),
            source: crate::mods::Source::ServerLocal,
        }
    }

    fn inst() -> HashMap<String, Mod> {
        [m("a", &["c"]), m("b", &[]), m("c", &["d"]), m("d", &[]), m("e", &[])]
            .into_iter()
            .map(|x| (x.id.clone(), x))
            .collect()
    }

    #[test]
    fn only_wrong_mods_are_moved() {
        let order: Vec<String> = ["a", "b", "c", "d", "e"].iter().map(|s| s.to_string()).collect();
        let (out, warnings, moved) = smart_sort(&order, &inst());
        assert!(warnings.is_empty());
        assert_eq!(out, ["d", "c", "a", "b", "e"]);
        assert_eq!(moved, 2, "переставлены только c и d");
    }

    #[test]
    fn sorted_order_is_left_alone() {
        let order: Vec<String> = ["d", "c", "a", "b", "e"].iter().map(|s| s.to_string()).collect();
        let (out, warnings, moved) = smart_sort(&order, &inst());
        assert!(warnings.is_empty());
        assert_eq!(out, order);
        assert_eq!(moved, 0);
    }

    #[test]
    fn dependency_cycle_is_reported_and_kept() {
        let inst: HashMap<String, Mod> = [m("a", &["b"]), m("b", &["a"]), m("c", &[])]
            .into_iter()
            .map(|x| (x.id.clone(), x))
            .collect();
        let order: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let (out, warnings, moved) = smart_sort(&order, &inst);
        assert_eq!(out, order);
        assert_eq!(moved, 0);
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn dependency_groups_keep_chain_together() {
        let order: Vec<String> = ["d", "c", "a", "b", "e"].iter().map(|s| s.to_string()).collect();
        let groups = dependency_groups(&order, &inst());
        assert_eq!(groups[0], DepGroup { root: Some("a".into()), members: vec![0, 1, 2] });
        assert_eq!(groups[1], DepGroup { root: None, members: vec![3, 4] });
    }
}
