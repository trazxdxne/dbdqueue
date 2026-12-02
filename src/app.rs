use crate::api::{self, RegionQueueData};
use crate::config::{AppConfig, GameMode, Language, SortOrder, TimeFormat};
use crate::i18n::{self, Locale};
use ratatui::widgets::TableState;
use std::collections::{HashMap, HashSet};
use std::time::Instant;

pub fn normalize_key_char(c: char) -> char {
    match c {
        'й' | 'Й' => 'q',
        'ц' | 'Ц' => 'w',
        'у' | 'У' => 'e',
        'к' | 'К' => 'r',
        'е' | 'Е' => 't',
        'н' | 'Н' => 'y',
        'г' | 'Г' => 'u',
        'ш' | 'Ш' => 'i',
        'щ' | 'Щ' => 'o',
        'з' | 'З' => 'p',
        'ф' | 'Ф' => 'a',
        'ы' | 'Ы' => 's',
        'в' | 'В' => 'd',
        'а' | 'А' => 'f',
        'п' | 'П' => 'g',
        'р' | 'Р' => 'h',
        'о' | 'О' => 'j',
        'л' | 'Л' => 'k',
        'д' | 'Д' => 'l',
        'я' | 'Я' => 'z',
        'ч' | 'Ч' => 'x',
        'с' | 'С' => 'c',
        'м' | 'М' => 'v',
        'и' | 'И' => 'b',
        'т' | 'Т' => 'n',
        'ь' | 'Ь' => 'm',
        other => other.to_ascii_lowercase(),
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum AppAction {
    None,
    Refresh,
    SaveConfig(AppConfig),
    ApplyLocks(Vec<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Error,
    Info,
    Success,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub message: String,
    pub kind: NoticeKind,
    pub expires_at: Option<Instant>,
}

impl Notice {
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            kind: NoticeKind::Error,
            expires_at: None,
        }
    }

    pub fn info(message: impl Into<String>, now: Instant, duration: std::time::Duration) -> Self {
        Self {
            message: message.into(),
            kind: NoticeKind::Info,
            expires_at: Some(now + duration),
        }
    }

    pub fn success(
        message: impl Into<String>,
        now: Instant,
        duration: std::time::Duration,
    ) -> Self {
        Self {
            message: message.into(),
            kind: NoticeKind::Success,
            expires_at: Some(now + duration),
        }
    }
}

pub const SPINNER_FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
}

pub const PAGE_STEP: usize = 5;

pub const SIMILAR_PING_TOLERANCE_MS: u32 = 25;
pub const SIMILAR_TIME_TOLERANCE_SECS: u32 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Killer,
    Survivor,
}

impl Role {
    pub fn ping_penalty(self, ping: u32) -> u32 {
        match self {
            Role::Killer => match ping {
                0..=70 => 0,
                71..=100 => 15,
                101..=140 => 95,
                141..=180 => 130,
                181..=220 => 190,
                221..=250 => 270,
                _ => 500u32.saturating_add(ping.saturating_sub(250).saturating_mul(4)),
            },
            Role::Survivor => match ping {
                0..=60 => 0,
                61..=90 => 20,
                91..=120 => 70,
                121..=150 => 120,
                151..=180 => 180,
                181..=220 => 260,
                221..=250 => 360,
                _ => 600u32.saturating_add(ping.saturating_sub(250).saturating_mul(5)),
            },
        }
    }

    pub fn queue_time(self, row: &RegionQueueData) -> &str {
        match self {
            Role::Killer => &row.killer,
            Role::Survivor => &row.survivor,
        }
    }

