// 핑 기록 한 건과 호스트별 누적 통계를 계산하는 모듈
use crate::*;

#[derive(Clone)]
pub(crate) struct Record {
    pub(crate) at: DateTime<Local>,
    pub(crate) ok: bool,
    pub(crate) ms: Option<f32>,
    pub(crate) ttl: Option<u8>,
    pub(crate) reply: Option<Ipv4Addr>,
    pub(crate) status: String,
}

#[derive(Default, Clone)]
pub(crate) struct Stats {
    pub(crate) sent: u32,
    pub(crate) succeed: u32,
    pub(crate) failed: u32,
    pub(crate) streak: u32,
    pub(crate) shown_streak: u32,
    pub(crate) max_streak: u32,
    pub(crate) sum_ms: f64,
    pub(crate) min_ms: Option<f32>,
    pub(crate) max_ms: Option<f32>,
    pub(crate) last_status: String,
    pub(crate) last_ms: Option<f32>,
    pub(crate) last_ttl: Option<u8>,
    pub(crate) last_reply: Option<Ipv4Addr>,
    pub(crate) last_succeed_on: Option<DateTime<Local>>,
    pub(crate) last_failed_on: Option<DateTime<Local>>,
}

impl Stats {
    pub(crate) fn add(&mut self, r: &Record) {
        self.sent += 1;
        self.last_status = r.status.clone();
        self.last_ms = r.ms;
        self.last_ttl = r.ttl;
        if r.reply.is_some() {
            self.last_reply = r.reply;
        }
        if r.ok {
            self.succeed += 1;
            // 원본: 연속 실패 값은 성공 후에도 마지막 값을 그대로 보여준다
            self.streak = 0;
            let ms = r.ms.unwrap_or(0.0);
            self.sum_ms += ms as f64;
            self.min_ms = Some(self.min_ms.map_or(ms, |m| m.min(ms)));
            self.max_ms = Some(self.max_ms.map_or(ms, |m| m.max(ms)));
            self.last_succeed_on = Some(r.at);
        } else {
            self.failed += 1;
            self.streak += 1;
            self.shown_streak = self.streak;
            self.max_streak = self.max_streak.max(self.streak);
            self.last_failed_on = Some(r.at);
        }
    }

    // 원본과 같이 소수 둘째 자리까지, 값이 0이면 "0"으로 표시
    pub(crate) fn percent_failed(&self) -> String {
        if self.sent == 0 {
            return String::new();
        }
        let text = format!("{:.2}", self.failed as f64 * 100.0 / self.sent as f64);
        if text == "0.00" {
            "0%".to_string()
        } else {
            format!("{text}%")
        }
    }

    pub(crate) fn average_ms(&self) -> Option<f32> {
        (self.succeed > 0).then(|| (self.sum_ms / self.succeed as f64) as f32)
    }
}
