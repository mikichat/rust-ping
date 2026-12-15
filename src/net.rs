// ICMP/TCP 핑 한 건과 핑 라운드(동시 작업 스레드)를 실행하는 네트워크 모듈
use crate::*;

#[repr(C)]
pub(crate) struct IpOptionInformation {
    pub(crate) ttl: u8,
    pub(crate) tos: u8,
    pub(crate) flags: u8,
    pub(crate) options_size: u8,
    pub(crate) options_data: *mut u8,
}

#[repr(C)]
pub(crate) struct IcmpEchoReply {
    pub(crate) address: u32,
    pub(crate) status: u32,
    pub(crate) round_trip_time: u32,
    pub(crate) data_size: u16,
    pub(crate) reserved: u16,
    pub(crate) data: *mut c_void,
    pub(crate) options: IpOptionInformation,
}

#[link(name = "iphlpapi")]
unsafe extern "system" {
    pub(crate) fn IcmpCreateFile() -> isize;
    pub(crate) fn IcmpCloseHandle(handle: isize) -> i32;
    pub(crate) fn IcmpSendEcho(
        handle: isize,
        dest: u32,
        request: *const c_void,
        request_size: u16,
        options: *const IpOptionInformation,
        reply: *mut c_void,
        reply_size: u32,
        timeout: u32,
    ) -> u32;
}

pub(crate) struct Job {
    pub(crate) host_id: u64,
    pub(crate) target: Target,
    pub(crate) ip: Option<Ipv4Addr>,
    pub(crate) timeout_ms: u32,
    pub(crate) size: u32,
    pub(crate) ip_options: Option<(u8, u8)>,
}

pub(crate) struct PingResult {
    pub(crate) host_id: u64,
    pub(crate) ip: Option<Ipv4Addr>,
    pub(crate) record: Record,
}

pub(crate) fn elapsed_ms(start: Instant) -> f32 {
    start.elapsed().as_secs_f64() as f32 * 1000.0
}

pub(crate) fn status_text(code: u32) -> String {
    let en = match code {
        0 => "Success",
        11002 => "Destination Net Unreachable",
        11003 => "Destination Host Unreachable",
        11004 => "Destination Protocol Unreachable",
        11009 => "Packet Too Big",
        11010 => "Request Timeout",
        11013 => "TTL Expired In Transit",
        11014 => "TTL Expired In Reassemble",
        other => return fill(tr("Error {}"), &[&other]),
    };
    tr(en).to_string()
}

// 리터럴 IPv4는 바로 반환하고, 그 밖의 이름은 timeout_ms 안에 풀리지 않으면 None을 반환한다
pub(crate) fn resolve_with_timeout(name: &str, timeout_ms: u32) -> Option<Ipv4Addr> {
    if let Ok(ip) = name.parse::<Ipv4Addr>() {
        return Some(ip);
    }
    let (tx, rx) = mpsc::channel();
    let host = name.to_string();
    // DNS가 느려도 라운드가 막히지 않도록 조회를 별도 스레드에서 돌린다
    std::thread::spawn(move || {
        let found = (host.as_str(), 0).to_socket_addrs().ok().and_then(|mut addrs| {
            addrs.find_map(|addr| match addr.ip() {
                IpAddr::V4(v4) => Some(v4),
                IpAddr::V6(_) => None,
            })
        });
        let _ = tx.send(found);
    });
    rx.recv_timeout(Duration::from_millis(timeout_ms.max(1) as u64))
        .ok()
        .flatten()
}

pub(crate) type Outcome = (bool, Option<f32>, Option<u8>, Option<Ipv4Addr>, String);

pub(crate) fn tcp_ping(ip: Ipv4Addr, port: u16, timeout_ms: u32) -> Outcome {
    let addr = SocketAddr::new(IpAddr::V4(ip), port);
    let start = Instant::now();
    match TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms.max(1) as u64)) {
        Ok(_) => (true, Some(elapsed_ms(start)), None, Some(ip), status_text(0)),
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {
            (false, None, None, None, status_text(11010))
        }
        Err(_) => (false, None, None, None, tr("Connection Failed").to_string()),
    }
}