    pub fn queue_time_secs(self, row: &RegionQueueData) -> Option<u32> {
        match self {
            Role::Killer => row.killer_secs.or_else(|| {
                let s = api::parse_time_to_seconds(&row.killer);
                if s < api::UNKNOWN_TIME_SECS {
                    Some(s)
                } else {
                    None
                }
            }),
            Role::Survivor => row.survivor_secs.or_else(|| {
                let s = api::parse_time_to_seconds(&row.survivor);
                if s < api::UNKNOWN_TIME_SECS {
                    Some(s)
                } else {
                    None
                }
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BestPick<'a> {
    pub row: &'a RegionQueueData,
    pub similar: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary<'a> {
    pub killer: Option<BestPick<'a>>,
    pub survivor: Option<BestPick<'a>>,
}

pub struct App {
    pub queues: Vec<RegionQueueData>,
    pub api_last_updated: i64,
    pub pings: HashMap<String, u32>,
    pub sort: SortOrder,
    pub mode: GameMode,
    pub time_format: TimeFormat,
    pub locked: HashSet<String>,
    pub notice: Option<Notice>,
    pub should_quit: bool,
    pub is_fetching: bool,
    pub is_manual_refreshing: bool,
    pub table_state: TableState,
    pub show_lock_modal: bool,
    pub lock_modal_selected: Vec<String>,
    pub lock_modal_cursor: usize,
    pub spinner_frame: usize,
    pub locale: Locale,
    pub lang: Language,
    pub api_url: Option<String>,
    pub current_event: Option<api::EventItem>,
    pub upcoming_event: Option<api::EventItem>,
}

impl App {
    pub fn new(
        sort: SortOrder,
        mode: GameMode,
        time_format: TimeFormat,
        locked: Vec<String>,
        lang: Language,
        api_url: Option<String>,
    ) -> Self {
        let locale = i18n::resolve_locale(lang);
        Self {
            queues: Vec::new(),
            api_last_updated: 0,
            pings: HashMap::new(),
            sort,
            mode,
            time_format,
            locked: locked.into_iter().collect(),
            notice: None,
            should_quit: false,
            is_fetching: true,
            is_manual_refreshing: false,
            table_state: TableState::default(),
            show_lock_modal: false,
            lock_modal_selected: Vec::new(),
            lock_modal_cursor: 0,
            spinner_frame: 0,
            locale,
            lang,
            api_url,
            current_event: None,
            upcoming_event: None,
        }
    }

    pub fn to_config(&self) -> AppConfig {
        let mut locked_vec: Vec<String> = self.locked.iter().cloned().collect();
        locked_vec.sort();
        AppConfig {
            locked: locked_vec,
            sort: self.sort,
            mode: self.mode,
            time_format: self.time_format,
            lang: self.lang,
            api_url: self.api_url.clone(),
        }
    }

    pub fn toggle_time_format(&mut self) {
        self.time_format = self.time_format.toggle();
        for q in &mut self.queues {
            q.reformat(self.time_format);
        }
    }

    fn matches_mode(&self, row: &RegionQueueData) -> bool {
        match self.mode {
            GameMode::Standard => row.mode == "Standard",
            GameMode::Event => row.mode == "Event",
        }
    }

    pub fn filtered_row_count(&self) -> usize {
        self.queues.iter().filter(|r| self.matches_mode(r)).count()
    }

    pub fn move_selection(&mut self, direction: Direction) {
        let total = self.filtered_row_count();
        if total == 0 {
            self.table_state.select(None);
            return;
        }
        let i = match self.table_state.selected() {
            Some(i) => {
                let clamped_i = i.min(total.saturating_sub(1));
                match direction {
                    Direction::Down => {
                        if clamped_i >= total.saturating_sub(1) {
                            0
                        } else {
                            clamped_i + 1
                        }
                    }
                    Direction::Up => {
                        if clamped_i == 0 {
                            total.saturating_sub(1)
                        } else {
                            clamped_i - 1
                        }
                    }
                }
            }
            None => match direction {
                Direction::Down => 0,
                Direction::Up => total.saturating_sub(1),
            },
        };
        self.table_state.select(Some(i));
    }

    pub fn next(&mut self) {
        self.move_selection(Direction::Down);
    }

    pub fn previous(&mut self) {
        self.move_selection(Direction::Up);
    }

    pub fn select_first(&mut self) {
        let total = self.filtered_row_count();
        if total > 0 {
            self.table_state.select(Some(0));
        } else {
            self.table_state.select(None);
        }
    }

    pub fn select_last(&mut self) {
        let total = self.filtered_row_count();
        if total > 0 {
            self.table_state.select(Some(total.saturating_sub(1)));
        } else {
            self.table_state.select(None);
        }
    }

    pub fn select_page_up(&mut self) {
        let total = self.filtered_row_count();
        if total == 0 {
            self.table_state.select(None);
            return;
        }
        let cur = self
            .table_state
            .selected()
            .unwrap_or(0)
            .min(total.saturating_sub(1));
        let next = cur.saturating_sub(PAGE_STEP);
        self.table_state.select(Some(next));
    }

    pub fn select_page_down(&mut self) {
        let total = self.filtered_row_count();
        if total == 0 {
            self.table_state.select(None);
            return;
        }
        let max_idx = total.saturating_sub(1);
        let cur = self.table_state.selected().unwrap_or(0).min(max_idx);
        let next = (cur + PAGE_STEP).min(max_idx);
        self.table_state.select(Some(next));
    }

    pub fn clamp_selection(&mut self) {
        let total = self.filtered_row_count();
        if total == 0 {
            self.table_state.select(None);
        } else if let Some(sel) = self.table_state.selected()
            && sel >= total
        {
            self.table_state.select(Some(total - 1));
        }

        let modal_total = self.get_modal_regions().len();
        if modal_total == 0 {
            self.lock_modal_cursor = 0;
        } else if self.lock_modal_cursor >= modal_total {
            self.lock_modal_cursor = modal_total - 1;
        }
    }

    pub fn get_modal_regions(&self) -> Vec<&'static str> {
        let disabled = api::get_disabled_aws_regions(&self.queues);
        let mut regions: Vec<&'static str> = api::get_all_aws_regions()
            .into_iter()
            .filter(|reg| !disabled.contains(*reg))
            .collect();
        let aws_to_api = api::get_aws_to_api();
        regions.sort_by_cached_key(|&reg| {
            let ping = self.pings.get(reg).copied().unwrap_or(u32::MAX);
            let name = aws_to_api.get(reg).unwrap_or(&reg);
            (ping, *name)
        });
        regions
    }

    /// Locked regions that are currently enabled. Regions disabled by the
    /// devs (e.g. London off-hours) are never counted as active locks.
    pub fn active_locked(&self) -> HashSet<String> {
        let disabled = api::get_disabled_aws_regions(&self.queues);
        self.locked
            .iter()
            .filter(|code| !disabled.contains(code.as_str()))
            .cloned()
            .collect()
    }

    pub fn open_lock_modal(&mut self) {
        self.show_lock_modal = true;
        let mut sel: Vec<String> = self.active_locked().into_iter().collect();
        sel.sort();
        self.lock_modal_selected = sel;
        self.lock_modal_cursor = 0;
        self.clamp_selection();
    }

    pub fn move_modal_cursor(&mut self, direction: Direction) {
        let regions = self.get_modal_regions();
        if regions.is_empty() {
            self.lock_modal_cursor = 0;
            return;
        }
        match direction {
            Direction::Up => {
                if self.lock_modal_cursor == 0 {
                    self.lock_modal_cursor = regions.len().saturating_sub(1);
                } else {
                    self.lock_modal_cursor -= 1;
                }
            }
            Direction::Down => {
                if self.lock_modal_cursor >= regions.len().saturating_sub(1) {
                    self.lock_modal_cursor = 0;
                } else {
                    self.lock_modal_cursor += 1;
                }
            }
        }
    }

    pub fn lock_modal_up(&mut self) {
        self.move_modal_cursor(Direction::Up);
    }

    pub fn lock_modal_down(&mut self) {
        self.move_modal_cursor(Direction::Down);
    }

    pub fn lock_modal_home(&mut self) {
        self.lock_modal_cursor = 0;
    }

    pub fn lock_modal_end(&mut self) {
        let modal_total = self.get_modal_regions().len();
        if modal_total > 0 {
            self.lock_modal_cursor = modal_total.saturating_sub(1);
        } else {
            self.lock_modal_cursor = 0;
        }
    }

    pub fn lock_modal_page_up(&mut self) {
        self.lock_modal_cursor = self.lock_modal_cursor.saturating_sub(PAGE_STEP);
    }

    pub fn lock_modal_page_down(&mut self) {
        let modal_total = self.get_modal_regions().len();
        if modal_total > 0 {
            self.lock_modal_cursor =
                (self.lock_modal_cursor + PAGE_STEP).min(modal_total.saturating_sub(1));
        } else {
            self.lock_modal_cursor = 0;
        }
    }

    pub fn lock_modal_select_all(&mut self) {
        let regions = self.get_modal_regions();
        if regions.is_empty() {
            return;
        }
        let all_selected = regions
            .iter()
            .all(|r| self.lock_modal_selected.iter().any(|s| s == *r));
        if all_selected {
            self.lock_modal_selected.clear();
        } else {
            self.lock_modal_selected = regions.iter().map(|r| r.to_string()).collect();
            self.lock_modal_selected.sort();
        }
    }

    pub fn lock_modal_invert(&mut self) {
        let mut inverted: Vec<String> = self
            .get_modal_regions()
            .into_iter()
            .filter(|r| !self.lock_modal_selected.iter().any(|s| s == *r))
            .map(str::to_string)
            .collect();
        inverted.sort();
        self.lock_modal_selected = inverted;
    }

    pub fn lock_modal_toggle(&mut self) {
        let regions = self.get_modal_regions();
        if let Some(code) = regions.get(self.lock_modal_cursor) {
            let code_str = code.to_string();
            if let Some(pos) = self.lock_modal_selected.iter().position(|r| r == &code_str) {
                self.lock_modal_selected.remove(pos);
            } else {
                self.lock_modal_selected.push(code_str);
            }
        }
    }

    pub fn apply_lock_modal(&mut self) -> AppAction {
        self.show_lock_modal = false;
        let disabled = api::get_disabled_aws_regions(&self.queues);
        let selected = self
            .lock_modal_selected
            .iter()
            .filter(|code| !disabled.contains(code.as_str()))
            .cloned()
            .collect();
        AppAction::ApplyLocks(selected)
    }

    pub fn cancel_lock_modal(&mut self) {
        self.show_lock_modal = false;
    }

    pub fn cycle_sort(&mut self) {
        self.sort = match self.sort {
            SortOrder::Default => SortOrder::Killer,
            SortOrder::Killer => SortOrder::Survivor,
            SortOrder::Survivor => SortOrder::Ping,
            SortOrder::Ping => SortOrder::Killer,
        };
    }

    pub fn on_tick(&mut self, now: Instant) {
        self.spinner_frame = (self.spinner_frame + 1) % SPINNER_FRAMES.len();
        if let Some(notice) = &self.notice
            && let Some(expires_at) = notice.expires_at
            && now >= expires_at
        {
            self.notice = None;
        }
    }

    pub fn handle_key(&mut self, c: char) -> AppAction {
        let norm = normalize_key_char(c);
        if self.show_lock_modal {
            match norm {
                ' ' => self.lock_modal_toggle(),
                'a' => self.lock_modal_select_all(),
                'i' => self.lock_modal_invert(),
                'j' => self.lock_modal_down(),
                'k' => self.lock_modal_up(),
                'q' => self.cancel_lock_modal(),
                _ => {}
            }
            AppAction::None
        } else {
            match norm {
                'j' => {
                    self.next();
                    AppAction::None
                }
                'k' => {
                    self.previous();
                    AppAction::None
                }
                'q' => {
                    self.should_quit = true;
                    AppAction::None
                }
                's' => {
                    self.cycle_sort();
                    self.clamp_selection();
                    AppAction::SaveConfig(self.to_config())
                }
                'l' => {
                    self.open_lock_modal();
                    AppAction::None
                }
                'm' => {
                    self.mode = self.mode.toggle();
                    self.clamp_selection();
                    AppAction::SaveConfig(self.to_config())
                }
                't' => {
                    self.toggle_time_format();
                    AppAction::SaveConfig(self.to_config())
                }
                'r' => {
                    if !self.is_fetching {
                        self.is_fetching = true;
                        self.is_manual_refreshing = true;
                        self.notice = None;
                        AppAction::Refresh
                    } else {
                        AppAction::None
                    }
                }
                _ => AppAction::None,
            }
        }
    }

    pub fn handle_up(&mut self) {
        if self.show_lock_modal {
            self.lock_modal_up();
        } else {
            self.previous();
        }
    }

    pub fn handle_down(&mut self) {
        if self.show_lock_modal {
            self.lock_modal_down();
        } else {
            self.next();
        }
    }

    pub fn handle_home(&mut self) {
        if self.show_lock_modal {
            self.lock_modal_home();
        } else {
            self.select_first();
        }
    }

    pub fn handle_end(&mut self) {
        if self.show_lock_modal {
            self.lock_modal_end();
        } else {
            self.select_last();
        }
    }

    pub fn handle_page_up(&mut self) {
        if self.show_lock_modal {
            self.lock_modal_page_up();
        } else {
            self.select_page_up();
        }
    }

    pub fn handle_page_down(&mut self) {
        if self.show_lock_modal {
            self.lock_modal_page_down();
        } else {
            self.select_page_down();
        }
    }

    pub fn handle_enter(&mut self) -> AppAction {
        if self.show_lock_modal {
            self.apply_lock_modal()
        } else {
            AppAction::None
        }
    }

    pub fn handle_esc(&mut self) {
        if self.show_lock_modal {
            self.cancel_lock_modal();
        } else {
            self.should_quit = true;
        }
    }

    pub fn handle_hosts_result(
        &mut self,
        res: crate::hosts::UpdateHostsResult,
        target_locked: Vec<String>,
        now: Instant,
    ) -> AppAction {
        let duration = std::time::Duration::from_secs(3);
        match res {
            crate::hosts::UpdateHostsResult::Updated => {
                self.locked = target_locked.into_iter().collect();
                let msg = i18n::tr(self.locale, i18n::TextKey::HostsUpdated);
                self.notice = Some(Notice::success(msg, now, duration));
                AppAction::SaveConfig(self.to_config())
            }
            crate::hosts::UpdateHostsResult::AlreadyUpToDate => {
                self.locked = target_locked.into_iter().collect();
                let msg = i18n::tr(self.locale, i18n::TextKey::HostsAlreadyUpToDate);
                self.notice = Some(Notice::info(msg, now, duration));
                AppAction::SaveConfig(self.to_config())
            }
            crate::hosts::UpdateHostsResult::ElevationFailed => {
                let msg = i18n::tr(self.locale, i18n::TextKey::HostsElevationFailed);
                self.notice = Some(Notice::error(msg));
                AppAction::None
            }
            crate::hosts::UpdateHostsResult::Error(e) => {
                let prefix = i18n::tr(self.locale, i18n::TextKey::ErrorPrefix);
                self.notice = Some(Notice::error(format!("{}{}", prefix, e)));
                AppAction::None
            }
        }
    }

    pub fn handle_manual_refresh_complete(
        &mut self,
        api_res: Result<(Vec<RegionQueueData>, i64), String>,
        ping_res: HashMap<String, u32>,
        misc_res: Result<api::MiscResponse, String>,
        now: Instant,
    ) {
        self.handle_misc_update(misc_res);
        self.is_fetching = false;
        self.is_manual_refreshing = false;
        for (reg, ms) in ping_res {
            self.pings.insert(reg, ms);
        }
        match api_res {
            Ok((mut queues, last_updated)) => {
                for q in &mut queues {
                    q.reformat(self.time_format);
                }
                let is_same = self.api_last_updated == last_updated && !self.queues.is_empty();
                self.queues = queues;
                self.api_last_updated = last_updated;
                self.clamp_selection();
                let feedback = if is_same {
                    i18n::tr(self.locale, i18n::TextKey::FeedbackUpToDate)
                } else {
                    i18n::tr(self.locale, i18n::TextKey::FeedbackUpdated)
                };
                self.notice = Some(Notice::success(
                    feedback,
                    now,
                    std::time::Duration::from_secs(3),
                ));
            }
            Err(e) => {
                self.notice = Some(Notice::error(e));
            }
        }
    }

    pub fn handle_api_update(&mut self, res: Result<(Vec<RegionQueueData>, i64), String>) {
        if !self.is_manual_refreshing {
            self.is_fetching = false;
        }
        match res {
            Ok((mut queues, last_updated)) => {
                for q in &mut queues {
                    q.reformat(self.time_format);
                }
                self.queues = queues;
                self.api_last_updated = last_updated;
                self.clamp_selection();
                if let Some(notice) = &self.notice
                    && notice.kind == NoticeKind::Error
                {
                    self.notice = None;
                }
            }
            Err(e) => {
                if self.queues.is_empty() {
                    self.notice = Some(Notice::error(e));
                }
            }
        }
    }

    pub fn handle_ping_update(&mut self, pings: HashMap<String, u32>) {
        for (reg, ms) in pings {
            self.pings.insert(reg, ms);
        }
    }

    pub fn handle_misc_update(&mut self, res: Result<api::MiscResponse, String>) {
        if let Ok(misc) = res {
            self.current_event = misc.current_events.into_iter().next();
            self.upcoming_event = misc.upcoming_events.into_iter().next();
        }
    }

    pub fn get_filtered_sorted_rows(&self) -> Vec<&RegionQueueData> {
        let mut filtered: Vec<&RegionQueueData> = self
            .queues
            .iter()
            .filter(|r| self.matches_mode(r))
            .collect();

        match self.sort {
            SortOrder::Survivor => {
                filtered.sort_by_cached_key(|r| {
                    (
                        r.is_disabled(),
                        Role::Survivor
                            .queue_time_secs(r)
                            .unwrap_or(api::UNKNOWN_TIME_SECS),
                        &r.name,
                    )
                });
            }
            SortOrder::Killer => {
                filtered.sort_by_cached_key(|r| {
                    (
                        r.is_disabled(),
                        Role::Killer
                            .queue_time_secs(r)
                            .unwrap_or(api::UNKNOWN_TIME_SECS),
                        &r.name,
                    )
                });
            }
            SortOrder::Ping => {
                let api_to_aws = api::get_api_to_aws();
                filtered.sort_by_cached_key(|r| {
                    let code = api_to_aws.get(r.name.as_str()).unwrap_or(&"");
                    let ping = self.pings.get(*code).copied().unwrap_or(u32::MAX);
                    (r.is_disabled(), ping, &r.name)
                });
            }
            SortOrder::Default => {
                filtered.sort_by_cached_key(|r| (r.is_disabled(), &r.name));
            }
        }
        filtered
    }

    pub fn summary(&self) -> Summary<'_> {
        let api_to_aws = api::get_api_to_aws();

        let get_ping = |row: &RegionQueueData| -> Option<u32> {
            let code = api_to_aws.get(row.name.as_str())?;
            self.pings.get(*code).copied()
        };

        let eligible_rows: Vec<&RegionQueueData> = self
            .get_filtered_sorted_rows()
            .into_iter()
            .filter(|r| !r.is_disabled() && get_ping(r).is_some())
            .collect();

        if eligible_rows.is_empty() {
            return Summary {
                killer: None,
                survivor: None,
            };
        }

        struct Candidate<'a> {
            row: &'a RegionQueueData,
            score: u32,
            ping: u32,
            secs: u32,
        }

        let pick_best = |role: Role| -> Option<BestPick<'_>> {
            let mut valid_candidates: Vec<Candidate<'_>> = Vec::new();

            for &row in &eligible_rows {
                let Some(secs) = role.queue_time_secs(row) else {
                    continue;
                };
                if secs >= api::UNKNOWN_TIME_SECS {
                    continue;
                }
                let ping = get_ping(row)?;
                let penalty = role.ping_penalty(ping);
                let score = secs.saturating_add(penalty);
                valid_candidates.push(Candidate {
                    row,
                    score,
                    ping,
                    secs,
                });
            }

            if valid_candidates.is_empty() {
                return None;
            }

            let best = valid_candidates
                .iter()
                .min_by_key(|c| (c.score, c.ping, c.secs, &c.row.name))?;

            let similar = valid_candidates
                .iter()
                .filter(|c| {
                    c.row.name != best.row.name
                        && c.ping.abs_diff(best.ping) <= SIMILAR_PING_TOLERANCE_MS
                        && c.secs.abs_diff(best.secs) <= SIMILAR_TIME_TOLERANCE_SECS
                })
                .count();

            Some(BestPick {
                row: best.row,
                similar,
            })
        };

        let killer = pick_best(Role::Killer);
        let survivor = pick_best(Role::Survivor);

        Summary { killer, survivor }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn make_test_app() -> App {
        App::new(
            SortOrder::Default,
            GameMode::Standard,
            TimeFormat::Exact,
            vec![],
            Language::En,
            None,
        )
    }

    #[test]
    fn test_normalize_key_char() {
        assert_eq!(normalize_key_char('д'), 'l');
        assert_eq!(normalize_key_char('Д'), 'l');
        assert_eq!(normalize_key_char('ы'), 's');
        assert_eq!(normalize_key_char('Ы'), 's');
        assert_eq!(normalize_key_char('л'), 'k');
        assert_eq!(normalize_key_char('Л'), 'k');
        assert_eq!(normalize_key_char('з'), 'p');
        assert_eq!(normalize_key_char('З'), 'p');
        assert_eq!(normalize_key_char('ь'), 'm');
        assert_eq!(normalize_key_char('Ь'), 'm');
        assert_eq!(normalize_key_char('L'), 'l');
        assert_eq!(normalize_key_char('l'), 'l');
    }

    #[test]
    fn test_sort_by_ping() {
        let mut app = make_test_app();
        app.sort = SortOrder::Ping;
        app.queues = vec![
            RegionQueueData::new("[US]", "Virginia", "Standard", "5s", "10s"),
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "5s", "10s"),
            RegionQueueData::new("[JP]", "Tokyo", "Standard", "5s", "10s"),
        ];
        // Frankfurt: 30ms, Virginia: 110ms, Tokyo: unmeasured
        app.pings.insert("eu-central-1".to_string(), 30);
        app.pings.insert("us-east-1".to_string(), 110);

        let rows = app.get_filtered_sorted_rows();
        assert_eq!(rows[0].name, "Frankfurt");
        assert_eq!(rows[1].name, "Virginia");
        assert_eq!(rows[2].name, "Tokyo");
    }

