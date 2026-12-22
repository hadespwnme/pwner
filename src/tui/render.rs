use super::*;

pub(super) fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Percentage(35),
            Constraint::Percentage(48),
            Constraint::Length(4),
        ])
        .split(area);
    let mut header = vec![
        Span::styled(
            " HTBtui ",
            Style::default().fg(Color::Black).bg(HTB_GREEN).bold(),
        ),
        Span::raw("  "),
    ];
    let mut header_x = 10;
    for (index, section) in Section::ALL.iter().enumerate() {
        let style = if *section == app.section {
            Style::default().fg(HTB_GREEN).bold()
        } else {
            Style::default().fg(Color::Gray)
        };
        let label = format!("F{} {}{} ", index + 1, section.icon(), section.title());
        let width = label.chars().count() as u16;
        header.push(Span::styled(label, style));
        app.hitboxes.push(Hitbox {
            area: Rect::new(header_x, area.y, width, 1),
            action: UiAction::Section(*section),
        });
        header_x = header_x.saturating_add(width);
    }
    frame.render_widget(Paragraph::new(Line::from(header)), root[0]);
    draw_player(frame, root[1], app);
    let lower = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(65), Constraint::Percentage(35)])
        .split(root[2]);
    if app.section == Section::Machines {
        draw_machines(frame, lower[0], app);
        draw_details(frame, lower[1], app);
    } else {
        draw_catalog(frame, lower[0], app);
        draw_record_details(frame, lower[1], app);
    }
    let status = if let Some(input) = &app.input {
        let label = match app.input_kind {
            InputKind::Filter => "⌕ Filter:",
            InputKind::UserFlag => "User flag>",
            InputKind::RootFlag => "Root flag>",
            InputKind::ChallengeFlag => "Challenge flag>",
            InputKind::FortressFlag => "Fortress flag>",
            InputKind::ChallengeDownloadPath | InputKind::VpnDownloadPath => "Save path>",
        };
        format!("{label} {input}")
    } else {
        format!("NORMAL · F1-F7/Tab panels · 1/2/3 machines · / filter · s spawn/stop · r reset · f flag · d download · y copy IP/instance · a activity · q quit · {}", app.status)
    };
    let footer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Length(1)])
        .split(root[3]);
    let bottom_panels = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(34),
            Constraint::Percentage(33),
            Constraint::Percentage(33),
        ])
        .split(footer[0]);
    frame.render_widget(
        Paragraph::new(app.data.vpn.as_str())
            .block(panel("◉ VPN Connection"))
            .wrap(Wrap { trim: true }),
        bottom_panels[0],
    );
    frame.render_widget(
        Paragraph::new(active_machine_label(app))
            .block(panel("🖥 Active Machine"))
            .wrap(Wrap { trim: true }),
        bottom_panels[1],
    );
    if active_machine_ip(app).is_some() {
        copy_button(frame, app, bottom_panels[1], UiAction::CopyMachineIp);
    }
    frame.render_widget(
        Paragraph::new(app.challenge_instance.as_str())
            .block(panel("🐳 Challenge Instance"))
            .wrap(Wrap { trim: true }),
        bottom_panels[2],
    );
    if app.challenge_instance_ready {
        copy_button(
            frame,
            app,
            bottom_panels[2],
            UiAction::CopyChallengeInstance,
        );
    }
    frame.render_widget(
        Paragraph::new(status)
            .style(Style::default().fg(Color::LightGreen))
            .block(Block::default().borders(Borders::TOP)),
        footer[1],
    );
    if let Some(input) = &app.input {
        let width = area.width.saturating_sub(4).min(80);
        let popup = Rect::new(
            area.x + (area.width - width) / 2,
            area.y + area.height.saturating_sub(5) / 2,
            width,
            5.min(area.height),
        );
        let title = match app.input_kind {
            InputKind::Filter => "INSERT · FILTER · Enter apply · Esc normal",
            InputKind::UserFlag => "INSERT · USER FLAG · Enter submit · Esc normal",
            InputKind::RootFlag => "INSERT · ROOT FLAG · Enter submit · Esc normal",
            InputKind::ChallengeFlag => "INSERT · CHALLENGE FLAG · Enter submit · Esc normal",
            InputKind::FortressFlag => "INSERT · FORTRESS FLAG · Enter submit · Esc normal",
            InputKind::ChallengeDownloadPath => {
                "INSERT · CHALLENGE PATH · Enter download · Esc cancel"
            }
            InputKind::VpnDownloadPath => "INSERT · VPN PATH · Enter download · Esc cancel",
        };
        frame.render_widget(Clear, popup);
        let inner_width = popup.width.saturating_sub(2) as usize;
        let visible = input
            .chars()
            .count()
            .saturating_sub(inner_width.saturating_sub(1));
        let shown = input.chars().skip(visible).collect::<String>();
        frame.render_widget(Paragraph::new(shown.as_str()).block(panel(title)), popup);
        frame.set_cursor_position((
            popup
                .x
                .saturating_add(1)
                .saturating_add(shown.chars().count() as u16),
            popup.y.saturating_add(2),
        ));
    }
    if let Some((message, shown_at)) = &app.notification {
        if shown_at.elapsed() < Duration::from_secs(4) {
            let width = area.width.min(message.chars().count() as u16 + 4);
            let toast = Rect::new(
                area.right().saturating_sub(width + 1),
                area.y + 1,
                width,
                3.min(area.height),
            );
            frame.render_widget(Clear, toast);
            frame.render_widget(
                Paragraph::new(message.as_str())
                    .style(Style::default().fg(Color::Black).bg(HTB_GREEN).bold())
                    .block(Block::default().borders(Borders::ALL)),
                toast,
            );
        }
    }
    if app.filter_open {
        draw_filter_modal(frame, area, app);
    }
    if app.vpn_protocol_open {
        draw_vpn_protocol_modal(frame, area, app);
    }
}

