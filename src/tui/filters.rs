use super::*;

pub(super) fn open_filter_modal(app: &mut App) {
    app.activity_focus = false;
    app.filter_draft = if app.section == Section::Challenges {
        app.challenge_filters.clone()
    } else {
        app.machine_filters.clone()
    };
    app.filter_group = 0;
    app.filter_option = 0;
    app.filter_open = true;
}

pub(super) fn filter_groups(app: &App) -> Vec<(String, Vec<String>)> {
    let status = (
        "Status".into(),
        vec!["Incomplete".into(), "Complete".into(), "Both".into()],
    );
    let difficulties = if app.section == Section::Challenges {
        vec!["Very Easy", "Easy", "Medium", "Hard", "Insane"]
    } else {
        vec!["Easy", "Medium", "Hard", "Insane"]
    };
    let mut groups = vec![
        status,
        (
            "Difficulty".into(),
            difficulties.into_iter().map(str::to_owned).collect(),
        ),
    ];
    if app.section == Section::Challenges {
        groups.push((
            "Category".into(),
            [
                "AI/ML",
                "Blockchain",
                "Coding",
                "Crypto",
                "Forensic",
                "Gamepwn",
                "Hardware",
                "ICS",
                "Misc",
                "Mobile",
                "OSINT",
                "Pwn",
                "Quantum",
                "Reversing",
                "Satellite",
                "Secure Coding",
                "Web",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        ));
    } else {
        groups.push((
            "OS".into(),
            ["Linux", "Windows", "FreeBSD", "OpenBSD", "Other"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
        ));
    }
    groups
}

pub(super) fn filter_group_selected(app: &App, group: usize, option: &str) -> bool {
    let filters = &app.filter_draft;
    match group {
        0 => filters.status == option,
        1 => filters.difficulty.iter().any(|item| item == option),
        _ if app.section == Section::Challenges => {
            filters.categories.iter().any(|item| item == option)
        }
        _ => filters.os.iter().any(|item| item == option),
    }
}

pub(super) fn toggle_filter_option(app: &mut App, group: usize, option: usize) {
    let groups = filter_groups(app);
    let Some(value) = groups
        .get(group)
        .and_then(|(_, options)| options.get(option))
        .cloned()
    else {
        return;
    };
    app.filter_group = group;
    app.filter_option = option;
    if group == 0 {
        app.filter_draft.status = value;
        return;
    }
    let selected = match group {
        1 => &mut app.filter_draft.difficulty,
        _ if app.section == Section::Challenges => &mut app.filter_draft.categories,
        _ => &mut app.filter_draft.os,
    };
    if let Some(index) = selected.iter().position(|item| item == &value) {
        selected.remove(index);
    } else {
        selected.push(value);
    }
}

pub(super) fn apply_filter_modal(
    app: &mut App,
    runtime: &tokio::runtime::Runtime,
    client: &HtbClient,
) {
    if app.section == Section::Challenges {
        app.challenge_filters = app.filter_draft.clone();
    } else {
        app.machine_filters = app.filter_draft.clone();
    }
    app.filter_open = false;
    refresh_challenge_results(app, runtime, client);
}

pub(super) fn reset_filter(app: &mut App, runtime: &tokio::runtime::Runtime, client: &HtbClient) {
    if app.section == Section::Challenges {
        app.challenge_filters = FilterState::default();
    } else {
        app.machine_filters = FilterState::default();
    }
    app.filter_draft = FilterState::default();
    app.filter_open = false;
    refresh_challenge_results(app, runtime, client);
}

pub(super) fn refresh_challenge_results(
    app: &mut App,
    runtime: &tokio::runtime::Runtime,
    client: &HtbClient,
) {
    app.selected.select(Some(0));
    if app.section != Section::Challenges {
        return;
    }
    let needs_full_scan = app.challenge_filters.status != "Both"
        || !app.challenge_filters.difficulty.is_empty()
        || !app.challenge_filters.categories.is_empty();
    if !needs_full_scan {
        match super::load_challenge_page(
            client,
            runtime,
            1,
            super::challenge_state(app.challenge_tab),
        ) {
            Ok((records, last_page)) => {
                app.records = records;
                app.challenge_page = 1;
                app.challenge_last_page = last_page;
                app.challenge_scanned = false;
                app.status = format!("Challenges page 1/{}", app.challenge_last_page);
            }
            Err(error) => app.status = error.to_string(),
        }
        refresh_selected_challenge(app, runtime, client);
        return;
    }

    let result: Result<(Vec<PanelRecord>, u32)> = runtime.block_on(async {
        let state = super::challenge_state(app.challenge_tab);
        let first = client
            .challenges()
            .list_with_state(1, CHALLENGE_PAGE_SIZE, None, state)
            .await?;
        let last_page = first.meta.last_page.max(1);
        let mut matched = first
            .data
            .into_iter()
            .map(super::challenge_record)
            .filter(|record| challenge_matches(app, record))
            .collect::<Vec<_>>();
        for page in 2..=last_page {
            matched.extend(
                client
                    .challenges()
                    .list_with_state(page, CHALLENGE_PAGE_SIZE, None, state)
                    .await?
                    .data
                    .into_iter()
                    .map(super::challenge_record)
                    .filter(|record| challenge_matches(app, record)),
            );
        }
        Ok((matched, last_page))
    });
    match result {
        Ok((records, source_pages)) => {
            let count = records.len();
            app.records = records;
            app.challenge_page = 1;
            app.challenge_last_page = count.div_ceil(CHALLENGE_PAGE_SIZE as usize).max(1) as u32;
            app.challenge_scanned = true;
            app.status = format!("Found {count} matching challenges across {source_pages} pages");
        }
        Err(error) => app.status = error.to_string(),
    }
    refresh_selected_challenge(app, runtime, client);
}

pub(super) fn active_filter_count(filters: &FilterState) -> usize {
    usize::from(filters.status != "Both")
        + filters.difficulty.len()
        + filters.os.len()
        + filters.categories.len()
}

pub(super) fn machine_matches(app: &App, machine: &MachineRow<'_>) -> bool {
    let filters = &app.machine_filters;
    let os_name = machine.os();
    let known_os = ["Linux", "Windows", "FreeBSD", "OpenBSD"];
    let os_matches = filters.os.is_empty()
        || filters.os.iter().any(|os| {
            if os == "Other" {
                !known_os
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(os_name))
            } else {
                os.eq_ignore_ascii_case(os_name)
            }
        });
    let difficulty_matches = filters.difficulty.is_empty()
        || filters
            .difficulty
            .iter()
            .any(|difficulty| difficulty.eq_ignore_ascii_case(machine.difficulty()));
    let status_matches = match filters.status.as_str() {
        "Complete" => machine.is_complete() == Some(true),
        "Incomplete" => machine.is_complete() == Some(false),
        _ => true,
    };
    machine
        .name()
        .to_lowercase()
        .contains(&app.filter.to_lowercase())
        && os_matches
        && difficulty_matches
        && status_matches
}

pub(super) fn challenge_matches(app: &App, record: &PanelRecord) -> bool {
    let filters = &app.challenge_filters;
    let retired = record.state.to_lowercase().contains("retired");
    let tab_matches = match app.challenge_tab {
        ChallengeTab::All => true,
        ChallengeTab::Active => !retired,
        ChallengeTab::Retired => retired,
    };
    let text = app.filter.to_lowercase();
    let text_matches = record.name.to_lowercase().contains(&text)
        || record.category.to_lowercase().contains(&text);
    let status_matches = match filters.status.as_str() {
        "Complete" => record.status == "Complete",
        "Incomplete" => record.status == "Incomplete",
        _ => true,
    };
    let difficulty_matches = filters.difficulty.is_empty()
        || filters
            .difficulty
            .iter()
            .any(|item| item.eq_ignore_ascii_case(&record.difficulty));
    let category_matches = filters.categories.is_empty()
        || filters.categories.iter().any(|item| {
            item.eq_ignore_ascii_case(&record.category)
                || match item.as_str() {
                    "AI/ML" => record.category.eq_ignore_ascii_case("AI"),
                    "Forensic" => record.category.eq_ignore_ascii_case("Forensics"),
                    "Satellite" => record.category.eq_ignore_ascii_case("Satelite"),
                    _ => false,
                }
        });
    tab_matches && text_matches && status_matches && difficulty_matches && category_matches
}
