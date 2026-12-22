use std::io;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, MouseButton, MouseEventKind},
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
};
use ratatui::{
    layout::{Constraint, Direction, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Clear, Paragraph, Row, Table, TableState, Wrap},
    DefaultTerminal, Frame,
};

use crate::{
    api::HtbClient,
    config,
    models::{
        challenge::Challenge,
        machine::{ActiveVmInfo, Machine},
        season::{SeasonMachine, SeasonUserRank},
        user::{ActivityEntry, UserProfile},
    },
};

const HTB_GREEN: Color = Color::Rgb(159, 239, 0);
const PANEL_BG: Color = Color::Rgb(23, 31, 45);
const CHALLENGE_PAGE_SIZE: u32 = 10;

#[derive(Clone, Copy, PartialEq, Eq)]
enum MachineTab {
    All,
    Active,
    Retired,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChallengeTab {
    All,
    Active,
    Retired,
}

#[derive(Clone, Copy)]
enum VpnProtocol {
    Udp,
    Tcp,
}

impl VpnProtocol {
    fn as_str(self) -> &'static str {
        match self {
            Self::Udp => "udp",
            Self::Tcp => "tcp",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Machines,
    Challenges,
    Seasons,
    Vpn,
    Search,
    PwnBox,
    Fortresses,
}

impl Section {
    const ALL: [Self; 7] = [
        Self::Machines,
        Self::Challenges,
        Self::Seasons,
        Self::Vpn,
        Self::Search,
        Self::PwnBox,
        Self::Fortresses,
    ];
    fn title(self) -> &'static str {
        match self {
            Self::Machines => "Machines",
            Self::Challenges => "Challenges",
            Self::Seasons => "Seasons",
            Self::Vpn => "VPN",
            Self::Search => "Search",
            Self::PwnBox => "PwnBox",
            Self::Fortresses => "Fortresses",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Self::Machines => "🖥",
            Self::Challenges => "✦",
            Self::Seasons => "◷",
            Self::Vpn => "◉",
            Self::Search => "⌕",
            Self::PwnBox => "▧",
            Self::Fortresses => "♜",
        }
    }
}

#[derive(Clone)]
struct PanelRecord {
    id: String,
    name: String,
    category: String,
    difficulty: String,
    status: String,
    state: String,
    details: String,
    container: bool,
}

struct Dashboard {
    profile: Option<UserProfile>,
    activity: Vec<ActivityEntry>,
    machines: Vec<Machine>,
    seasonal: Vec<SeasonMachine>,
    season_name: String,
    season_rank: Option<SeasonUserRank>,
    active: Option<ActiveVmInfo>,
    vpn: String,
}

impl Dashboard {
    fn load(client: &HtbClient, runtime: &tokio::runtime::Runtime) -> Result<Self> {
        runtime.block_on(async {
            let current = client.user().current().await?;
            let profile = client.user().profile(current.id).await.ok();
            let activity = client.user().activity(current.id).await.unwrap_or_default();
            let first = client.machines().list(1, 100).await?;
            let mut machines = first.data;
            let mut page = 1;
            while page < first.meta.last_page {
                page += 1;
                machines.extend(client.machines().list(page, 100).await?.data);
            }
            let seasons = client.seasons().list().await.unwrap_or_default();
            let active_season = seasons.iter().find(|s| s.active);
            let (season_name, seasonal, season_rank) = if let Some(season) = active_season {
                let machines = client
                    .seasons()
                    .machines(season.id)
                    .await
                    .unwrap_or_default();
                let rank = client
                    .seasons()
                    .user_ranks(current.id)
                    .await
                    .unwrap_or_default()
                    .into_iter()
                    .find(|rank| rank.season_id == season.id);
                (season.name.clone(), machines, rank)
            } else {
                ("No active season".into(), Vec::new(), None)
            };
            let active = client.machines().active().await.unwrap_or_default();
            let status = client.vpn().status().await.unwrap_or_default();
            let labs = client
                .vpn()
                .connections()
                .await
                .unwrap_or_default()
                .into_iter()
                .find(|connection| connection.connection_type == "labs")
                .and_then(|connection| connection.assigned_server);
            let vpn = if status.is_empty() {
                "Disconnected".into()
            } else {
                let active = status.first();
                let server = active
                    .and_then(|value| value.get("server"))
                    .and_then(|value| {
                        value
                            .get("friendly_name")
                            .and_then(serde_json::Value::as_str)
                            .or_else(|| value.get("hostname").and_then(serde_json::Value::as_str))
                    })
                    .map(str::to_owned)
                    .or_else(|| {
                        labs.as_ref()
                            .map(|server| format!("{} (#{})", server.friendly_name, server.id))
                    })
                    .unwrap_or_else(|| "server unknown".into());
                let protocol = active
                    .and_then(|value| {
                        json_string_for(
                            value,
                            &["protocol", "transport", "vpn_protocol", "vpnProtocol"],
                        )
                    })
                    .unwrap_or_else(|| "protocol unknown".into());
                let ip = active
                    .and_then(|value| json_string_for(value, &["ip4", "ip", "address"]))
                    .unwrap_or_default();
                format!(
                    "Connected · {server} · {protocol}{}",
                    if ip.is_empty() {
                        String::new()
                    } else {
                        format!(" · {ip}")
                    }
                )
            };
            Ok(Self {
                profile,
                activity,
                machines,
                seasonal,
                season_name,
                season_rank,
                active,
                vpn,
            })
        })
    }

    fn tab_machines(&self, tab: MachineTab) -> Vec<MachineRow<'_>> {
        match tab {
            MachineTab::All => self.machines.iter().map(MachineRow).collect(),
            MachineTab::Active => self
                .machines
                .iter()
                .filter(|m| !m.state.as_deref().unwrap_or_default().contains("retired"))
                .map(MachineRow)
                .collect(),
            MachineTab::Retired => self
                .machines
                .iter()
                .filter(|m| m.state.as_deref().unwrap_or_default().contains("retired"))
                .map(MachineRow)
                .collect(),
        }
    }
}

fn json_string_for(value: &serde_json::Value, keys: &[&str]) -> Option<String> {
    match value {
        serde_json::Value::Object(map) => keys
            .iter()
            .find_map(|key| {
                map.get(*key)
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
            })
            .or_else(|| map.values().find_map(|child| json_string_for(child, keys))),
        serde_json::Value::Array(items) => {
            items.iter().find_map(|child| json_string_for(child, keys))
        }
        _ => None,
    }
}

struct MachineRow<'a>(&'a Machine);