fn copy_button(frame: &mut Frame, app: &mut App, panel: Rect, action: UiAction) {
    let area = Rect::new(panel.right().saturating_sub(5), panel.y, 4, 1);
    frame.render_widget(
        Paragraph::new(" ⧉ ").style(Style::default().fg(Color::Black).bg(Color::Cyan).bold()),
        area,
    );
    app.hitboxes.push(Hitbox { area, action });
}

fn draw_vpn_protocol_modal(frame: &mut Frame, area: Rect, app: &mut App) {
    let width = area.width.min(54);
    let height = area.height.min(7);
    let popup = Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, popup);
    frame.render_widget(
        panel("Download VPN · UDP (u) / TCP (t) · Enter pilih · Esc batal"),
        popup,
    );
    let options = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(40),
            Constraint::Percentage(40),
            Constraint::Percentage(20),
        ])
        .split(Rect::new(
            popup.x + 1,
            popup.y + popup.height.saturating_sub(3),
            popup.width.saturating_sub(2),
            3,
        ));
    button(
        frame,
        app,
        options[0],
        "UDP · .ovpn",
        if matches!(app.vpn_protocol, VpnProtocol::Udp) {
            HTB_GREEN
        } else {
            Color::Cyan
        },
        UiAction::ChooseVpnProtocol(VpnProtocol::Udp),
    );
    button(
        frame,
        app,
        options[1],
        "TCP · .ovpn",
        if matches!(app.vpn_protocol, VpnProtocol::Tcp) {
            HTB_GREEN
        } else {
            Color::Cyan
        },
        UiAction::ChooseVpnProtocol(VpnProtocol::Tcp),
    );
    button(
        frame,
        app,
        options[2],
        "Cancel",
        Color::Red,
        UiAction::CloseVpnProtocol,
    );
}

