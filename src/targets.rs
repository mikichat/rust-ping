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
    // /31과 /32에는 네트워크·브로드캐스트 주소가 없으므로 건너뛰지 않는다
    let (skip_first, skip_last) = if prefix >= 31 { (false, false) } else { (skip_first, skip_last) };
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
            let (address, description) = if use_desc {
                match line.split_once(char::is_whitespace) {
                    Some((addr, desc)) => (addr, desc.trim().to_string()),
                    None => (line, String::new()),
                }
            } else {
                (line, String::new())
            };
            if let Some(list) = expand_cidr(address, skip_first, skip_last) {
                return list
                    .into_iter()
                    .map(|target| Target { description: description.clone(), ..target })
                    .collect();
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cidr_with_description_expands_and_gives_each_target_the_description() {
        let all = parse_targets("192.168.0.0/30 office", true, false, false);
        assert_eq!(all.len(), 4);
        assert_eq!(all[0].name, "192.168.0.0");
        assert_eq!(all[3].name, "192.168.0.3");
        assert!(all.iter().all(|t| t.description == "office" && t.port.is_none()));

        let trimmed = parse_targets("192.168.0.0/30 office", true, true, true);
        assert_eq!(trimmed.len(), 2);
        assert_eq!(trimmed[0].name, "192.168.0.1");
        assert_eq!(trimmed[1].name, "192.168.0.2");
        assert!(trimmed.iter().all(|t| t.description == "office"));
    }

    #[test]
    fn slash_32_is_kept_when_skip_flags_are_on() {
        let targets = parse_targets("10.0.0.5/32", true, true, true);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].name, "10.0.0.5");
    }

    #[test]
    fn slash_31_is_kept_when_skip_flags_are_on() {
        let targets = parse_targets("10.0.0.4/31", true, true, true);
        assert_eq!(targets.len(), 2);
        assert_eq!(targets[0].name, "10.0.0.4");
        assert_eq!(targets[1].name, "10.0.0.5");
    }
}
