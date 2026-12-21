// 즐겨찾기: 이름을 붙인 주소 목록들을 실행 파일 옆 JSON 파일에 저장하고 불러오는 모듈
use crate::*;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Favorite {
    pub(crate) name: String,
    pub(crate) list: String,
}

// JSON 배열 [{"name": "...", "list": "..."}] 을 읽는다. 이름이 비었거나 모양이 틀린 항목은 건너뛴다
pub(crate) fn parse_favorites(text: &str) -> Result<Vec<Favorite>, String> {
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let items = value.as_array().ok_or_else(|| "not a JSON array".to_string())?;
    let mut out: Vec<Favorite> = Vec::new();
    for item in items {
        let name = item.get("name").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
        let list = item.get("list").and_then(|v| v.as_str()).unwrap_or("");
        if !name.is_empty() {
            upsert_favorite(&mut out, name, list);
        }
    }
    Ok(out)
}

pub(crate) fn serialize_favorites(favs: &[Favorite]) -> String {
    let items: Vec<serde_json::Value> = favs
        .iter()
        .map(|f| serde_json::json!({ "name": f.name, "list": f.list }))
        .collect();
    serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".to_string())
}

// 같은 이름(대소문자 무시)이 있으면 목록을 바꾸고 true, 없으면 끝에 더하고 false
pub(crate) fn upsert_favorite(favs: &mut Vec<Favorite>, name: &str, list: &str) -> bool {
    let name = name.trim();
    if let Some(f) = favs.iter_mut().find(|f| f.name.eq_ignore_ascii_case(name) || f.name == name) {
        f.name = name.to_string();
        f.list = list.to_string();
        true
    } else {
        favs.push(Favorite { name: name.to_string(), list: list.to_string() });
        false
    }
}

// 이름(대소문자 무시)이 같은 항목의 위치
pub(crate) fn find_favorite(favs: &[Favorite], name: &str) -> Option<usize> {
    let name = name.trim();
    favs.iter().position(|f| f.name.eq_ignore_ascii_case(name) || f.name == name)
}

// 파일이 없으면 빈 목록, 읽기나 해석에 실패하면 Err
pub(crate) fn read_favorites_file() -> Result<Vec<Favorite>, String> {
    match std::fs::read(app_path(FAVORITES_FILE)) {
        Ok(bytes) => parse_favorites(&String::from_utf8(bytes).map_err(|e| e.to_string())?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

pub(crate) fn write_favorites_file(favs: &[Favorite]) -> std::io::Result<()> {
    std::fs::write(app_path(FAVORITES_FILE), serialize_favorites(favs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favorites_round_trip_keeps_order_and_text() {
        let favs = vec![
            Favorite { name: "Office".into(), list: "192.168.0.1 Router\n10.0.0.0/30\n".into() },
            Favorite { name: "웹 서버".into(), list: "example.com:443\n\"quoted\"\n".into() },
        ];
        assert_eq!(parse_favorites(&serialize_favorites(&favs)).unwrap(), favs);
    }

    #[test]
    fn empty_bad_and_nameless_entries() {
        assert_eq!(parse_favorites("").unwrap(), vec![]);
        assert_eq!(parse_favorites("\u{feff}[]").unwrap(), vec![]);
        assert!(parse_favorites("{oops").is_err());
        assert!(parse_favorites("{}").is_err());
        let favs = parse_favorites(r#"[{"name":"  ","list":"a"},{"list":"b"},{"name":" A ","list":"c"},7]"#).unwrap();
        assert_eq!(favs, vec![Favorite { name: "A".into(), list: "c".into() }]);
    }

    #[test]
    fn upsert_replaces_same_name_ignoring_case() {
        let mut favs = Vec::new();
        assert!(!upsert_favorite(&mut favs, "Lab", "1.1.1.1"));
        assert!(upsert_favorite(&mut favs, " lab ", "8.8.8.8"));
        assert_eq!(favs, vec![Favorite { name: "lab".into(), list: "8.8.8.8".into() }]);
        assert_eq!(find_favorite(&favs, "LAB"), Some(0));
        assert_eq!(find_favorite(&favs, "x"), None);
    }
}