fn draw_filter_modal(frame: &mut Frame, area: Rect, app: &mut App) {
    let width = (area.width * 92 / 100).max(30).min(area.width);
    let height = (area.height * 78 / 100).max(12).min(area.height);
    let popup = Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, popup);
    frame.render_widget(
        panel("☷ Machine Filters · Space toggle · Enter accept · Esc cancel"),
        popup,
    );
    let inner = Rect::new(
        popup.x + 1,
        popup.y + 1,
        popup.width.saturating_sub(2),
        popup.height.saturating_sub(2),
    );
    let content = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(3)])
        .split(inner);
    let groups = filter_groups(app);
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(34),
            Constraint::Percentage(33),
            Constraint::Percentage(33),
        ])
        .split(content[0]);
    for (group_index, ((title, options), column)) in groups.iter().zip(columns.iter()).enumerate() {
        let visible = column.height.saturating_sub(2) as usize;
        let start = if group_index == app.filter_group {
            app.filter_option.saturating_sub(visible.saturating_sub(1))
        } else {
            0
        };
        let title_area = Rect::new(column.x, column.y, column.width, 1);
        frame.render_widget(
            Paragraph::new(title.as_str()).style(
                Style::default()
                    .fg(if group_index == app.filter_group {
                        HTB_GREEN
                    } else {
                        Color::White
                    })
                    .bold(),
            ),
            title_area,
        );
        for (visible_index, option_index) in (start..options.len()).take(visible).enumerate() {
            let option = &options[option_index];
            let selected = filter_group_selected(app, group_index, option);
            let focused = group_index == app.filter_group && option_index == app.filter_option;
            let mark = if group_index == 0 {
                if selected {
                    "●"
                } else {
                    "○"
                }
            } else if selected {
                "☒"
            } else {
                "☐"
            };
            let row = Rect::new(
                column.x,
                column.y + 2 + visible_index as u16,
                column.width,
                1,
            );
            frame.render_widget(
                Paragraph::new(format!("{mark} {option}")).style(
                    Style::default()
                        .fg(if focused { Color::Black } else { Color::White })
                        .bg(if focused { HTB_GREEN } else { PANEL_BG }),
                ),
                row,
            );
            app.hitboxes.push(Hitbox {
                area: row,
                action: UiAction::FilterToggle(group_index, option_index),
            });
        }
    }
    let buttons = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(34),
            Constraint::Percentage(33),
            Constraint::Percentage(33),
        ])
        .split(content[1]);
    button(
        frame,
        app,
        buttons[0],
        "↺ Reset filters",
        Color::Yellow,
        UiAction::FilterReset,
    );
    button(
        frame,
        app,
        buttons[1],
        "Cancel",
        Color::Red,
        UiAction::FilterCancel,
    );
    button(
        frame,
        app,
        buttons[2],
        "Apply",
        HTB_GREEN,
        UiAction::FilterAccept,
    );
}

fn active_machine_label(app: &App) -> String {
    app.data
        .active
        .as_ref()
        .map(|active| {
            let ip = app
                .data
                .machines
                .iter()
                .find(|machine| machine.id == active.id)
                .and_then(|machine| machine.ip.as_deref());
            format!(
                "🖥 {} ({}){}",
                active.name,
                active.id,
                ip.map(|ip| format!(" · {ip}")).unwrap_or_default()
            )
        })
        .unwrap_or_else(|| "No active machine".into())
}