impl MachineRow<'_> {
    fn id(&self) -> Option<u64> {
        Some(self.0.id)
    }
    fn name(&self) -> &str {
        &self.0.name
    }
    fn os(&self) -> &str {
        &self.0.os
    }
    fn difficulty(&self) -> &str {
        self.0.difficulty_text.as_deref().unwrap_or("-")
    }
    fn rating(&self) -> String {
        self.0
            .rating
            .map(|rating| format!("{rating:.1}"))
            .unwrap_or_else(|| "-".into())
    }
    fn points(&self) -> u32 {
        self.0.points
    }
    fn user_owns(&self) -> u32 {
        self.0.user_owns_count
    }
    fn root_owns(&self) -> u32 {
        self.0.root_owns_count
    }
    fn user_solved(&self) -> bool {
        self.0.auth_user_in_user_owns == Some(true)
    }
    fn root_solved(&self) -> bool {
        self.0.auth_user_in_root_owns == Some(true)
    }
    fn release_date(&self) -> Option<&str> {
        self.0.release_date.as_deref()
    }
    fn ip(&self) -> Option<&str> {
        self.0.ip.as_deref()
    }
    fn is_complete(&self) -> Option<bool> {
        Some(
            self.0.auth_user_in_user_owns == Some(true)
                && self.0.auth_user_in_root_owns == Some(true),
        )
    }
}

fn load_panel(
    section: Section,
    query: Option<&str>,
    client: &HtbClient,
    runtime: &tokio::runtime::Runtime,
) -> Result<Vec<PanelRecord>> {
    runtime.block_on(async {
        Ok(match section {
            Section::Machines => Vec::new(),
            Section::Challenges => client
                .challenges()
                .list(1, CHALLENGE_PAGE_SIZE, None)
                .await?
                .data
                .into_iter()
                .map(challenge_record)
                .collect(),
            Section::Seasons => client
                .seasons()
                .list()
                .await?
                .into_iter()
                .map(|item| PanelRecord {
                    id: item.id.to_string(),
                    name: item.name,
                    category: item.state.unwrap_or_default(),
                    difficulty: String::new(),
                    status: if item.active {
                        "Active".into()
                    } else {
                        String::new()
                    },
                    state: String::new(),
                    details: format!(
                        "{} players · week {} of {}",
                        item.players
                            .map(|n| n.to_string())
                            .unwrap_or_else(|| "-".into()),
                        item.current_week
                            .map(|n| n.to_string())
                            .unwrap_or_else(|| "-".into()),
                        item.weeks
                            .map(|n| n.to_string())
                            .unwrap_or_else(|| "-".into())
                    ),
                    container: false,
                })
                .collect(),
            Section::Vpn => client
                .vpn()
                .connections()
                .await?
                .into_iter()
                .map(|item| {
                    let server = item.assigned_server;
                    PanelRecord {
                        id: server
                            .as_ref()
                            .map(|s| s.id.to_string())
                            .unwrap_or_default(),
                        name: server
                            .as_ref()
                            .map(|s| s.friendly_name.clone())
                            .unwrap_or_else(|| item.connection_type.clone()),
                        category: item.location_type_friendly.unwrap_or_default(),
                        difficulty: String::new(),
                        status: if server.is_some() {
                            "Assigned"
                        } else {
                            "Available"
                        }
                        .into(),
                        state: String::new(),
                        details: server
                            .map(|s| {
                                format!(
                                    "{} clients · {}",
                                    s.current_clients,
                                    s.location.unwrap_or_default()
                                )
                            })
                            .unwrap_or_default(),
                        container: false,
                    }
                })
                .collect(),
            Section::Search => {
                if let Some(query) = query.filter(|query| !query.is_empty()) {
                    let result = client.search().fetch(query).await?;
                    if let Some(items) = result
                        .get("data")
                        .and_then(serde_json::Value::as_array)
                        .or_else(|| result.as_array())
                    {
                        items
                            .iter()
                            .map(|item| record_from_json(item, None))
                            .collect()
                    } else if let Some(groups) = result.as_object() {
                        groups
                            .iter()
                            .flat_map(|(kind, items)| {
                                items
                                    .as_array()
                                    .into_iter()
                                    .flatten()
                                    .map(move |item| record_from_json(item, Some(kind)))
                            })
                            .collect()
                    } else {
                        vec![record_from_json(&result, None)]
                    }
                } else {
                    Vec::new()
                }
            }
            Section::PwnBox => {
                let usage: serde_json::Value = client.get("/api/v4/pwnbox/usage").await?;
                let status: serde_json::Value = client
                    .get("/api/v4/pwnbox/status")
                    .await
                    .unwrap_or(serde_json::Value::Null);
                vec![
                    PanelRecord {
                        id: "usage".into(),
                        name: "PwnBox Usage".into(),
                        category: "Quota".into(),
                        difficulty: String::new(),
                        status: "Usage".into(),
                        state: String::new(),
                        details: serde_json::to_string_pretty(&usage).unwrap_or_default(),
                        container: false,
                    },
                    PanelRecord {
                        id: "status".into(),
                        name: "PwnBox Status".into(),
                        category: "Instance".into(),
                        difficulty: String::new(),
                        status: if status.get("hostname").is_some() {
                            "Active"
                        } else {
                            "Inactive"
                        }
                        .into(),
                        state: String::new(),
                        details: serde_json::to_string_pretty(&status).unwrap_or_default(),
                        container: false,
                    },
                ]
            }
            Section::Fortresses => {
                let result = client.fortresses().list().await?;
                let entries = result
                    .get("data")
                    .or_else(|| result.get("fortresses"))
                    .unwrap_or(&result);
                if let Some(items) = entries.as_array() {
                    items
                        .iter()
                        .map(|item| record_from_json(item, None))
                        .collect()
                } else if let Some(items) = entries.as_object() {
                    items
                        .iter()
                        .map(|(id, item)| {
                            let mut record = record_from_json(item, None);
                            if record.id.is_empty() {
                                record.id = id.clone();
                            }
                            record
                        })
                        .collect()
                } else {
                    Vec::new()
                }
            }
        })
    })
}

fn challenge_record(item: Challenge) -> PanelRecord {
    PanelRecord {
        id: item.id.to_string(),
        name: item.name,
        category: item.category_name.unwrap_or_default(),
        difficulty: item.difficulty.unwrap_or_default(),
        status: if item.is_owned {
            "Complete"
        } else {
            "Incomplete"
        }
        .into(),
        state: item.state.unwrap_or_default(),
        details: format!(
            "Solves: {} · Rating: {}",
            item.solves,
            item.rating
                .map(|rating| format!("{rating:.1}"))
                .unwrap_or_else(|| "-".into())
        ),
        container: item.play_methods.iter().any(|method| method == "container"),
    }
}