pub(crate) fn icmp_ping(ip: Ipv4Addr, icmp: isize, timeout_ms: u32, size: u32, ip_options: Option<(u8, u8)>) -> Outcome {
    if icmp == -1 || icmp == 0 {
        return (false, None, None, None, tr("Ping Channel Failed").to_string());
    }
    let size = if size == 0 { DEFAULT_PING_SIZE } else { size.min(65_535) };
    let payload = vec![0x61u8; size as usize];
    let reply_bytes = std::mem::size_of::<IcmpEchoReply>() + size as usize + 8;
    let mut buffer = vec![0u64; reply_bytes / 8 + 1];
    let options = ip_options.map(|(ttl, flags)| IpOptionInformation {
        ttl,
        tos: 0,
        flags,
        options_size: 0,
        options_data: std::ptr::null_mut(),
    });
    let options_ptr = options
        .as_ref()
        .map_or(std::ptr::null(), |o| o as *const IpOptionInformation);
    let dest = u32::from_le_bytes(ip.octets());
    let start = Instant::now();
    // SAFETY: 응답 버퍼는 ICMP_ECHO_REPLY 크기 이상으로 잡았고 8바이트 정렬되어 있다.
    let count = unsafe {
        IcmpSendEcho(
            icmp,
            dest,
            payload.as_ptr() as *const c_void,
            size as u16,
            options_ptr,
            buffer.as_mut_ptr() as *mut c_void,
            reply_bytes as u32,
            timeout_ms,
        )
    };
    let elapsed = elapsed_ms(start);
    if count == 0 {
        let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
        return (false, None, None, None, status_text(code));
    }
    // SAFETY: 위에서 응답이 돌아왔으므로 버퍼 앞부분은 ICMP_ECHO_REPLY이다.
    let reply = unsafe { &*(buffer.as_ptr() as *const IcmpEchoReply) };
    let reply_ip = Ipv4Addr::from(reply.address.to_le_bytes());
    if reply.status == 0 {
        (true, Some(elapsed), Some(reply.options.ttl), Some(reply_ip), status_text(0))
    } else {
        (false, None, None, Some(reply_ip), status_text(reply.status))
    }
}

pub(crate) fn do_ping(job: &Job, icmp: isize) -> PingResult {
    let at = Local::now();
    let Some(ip) = job.ip.or_else(|| resolve_with_timeout(&job.target.name, job.timeout_ms)) else {
        return PingResult {
            host_id: job.host_id,
            ip: None,
            record: Record {
                at,
                ok: false,
                ms: None,
                ttl: None,
                reply: None,
                status: tr("Bad Host Name").to_string(),
            },
        };
    };
    let (ok, ms, ttl, reply, status) = match job.target.port {
        Some(port) => tcp_ping(ip, port, job.timeout_ms),
        None => icmp_ping(ip, icmp, job.timeout_ms, job.size, job.ip_options),
    };
    PingResult {
        host_id: job.host_id,
        ip: Some(ip),
        record: Record { at, ok, ms, ttl, reply, status },
    }
}

// 한 번의 라운드를 최대 MAX_CONCURRENT개의 스레드로 나눠 처리한다
pub(crate) fn run_round(jobs: Vec<Job>, tx: mpsc::Sender<PingResult>) {
    let count = jobs.len().min(MAX_CONCURRENT);
    let queue = Arc::new(Mutex::new(VecDeque::from(jobs)));
    let mut handles = Vec::new();
    for _ in 0..count {
        let queue = Arc::clone(&queue);
        let tx = tx.clone();
        handles.push(std::thread::spawn(move || {
            // SAFETY: 핑 채널은 스레드마다 한 번 열고 끝에 닫는다.
            let icmp = unsafe { IcmpCreateFile() };
            loop {
                let job = queue.lock().unwrap().pop_front();
                let Some(job) = job else { break };
                let _ = tx.send(do_ping(&job, icmp));
            }
            if icmp != -1 && icmp != 0 {
                // SAFETY: 위에서 연 핸들을 한 번만 닫는다.
                unsafe { IcmpCloseHandle(icmp) };
            }
        }));
    }
    for handle in handles {
        let _ = handle.join();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_ipv4_resolves_instantly() {
        let start = Instant::now();
        assert_eq!(resolve_with_timeout("192.0.2.7", 1), Some(Ipv4Addr::new(192, 0, 2, 7)));
        assert!(start.elapsed() < Duration::from_millis(100));
    }

    #[test]
    fn localhost_resolves_within_timeout() {
        assert_eq!(resolve_with_timeout("localhost", 2_000), Some(Ipv4Addr::LOCALHOST));
    }

    #[test]
    fn invalid_name_resolves_to_none() {
        assert_eq!(resolve_with_timeout("no-such-host.invalid", 2_000), None);
    }
}