fn draw_player(frame: &mut Frame, area: Rect, app: &mut App) {
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(area);
    let profile = app.data.profile.as_ref();
    let stats = vec![
        Line::from(format!(
            "☺ Player: {}",
            profile.map(|p| p.name.as_str()).unwrap_or("HTB user")
        )),
        Line::from(format!(
            "Rank: {} · Global #{}",
            profile.and_then(|p| p.rank.as_deref()).unwrap_or("unknown"),
            profile
                .and_then(|p| p.ranking)
                .map(|rank| rank.to_string())
                .unwrap_or_else(|| "-".into())
        )),
        Line::from(format!(
            "Membership: {} · Country: {}",
            if profile.is_some_and(|p| p.is_vip) {
                "VIP"
            } else {
                "Non-VIP"
            },
            profile
                .and_then(|p| p.country_name.as_deref().or(p.country_code.as_deref()))
                .unwrap_or("unknown")
        )),
        Line::from(format!(
            "Points: {}",
            profile.map(|p| p.points).unwrap_or_default()
        )),
        Line::from(format!(
            "User owns: {}    System owns: {}",
            profile.map(|p| p.user_owns).unwrap_or_default(),
            profile.map(|p| p.system_owns).unwrap_or_default()
        )),
        Line::from(format!(
            "Bloods: user {} / system {}",
            profile.map(|p| p.user_bloods).unwrap_or_default(),
            profile.map(|p| p.system_bloods).unwrap_or_default()
        )),
        Line::from(format!(
            "Season: {} · rank {} · points {}",
            app.data.season_name,
            app.data
                .season_rank
                .as_ref()
                .and_then(|r| r.rank)
                .map(|r| r.to_string())
                .unwrap_or_else(|| "-".into()),
            app.data
                .season_rank
                .as_ref()
                .map(|r| r.total_season_points)
                .unwrap_or_default()
        )),
    ];
    frame.render_widget(
        Paragraph::new(stats)
            .block(panel("♙ Player Statistics"))
            .wrap(Wrap { trim: true }),
        panes[0],
    );
    let rows = app.data.activity.iter().map(|a| {
        Row::new(vec![
            a.activity_type.clone(),
            a.name.clone(),
            a.points.to_string(),
            if a.blood { "🩸" } else { "—" }.to_owned(),
            a.own_date
                .as_deref()
                .unwrap_or("-")
                .chars()
                .take(10)
                .collect(),
        ])
    });
    let table = Table::new(
        rows,
        [
            Constraint::Length(12),
            Constraint::Min(16),
            Constraint::Length(8),
            Constraint::Length(7),
            Constraint::Length(12),
        ],
    )
    .header(
        Row::new(["Type", "Activity", "Points", "Blood", "Date"])
            .style(Style::default().fg(Color::LightGreen).bold()),
    )
    .block(panel("◷ Player Activity"));
    let table = table.row_highlight_style(if app.activity_focus {
        Style::default().fg(HTB_GREEN).bg(PANEL_BG).bold()
    } else {
        Style::default()
    });
    frame.render_stateful_widget(table, panes[1], &mut app.activity_state);
    app.hitboxes.push(Hitbox {
        area: panes[1],
        action: UiAction::FocusActivity,
    });
}

