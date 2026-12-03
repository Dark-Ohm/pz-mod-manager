//! Минимальная работа с servertest-подобными ini: чтение ключей и точечная замена
//! (сохраняет CRLF/LF, порядок строк и комментарии).
use crate::atomic;
use anyhow::Result;
use std::path::Path;

pub fn get(text: &str, key: &str) -> Option<String> {
    let pre = format!("{key}=");
    text.lines().find(|l| l.starts_with(&pre)).map(|l| l[pre.len()..].trim().to_string())
}

pub fn read_key(path: &Path, key: &str) -> Option<String> {
    get(&std::fs::read_to_string(path).ok()?, key)
}

/// Пара портов сервера годится: числа от 1024 до 65535, разные.
pub fn ports_valid(port: &str, udp: &str) -> bool {
    let ok = |v: &str| v.trim().parse::<u16>().is_ok_and(|n| n >= 1024);
    ok(port) && ok(udp) && port.trim() != udp.trim()
}

/// Порты из полей «Сеть», которые ещё не записаны в ini (`saved` — то, что сейчас в ini).
/// None — ничего не менялось или значения неверные.
pub fn pending_ports(edited: (&str, &str), saved: (&str, &str)) -> Option<Vec<(String, String)>> {
    let (p, u) = (edited.0.trim(), edited.1.trim());
    if (p, u) == (saved.0.trim(), saved.1.trim()) || !ports_valid(p, u) {
        return None;
    }
    Some(vec![("DefaultPort".into(), p.into()), ("UDPPort".into(), u.into())])
}

/// Заменяет значения только у УЖЕ существующих ключей (неизвестные пропускает).
/// Возвращает (применённые ключи, путь бэкапа).
pub fn set_existing(path: &Path, kv: &[(String, String)]) -> Result<(Vec<String>, Option<std::path::PathBuf>)> {
    let text = std::fs::read_to_string(path)?;
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut applied = vec![];
    let lines: Vec<String> = text
        .lines()
        .map(|l| {
            for (k, v) in kv {
                if l.starts_with(&format!("{k}=")) {
                    applied.push(k.clone());
                    return format!("{k}={v}");
                }
            }
            l.to_string()
        })
        .collect();
    let bak = atomic::write(path, (lines.join(eol) + eol).as_bytes())?;
    Ok((applied, bak))
}