fn load_challenge_page(
    client: &HtbClient,
    runtime: &tokio::runtime::Runtime,
    page: u32,
    state: Option<&str>,
) -> Result<(Vec<PanelRecord>, u32)> {
    runtime.block_on(async {
        let response = client
            .challenges()
            .list_with_state(page, CHALLENGE_PAGE_SIZE, None, state)
            .await?;
        let last_page = response.meta.last_page.max(1);
        Ok((
            response.data.into_iter().map(challenge_record).collect(),
            last_page,
        ))
    })
}

fn record_from_json(value: &serde_json::Value, group: Option<&str>) -> PanelRecord {
    let field = |key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let name = field("name");
    let category = field("type");
    let fallback_category = field("category_name");
    PanelRecord {
        id: value.get("id").map(ToString::to_string).unwrap_or_default(),
        name: if !name.is_empty() {
            name
        } else if !field("title").is_empty() {
            field("title")
        } else if !field("value").is_empty() {
            field("value")
        } else {
            "Result".into()
        },
        category: if let Some(group) = group {
            group.to_owned()
        } else if category.is_empty() {
            if fallback_category.is_empty() {
                field("category")
            } else {
                fallback_category
            }
        } else {
            category
        },
        difficulty: field("difficulty"),
        status: field("state"),
        state: field("state"),
        details: serde_json::to_string_pretty(value).unwrap_or_default(),
        container: false,
    }
}

struct App {
    data: Dashboard,
    section: Section,
    tab: MachineTab,
    challenge_tab: ChallengeTab,
    challenge_page: u32,
    challenge_last_page: u32,
    challenge_scanned: bool,
    vpn_protocol_open: bool,
    vpn_protocol: VpnProtocol,
    records: Vec<PanelRecord>,
    selected: TableState,
    filter: String,
    input: Option<String>,
    input_kind: InputKind,
    hitboxes: Vec<Hitbox>,
    activity_state: TableState,
    activity_focus: bool,
    status: String,
    notification: Option<(String, Instant)>,
    machine_stopped_at: Option<(u64, Instant)>,
    machine_ip_poll: Option<(u64, Instant)>,
    machine_ip_last_refresh: Option<Instant>,
    challenge_instance: String,
    filter_open: bool,
    filter_group: usize,
    filter_option: usize,
    machine_filters: FilterState,
    challenge_filters: FilterState,
    filter_draft: FilterState,
    challenge_spawned: Option<(u64, Instant)>,
    challenge_last_refresh: Option<Instant>,
    challenge_instance_ready: bool,
}

#[derive(Clone)]
struct FilterState {
    status: String,
    difficulty: Vec<String>,
    os: Vec<String>,
    categories: Vec<String>,
}

impl Default for FilterState {
    fn default() -> Self {
        Self {
            status: "Both".into(),
            difficulty: Vec::new(),
            os: Vec::new(),
            categories: Vec::new(),
        }
    }
}

struct Hitbox {
    area: Rect,
    action: UiAction,
}

#[derive(Clone, Copy)]
enum UiAction {
    Section(Section),
    MachineTab(MachineTab),
    ChallengeTab(ChallengeTab),
    ChallengePage(isize),
    CopyMachineIp,
    CopyChallengeInstance,
    ChooseVpnProtocol(VpnProtocol),
    CloseVpnProtocol,
    Filter,
    SelectMachine(usize),
    SelectRecord(usize),
    SpawnStop,
    ResetMachine,
    SubmitUserFlag,
    SubmitRootFlag,
    DownloadChallenge,
    DownloadVpn,
    SubmitChallengeFlag,
    SubmitFortressFlag,
    ResetFortress,
    ChallengeStart,
    ChallengeStop,
    ChallengeRestart,
    FilterToggle(usize, usize),
    FilterAccept,
    FilterCancel,
    FilterReset,
    FocusActivity,
}

#[derive(Clone, Copy)]
enum InputKind {
    Filter,
    UserFlag,
    RootFlag,
    ChallengeFlag,
    FortressFlag,
    ChallengeDownloadPath,
    VpnDownloadPath,
}

pub fn run_app() -> Result<()> {
    let token =
        config::read_token().context("set HTB_TOKEN or save a token to ~/.htb-cli/.token")?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let client = HtbClient::new(token);
    let data = Dashboard::load(&client, &runtime)?;
    let mut app = App {
        data,
        section: Section::Machines,
        tab: MachineTab::All,
        challenge_tab: ChallengeTab::All,
        challenge_page: 1,
        challenge_last_page: 1,
        challenge_scanned: false,
        vpn_protocol_open: false,
        vpn_protocol: VpnProtocol::Udp,
        records: Vec::new(),
        selected: TableState::default(),
        filter: String::new(),
        input: None,
        input_kind: InputKind::Filter,
        hitboxes: Vec::new(),
        activity_state: TableState::default(),
        activity_focus: false,
        status: "Ready".into(),
        notification: None,
        machine_stopped_at: None,
        machine_ip_poll: None,
        machine_ip_last_refresh: None,
        challenge_instance: "No active challenge instance".into(),
        filter_open: false,
        filter_group: 0,
        filter_option: 0,
        machine_filters: FilterState::default(),
        challenge_filters: FilterState::default(),
        filter_draft: FilterState::default(),
        challenge_spawned: None,
        challenge_last_refresh: None,
        challenge_instance_ready: false,
    };
    app.selected.select(Some(0));
    app.activity_state
        .select((!app.data.activity.is_empty()).then_some(0));
    execute!(io::stdout(), EnableMouseCapture)?;
    let result = ratatui::run(|terminal| run_loop(terminal, &mut app, &runtime, &client));
    let restore_mouse = execute!(io::stdout(), DisableMouseCapture);
    result?;
    restore_mouse?;
    Ok(())
}