    #[test]
    fn test_modal_regions_sorted_by_ping() {
        let mut app = make_test_app();
        app.pings.insert("eu-central-1".to_string(), 25);
        app.pings.insert("eu-west-1".to_string(), 45);
        app.pings.insert("us-east-1".to_string(), 105);

        let modal_regs = app.get_modal_regions();
        assert_eq!(modal_regs[0], "eu-central-1");
        assert_eq!(modal_regs[1], "eu-west-1");
        assert_eq!(modal_regs[2], "us-east-1");
    }

    #[test]
    fn test_modal_regions_filter_disabled() {
        let mut app = make_test_app();
        app.queues = vec![
            RegionQueueData::new("[GB]", "London", "Standard", "—", "—"),
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "15s", "30s"),
        ];
        let modal_regs = app.get_modal_regions();
        assert!(!modal_regs.contains(&"eu-west-2")); // London is disabled
        assert!(modal_regs.contains(&"eu-central-1")); // Frankfurt is active
    }

    #[test]
    fn test_disabled_servers_at_bottom() {
        let mut app = make_test_app();
        app.sort = SortOrder::Ping;
        app.queues = vec![
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "—", "—"),
            RegionQueueData::new("[US]", "Virginia", "Standard", "15s", "45s"),
            RegionQueueData::new("[IE]", "Dublin", "Standard", "2m", "1m"),
        ];
        app.pings.insert("eu-central-1".to_string(), 15); // Frankfurt (disabled)
        app.pings.insert("us-east-1".to_string(), 80); // Virginia (active)
        app.pings.insert("eu-west-1".to_string(), 40); // Dublin (active)

        let rows = app.get_filtered_sorted_rows();
        assert_eq!(rows[0].name, "Dublin");
        assert_eq!(rows[1].name, "Virginia");
        assert_eq!(rows[2].name, "Frankfurt");
    }

    #[test]
    fn test_cycle_sort() {
        let mut app = make_test_app();
        app.sort = SortOrder::Killer;
        app.cycle_sort();
        assert_eq!(app.sort, SortOrder::Survivor);
        app.cycle_sort();
        assert_eq!(app.sort, SortOrder::Ping);
        app.cycle_sort();
        assert_eq!(app.sort, SortOrder::Killer);

        // From default
        app.sort = SortOrder::Default;
        app.cycle_sort();
        assert_eq!(app.sort, SortOrder::Killer);
    }

    #[test]
    fn test_actions_returned_instead_of_io() {
        let mut app = make_test_app();

        // Sort key returns SaveConfig
        let action = app.handle_key('s');
        match action {
            AppAction::SaveConfig(cfg) => assert_eq!(cfg.sort, SortOrder::Killer),
            other => panic!("Expected SaveConfig, got {:?}", other),
        }

        // Mode key returns SaveConfig
        let action = app.handle_key('m');
        match action {
            AppAction::SaveConfig(cfg) => assert_eq!(cfg.mode, GameMode::Event),
            other => panic!("Expected SaveConfig, got {:?}", other),
        }

        // Time format key returns SaveConfig
        let action = app.handle_key('t');
        match action {
            AppAction::SaveConfig(cfg) => assert_eq!(cfg.time_format, TimeFormat::Rounded),
            other => panic!("Expected SaveConfig, got {:?}", other),
        }

        // Refresh key returns Refresh
        app.is_fetching = false;
        let action = app.handle_key('r');
        assert_eq!(action, AppAction::Refresh);

        // Applying lock modal returns ApplyLocks without modifying app.locked
        app.open_lock_modal();
        app.lock_modal_selected = vec!["eu-central-1".to_string()];
        let action = app.handle_enter();
        match action {
            AppAction::ApplyLocks(regions) => assert_eq!(regions, vec!["eu-central-1"]),
            other => panic!("Expected ApplyLocks, got {:?}", other),
        }
        // App's locked set is still empty until hosts result comes back
        assert!(app.locked.is_empty());
    }

    #[test]
    fn test_handle_key_time_toggle_reformats_queues() {
        let mut app = make_test_app();
        app.queues = vec![RegionQueueData::new(
            "[DE]",
            "Frankfurt",
            "Standard",
            "294",
            "1852",
        )];
        // Initially in Exact mode
        app.queues[0].reformat(app.time_format);
        assert_eq!(app.queues[0].survivor, "4:54");
        assert_eq!(app.queues[0].killer, "30:52");

        // Toggle to Rounded
        app.handle_key('t');
        assert_eq!(app.time_format, TimeFormat::Rounded);
        assert_eq!(app.queues[0].survivor, "5m");
        assert_eq!(app.queues[0].killer, "31m");

        // Toggle back to Exact
        app.handle_key('t');
        assert_eq!(app.time_format, TimeFormat::Exact);
        assert_eq!(app.queues[0].survivor, "4:54");
        assert_eq!(app.queues[0].killer, "30:52");
    }

    #[test]
    fn test_hosts_then_config_ordering() {
        let mut app = make_test_app();
        let now = Instant::now();

        // Success: update_hosts succeeds -> locked updated, success notice, SaveConfig action returned
        let action = app.handle_hosts_result(
            crate::hosts::UpdateHostsResult::Updated,
            vec!["eu-central-1".to_string()],
            now,
        );
        assert!(app.locked.contains("eu-central-1"));
        assert!(app.notice.as_ref().map(|n| n.kind) == Some(NoticeKind::Success));
        match action {
            AppAction::SaveConfig(cfg) => assert_eq!(cfg.locked, vec!["eu-central-1"]),
            other => panic!("Expected SaveConfig, got {:?}", other),
        }

        // Failure: elevation denied -> locked preserved, error notice, AppAction::None
        let action2 = app.handle_hosts_result(
            crate::hosts::UpdateHostsResult::ElevationFailed,
            vec!["us-east-1".to_string()],
            now,
        );
        assert!(app.locked.contains("eu-central-1"));
        assert!(!app.locked.contains("us-east-1"));
        assert!(app.notice.as_ref().map(|n| n.kind) == Some(NoticeKind::Error));
        assert_eq!(action2, AppAction::None);

        // Failure: generic error -> locked preserved, error notice, AppAction::None
        let action3 = app.handle_hosts_result(
            crate::hosts::UpdateHostsResult::Error("write error".to_string()),
            vec!["us-east-1".to_string()],
            now,
        );
        assert!(app.locked.contains("eu-central-1"));
        assert!(!app.locked.contains("us-east-1"));
        assert!(app.notice.as_ref().map(|n| n.kind) == Some(NoticeKind::Error));
        assert_eq!(action3, AppAction::None);
    }

    #[test]
    fn test_notice_expiry_injected_time() {
        let mut app = make_test_app();
        let start = Instant::now();

        // Set info notice with 3 second expiry
        app.notice = Some(Notice::info("Info message", start, Duration::from_secs(3)));

        // Tick at start + 1s: still active
        app.on_tick(start + Duration::from_secs(1));
        assert!(app.notice.is_some());

        // Tick at start + 3s: expired
        app.on_tick(start + Duration::from_secs(3));
        assert!(app.notice.is_none());

        // Error notice: has no expiry, should persist across ticks
        app.notice = Some(Notice::error("Persistent error"));
        app.on_tick(start + Duration::from_secs(10));
        assert!(app.notice.is_some());
        assert_eq!(app.notice.as_ref().unwrap().kind, NoticeKind::Error);
    }

    #[test]
    fn test_selection_clamping() {
        let mut app = make_test_app();
        app.queues = vec![
            RegionQueueData::new("[US]", "Virginia", "Standard", "5s", "10s"),
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "5s", "10s"),
        ];

        app.table_state.select(Some(1));
        assert_eq!(app.table_state.selected(), Some(1));

        // Queues cleared -> selection clamped to None
        app.queues.clear();
        app.clamp_selection();
        assert_eq!(app.table_state.selected(), None);

        // Modal cursor clamping
        app.lock_modal_cursor = 100;
        app.clamp_selection();
        let modal_len = app.get_modal_regions().len();
        assert!(app.lock_modal_cursor < modal_len);
    }

    #[test]
    fn test_move_selection_wrap() {
        let mut app = make_test_app();
        app.queues = vec![
            RegionQueueData::new("[US]", "Virginia", "Standard", "5s", "10s"),
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "5s", "10s"),
        ];

        app.table_state.select(Some(0));
        app.move_selection(Direction::Up);
        assert_eq!(app.table_state.selected(), Some(1)); // wrapped to bottom

        app.move_selection(Direction::Down);
        assert_eq!(app.table_state.selected(), Some(0)); // wrapped to top
    }

    #[test]
    fn test_summary_four_tied_lowest_ping_wins() {
        // (a) four regions tied at 6s killer with different pings → lowest ping wins, similar == 3;
        let mut app = make_test_app();
        app.queues = vec![
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "10s", "6s"),
            RegionQueueData::new("[IE]", "Dublin", "Standard", "10s", "6s"),
            RegionQueueData::new("[GB]", "London", "Standard", "10s", "6s"),
            RegionQueueData::new("[US]", "Virginia", "Standard", "10s", "6s"),
        ];
        // Frankfurt: 50ms, Dublin: 25ms, London: 60ms, Virginia: 110ms
        app.pings.insert("eu-central-1".to_string(), 50);
        app.pings.insert("eu-west-1".to_string(), 25);
        app.pings.insert("eu-west-2".to_string(), 60);
        app.pings.insert("us-east-1".to_string(), 110);

        let summary = app.summary();
        let killer_pick = summary.killer.expect("killer pick should be present");
        assert_eq!(killer_pick.row.name, "Dublin");
        // Only Frankfurt (50ms) is within SIMILAR_PING_TOLERANCE_MS (25ms) of Dublin (25ms)
        assert_eq!(killer_pick.similar, 1);
    }

    #[test]
    fn test_summary_within_tolerance_lower_ping_wins() {
        // 6s region with 296 ms vs 9s region with 40 ms → the 9s region wins
        let mut app = make_test_app();
        app.queues = vec![
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "10s", "6s"),
            RegionQueueData::new("[IE]", "Dublin", "Standard", "10s", "9s"),
        ];
        app.pings.insert("eu-central-1".to_string(), 296);
        app.pings.insert("eu-west-1".to_string(), 40);

        let summary = app.summary();
        let killer_pick = summary.killer.expect("killer pick should be present");
        assert_eq!(killer_pick.row.name, "Dublin");
        // 296ms vs 40ms exceeds ping tolerance, so similar is 0
        assert_eq!(killer_pick.similar, 0);
    }

    #[test]
    fn test_summary_outside_tolerance_lower_ping_loses() {
        // 6s vs 30s → 6s wins even if 30s has lower ping (outside tolerance), similar == 0;
        let mut app = make_test_app();
        app.queues = vec![
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "10s", "6s"),
            RegionQueueData::new("[IE]", "Dublin", "Standard", "10s", "30s"),
        ];
        app.pings.insert("eu-central-1".to_string(), 100);
        app.pings.insert("eu-west-1".to_string(), 20);

        let summary = app.summary();
        let killer_pick = summary.killer.expect("killer pick should be present");
        assert_eq!(killer_pick.row.name, "Frankfurt");
        assert_eq!(killer_pick.similar, 0);
    }

    #[test]
    fn test_summary_disabled_row_ignored() {
        // (d) a disabled row ("—"/"—") is ignored even with the lowest ping;
        let mut app = make_test_app();
        app.queues = vec![
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "—", "—"),
            RegionQueueData::new("[IE]", "Dublin", "Standard", "15s", "15s"),
        ];
        app.pings.insert("eu-central-1".to_string(), 10);
        app.pings.insert("eu-west-1".to_string(), 50);

        let summary = app.summary();
        let killer_pick = summary.killer.expect("killer pick should be present");
        assert_eq!(killer_pick.row.name, "Dublin");
        assert_eq!(killer_pick.similar, 0);
    }

    #[test]
    fn test_summary_unmeasured_ping_ignored_from_candidates() {
        // (e) region with no measured ping is excluded from Best pick candidates
        let mut app = make_test_app();
        app.queues = vec![
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "10s", "6s"),
            RegionQueueData::new("[IE]", "Dublin", "Standard", "10s", "6s"),
        ];
        // Only Frankfurt has a measured ping
        app.pings.insert("eu-central-1".to_string(), 40);

        let summary = app.summary();
        let killer_pick = summary.killer.expect("killer pick should be present");
        assert_eq!(killer_pick.row.name, "Frankfurt");
        assert_eq!(killer_pick.similar, 0);
    }

    #[test]
    fn test_summary_unplayable_high_ping_loses_to_reasonable_queue() {
        // Tokyo 286ms @ 6s vs Frankfurt 150ms @ 1m (60s) -> Frankfurt must win
        let mut app = make_test_app();
        app.queues = vec![
            RegionQueueData::new("[JP]", "Tokyo", "Standard", "6s", "6s"),
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "1m", "1m"),
        ];
        app.pings.insert("ap-northeast-1".to_string(), 286);
        app.pings.insert("eu-central-1".to_string(), 150);

        let summary = app.summary();
        let killer_pick = summary.killer.expect("killer pick should be present");
        let survivor_pick = summary.survivor.expect("survivor pick should be present");
        assert_eq!(killer_pick.row.name, "Frankfurt");
        assert_eq!(survivor_pick.row.name, "Frankfurt");
    }

    #[test]
    fn test_summary_five_minutes_wait_loses_to_playable_high_ping() {
        // Duel 2: Frankfurt 80ms @ 5m (300s) vs Tokyo 220ms @ 10s -> 5m is too long, Tokyo wins
        let mut app = make_test_app();
        app.queues = vec![
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "5m", "5m"),
            RegionQueueData::new("[JP]", "Tokyo", "Standard", "10s", "10s"),
        ];
        app.pings.insert("eu-central-1".to_string(), 80);
        app.pings.insert("ap-northeast-1".to_string(), 220);

        let summary = app.summary();
        let killer_pick = summary.killer.expect("killer pick should be present");
        let survivor_pick = summary.survivor.expect("survivor pick should be present");
        assert_eq!(killer_pick.row.name, "Tokyo");
        assert_eq!(survivor_pick.row.name, "Tokyo");
    }

    #[test]
    fn test_summary_role_tolerance_difference() {
        // 160ms @ 10s vs 60ms @ 150s (2m 30s):
        // For Killer: 160ms is playable (+130s penalty => 140s vs 150s => 160ms wins)
        // For Survivor: 160ms is painful (+180s penalty => 190s vs 150s => 60ms wins)
        let mut app = make_test_app();
        app.queues = vec![
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "2m 30s", "2m 30s"),
            RegionQueueData::new("[US]", "Virginia", "Standard", "10s", "10s"),
        ];
        app.pings.insert("eu-central-1".to_string(), 60);
        app.pings.insert("us-east-1".to_string(), 160);

        let summary = app.summary();
        let killer_pick = summary.killer.expect("killer pick should be present");
        let survivor_pick = summary.survivor.expect("survivor pick should be present");
        assert_eq!(killer_pick.row.name, "Virginia");
        assert_eq!(survivor_pick.row.name, "Frankfurt");
    }

    #[test]
    fn test_summary_similar_requires_both_ping_and_time() {
        let mut app = make_test_app();
        app.queues = vec![
            RegionQueueData::new("[IE]", "Dublin", "Standard", "10s", "10s"),
            RegionQueueData::new("[GB]", "London", "Standard", "15s", "15s"),
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "12s", "12s"),
            RegionQueueData::new("[US]", "Ohio", "Standard", "40s", "40s"),
        ];
        // Dublin: 25ms, 10s (winner)
        // London: 35ms, 15s (ping diff 10 <= 25, time diff 5 <= 15 => similar!)
        // Frankfurt: 70ms, 12s (ping diff 45 > 25 => not similar)
        // Ohio: 30ms, 40s (time diff 30 > 15 => not similar)
        app.pings.insert("eu-west-1".to_string(), 25);
        app.pings.insert("eu-west-2".to_string(), 35);
        app.pings.insert("eu-central-1".to_string(), 70);
        app.pings.insert("us-east-2".to_string(), 30);

        let summary = app.summary();
        let killer_pick = summary.killer.expect("killer pick should be present");
        assert_eq!(killer_pick.row.name, "Dublin");
        assert_eq!(killer_pick.similar, 1);
    }

    #[test]
    fn test_summary_all_unmeasured_returns_none() {
        let mut app = make_test_app();
        app.queues = vec![RegionQueueData::new(
            "[DE]",
            "Frankfurt",
            "Standard",
            "10s",
            "10s",
        )];
        app.pings.clear();

        let summary = app.summary();
        assert!(summary.killer.is_none());
        assert!(summary.survivor.is_none());
    }

    #[test]
    fn test_summary_respects_mode_filter() {
        // (f) mode filter is respected (Event rows ignored when mode == Standard).
        let mut app = make_test_app();
        app.mode = GameMode::Standard;
        app.queues = vec![
            RegionQueueData::new("[DE]", "Frankfurt", "Event", "2s", "2s"),
            RegionQueueData::new("[IE]", "Dublin", "Standard", "15s", "15s"),
        ];
        app.pings.insert("eu-central-1".to_string(), 10);
        app.pings.insert("eu-west-1".to_string(), 50);

        let summary = app.summary();
        let killer_pick = summary.killer.expect("killer pick should be present");
        assert_eq!(killer_pick.row.name, "Dublin");
    }

    #[test]
    fn test_role_ping_penalty_and_queue_time() {
        let row = RegionQueueData::new("[DE]", "Frankfurt", "Standard", "12s", "5s");

        assert_eq!(Role::Killer.queue_time(&row), "5s");
        assert_eq!(Role::Survivor.queue_time(&row), "12s");

        assert_eq!(Role::Killer.ping_penalty(50), 0);
        assert_eq!(Role::Killer.ping_penalty(80), 15);
        assert_eq!(Role::Killer.ping_penalty(300), 700);

        assert_eq!(Role::Survivor.ping_penalty(50), 0);
        assert_eq!(Role::Survivor.ping_penalty(80), 20);
        assert_eq!(Role::Survivor.ping_penalty(300), 850);
    }

    #[test]
    fn test_handle_misc_update_current_event() {
        let mut app = make_test_app();
        let misc = api::MiscResponse {
            online: true,
            current_events: vec![api::EventItem {
                name: "2v8 event".to_string(),
                start: "1788879600".to_string(),
                end: "1790694000".to_string(),
            }],
            upcoming_events: vec![],
        };
        app.handle_misc_update(Ok(misc));
        assert!(app.current_event.is_some());
        assert_eq!(app.current_event.as_ref().unwrap().name, "2v8 event");
        assert!(app.upcoming_event.is_none());
    }

    #[test]
    fn test_handle_misc_update_upcoming_event() {
        let mut app = make_test_app();
        let misc = api::MiscResponse {
            online: true,
            current_events: vec![],
            upcoming_events: vec![api::EventItem {
                name: "Anniversary".to_string(),
                start: "1800000000".to_string(),
                end: "1800100000".to_string(),
            }],
        };
        app.handle_misc_update(Ok(misc));
        assert!(app.current_event.is_none());
        assert!(app.upcoming_event.is_some());
        assert_eq!(app.upcoming_event.as_ref().unwrap().name, "Anniversary");
    }

    #[test]
    fn test_handle_misc_update_empty() {
        let mut app = make_test_app();
        let misc = api::MiscResponse {
            online: true,
            current_events: vec![],
            upcoming_events: vec![],
        };
        app.handle_misc_update(Ok(misc));
        assert!(app.current_event.is_none());
        assert!(app.upcoming_event.is_none());
    }

    #[test]
    fn test_handle_misc_update_error_preserves_state() {
        let mut app = make_test_app();
        // Set initial event data
        app.current_event = Some(api::EventItem {
            name: "old event".to_string(),
            start: "100".to_string(),
            end: "200".to_string(),
        });
        // Error should not clear existing data
        app.handle_misc_update(Err("network error".to_string()));
        assert!(app.current_event.is_some());
        assert_eq!(app.current_event.as_ref().unwrap().name, "old event");
    }

    #[test]
    fn test_handle_ping_update_merges_and_preserves_existing() {
        let mut app = make_test_app();
        app.pings.insert("eu-central-1".to_string(), 35);
        app.pings.insert("us-east-1".to_string(), 105);

        // Update with only eu-central-1 changed, us-east-1 not present (e.g. timed out)
        let mut update = HashMap::new();
        update.insert("eu-central-1".to_string(), 40);
        update.insert("ap-northeast-1".to_string(), 220);
        app.handle_ping_update(update);

        assert_eq!(app.pings.get("eu-central-1"), Some(&40));
        assert_eq!(app.pings.get("us-east-1"), Some(&105)); // Preserved!
        assert_eq!(app.pings.get("ap-northeast-1"), Some(&220));
    }

    #[test]
    fn test_disabled_region_masked_even_with_cached_ping() {
        let mut app = make_test_app();
        // Frankfurt is disabled by devs (queue time = "—")
        app.queues = vec![
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "—", "—"),
            RegionQueueData::new("[IE]", "Dublin", "Standard", "15s", "15s"),
        ];
        // Both have cached pings
        app.pings.insert("eu-central-1".to_string(), 10);
        app.pings.insert("eu-west-1".to_string(), 50);

        let summary = app.summary();
        let killer_pick = summary.killer.expect("killer pick should be present");
        // Must pick Dublin, ignoring Frankfurt completely even though Frankfurt has lower ping
        assert_eq!(killer_pick.row.name, "Dublin");

        // And sort order Ping must place disabled at bottom
        app.sort = SortOrder::Ping;
        let rows = app.get_filtered_sorted_rows();
        assert_eq!(rows[0].name, "Dublin");
        assert_eq!(rows[1].name, "Frankfurt");
        assert!(rows[1].is_disabled());
    }

    #[test]
    fn test_vim_keys_table_navigation() {
        let mut app = make_test_app();
        app.queues = vec![
            RegionQueueData::new("[US]", "Virginia", "Standard", "5s", "10s"),
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "5s", "10s"),
            RegionQueueData::new("[IE]", "Dublin", "Standard", "5s", "10s"),
        ];

        // Start at 0
        app.table_state.select(Some(0));
        app.handle_key('j');
        assert_eq!(app.table_state.selected(), Some(1));
        app.handle_key('j');
        assert_eq!(app.table_state.selected(), Some(2));
        // Wrap to 0
        app.handle_key('j');
        assert_eq!(app.table_state.selected(), Some(0));

        // 'k' moves up, wraps to 2
        app.handle_key('k');
        assert_eq!(app.table_state.selected(), Some(2));
        app.handle_key('k');
        assert_eq!(app.table_state.selected(), Some(1));
    }

    #[test]
    fn test_home_end_page_up_down_table() {
        let mut app = make_test_app();
        for i in 0..12 {
            app.queues.push(RegionQueueData::new(
                "[US]",
                format!("Region-{}", i),
                "Standard",
                "5s",
                "10s",
            ));
        }

        app.table_state.select(Some(5));
        app.handle_home();
        assert_eq!(app.table_state.selected(), Some(0));

        app.handle_end();
        assert_eq!(app.table_state.selected(), Some(11));

        app.handle_page_up();
        assert_eq!(app.table_state.selected(), Some(6));

        app.handle_page_down();
        assert_eq!(app.table_state.selected(), Some(11));
    }

    #[test]
    fn test_quit_ladder_main_and_modal() {
        let mut app = make_test_app();

        // On main screen: 'q' quits
        assert!(!app.should_quit);
        app.handle_key('q');
        assert!(app.should_quit);

        // Reset
        app.should_quit = false;
        app.handle_esc();
        assert!(app.should_quit);

        // In lock modal: 'q' cancels modal, does NOT quit app
        app.should_quit = false;
        app.open_lock_modal();
        assert!(app.show_lock_modal);
        app.handle_key('q');
        assert!(!app.show_lock_modal);
        assert!(!app.should_quit);

        // In lock modal: Esc cancels modal, does NOT quit app
        app.open_lock_modal();
        assert!(app.show_lock_modal);
        app.handle_esc();
        assert!(!app.show_lock_modal);
        assert!(!app.should_quit);
    }

    #[test]
    fn test_lock_modal_select_all_and_invert() {
        let mut app = make_test_app();
        app.queues = vec![
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "5s", "10s"),
            RegionQueueData::new("[US]", "Virginia", "Standard", "5s", "10s"),
        ];
        app.open_lock_modal();
        let modal_regions = app.get_modal_regions();
        assert!(modal_regions.len() >= 2);

        // Select All ('a')
        app.handle_key('a');
        assert_eq!(app.lock_modal_selected.len(), modal_regions.len());

        // Pressing 'a' again deselects all
        app.handle_key('a');
        assert!(app.lock_modal_selected.is_empty());

        // Select one, then invert ('i')
        app.handle_key(' '); // toggle first
        assert_eq!(app.lock_modal_selected.len(), 1);
        app.handle_key('i');
        assert_eq!(app.lock_modal_selected.len(), modal_regions.len() - 1);
    }

    #[test]
    fn test_modal_navigation_and_clamping() {
        let mut app = make_test_app();
        app.open_lock_modal();
        let total = app.get_modal_regions().len();
        assert!(total > 0);

        app.handle_key('j');
        assert_eq!(app.lock_modal_cursor, 1);

        app.handle_key('k');
        assert_eq!(app.lock_modal_cursor, 0);

        app.handle_end();
        assert_eq!(app.lock_modal_cursor, total - 1);

        app.handle_home();
        assert_eq!(app.lock_modal_cursor, 0);

        app.handle_page_down();
        assert_eq!(app.lock_modal_cursor, PAGE_STEP.min(total - 1));

        app.handle_page_up();
        assert_eq!(app.lock_modal_cursor, 0);
    }

    #[test]
    fn test_disabled_region_not_counted_as_active_lock() {
        let mut app = make_test_app();
        app.locked = ["eu-west-2", "eu-central-1"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        app.queues = vec![
            RegionQueueData::new("[GB]", "London", "Standard", "—", "—"),
            RegionQueueData::new("[DE]", "Frankfurt", "Standard", "10s", "5s"),
        ];
        assert_eq!(app.active_locked().len(), 1);
        assert!(app.active_locked().contains("eu-central-1"));

        app.open_lock_modal();
        assert_eq!(app.lock_modal_selected, vec!["eu-central-1".to_string()]);

        app.lock_modal_selected.push("eu-west-2".to_string());
        match app.apply_lock_modal() {
            AppAction::ApplyLocks(v) => assert_eq!(v, vec!["eu-central-1".to_string()]),
            other => panic!("unexpected action: {:?}", other),
        }
    }

    #[test]
    fn test_handle_api_update_clears_is_fetching_and_allows_retry() {
        let mut app = make_test_app();
        assert!(app.is_fetching);

        // Initial error clears is_fetching so user can press 'r' to retry
        app.handle_api_update(Err("network timeout".to_string()));
        assert!(!app.is_fetching);
        assert_eq!(app.notice.as_ref().map(|n| n.kind), Some(NoticeKind::Error));
        assert_eq!(app.handle_key('r'), AppAction::Refresh);
        assert!(app.is_fetching);
        assert!(app.is_manual_refreshing);

        // Background ApiUpdate during manual refresh preserves spinner until ManualRefreshComplete
        app.notice = Some(Notice::error("previous error"));
        app.handle_api_update(Ok((
            vec![RegionQueueData::new(
                "[DE]",
                "Frankfurt",
                "Standard",
                "10s",
                "5s",
            )],
            12345,
        )));
        assert!(app.is_fetching);
        assert!(app.notice.is_none());
        assert_eq!(app.filtered_row_count(), 1);

        // ManualRefreshComplete clears both flags
        app.handle_manual_refresh_complete(
            Ok((
                vec![RegionQueueData::new(
                    "[DE]",
                    "Frankfurt",
                    "Standard",
                    "10s",
                    "5s",
                )],
                12345,
            )),
            HashMap::new(),
            Err("unused".to_string()),
            Instant::now(),
        );
        assert!(!app.is_fetching);
        assert!(!app.is_manual_refreshing);

        // Initial ApiUpdate(Ok) when not manually refreshing clears is_fetching
        let mut app2 = make_test_app();
        app2.handle_api_update(Ok((vec![], 100)));
        assert!(!app2.is_fetching);
    }
}