fn draw_machines(frame: &mut Frame, area: Rect, app: &mut App) {
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1)])
        .split(area);
    frame.render_widget(panel("🖥 Machines"), sections[0]);
    let button_row = Rect::new(
        sections[0].x + 1,
        sections[0].y + 1,
        sections[0].width.saturating_sub(2),
        1,
    );
    let widths = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(27),
            Constraint::Percentage(27),
            Constraint::Percentage(27),
            Constraint::Percentage(19),
        ])
        .split(button_row);
    for (tab, label, rect) in [
        (MachineTab::All, "● All", widths[0]),
        (MachineTab::Active, "◷ Active", widths[1]),
        (MachineTab::Retired, "◌ Retired", widths[2]),
    ] {
        let style = if app.tab == tab {
            Style::default().fg(Color::Black).bg(HTB_GREEN).bold()
        } else {
            Style::default().fg(Color::White).bg(PANEL_BG)
        };
        frame.render_widget(Paragraph::new(label).style(style), rect);
        app.hitboxes.push(Hitbox {
            area: rect,
            action: UiAction::MachineTab(tab),
        });
    }
    let filter_count = active_filter_count(&app.machine_filters);
    let filter_label = if filter_count == 0 {
        "⌕ Filter".to_owned()
    } else {
        format!("⌕ Filter ✓ {filter_count}")
    };
    frame.render_widget(
        Paragraph::new(filter_label)
            .style(Style::default().fg(Color::Black).bg(Color::Cyan).bold()),
        widths[3],
    );
    app.hitboxes.push(Hitbox {
        area: widths[3],
        action: UiAction::Filter,
    });
    let rows: Vec<_> = app
        .data
        .tab_machines(app.tab)
        .into_iter()
        .filter(|machine| machine_matches(app, machine))
        .collect();
    if app.selected.selected().is_some_and(|i| i >= rows.len()) {
        app.selected.select(rows.len().checked_sub(1));
    }
    let table_rows = rows.iter().map(|m| {
        Row::new(vec![
            Cell::from(m.id().map(|i| i.to_string()).unwrap_or_default()),
            Cell::from(format!("{}", m.name())),
            Cell::from(m.os()),
            Cell::from(m.difficulty()),
            Cell::from(m.rating()),
            Cell::from(m.user_owns().to_string()),
            Cell::from(m.root_owns().to_string()),
            Cell::from(Line::from(vec![
                Span::styled(
                    if m.user_solved() { "✓" } else { "✗" },
                    Style::default().fg(if m.user_solved() {
                        HTB_GREEN
                    } else {
                        Color::Red
                    }),
                ),
                Span::styled(" | ", Style::default().fg(Color::Gray)),
                Span::styled(
                    if m.root_solved() { "✓" } else { "✗" },
                    Style::default().fg(if m.root_solved() {
                        HTB_GREEN
                    } else {
                        Color::Red
                    }),
                ),
            ])),
        ])
    });
    let table = Table::new(
        table_rows,
        [
            Constraint::Length(7),
            Constraint::Percentage(34),
            Constraint::Length(6),
            Constraint::Length(14),
            Constraint::Length(8),
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Length(9),
        ],
    )
    .header(
        Row::new([
            "ID",
            "Name",
            "OS",
            "Difficulty",
            "Rating",
            "User Solves",
            "Root Solves",
            "Owned",
        ])
        .style(Style::default().fg(Color::LightGreen).bold()),
    )
    .row_highlight_style(
        Style::default()
            .bg(Color::DarkGray)
            .add_modifier(Modifier::BOLD),
    )
    .block(Block::default().borders(Borders::LEFT | Borders::RIGHT | Borders::BOTTOM));
    frame.render_stateful_widget(table, sections[1], &mut app.selected);
    add_row_hitboxes(app, sections[1], rows.len(), true);
}