fn run_loop(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    runtime: &tokio::runtime::Runtime,
    client: &HtbClient,
) -> io::Result<()> {
    loop {
        app.hitboxes.clear();
        refresh_active_machine_ip(app, runtime, client);
        if app.section == Section::Challenges
            && !app.challenge_instance_ready
            && app
                .challenge_last_refresh
                .is_none_or(|last| last.elapsed() >= Duration::from_secs(2))
            && app.challenge_spawned.is_some_and(|(id, spawned)| {
                spawned.elapsed() < Duration::from_secs(60)
                    && selected_record(app)
                        .is_some_and(|record| record.id.parse::<u64>().ok() == Some(id))
            })
        {
            app.challenge_last_refresh = Some(Instant::now());
            refresh_selected_challenge(app, runtime, client);
        }
        terminal.draw(|frame| render::draw(frame, app))?;
        if !event::poll(Duration::from_millis(250))? {
            continue;
        }
        match event::read()? {
            Event::Mouse(mouse) if mouse.kind == MouseEventKind::Down(MouseButton::Left) => {
                let position = Position::new(mouse.column, mouse.row);
                if let Some(action) = app
                    .hitboxes
                    .iter()
                    .rev()
                    .find(|hitbox| hitbox.area.contains(position))
                    .map(|hitbox| hitbox.action)
                {
                    match action {
                        UiAction::Section(section) => change_section(app, section, runtime, client),
                        UiAction::MachineTab(tab) => {
                            app.activity_focus = false;
                            app.tab = tab;
                            app.selected.select(Some(0));
                        }
                        UiAction::ChallengeTab(tab) => {
                            app.activity_focus = false;
                            app.challenge_tab = tab;
                            refresh_challenge_results(app, runtime, client);
                        }
                        UiAction::ChallengePage(delta) => {
                            change_challenge_page(app, delta, runtime, client);
                        }
                        UiAction::CopyMachineIp => {
                            let ip = active_machine_ip(app);
                            copy_to_clipboard(app, ip.as_deref(), "Active machine IP copied");
                        }
                        UiAction::CopyChallengeInstance => {
                            let instance = app.challenge_instance.clone();
                            copy_to_clipboard(app, Some(&instance), "Challenge instance copied");
                        }
                        UiAction::ChooseVpnProtocol(protocol) => {
                            begin_vpn_download(app, protocol);
                        }
                        UiAction::CloseVpnProtocol => app.vpn_protocol_open = false,
                        UiAction::Filter => {
                            if app.section == Section::Machines {
                                open_filter_modal(app);
                            } else if app.section == Section::Challenges {
                                open_filter_modal(app);
                            }
                        }
                        UiAction::SelectMachine(index) | UiAction::SelectRecord(index) => {
                            app.activity_focus = false;
                            app.selected.select(Some(index));
                            refresh_selected_challenge(app, runtime, client);
                        }
                        UiAction::SpawnStop => machine_action(app, runtime, client, "toggle"),
                        UiAction::ResetMachine => machine_action(app, runtime, client, "reset"),
                        UiAction::SubmitUserFlag | UiAction::SubmitRootFlag => {
                            app.input = Some(String::new());
                            app.input_kind = if matches!(action, UiAction::SubmitUserFlag) {
                                InputKind::UserFlag
                            } else {
                                InputKind::RootFlag
                            };
                        }
                        UiAction::DownloadChallenge => {
                            begin_challenge_download(app);
                        }
                        UiAction::DownloadVpn => {
                            app.vpn_protocol_open = true;
                        }
                        UiAction::SubmitChallengeFlag => {
                            app.input = Some(String::new());
                            app.input_kind = InputKind::ChallengeFlag;
                        }
                        UiAction::SubmitFortressFlag => {
                            app.input = Some(String::new());
                            app.input_kind = InputKind::FortressFlag;
                        }
                        UiAction::ResetFortress => fortress_action(app, runtime, client),
                        UiAction::ChallengeStart => challenge_action(app, runtime, client, "start"),
                        UiAction::ChallengeStop => challenge_action(app, runtime, client, "stop"),
                        UiAction::ChallengeRestart => {
                            challenge_action(app, runtime, client, "restart")
                        }
                        UiAction::FilterToggle(group, option) => {
                            toggle_filter_option(app, group, option)
                        }
                        UiAction::FilterAccept => apply_filter_modal(app, runtime, client),
                        UiAction::FilterCancel => app.filter_open = false,
                        UiAction::FilterReset => reset_filter(app, runtime, client),
                        UiAction::FocusActivity => app.activity_focus = true,
                    }
                }
            }
            Event::Key(key) => {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                if key.code == KeyCode::Char('c')
                    && key
                        .modifiers
                        .contains(crossterm::event::KeyModifiers::CONTROL)
                {
                    return Ok(());
                }
                if app.vpn_protocol_open {
                    match key.code {
                        KeyCode::Esc => app.vpn_protocol_open = false,
                        KeyCode::Char('u') => begin_vpn_download(app, VpnProtocol::Udp),
                        KeyCode::Char('t') => begin_vpn_download(app, VpnProtocol::Tcp),
                        KeyCode::Enter => begin_vpn_download(app, app.vpn_protocol),
                        _ => {}
                    }
                    continue;
                }
                if app.filter_open {
                    match key.code {
                        KeyCode::Esc | KeyCode::Char('q') => app.filter_open = false,
                        KeyCode::Enter => apply_filter_modal(app, runtime, client),
                        KeyCode::Left => app.filter_group = app.filter_group.saturating_sub(1),
                        KeyCode::Right => {
                            app.filter_group = (app.filter_group + 1).min(2);
                            app.filter_option = 0;
                        }
                        KeyCode::Up => app.filter_option = app.filter_option.saturating_sub(1),
                        KeyCode::Down => {
                            let groups = filter_groups(app);
                            app.filter_option = (app.filter_option + 1)
                                .min(groups[app.filter_group].1.len().saturating_sub(1));
                        }
                        KeyCode::Char(' ') => {
                            toggle_filter_option(app, app.filter_group, app.filter_option)
                        }
                        _ => {}
                    }
                    continue;
                }
                if let Some(input) = app.input.as_mut() {
                    match key.code {
                        KeyCode::Esc => app.input = None,
                        KeyCode::Enter => {
                            let input = app.input.take().unwrap_or_default();
                            match app.input_kind {
                                InputKind::Filter if app.section == Section::Search => {
                                    match load_panel(Section::Search, Some(&input), client, runtime)
                                    {
                                        Ok(records) => {
                                            app.records = records;
                                            app.filter.clear();
                                            app.status =
                                                format!("{} search results", app.records.len());
                                        }
                                        Err(error) => app.status = error.to_string(),
                                    }
                                }
                                InputKind::Filter => {
                                    app.filter = input;
                                    refresh_selected_challenge(app, runtime, client);
                                }
                                InputKind::UserFlag | InputKind::RootFlag => {
                                    let rows = app
                                        .data
                                        .tab_machines(app.tab)
                                        .into_iter()
                                        .filter(|row| {
                                            row.name()
                                                .to_lowercase()
                                                .contains(&app.filter.to_lowercase())
                                        })
                                        .collect::<Vec<_>>();
                                    if let Some(row) =
                                        rows.get(app.selected.selected().unwrap_or(0))
                                    {
                                        let result = row
                                            .id()
                                            .ok_or_else(|| anyhow!("machine id unavailable"))
                                            .and_then(|id| {
                                                runtime
                                                    .block_on(
                                                        client.machines().submit_flag(id, &input),
                                                    )
                                                    .map_err(Into::into)
                                            });
                                        app.status = result
                                            .map(|r| r.message)
                                            .unwrap_or_else(|e| e.to_string());
                                    }
                                }
                                InputKind::ChallengeFlag => {
                                    if let Some(record) = selected_record(app) {
                                        let result = record
                                            .id
                                            .parse::<u64>()
                                            .map_err(|_| anyhow!("challenge id unavailable"))
                                            .and_then(|id| {
                                                runtime
                                                    .block_on(
                                                        client.challenges().submit_flag(id, &input),
                                                    )
                                                    .map_err(Into::into)
                                            });
                                        app.status = result
                                            .map(|r| r.message)
                                            .unwrap_or_else(|e| e.to_string());
                                    }
                                }
                                InputKind::FortressFlag => {
                                    submit_fortress_flag(app, runtime, client, &input)
                                }
                                InputKind::ChallengeDownloadPath => {
                                    app.status =
                                        download_challenge_to(app, runtime, client, &input);
                                    if app.status.starts_with("Downloaded ") {
                                        app.notification =
                                            Some((app.status.clone(), Instant::now()));
                                    }
                                }
                                InputKind::VpnDownloadPath => {
                                    app.status = download_vpn_to(app, runtime, client, &input);
                                    if app.status.starts_with("Downloaded ") {
                                        app.notification =
                                            Some((app.status.clone(), Instant::now()));
                                    }
                                }
                            }
                        }
                        KeyCode::Backspace => {
                            input.pop();
                        }
                        KeyCode::Char(c) => input.push(c),
                        _ => {}
                    }
                    continue;
                }
                match key.code {
                    KeyCode::Char('q') => return Ok(()),
                    KeyCode::Esc => {}
                    KeyCode::F(n @ 1..=7) => {
                        change_section(app, Section::ALL[(n - 1) as usize], runtime, client)
                    }
                    KeyCode::Tab => {
                        let index = Section::ALL
                            .iter()
                            .position(|section| *section == app.section)
                            .unwrap_or(0);
                        change_section(
                            app,
                            Section::ALL[(index + 1) % Section::ALL.len()],
                            runtime,
                            client,
                        );
                    }
                    KeyCode::Char('/') => {
                        if app.section == Section::Machines {
                            open_filter_modal(app);
                        } else if app.section == Section::Challenges {
                            open_filter_modal(app);
                        }
                    }
                    KeyCode::Char('f')
                        if app.section == Section::Machines && selected_machine_is_active(app) =>
                    {
                        app.input = Some(String::new());
                        app.input_kind = InputKind::UserFlag;
                    }
                    KeyCode::Char('f') if app.section == Section::Challenges => {
                        app.input = Some(String::new());
                        app.input_kind = InputKind::ChallengeFlag;
                    }
                    KeyCode::Char('d') if app.section == Section::Challenges => {
                        begin_challenge_download(app);
                    }
                    KeyCode::Char('d') if app.section == Section::Vpn => {
                        app.vpn_protocol_open = true
                    }
                    KeyCode::Char('a') => app.activity_focus = !app.activity_focus,
                    KeyCode::Char('y') if app.section == Section::Machines => {
                        let ip = app.data.active.as_ref().and_then(|active| {
                            app.data
                                .machines
                                .iter()
                                .find(|machine| machine.id == active.id)
                                .and_then(|machine| machine.ip.clone())
                        });
                        copy_to_clipboard(app, ip.as_deref(), "Active machine IP copied");
                    }
                    KeyCode::Char('y') if app.section == Section::Challenges => {
                        let instance = (!app.challenge_instance.starts_with("No active")
                            && !app.challenge_instance.contains("address pending"))
                        .then(|| app.challenge_instance.clone());
                        copy_to_clipboard(app, instance.as_deref(), "Challenge instance copied");
                    }
                    KeyCode::Char('1') if app.section == Section::Machines => {
                        app.activity_focus = false;
                        app.tab = MachineTab::All;
                        app.selected.select(Some(0));
                    }
                    KeyCode::Char('2') if app.section == Section::Machines => {
                        app.activity_focus = false;
                        app.tab = MachineTab::Active;
                        app.selected.select(Some(0));
                    }
                    KeyCode::Char('3') if app.section == Section::Machines => {
                        app.activity_focus = false;
                        app.tab = MachineTab::Retired;
                        app.selected.select(Some(0));
                    }
                    KeyCode::Char('1') if app.section == Section::Challenges => {
                        app.challenge_tab = ChallengeTab::All;
                        refresh_challenge_results(app, runtime, client);
                    }
                    KeyCode::Char('2') if app.section == Section::Challenges => {
                        app.challenge_tab = ChallengeTab::Active;
                        refresh_challenge_results(app, runtime, client);
                    }
                    KeyCode::Char('3') if app.section == Section::Challenges => {
                        app.challenge_tab = ChallengeTab::Retired;
                        refresh_challenge_results(app, runtime, client);
                    }
                    KeyCode::Left if app.section == Section::Machines => cycle_machine_tab(app, -1),
                    KeyCode::Right if app.section == Section::Machines => cycle_machine_tab(app, 1),
                    KeyCode::Left if app.section == Section::Challenges => {
                        cycle_challenge_tab(app, -1, runtime, client)
                    }
                    KeyCode::Right if app.section == Section::Challenges => {
                        cycle_challenge_tab(app, 1, runtime, client)
                    }
                    KeyCode::PageUp | KeyCode::Char('[') if app.section == Section::Challenges => {
                        change_challenge_page(app, -1, runtime, client)
                    }
                    KeyCode::PageDown | KeyCode::Char(']')
                        if app.section == Section::Challenges =>
                    {
                        change_challenge_page(app, 1, runtime, client)
                    }
                    KeyCode::Down | KeyCode::Char('j') if app.activity_focus => {
                        move_activity(app, 1)
                    }
                    KeyCode::Up | KeyCode::Char('k') if app.activity_focus => {
                        move_activity(app, -1)
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        move_selected(app, 1);
                        refresh_selected_challenge(app, runtime, client);
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        move_selected(app, -1);
                        refresh_selected_challenge(app, runtime, client);
                    }
                    KeyCode::Char('s') if app.section == Section::Machines => {
                        machine_action(app, runtime, client, "toggle")
                    }
                    KeyCode::Char('r') if selected_machine_is_active(app) => {
                        machine_action(app, runtime, client, "reset")
                    }
                    KeyCode::Char('R') => {
                        app.data = Dashboard::load(client, runtime)
                            .map_err(|e| io::Error::other(e.to_string()))?;
                        if app.section == Section::Challenges {
                            refresh_challenge_results(app, runtime, client);
                        } else {
                            app.records =
                                load_panel(app.section, None, client, runtime).unwrap_or_default();
                        }
                        app.status = "Dashboard refreshed".into();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn move_selected(app: &mut App, delta: isize) {
    let len = if app.section == Section::Machines {
        app.data
            .tab_machines(app.tab)
            .iter()
            .filter(|machine| machine_matches(app, machine))
            .count()
    } else if app.section == Section::Challenges {
        visible_challenges(app).len()
    } else {
        app.records
            .iter()
            .filter(|record| {
                let q = app.filter.to_lowercase();
                record.name.to_lowercase().contains(&q)
                    || record.category.to_lowercase().contains(&q)
            })
            .count()
    };
    if len > 0 {
        let i = app.selected.selected().unwrap_or(0) as isize;
        app.selected
            .select(Some((i + delta).rem_euclid(len as isize) as usize));
    }
}

fn visible_challenges(app: &App) -> Vec<&PanelRecord> {
    let rows = app
        .records
        .iter()
        .filter(|record| challenge_matches(app, record))
        .collect::<Vec<_>>();
    if app.challenge_scanned {
        let start = app.challenge_page.saturating_sub(1) as usize * CHALLENGE_PAGE_SIZE as usize;
        rows.into_iter()
            .skip(start)
            .take(CHALLENGE_PAGE_SIZE as usize)
            .collect()
    } else {
        rows
    }
}

mod filters;
use filters::{
    active_filter_count, apply_filter_modal, challenge_matches, filter_group_selected,
    filter_groups, machine_matches, open_filter_modal, refresh_challenge_results, reset_filter,
    toggle_filter_option,
};

fn cycle_machine_tab(app: &mut App, delta: isize) {
    app.activity_focus = false;
    let current = match app.tab {
        MachineTab::All => 0,
        MachineTab::Active => 1,
        MachineTab::Retired => 2,
    };
    app.tab = match (current as isize + delta).rem_euclid(3) {
        0 => MachineTab::All,
        1 => MachineTab::Active,
        _ => MachineTab::Retired,
    };
    app.selected.select(Some(0));
}

fn cycle_challenge_tab(
    app: &mut App,
    delta: isize,
    runtime: &tokio::runtime::Runtime,
    client: &HtbClient,
) {
    let current = match app.challenge_tab {
        ChallengeTab::All => 0,
        ChallengeTab::Active => 1,
        ChallengeTab::Retired => 2,
    };
    app.challenge_tab = match (current as isize + delta).rem_euclid(3) {
        0 => ChallengeTab::All,
        1 => ChallengeTab::Active,
        _ => ChallengeTab::Retired,
    };
    refresh_challenge_results(app, runtime, client);
}

fn challenge_state(tab: ChallengeTab) -> Option<&'static str> {
    match tab {
        ChallengeTab::All => None,
        ChallengeTab::Active => Some("active"),
        ChallengeTab::Retired => Some("retired"),
    }
}

fn selected_machine_is_active(app: &App) -> bool {
    app.data
        .tab_machines(app.tab)
        .iter()
        .filter(|machine| machine_matches(app, machine))
        .nth(app.selected.selected().unwrap_or(0))
        .and_then(MachineRow::id)
        .is_some_and(|id| {
            app.data
                .active
                .as_ref()
                .is_some_and(|active| active.id == id)
        })
}

fn move_activity(app: &mut App, delta: isize) {
    let len = app.data.activity.len();
    if len > 0 {
        let selected = app.activity_state.selected().unwrap_or(0) as isize;
        app.activity_state
            .select(Some((selected + delta).clamp(0, len as isize - 1) as usize));
    }
}

fn copy_to_clipboard(app: &mut App, value: Option<&str>, success: &str) {
    let Some(value) = value else {
        app.status = "No active IP or instance to copy".into();
        return;
    };
    let encoded = base64(value.as_bytes());
    let result = execute!(
        io::stdout(),
        crossterm::style::Print(format!("\x1b]52;c;{encoded}\x07"))
    );
    app.status = if result.is_ok() {
        success.into()
    } else {
        "Clipboard copy failed".into()
    };
    app.notification = Some((app.status.clone(), Instant::now()));
}

fn active_machine_ip(app: &App) -> Option<String> {
    let id = app.data.active.as_ref()?.id;
    app.data
        .machines
        .iter()
        .find(|machine| machine.id == id)
        .and_then(|machine| machine.ip.clone())
        .or_else(|| {
            app.data
                .seasonal
                .iter()
                .find(|machine| machine.id == Some(id))
                .and_then(|machine| machine.ip.clone())
        })
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let value = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        encoded.push(TABLE[((value >> 18) & 63) as usize] as char);
        encoded.push(TABLE[((value >> 12) & 63) as usize] as char);
        encoded.push(if chunk.len() > 1 {
            TABLE[((value >> 6) & 63) as usize] as char
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            TABLE[(value & 63) as usize] as char
        } else {
            '='
        });
    }
    encoded
}

fn machine_action(
    app: &mut App,
    runtime: &tokio::runtime::Runtime,
    client: &HtbClient,
    action: &str,
) {
    let rows = app.data.tab_machines(app.tab);
    let selected = app.selected.selected().unwrap_or(0);
    let id = rows
        .iter()
        .filter(|machine| machine_matches(app, machine))
        .nth(selected)
        .and_then(MachineRow::id);
    if let Some(id) = id {
        let action = if action == "toggle"
            && app
                .data
                .active
                .as_ref()
                .is_some_and(|active| active.id == id)
        {
            "stop"
        } else if action == "toggle" {
            "start"
        } else {
            action
        };
        if action == "start" {
            if let Some((stopped_id, stopped_at)) = app.machine_stopped_at {
                if stopped_id == id && stopped_at.elapsed() < Duration::from_secs(60) {
                    let remaining = 60 - stopped_at.elapsed().as_secs();
                    app.notification = Some((
                        format!("Tunggu {remaining} detik sebelum spawn machine lagi."),
                        Instant::now(),
                    ));
                    return;
                }
            }
        }
        let result = runtime.block_on(async {
            match action {
                "start" => client.machines().start(id).await,
                "stop" => client.machines().stop(id).await,
                _ => client.machines().reset(id).await,
            }
        });
        let succeeded = result.is_ok();
        app.status = result.map(|r| r.message).unwrap_or_else(|e| e.to_string());
        if action == "start" && succeeded {
            app.notification = Some(("Machine berhasil di-spawn.".into(), Instant::now()));
        }
        if action == "stop" && succeeded {
            app.machine_stopped_at = Some((id, Instant::now()));
        }
        app.data.active = runtime
            .block_on(client.machines().active())
            .unwrap_or_default();
        if action == "start" && succeeded {
            app.machine_ip_poll = Some((id, Instant::now()));
            app.machine_ip_last_refresh = None;
        }
        refresh_active_machine_ip(app, runtime, client);
    }
}

fn refresh_active_machine_ip(app: &mut App, runtime: &tokio::runtime::Runtime, client: &HtbClient) {
    if app.machine_ip_poll.is_none() {
        let Some(active) = app.data.active.as_ref() else {
            return;
        };
        let has_ip = app
            .data
            .machines
            .iter()
            .find(|machine| machine.id == active.id)
            .and_then(|machine| machine.ip.as_ref())
            .or_else(|| {
                app.data
                    .seasonal
                    .iter()
                    .find(|machine| machine.id == Some(active.id))
                    .and_then(|machine| machine.ip.as_ref())
            })
            .is_some();
        if has_ip {
            return;
        }
        app.machine_ip_poll = Some((active.id, Instant::now()));
    }
    let (id, started) = app
        .machine_ip_poll
        .expect("poll state was initialized above");
    if started.elapsed() >= Duration::from_secs(180) {
        app.machine_ip_poll = None;
        app.machine_ip_last_refresh = None;
        return;
    }
    if app
        .machine_ip_last_refresh
        .is_some_and(|last| last.elapsed() < Duration::from_secs(2))
    {
        return;
    }
    app.machine_ip_last_refresh = Some(Instant::now());
    if let Ok(active) = runtime.block_on(client.machines().active()) {
        if active.as_ref().is_some_and(|active| active.id == id) {
            app.data.active = active;
        }
    }
    if !app
        .data
        .active
        .as_ref()
        .is_some_and(|active| active.id == id)
    {
        return;
    }
    if let Ok(profile) = runtime.block_on(client.machines().profile(&id.to_string())) {
        if profile.ip.is_some() {
            for machine in &mut app.data.machines {
                if machine.id == id {
                    machine.ip = profile.ip.clone();
                }
            }
            for machine in &mut app.data.seasonal {
                if machine.id == Some(id) {
                    machine.ip = profile.ip.clone();
                }
            }
            app.machine_ip_poll = None;
        }
    }
}

fn change_challenge_page(
    app: &mut App,
    delta: isize,
    runtime: &tokio::runtime::Runtime,
    client: &HtbClient,
) {
    let page =
        (app.challenge_page as isize + delta).clamp(1, app.challenge_last_page as isize) as u32;
    if page == app.challenge_page {
        return;
    }
    if app.challenge_scanned {
        app.challenge_page = page;
        app.selected.select(Some(0));
        app.status = format!(
            "Filtered challenges page {page}/{}",
            app.challenge_last_page
        );
        refresh_selected_challenge(app, runtime, client);
        return;
    }
    match load_challenge_page(client, runtime, page, challenge_state(app.challenge_tab)) {
        Ok((records, last_page)) => {
            app.challenge_page = page;
            app.challenge_last_page = last_page;
            app.records = records;
            app.challenge_scanned = false;
            app.selected.select(Some(0));
            app.status = format!("Challenges page {page}/{}", app.challenge_last_page);
            refresh_selected_challenge(app, runtime, client);
        }
        Err(error) => app.status = error.to_string(),
    }
}

fn change_section(
    app: &mut App,
    section: Section,
    runtime: &tokio::runtime::Runtime,
    client: &HtbClient,
) {
    app.activity_focus = false;
    app.section = section;
    app.filter.clear();
    app.selected.select(Some(0));
    app.records.clear();
    if section == Section::Challenges {
        refresh_challenge_results(app, runtime, client);
        return;
    }
    match load_panel(section, None, client, runtime) {
        Ok(records) => {
            app.records = records;
            app.status = format!("{} panel loaded", section.title());
        }
        Err(error) => app.status = error.to_string(),
    }
    refresh_selected_challenge(app, runtime, client);
}

fn refresh_selected_challenge(
    app: &mut App,
    runtime: &tokio::runtime::Runtime,
    client: &HtbClient,
) {
    if app.section == Section::Fortresses {
        let Some(id) = selected_record(app).and_then(|record| record.id.parse::<u64>().ok()) else {
            return;
        };
        if let Ok(result) = runtime.block_on(client.fortresses().info(id)) {
            let data = result.get("data").unwrap_or(&result);
            if let Some(record) = app
                .records
                .iter_mut()
                .find(|record| record.id == id.to_string())
            {
                let company = data
                    .pointer("/company/name")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("-");
                let flags = data
                    .get("flags")
                    .and_then(serde_json::Value::as_array)
                    .map(Vec::len)
                    .unwrap_or_default();
                record.details = format!(
                    "IP: {}\nCompany: {}\nCompleted: {}%\nDescription: {}\nPoints: {}\nFlags: {}",
                    data.get("ip")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("-"),
                    company,
                    data.get("progress_percent")
                        .or_else(|| data.get("progress"))
                        .map(ToString::to_string)
                        .unwrap_or_else(|| "-".into()),
                    data.get("description")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("-"),
                    data.get("points")
                        .map(ToString::to_string)
                        .unwrap_or_else(|| "-".into()),
                    flags,
                );
            }
        }
        return;
    }
    if app.section != Section::Challenges {
        return;
    }
    let Some((name, id)) =
        selected_record(app).map(|record| (record.name.clone(), record.id.clone()))
    else {
        return;
    };
    if let Ok(detail) = runtime.block_on(client.challenges().info(&name)) {
        app.challenge_instance = challenge_instance_label(&name, &detail);
        app.challenge_instance_ready = detail
            .play_info
            .as_ref()
            .and_then(|info| info.ip.as_ref())
            .or(detail.docker_ip.as_ref())
            .is_some();
        app.challenge_last_refresh = Some(Instant::now());
        if let Some(record) = app.records.iter_mut().find(|record| record.id == id) {
            record.details = format!(
                "Solves: {} · Rating: {}\nDescription: {}",
                detail.solves,
                detail
                    .stars
                    .map(|rating| format!("{rating:.1}"))
                    .unwrap_or_else(|| "-".into()),
                detail
                    .description
                    .unwrap_or_else(|| "No description available".into())
            );
            record.container = detail
                .play_methods
                .iter()
                .any(|method| method == "container");
        }
    }
}

fn challenge_instance_label(
    name: &str,
    detail: &crate::models::challenge::ChallengeDetail,
) -> String {
    let ip = detail
        .play_info
        .as_ref()
        .and_then(|info| info.ip.as_deref())
        .or(detail.docker_ip.as_deref());
    if ip.is_none() && detail.play_info.is_none() && detail.docker_ip.is_none() {
        return "No active challenge instance".into();
    }
    let Some(ip) = ip else {
        return "Challenge instance starting · address pending".into();
    };
    let ports = detail
        .play_info
        .as_ref()
        .and_then(|info| info.ports.as_ref())
        .or(detail.docker_ports.as_ref())
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_u64)
        .collect::<Vec<_>>();
    let ports = if ports.is_empty() {
        detail
            .docker_port
            .into_iter()
            .map(u64::from)
            .collect::<Vec<_>>()
    } else {
        ports
    };
    let is_web = detail
        .category_name
        .as_deref()
        .is_some_and(|category| category.eq_ignore_ascii_case("web"));
    let targets = ports
        .into_iter()
        .map(|port| {
            if is_web {
                let scheme = if port == 443 { "https" } else { "http" };
                if (port == 80 && scheme == "http") || (port == 443 && scheme == "https") {
                    format!("{scheme}://{ip}")
                } else {
                    format!("{scheme}://{ip}:{port}")
                }
            } else {
                format!("{ip}:{port}")
            }
        })
        .collect::<Vec<_>>();
    if targets.is_empty() {
        format!("{name} · {ip}")
    } else {
        format!("{name} · {}", targets.join(", "))
    }
}

mod render;

fn selected_record(app: &App) -> Option<&PanelRecord> {
    if app.section == Section::Challenges {
        return visible_challenges(app)
            .into_iter()
            .nth(app.selected.selected().unwrap_or(0));
    }
    app.records
        .iter()
        .filter(|record| {
            let query = app.filter.to_lowercase();
            record.name.to_lowercase().contains(&query)
                || record.category.to_lowercase().contains(&query)
        })
        .nth(app.selected.selected().unwrap_or(0))
}

fn begin_challenge_download(app: &mut App) {
    let Some(record) = selected_record(app) else {
        app.status = "Select a challenge first".into();
        return;
    };
    app.input = Some(crate::sanitize_filename(
        &format!("{}.zip", record.name),
        "challenge.zip",
    ));
    app.input_kind = InputKind::ChallengeDownloadPath;
}

fn begin_vpn_download(app: &mut App, protocol: VpnProtocol) {
    let Some(server_id) = selected_record(app).and_then(|record| record.id.parse::<u32>().ok())
    else {
        app.status = "Select an assigned VPN server first".into();
        return;
    };
    app.vpn_protocol = protocol;
    app.vpn_protocol_open = false;
    app.input = Some(format!("lab-vpn-{server_id}-{}.ovpn", protocol.as_str()));
    app.input_kind = InputKind::VpnDownloadPath;
}

fn save_download(path: &str, bytes: &[u8]) -> Result<String> {
    let path = std::path::Path::new(path);
    if path.as_os_str().is_empty() {
        anyhow::bail!("download path cannot be empty");
    }
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)?;
    Ok(format!(
        "Downloaded {} ({} bytes)",
        path.display(),
        bytes.len()
    ))
}

fn download_challenge_to(
    app: &App,
    runtime: &tokio::runtime::Runtime,
    client: &HtbClient,
    path: &str,
) -> String {
    let Some(name) = selected_record(app).map(|record| record.name.clone()) else {
        return "Select a challenge first".into();
    };
    (|| -> Result<String> {
        let detail = runtime.block_on(client.challenges().info(&name))?;
        let url = runtime.block_on(client.challenges().download_link(detail.id))?;
        let bytes = runtime.block_on(client.challenges().download_file(&url))?;
        save_download(path, &bytes)
    })()
    .unwrap_or_else(|error| error.to_string())
}

fn download_vpn_to(
    app: &App,
    runtime: &tokio::runtime::Runtime,
    client: &HtbClient,
    path: &str,
) -> String {
    let Some(server_id) = selected_record(app).and_then(|record| record.id.parse::<u32>().ok())
    else {
        return "Select an assigned VPN server first".into();
    };
    (|| -> Result<String> {
        let bytes = runtime.block_on(
            client
                .vpn()
                .download_ovpn(server_id, app.vpn_protocol.as_str()),
        )?;
        save_download(path, &bytes)
    })()
    .unwrap_or_else(|error| error.to_string())
}

fn fortress_action(app: &mut App, runtime: &tokio::runtime::Runtime, client: &HtbClient) {
    let Some(id) = selected_record(app).and_then(|record| record.id.parse::<u64>().ok()) else {
        app.status = "Select a fortress first".into();
        return;
    };
    let result = runtime.block_on(client.fortresses().reset(id));
    app.status = result
        .map(|value| {
            value
                .pointer("/data/message")
                .or_else(|| value.get("message"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or("Fortress reset requested")
                .to_owned()
        })
        .unwrap_or_else(|error| error.to_string());
    app.notification = Some((app.status.clone(), Instant::now()));
    refresh_selected_challenge(app, runtime, client);
}

fn submit_fortress_flag(
    app: &mut App,
    runtime: &tokio::runtime::Runtime,
    client: &HtbClient,
    flag: &str,
) {
    let Some(id) = selected_record(app).and_then(|record| record.id.parse::<u64>().ok()) else {
        app.status = "Select a fortress first".into();
        return;
    };
    let result = runtime.block_on(client.fortresses().submit_flag(id, flag));
    app.status = result
        .map(|value| {
            value
                .pointer("/data/message")
                .or_else(|| value.get("message"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or("Fortress flag submitted")
                .to_owned()
        })
        .unwrap_or_else(|error| error.to_string());
    app.notification = Some((app.status.clone(), Instant::now()));
    refresh_selected_challenge(app, runtime, client);
}

fn challenge_action(
    app: &mut App,
    runtime: &tokio::runtime::Runtime,
    client: &HtbClient,
    action: &str,
) {
    let Some(id) = selected_record(app).and_then(|record| record.id.parse::<u64>().ok()) else {
        app.status = "Select a challenge first".into();
        return;
    };
    let result = runtime.block_on(async {
        if action == "restart" {
            client.challenges().stop(id).await?;
            client.challenges().start(id).await
        } else if action == "start" {
            client.challenges().start(id).await
        } else {
            client.challenges().stop(id).await
        }
    });
    let succeeded = result.is_ok();
    app.status = result
        .map(|response| response.message)
        .unwrap_or_else(|error| error.to_string());
    if succeeded {
        if action == "stop" {
            if app
                .challenge_spawned
                .is_some_and(|(spawned_id, _)| spawned_id == id)
            {
                app.challenge_spawned = None;
            }
        } else {
            app.challenge_spawned = Some((id, Instant::now()));
            app.challenge_instance_ready = false;
        }
    }
    app.notification = Some((app.status.clone(), Instant::now()));
    refresh_selected_challenge(app, runtime, client);
}
