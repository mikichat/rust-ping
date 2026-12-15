// 호스트 목록 텍스트와 CIDR을 핑 대상 목록으로 바꾸는 파서
use crate::*;

#[derive(Clone, PartialEq)]
pub(crate) struct Target {
    pub(crate) name: String,
    pub(crate) port: Option<u16>,
    pub(crate) description: String,
}

// CIDR(예: 192.168.0.0/24)을 주소 목록으로 펼친다. 16~32비트만 받는다
pub(crate) fn expand_cidr(text: &str, skip_first: bool, skip_last: bool) -> Option<Vec<Target>> {
    let (addr, prefix) = text.split_once('/')?;
    let ip: Ipv4Addr = addr.trim().parse().ok()?;
    let prefix: u32 = prefix.trim().parse().ok()?;
    if !(16..=32).contains(&prefix) {
        return None;
    }
    let size = 1u32 << (32 - prefix);
    let base = u32::from(ip) & !(size - 1);
    let mut list = Vec::new();
    for offset in 0..size {
        if (offset == 0 && skip_first) || (offset == size - 1 && skip_last) {
            continue;
        }
        list.push(Target {
            name: Ipv4Addr::from(base + offset).to_string(),
            port: None,
            description: String::new(),
        });
    }
    Some(list)
}

// 줄마다 "주소[:포트]"를 읽는다. 설명 형식을 켜면 뒤의 글자를 설명으로 쓴다
pub(crate) fn parse_targets(text: &str, use_desc: bool, skip_first: bool, skip_last: bool) -> Vec<Target> {
    text.lines()
        .flat_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return Vec::new();
            }
            if let Some(list) = expand_cidr(line, skip_first, skip_last) {
                return list;
            }
            let (address, description) = if use_desc {
                match line.split_once(char::is_whitespace) {
                    Some((addr, desc)) => (addr, desc.trim().to_string()),
                    None => (line, String::new()),
                }
            } else {
                (line, String::new())
            };
            let (name, port) = match address.rsplit_once(':') {
                Some((host, port_text)) => match port_text.parse::<u16>() {
                    Ok(port) => (host.to_string(), Some(port)),
                    Err(_) => (address.to_string(), None),
                },
                None => (address.to_string(), None),
            };
            vec![Target { name, port, description }]
        })
        .collect()
}