fn draw_catalog(frame: &mut Frame, area: Rect, app: &mut App) {
    let rows: Vec<PanelRecord> = if app.section == Section::Challenges {
        visible_challenges(app).into_iter().cloned().collect()
    } else {
        app.records
            .iter()
            .filter(|record| {
                let q = app.filter.to_lowercase();
                record.name.to_lowercase().contains(&q)
                    || record.category.to_lowercase().contains(&q)
            })
            .cloned()
            .collect()
    };
    if app
        .selected
        .selected()
        .is_some_and(|index| index >= rows.len())
    {
        app.selected.select(rows.len().checked_sub(1));
    }
    let records = rows.iter().map(|record| {
        Row::new(vec![
            record.id.clone(),
            record.name.clone(),
            record.category.clone(),
            record.difficulty.clone(),
            record.status.clone(),
        ])
    });
    let title = format!("{} {}", app.section.icon(), app.section.title());
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(if app.section == Section::Challenges {
                4
            } else {
                3
            }),
            Constraint::Min(1),
        ])
        .split(area);
    frame.render_widget(panel(&title), sections[0]);
    if app.section == Section::Challenges {
        let tab_row = Rect::new(
            sections[0].x + 1,
            sections[0].y + 1,
            sections[0].width.saturating_sub(2),
            1,
        );
        let widths = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(27),
                Constraint::Percentage(27),
                Constraint::Percentage(27),
                Constraint::Percentage(19),
            ])
            .split(tab_row);
        for (tab, label, rect) in [
            (ChallengeTab::All, "● All", widths[0]),
            (ChallengeTab::Active, "◷ Active", widths[1]),
            (ChallengeTab::Retired, "◌ Retired", widths[2]),
        ] {
            let style = if app.challenge_tab == tab {
                Style::default().fg(Color::Black).bg(HTB_GREEN).bold()
            } else {
                Style::default().fg(Color::White).bg(PANEL_BG)
            };
            frame.render_widget(Paragraph::new(label).style(style), rect);
            app.hitboxes.push(Hitbox {
                area: rect,
                action: UiAction::ChallengeTab(tab),
            });
        }
        let filter_rect = widths[3];
        let count = active_filter_count(&app.challenge_filters);
        let label = if count == 0 {
            "⌕ Filter".to_owned()
        } else {
            format!("⌕ Filter ✓ {count}")
        };
        frame.render_widget(
            Paragraph::new(label).style(Style::default().fg(Color::Black).bg(Color::Cyan).bold()),
            filter_rect,
        );
        app.hitboxes.push(Hitbox {
            area: filter_rect,
            action: UiAction::Filter,
        });
        let page_row = Rect::new(
            sections[0].x + 1,
            sections[0].y + 2,
            sections[0].width.saturating_sub(2),
            1,
        );
        let page_parts = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(20),
                Constraint::Percentage(60),
                Constraint::Percentage(20),
            ])
            .split(page_row);
        for (rect, text, delta, color) in [
            (page_parts[0], "‹ Prev", -1, Color::Cyan),
            (page_parts[2], "Next ›", 1, Color::Cyan),
        ] {
            frame.render_widget(
                Paragraph::new(text).style(Style::default().fg(color).bold()),
                rect,
            );
            app.hitboxes.push(Hitbox {
                area: rect,
                action: UiAction::ChallengePage(delta),
            });
        }
        frame.render_widget(
            Paragraph::new(format!(
                "Page {} / {} · {} per page",
                app.challenge_page, app.challenge_last_page, CHALLENGE_PAGE_SIZE
            ))
            .style(Style::default().fg(Color::Gray)),
            page_parts[1],
        );
    }
    let table = Table::new(
        records,
        [
            Constraint::Length(8),
            Constraint::Percentage(32),
            Constraint::Percentage(22),
            Constraint::Length(12),
            Constraint::Min(10),
        ],
    )
    .header(
        Row::new(["ID", "Name", "Category", "Difficulty", "Status"])
            .style(Style::default().fg(HTB_GREEN).bold()),
    )
    .row_highlight_style(
        Style::default()
            .fg(HTB_GREEN)
            .bg(PANEL_BG)
            .add_modifier(Modifier::BOLD),
    )
    .block(
        Block::default()
            .borders(Borders::LEFT | Borders::RIGHT | Borders::BOTTOM)
            .style(Style::default().bg(PANEL_BG)),
    );
    frame.render_stateful_widget(table, sections[1], &mut app.selected);
    add_row_hitboxes(app, sections[1], rows.len(), false);
}

fn add_row_hitboxes(app: &mut App, area: Rect, row_count: usize, machines: bool) {
    let offset = app.selected.offset();
    let visible = area.height.saturating_sub(1) as usize;
    for row in 0..visible.min(row_count.saturating_sub(offset)) {
        let action = if machines {
            UiAction::SelectMachine(offset + row)
        } else {
            UiAction::SelectRecord(offset + row)
        };
        app.hitboxes.push(Hitbox {
            area: Rect::new(area.x, area.y + 1 + row as u16, area.width, 1),
            action,
        });
    }
}

