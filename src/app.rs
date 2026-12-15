// 메인 창 상태(App)와 메뉴, 표, 핑 옵션 창 등 egui 화면을 그리는 모듈
use crate::*;

pub(crate) struct Host {
    pub(crate) id: u64,
    pub(crate) target: Target,
    pub(crate) ip: Option<Ipv4Addr>,
    pub(crate) stats: Stats,
    pub(crate) log: VecDeque<Record>,
    pub(crate) last_ok: Option<bool>,
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum Filter {
    All,
    FailedOnly,
    SucceededOnly,
}

impl Filter {
    pub(crate) fn allows(self, last_ok: Option<bool>) -> bool {
        match self {
            Filter::All => true,
            Filter::FailedOnly => last_ok == Some(false),
            Filter::SucceededOnly => last_ok == Some(true),
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Filter::All => tr("Show All Hosts"),
            Filter::FailedOnly => tr("Show Only Failed Hosts"),
            Filter::SucceededOnly => tr("Show Only Succeeded Hosts"),
        }
    }
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum DialogAction {
    Start,
    Cancel,
}

pub(crate) struct Screenshot {
    pub(crate) path: PathBuf,
    pub(crate) frames: u32,
    pub(crate) requested: bool,
    pub(crate) done: Arc<AtomicBool>,
}

pub(crate) struct App {
    pub(crate) hosts: Vec<Host>,
    pub(crate) next_id: u64,
    // Ping Options 창 (원본 대화상자와 같은 이름의 항목)
    pub(crate) show_options: bool,
    pub(crate) list_text: String,
    pub(crate) applied_text: String,
    pub(crate) use_desc: bool,
    pub(crate) skip_first: bool,
    pub(crate) skip_last: bool,
    pub(crate) start_immediately: bool,
    pub(crate) remember_list: bool,
    pub(crate) ping_every: bool,
    pub(crate) interval_secs: u32,
    pub(crate) timeout_ms: u32,
    pub(crate) timeout_text: String,
    pub(crate) ping_size: u32,
    pub(crate) resolve_every: bool,
    pub(crate) use_ip_options: bool,
    pub(crate) ttl: u32,
    pub(crate) dont_fragment: bool,
    pub(crate) window_title: String,
    pub(crate) shown_title: String,
    // 실행 상태
    pub(crate) high_res: bool,
    pub(crate) running: bool,
    pub(crate) last_round: Option<Instant>,
    pub(crate) tx: mpsc::Sender<PingResult>,
    pub(crate) rx: mpsc::Receiver<PingResult>,
    pub(crate) selected: Option<u64>,
    pub(crate) filter: Filter,
    pub(crate) message: String,
    pub(crate) dark_mode: bool,
    pub(crate) applied_dark: Option<bool>,
    // 자동 업데이트
    pub(crate) update_tx: mpsc::Sender<UpdateEvent>,
    pub(crate) update_rx: mpsc::Receiver<UpdateEvent>,
    pub(crate) update_busy: bool,
    pub(crate) update_info: Option<UpdateInfo>,
    pub(crate) show_update: bool,
    pub(crate) update_message: String,
    pub(crate) shot: Option<Screenshot>,
}

// 호스트 이름 앞 상태 아이콘 색: 응답 성공은 파랑, 실패는 빨강, 결과 없음은 표시하지 않음
pub(crate) fn host_status_color(last_ok: Option<bool>) -> Option<egui::Color32> {
    match last_ok {
        Some(true) => Some(egui::Color32::from_rgb(0x1E, 0x88, 0xE5)),
        Some(false) => Some(egui::Color32::from_rgb(0xE5, 0x39, 0x35)),
        None => None,
    }
}

pub(crate) fn fmt_ms(ms: f32, high_res: bool) -> String {
    if high_res {
        format!("{ms:.3}")
    } else {
        format!("{ms:.0}")
    }
}

pub(crate) fn opt_ms(ms: Option<f32>, high_res: bool) -> String {
    ms.map(|v| fmt_ms(v, high_res)).unwrap_or_default()
}

pub(crate) fn fmt_time(t: Option<DateTime<Local>>) -> String {
    t.map(|v| v.format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default()
}

pub(crate) fn csv_field(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

impl App {
    pub(crate) fn new(shot_path: Option<PathBuf>) -> Self {
        let (tx, rx) = mpsc::channel();
        let (update_tx, update_rx) = mpsc::channel();
        let auto_check = shot_path.is_none();
        let list = std::fs::read_to_string(app_path(HOSTS_FILE))
            .unwrap_or_else(|_| SAMPLE_HOSTS.to_string());
        let mut app = App {
            hosts: Vec::new(),
            next_id: 1,
            show_options: true,
            list_text: list.clone(),
            applied_text: list,
            use_desc: false,
            skip_first: false,
            skip_last: true,
            start_immediately: false,
            remember_list: true,
            ping_every: true,
            interval_secs: DEFAULT_INTERVAL_SECS,
            timeout_ms: DEFAULT_TIMEOUT_MS,
            timeout_text: DEFAULT_TIMEOUT_MS.to_string(),
            ping_size: DEFAULT_PING_SIZE,
            resolve_every: false,
            use_ip_options: false,
            ttl: DEFAULT_TTL,
            dont_fragment: false,
            window_title: String::new(),
            shown_title: APP_TITLE.to_string(),
            high_res: true,
            running: false,
            last_round: None,
            tx,
            rx,
            selected: None,
            filter: Filter::All,
            message: String::new(),
            dark_mode: load_dark_mode(),
            applied_dark: None,
            update_tx,
            update_rx,
            update_busy: auto_check,
            update_info: None,
            show_update: false,
            update_message: String::new(),
            shot: shot_path.map(|path| Screenshot {
                path,
                frames: 0,
                requested: false,
                done: Arc::new(AtomicBool::new(false)),
            }),
        };
        app.rebuild_hosts();
        if app.start_immediately {
            app.show_options = false;
            app.running = true;
        }
        if auto_check {
            // 시작할 때 조용히 최신 릴리스를 확인한다
            let tx = app.update_tx.clone();
            std::thread::spawn(move || {
                let event = match check_update() {
                    Ok(Some(info)) => UpdateEvent::Available { info },
                    Ok(None) => UpdateEvent::UpToDate { manual: false },
                    Err(message) => UpdateEvent::Error { message, manual: false },
                };
                let _ = tx.send(event);
            });
        }
        app
    }

    pub(crate) fn new_host(&mut self, target: Target) -> Host {
        let id = self.next_id;
        self.next_id += 1;
        Host { id, target, ip: None, stats: Stats::default(), log: VecDeque::new(), last_ok: None }
    }

    // 목록을 다시 읽되 같은 호스트의 통계는 그대로 둔다
    pub(crate) fn rebuild_hosts(&mut self) {
        let targets = parse_targets(&self.applied_text, self.use_desc, self.skip_first, self.skip_last);
        let mut old = std::mem::take(&mut self.hosts);
        for target in targets {
            let found = old
                .iter()
                .position(|h| h.target.name == target.name && h.target.port == target.port);
            let host = match found {
                Some(pos) => {
                    let mut kept = old.remove(pos);
                    kept.target.description = target.description;
                    kept
                }
                None => self.new_host(target),
            };
            self.hosts.push(host);
        }
        if self.selected.is_some_and(|id| !self.hosts.iter().any(|h| h.id == id)) {
            self.selected = None;
        }
    }

    // Start 를 누르면 목록을 적용하고, 켜져 있으면 파일로 저장한다
    pub(crate) fn apply_list(&mut self) {
        self.applied_text = self.list_text.clone();
        self.rebuild_hosts();
        if self.remember_list {
            self.message = match std::fs::write(app_path(HOSTS_FILE), &self.applied_text) {
                Ok(_) => fill(tr("{} host(s) applied and saved"), &[&self.hosts.len()]),
                Err(e) => fill(tr("Could not save the list: {}"), &[&e]),
            };
        } else {
            self.message = fill(tr("{} host(s) applied"), &[&self.hosts.len()]);
        }
    }

    pub(crate) fn reset_stats(&mut self) {
        for host in &mut self.hosts {
            host.stats = Stats::default();
            host.log.clear();
            host.last_ok = None;
        }
        self.message = tr("Statistics reset").to_string();
    }

    pub(crate) fn start_round(&mut self) {
        let timeout_ms = self.timeout_ms.max(1);
        let ip_options = self
            .use_ip_options
            .then(|| (self.ttl.clamp(1, 255) as u8, if self.dont_fragment { 0x02 } else { 0 }));
        let jobs: Vec<Job> = self
            .hosts
            .iter()
            .map(|h| Job {
                host_id: h.id,
                target: h.target.clone(),
                ip: if self.resolve_every { None } else { h.ip },
                timeout_ms,
                size: self.ping_size,
                ip_options,
            })
            .collect();
        if jobs.is_empty() {
            return;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || run_round(jobs, tx));
    }

    pub(crate) fn drain_results(&mut self) {
        while let Ok(result) = self.rx.try_recv() {
            if let Some(host) = self.hosts.iter_mut().find(|h| h.id == result.host_id) {
                if result.ip.is_some() {
                    host.ip = result.ip;
                }
                host.stats.add(&result.record);
                host.last_ok = Some(result.record.ok);
                host.log.push_back(result.record);
                while host.log.len() > MAX_LOG_PER_HOST {
                    host.log.pop_front();
                }
            }
        }
    }

    pub(crate) fn save_csv(&mut self) {
        let path = app_path(&format!("pinginfo_export_{}.csv", Local::now().format("%Y%m%d%H%M%S")));
        let mut out = String::from("\u{feff}");
        out.push_str(&HOST_HEADERS.map(tr).join(","));
        out.push('\n');
        for h in &self.hosts {
            let s = &h.stats;
            let row = [
                csv_field(&h.target.name),
                csv_field(&h.ip.map(|i| i.to_string()).unwrap_or_default()),
                csv_field(&s.last_reply.map(|i| i.to_string()).unwrap_or_default()),
                s.succeed.to_string(),
                s.failed.to_string(),
                s.shown_streak.to_string(),
                s.max_streak.to_string(),
                csv_field(&s.percent_failed()),
                s.sent.to_string(),
                csv_field(&s.last_status),
                csv_field(&opt_ms(s.last_ms, self.high_res)),
                csv_field(&s.last_ttl.map(|t| t.to_string()).unwrap_or_default()),
                csv_field(&s.average_ms().map(|v| fmt_ms(v, self.high_res)).unwrap_or_default()),
                csv_field(&opt_ms(s.min_ms, self.high_res)),
                csv_field(&opt_ms(s.max_ms, self.high_res)),
                csv_field(&h.target.description),
            ];
            out.push_str(&row.join(","));
            out.push('\n');
        }
        self.message = match std::fs::write(&path, out) {
            Ok(_) => fill(tr("Saved {}"), &[&path.display()]),
            Err(e) => fill(tr("Could not save CSV: {}"), &[&e]),
        };
    }

    pub(crate) fn dialog(&mut self, ctx: &egui::Context) {
        let mut action: Option<DialogAction> = None;
        let mut open = self.show_options;
        egui::Window::new(tr("Ping Options"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                let list_label = ui.label(tr("Addresses list to ping:"));
                ui.add(
                    egui::TextEdit::multiline(&mut self.list_text)
                        .desired_rows(8)
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(list_label.id);
                ui.checkbox(&mut self.use_desc, tr("Use IP-Host Description format"));
                ui.checkbox(
                    &mut self.start_immediately,
                    tr("Start pinging immediately without displaying this dialog-box"),
                );
                ui.checkbox(&mut self.remember_list, tr("Remember addresses list"));
                ui.separator();
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.ping_every, tr("Ping again every..."));
                    ui.add_enabled(
                        self.ping_every,
                        egui::DragValue::new(&mut self.interval_secs).range(1..=86_400),
                    );
                    ui.label(tr("seconds"));
                });
                ui.horizontal(|ui| {
                    let label = ui.label(tr("Ping Timeout (in ms):"));
                    // 원본처럼 입력칸에 직접 쓰고, 옆의 목록에서 고를 수도 있다
                    let edit = ui
                        .add(egui::TextEdit::singleline(&mut self.timeout_text).desired_width(70.0))
                        .labelled_by(label.id);
                    if edit.changed() {
                        if let Ok(v) = self.timeout_text.trim().parse::<u32>() {
                            self.timeout_ms = v.clamp(1, 60_000);
                        }
                    }
                    let before = self.timeout_ms;
                    egui::ComboBox::from_id_salt("timeout_presets")
                        .width(24.0)
                        .selected_text("")
                        .show_ui(ui, |ui| {
                            for preset in [500u32, 1000, 1500, 2000, 3000, 5000] {
                                ui.selectable_value(&mut self.timeout_ms, preset, preset.to_string());
                            }
                        });
                    if self.timeout_ms != before {
                        self.timeout_text = self.timeout_ms.to_string();
                    }
                });
                ui.horizontal(|ui| {
                    let label = ui.label(tr("Ping Size (in bytes):"));
                    ui.add(egui::DragValue::new(&mut self.ping_size).range(0..=65_535))
                        .labelled_by(label.id);
                });
                ui.label(tr("When CIDR is specified:"));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.skip_first, tr("Skip the first address"));
                    ui.checkbox(&mut self.skip_last, tr("Skip the last address"));
                });
                ui.checkbox(
                    &mut self.resolve_every,
                    tr("Resolve host name to IP address on every ping"),
                );
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.use_ip_options, tr("Use IP Options:"));
                    let ttl_label = ui.label(tr("Time To Live:"));
                    ui.add_enabled(
                        self.use_ip_options,
                        egui::DragValue::new(&mut self.ttl).range(1..=255),
                    )
                    .labelled_by(ttl_label.id);
                    ui.add_enabled(
                        self.use_ip_options,
                        egui::Checkbox::new(&mut self.dont_fragment, tr("Don't Fragment")),
                    );
                });
                ui.horizontal(|ui| {
                    let title_label = ui.label(tr("Window Title:"));
                    ui.add(egui::TextEdit::singleline(&mut self.window_title).desired_width(260.0))
                        .labelled_by(title_label.id);
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(tr("Start")).clicked() {
                        action = Some(DialogAction::Start);
                    }
                    if ui.button(tr("Cancel")).clicked() {
                        action = Some(DialogAction::Cancel);
                    }
                });
            });
        self.show_options = open;
        match action {
            Some(DialogAction::Start) => {
                self.apply_list();
                self.show_options = false;
                self.running = true;
                self.last_round = None;
            }
            Some(DialogAction::Cancel) => {
                self.list_text = self.applied_text.clone();
                self.show_options = false;
            }
            None => {}
        }
    }

    pub(crate) fn check_updates(&mut self) {
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_message.clear();
        self.message = tr("Checking for updates...").to_string();
        let tx = self.update_tx.clone();
        std::thread::spawn(move || {
            let event = match check_update() {
                Ok(Some(info)) => UpdateEvent::Available { info },
                Ok(None) => UpdateEvent::UpToDate { manual: true },
                Err(message) => UpdateEvent::Error { message, manual: true },
            };
            let _ = tx.send(event);
        });
    }

    pub(crate) fn start_update_download(&mut self) {
        let Some(info) = self.update_info.clone() else {
            return;
        };
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_message.clear();
        let tx = self.update_tx.clone();
        std::thread::spawn(move || {
            let dest = std::env::temp_dir().join(format!("MultiPing-{}.update.exe", info.version));
            let result = download_update(&info, &dest).map(|_| dest);
            let _ = tx.send(UpdateEvent::Downloaded { result });
        });
    }

    pub(crate) fn poll_updates(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.update_rx.try_recv() {
            match event {
                UpdateEvent::Available { info } => {
                    self.update_busy = false;
                    self.message = fill(tr("Update v{} is available"), &[&info.version]);
                    self.update_info = Some(info);
                    self.update_message.clear();
                    self.show_update = true;
                }
                UpdateEvent::UpToDate { manual } => {
                    self.update_busy = false;
                    if manual {
                        self.message = fill(tr("MultiPing v{} is up to date"), &[&CURRENT_VERSION]);
                    }
                }
                UpdateEvent::Error { message, manual } => {
                    self.update_busy = false;
                    if manual {
                        self.message = fill(tr("Update check failed: {}"), &[&message]);
                    }
                }
                UpdateEvent::Downloaded { result } => {
                    self.update_busy = false;
                    match result {
                        Ok(path) => match spawn_update_helper(&path) {
                            Ok(_) => {
                                self.message = tr("Restarting to install update...").to_string();
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            Err(e) => {
                                self.update_message = fill(tr("Could not start updater: {}"), &[&e]);
                                self.message = self.update_message.clone();
                            }
                        },
                        Err(e) => {
                            self.update_message = fill(tr("Download failed: {}"), &[&e]);
                            self.message = self.update_message.clone();
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn update_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_update {
            return;
        }
        let Some(info) = self.update_info.clone() else {
            return;
        };
        let mut open = true;
        egui::Window::new(tr("Update Available"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(fill(
                    tr("MultiPing v{} is available (current: v{})."),
                    &[&info.version, &CURRENT_VERSION],
                ));
                if !info.notes.is_empty() {
                    let notes: String = info.notes.chars().take(1500).collect();
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                        ui.label(notes);
                    });
                }
                ui.add_space(6.0);
                if self.update_busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr("Downloading update..."));
                    });
                } else {
                    ui.horizontal(|ui| {
                        if ui.button(tr("Update and Restart")).clicked() {
                            self.start_update_download();
                        }
                        if ui.button(tr("Later")).clicked() {
                            self.show_update = false;
                        }
                    });
                }
                if !self.update_message.is_empty() {
                    ui.label(&self.update_message);
                }
            });
        self.show_update = open && self.show_update;
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.drain_results();
        self.poll_updates(&ctx);
        if self.update_busy {
            ctx.request_repaint_after(Duration::from_millis(200));
        }

        // 다크 모드 설정 적용 및 저장
        if self.applied_dark != Some(self.dark_mode) {
            ctx.set_visuals(if self.dark_mode {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            });
            if self.applied_dark.is_some() {
                save_dark_mode(self.dark_mode);
            }
            self.applied_dark = Some(self.dark_mode);
        }

        // 창 제목 (Window Title 항목)
        let title = if self.window_title.trim().is_empty() {
            APP_TITLE.to_string()
        } else {
            self.window_title.trim().to_string()
        };
        if title != self.shown_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.shown_title = title;
        }

        // 핑 라운드 시작 (간격마다, 또는 한 번만)
        if self.running {
            let interval = Duration::from_secs(self.interval_secs as u64);
            match self.last_round {
                None => {
                    self.last_round = Some(Instant::now());
                    self.start_round();
                }
                Some(t) if self.ping_every && t.elapsed() >= interval => {
                    self.last_round = Some(Instant::now());
                    self.start_round();
                }
                _ => {}
            }
            if !self.ping_every {
                self.running = false;
            }
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        // --screenshot 모드: 약 120프레임 뒤 창 그림을 PNG로 저장하고 종료한다
        if let Some(shot) = &mut self.shot {
            shot.frames += 1;
            if shot.frames >= 120 && !shot.requested {
                shot.requested = true;
                let path = shot.path.clone();
                let done = Arc::clone(&shot.done);
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::ScreenshotCallback::new(move |image| {
                        let [w, h] = image.resolution();
                        if let Some(buf) =
                            image::RgbaImage::from_raw(w as u32, h as u32, image.as_raw().to_vec())
                        {
                            if let Err(e) = buf.save(&path) {
                                eprintln!("save failed: {e}");
                            }
                        }
                        done.store(true, Ordering::SeqCst);
                    }),
                ));
            }
            if shot.done.load(Ordering::SeqCst) || shot.frames > 600 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint();
        }

        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(tr("File"), |ui| {
                    if ui.button(tr("Save Pings to CSV")).clicked() {
                        self.save_csv();
                        ui.close();
                    }
                    if ui.button(tr("Exit")).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button(tr("Edit"), |ui| {
                    if ui.button(tr("Reset")).clicked() {
                        self.reset_stats();
                        ui.close();
                    }
                });
                ui.menu_button(tr("View"), |ui| {
                    ui.radio_value(&mut self.filter, Filter::All, Filter::All.label());
                    ui.radio_value(&mut self.filter, Filter::FailedOnly, Filter::FailedOnly.label());
                    ui.radio_value(&mut self.filter, Filter::SucceededOnly, Filter::SucceededOnly.label());
                    ui.separator();
                    ui.checkbox(&mut self.high_res, tr("High Resolution Ping Time"));
                    ui.checkbox(&mut self.dark_mode, tr("Dark Mode"));
                });
                ui.menu_button(tr("Options"), |ui| {
                    if ui.button(tr("Ping Options")).clicked() {
                        self.show_options = true;
                        ui.close();
                    }
                    if ui.button(tr("Start Pinging")).clicked() {
                        self.running = true;
                        self.last_round = None;
                        ui.close();
                    }
                    if ui.button(tr("Stop Pinging")).clicked() {
                        self.running = false;
                        ui.close();
                    }
                });
                ui.menu_button(tr("Help"), |ui| {
                    if ui.button(tr("Check for Updates...")).clicked() {
                        self.check_updates();
                        ui.close();
                    }
                    ui.separator();
                    ui.label(fill(tr("MultiPing v{} - Rust rebuild"), &[&CURRENT_VERSION]));
                });
            });
        });

        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button(tr("Ping Options")).clicked() {
                    self.show_options = true;
                }
                if ui.button(tr("Start Pinging")).clicked() {
                    self.running = true;
                    self.last_round = None;
                }
                if ui.button(tr("Stop Pinging")).clicked() {
                    self.running = false;
                }
                ui.separator();
                egui::ComboBox::from_id_salt("filter")
                    .selected_text(self.filter.label())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.filter, Filter::All, Filter::All.label());
                        ui.selectable_value(&mut self.filter, Filter::FailedOnly, Filter::FailedOnly.label());
                        ui.selectable_value(&mut self.filter, Filter::SucceededOnly, Filter::SucceededOnly.label());
                    });
                ui.separator();
                if ui.selectable_label(self.dark_mode, tr("Dark Mode")).clicked() {
                    self.dark_mode = !self.dark_mode;
                }
            });
        });

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                let state = tr(if self.running { "Pinging" } else { "Stopped" });
                let next = match (self.running, self.last_round) {
                    (true, Some(t)) if self.ping_every => {
                        let left = (self.interval_secs as i64 - t.elapsed().as_secs() as i64).max(0);
                        fill(tr("Next ping in {} s"), &[&left])
                    }
                    _ => String::new(),
                };
                ui.label(fill(tr("{} | {} item(s) | {}"), &[&state, &self.hosts.len(), &next]));
                ui.separator();
                ui.label(&self.message);
            });
        });

        egui::Panel::bottom("log").resizable(true).default_size(220.0).show(ui, |ui| {
            let Some(id) = self.selected else {
                ui.label(tr("Click a host in the upper list to see its ping log here."));
                return;
            };
            let Some(host) = self.hosts.iter().find(|h| h.id == id) else {
                return;
            };
            ui.label(fill(
                tr("{}: {} pings logged, showing the latest {}"),
                &[&host.target.name, &host.log.len(), &SHOW_LOG_ROWS.min(host.log.len())],
            ));
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Grid::new("log_grid").striped(true).num_columns(5).show(ui, |ui| {
                    for title in ["Sent On", "Reply IP Address", "Ping Time", "Ping TTL", "Ping Status"] {
                        ui.strong(tr(title));
                    }
                    ui.end_row();
                    for r in host.log.iter().rev().take(SHOW_LOG_ROWS) {
                        ui.label(r.at.format("%Y-%m-%d %H:%M:%S").to_string());
                        ui.label(r.reply.map(|i| i.to_string()).unwrap_or_default());
                        ui.label(opt_ms(r.ms, self.high_res));
                        ui.label(r.ttl.map(|t| t.to_string()).unwrap_or_default());
                        ui.label(&r.status);
                        ui.end_row();
                    }
                });
            });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            let mut clicked: Option<u64> = None;
            egui::ScrollArea::both().show(ui, |ui| {
                egui::Grid::new("host_grid").striped(true).num_columns(HOST_HEADERS.len()).show(ui, |ui| {
                    for title in HOST_HEADERS {
                        ui.strong(tr(title));
                    }
                    ui.end_row();
                    for h in self.hosts.iter().filter(|h| self.filter.allows(h.last_ok)) {
                        let s = &h.stats;
                        ui.horizontal(|ui| {
                            let (icon_rect, _) = ui.allocate_exact_size(
                                egui::vec2(12.0, 16.0),
                                egui::Sense::hover(),
                            );
                            if let Some(color) = host_status_color(h.last_ok) {
                                ui.painter().circle_filled(icon_rect.center(), 4.0, color);
                            }
                            if ui
                                .selectable_label(self.selected == Some(h.id), &h.target.name)
                                .clicked()
                            {
                                clicked = Some(h.id);
                            }
                        });
                        ui.label(h.ip.map(|i| i.to_string()).unwrap_or_default());
                        ui.label(s.last_reply.map(|i| i.to_string()).unwrap_or_default());
                        ui.label(s.succeed.to_string());
                        ui.label(s.failed.to_string());
                        ui.label(s.shown_streak.to_string());
                        ui.label(s.max_streak.to_string());
                        ui.label(s.percent_failed());
                        ui.label(s.sent.to_string());
                        ui.label(&s.last_status);
                        ui.label(opt_ms(s.last_ms, self.high_res));
                        ui.label(s.last_ttl.map(|t| t.to_string()).unwrap_or_default());
                        ui.label(s.average_ms().map(|v| fmt_ms(v, self.high_res)).unwrap_or_default());
                        ui.label(opt_ms(s.min_ms, self.high_res));
                        ui.label(opt_ms(s.max_ms, self.high_res));
                        ui.label(&h.target.description);
                        ui.label(fmt_time(s.last_succeed_on));
                        ui.label(fmt_time(s.last_failed_on));
                        ui.end_row();
                    }
                });
            });
            if let Some(id) = clicked {
                self.selected = Some(id);
            }
        });

        if self.show_options {
            self.dialog(&ctx);
        }
        self.update_dialog(&ctx);
    }
}