fn draw_record_details(frame: &mut Frame, area: Rect, app: &mut App) {
    let rows: Vec<PanelRecord> = if app.section == Section::Challenges {
        visible_challenges(app).into_iter().cloned().collect()
    } else {
        app.records
            .iter()
            .filter(|record| {
                let q = app.filter.to_lowercase();
                record.name.to_lowercase().contains(&q)
                    || record.category.to_lowercase().contains(&q)
            })
            .cloned()
            .collect()
    };
    let mut lines = vec![
        Line::from(Span::styled(
            format!("{} Details", app.section.title()),
            Style::default().fg(HTB_GREEN).bold(),
        )),
        Line::from(""),
    ];
    if let Some(record) = rows.get(app.selected.selected().unwrap_or(0)) {
        lines.extend([
            Line::from(format!("Name: {}", record.name)),
            Line::from(format!("ID: {}", record.id)),
            Line::from(format!("Category: {}", record.category)),
            Line::from(format!("Difficulty: {}", record.difficulty)),
            Line::from(format!("Status: {}", record.status)),
            Line::from(""),
        ]);
        lines.extend(
            record
                .details
                .lines()
                .map(|line| Line::from(line.to_owned())),
        );
    } else {
        lines.push(Line::from(match app.section {
            Section::Search => "Type / then enter a search term",
            _ => "No entries in this panel",
        }));
    }
    let challenge_selected = app.section == Section::Challenges
        && rows.get(app.selected.selected().unwrap_or(0)).is_some();
    let has_container = challenge_selected && rows[app.selected.selected().unwrap_or(0)].container;
    if challenge_selected {
        let sections = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(3),
                Constraint::Length(if has_container { 6 } else { 3 }),
            ])
            .split(area);
        frame.render_widget(
            Paragraph::new(lines)
                .block(panel(app.section.title()))
                .wrap(Wrap { trim: true }),
            sections[0],
        );
        let buttons = if has_container {
            Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(3), Constraint::Length(3)])
                .split(sections[1])
        } else {
            Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(3)])
                .split(sections[1])
        };
        let file_flag = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(buttons[0]);
        button(
            frame,
            app,
            file_flag[0],
            "⬇ Download",
            Color::Cyan,
            UiAction::DownloadChallenge,
        );
        button(
            frame,
            app,
            file_flag[1],
            "⚑ Submit flag",
            Color::Magenta,
            UiAction::SubmitChallengeFlag,
        );
        if has_container {
            let docker = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Percentage(34),
                    Constraint::Percentage(33),
                    Constraint::Percentage(33),
                ])
                .split(buttons[1]);
            button(
                frame,
                app,
                docker[0],
                "🐳 Spawn",
                HTB_GREEN,
                UiAction::ChallengeStart,
            );
            button(
                frame,
                app,
                docker[1],
                "🐳 Stop",
                Color::Red,
                UiAction::ChallengeStop,
            );
            button(
                frame,
                app,
                docker[2],
                "🐳 Restart",
                Color::Yellow,
                UiAction::ChallengeRestart,
            );
        }
    } else if app.section == Section::Vpn
        && rows.get(app.selected.selected().unwrap_or(0)).is_some()
    {
        let sections = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(3), Constraint::Length(3)])
            .split(area);
        frame.render_widget(
            Paragraph::new(lines)
                .block(panel(app.section.title()))
                .wrap(Wrap { trim: true }),
            sections[0],
        );
        button(
            frame,
            app,
            sections[1],
            "⬇ Download VPN profile",
            Color::Cyan,
            UiAction::DownloadVpn,
        );
    } else if app.section == Section::Fortresses
        && rows.get(app.selected.selected().unwrap_or(0)).is_some()
    {
        let sections = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(3), Constraint::Length(3)])
            .split(area);
        frame.render_widget(
            Paragraph::new(lines)
                .block(panel(app.section.title()))
                .wrap(Wrap { trim: true }),
            sections[0],
        );
        let controls = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(sections[1]);
        button(
            frame,
            app,
            controls[0],
            "⚑ Submit flag",
            Color::Magenta,
            UiAction::SubmitFortressFlag,
        );
        button(
            frame,
            app,
            controls[1],
            "↻ Reset",
            Color::Yellow,
            UiAction::ResetFortress,
        );
    } else {
        frame.render_widget(
            Paragraph::new(lines)
                .block(panel(app.section.title()))
                .wrap(Wrap { trim: true }),
            area,
        );
    }
}

fn draw_details(frame: &mut Frame, area: Rect, app: &mut App) {
    let rows: Vec<_> = app
        .data
        .tab_machines(app.tab)
        .into_iter()
        .filter(|machine| machine_matches(app, machine))
        .collect();
    let selected = rows.get(app.selected.selected().unwrap_or(0));
    frame.render_widget(panel("🖥 Machine Control"), area);
    let inner = Rect::new(
        area.x + 1,
        area.y + 1,
        area.width.saturating_sub(2),
        area.height.saturating_sub(2),
    );
    if let Some(m) = selected {
        let is_active = m.id().is_some_and(|id| {
            app.data
                .active
                .as_ref()
                .is_some_and(|active| active.id == id)
        });
        let mut constraints = vec![Constraint::Min(5), Constraint::Length(3)];
        if is_active {
            constraints.push(Constraint::Length(3));
        }
        let parts = Layout::default()
            .direction(Direction::Vertical)
            .constraints(constraints)
            .split(inner);
        let mut lines = vec![
            Line::from(format!(
                "{} · #{}",
                m.name(),
                m.id()
                    .map(|id| id.to_string())
                    .unwrap_or_else(|| "-".into())
            )),
            Line::from(format!("OS: {} · Difficulty: {}", m.os(), m.difficulty())),
            Line::from(format!("Rating: {} · Points: {}", m.rating(), m.points())),
            Line::from(format!(
                "User owned: {} · Root owned: {}",
                m.user_owns(),
                m.root_owns()
            )),
            Line::from(format!("Released: {}", m.release_date().unwrap_or("-"))),
        ];
        if is_active {
            lines.push(Line::from(format!(
                "IP: {}",
                m.ip().unwrap_or("Waiting for IP")
            )));
        }
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), parts[0]);
        if is_active {
            let action_row = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(parts[1]);
            button(
                frame,
                app,
                action_row[0],
                "⏹ Stop",
                Color::Red,
                UiAction::SpawnStop,
            );
            button(
                frame,
                app,
                action_row[1],
                "↻ Reset",
                Color::Yellow,
                UiAction::ResetMachine,
            );
            let flag_row = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(parts[2]);
            button(
                frame,
                app,
                flag_row[0],
                "⚑ User Flag",
                Color::Cyan,
                UiAction::SubmitUserFlag,
            );
            button(
                frame,
                app,
                flag_row[1],
                "⚑ Root Flag",
                Color::Magenta,
                UiAction::SubmitRootFlag,
            );
        } else {
            button(
                frame,
                app,
                parts[1],
                "▶ Spawn Machine",
                HTB_GREEN,
                UiAction::SpawnStop,
            );
        }
    } else {
        frame.render_widget(
            Paragraph::new("Select a machine to see controls").wrap(Wrap { trim: true }),
            inner,
        );
    }
}

fn button(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    label: &str,
    color: Color,
    action: UiAction,
) {
    frame.render_widget(
        Paragraph::new(label)
            .alignment(ratatui::layout::Alignment::Center)
            .style(Style::default().fg(Color::Black).bg(color).bold())
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(color))
                    .style(Style::default().fg(Color::Black).bg(color)),
            ),
        area,
    );
    app.hitboxes.push(Hitbox { area, action });
}

fn panel(title: &str) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .title(title)
        .style(Style::default().bg(PANEL_BG).fg(Color::White))
        .border_style(Style::default().fg(Color::Rgb(61, 82, 118)))
        .title_style(Style::default().fg(HTB_GREEN).bold())
}
