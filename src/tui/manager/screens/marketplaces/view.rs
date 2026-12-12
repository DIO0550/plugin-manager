//! Marketplaces タブの view（描画）

use super::model::{
    AddFormModel, BrowsePlugin, DetailAction, InstallSummary, MarketplacesScreenModel,
    OperationStatus, PluginInstallOutcome,
};
use crate::component::Scope;
use crate::marketplace::PluginSource;
use crate::tui::manager::core::layout::{
    framed_layout, modal_layout, outer_rect, split_horizontal,
};
use crate::tui::manager::core::style::{
    bordered_block, highlight_line, menu_list, selectable_list, CHECKBOX_SELECTED,
    CHECKBOX_UNSELECTED, LIST_ITEM_INDENT, MARK_MARKED, RADIO_SELECTED, RADIO_UNSELECTED,
};
use crate::tui::manager::core::{
    render_filter_bar, truncate_for_list, truncate_for_paragraph, DataStore, MarketplaceItem, Tab,
};
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Clear, Gauge, ListItem, ListState, Paragraph, Tabs, Wrap};
use std::collections::HashSet;

/// 描画用共通コンテキスト（DataStore + フィルタ情報）
struct ViewCtx<'a> {
    data: &'a DataStore,
    filter_text: &'a str,
    filter_focused: bool,
}

/// フィルタ情報のみのコンテキスト
struct FilterCtx<'a> {
    text: &'a str,
    focused: bool,
}

/// ブラウズ画面のデータ
struct BrowseData<'a> {
    plugins: &'a [BrowsePlugin],
    selected_plugins: &'a HashSet<String>,
    highlighted_idx: usize,
}

/// 画面を描画
///
/// # Arguments
///
/// * `f` - Ratatui frame to draw into.
/// * `model` - Marketplaces tab model to render.
/// * `data` - Shared data store for marketplaces.
/// * `filter_text` - Current filter input text.
/// * `filter_focused` - Whether the filter bar currently has focus.
pub fn view(
    f: &mut Frame,
    model: &MarketplacesScreenModel,
    data: &DataStore,
    filter_text: &str,
    filter_focused: bool,
) {
    let ctx = ViewCtx {
        data,
        filter_text,
        filter_focused,
    };
    let filter = FilterCtx {
        text: filter_text,
        focused: filter_focused,
    };
    match model {
        MarketplacesScreenModel::MarketList {
            selection,
            operation_status,
            error_message,
            ..
        } => {
            view_market_list(
                f,
                *selection.list_state(),
                &ctx,
                operation_status,
                error_message,
            );
        }
        MarketplacesScreenModel::MarketDetail {
            marketplace_name,
            state,
            error_message,
            ..
        } => {
            view_market_detail(f, marketplace_name, *state, &ctx, error_message);
        }
        MarketplacesScreenModel::PluginList {
            marketplace_name,
            state,
            plugins,
            ..
        } => {
            view_plugin_list(f, marketplace_name, *state, plugins, &filter);
        }
        MarketplacesScreenModel::AddForm(form) => {
            view_add_form(f, form, filter_text, filter_focused);
        }
        MarketplacesScreenModel::PluginBrowse {
            marketplace_name,
            plugins,
            selected_plugins,
            highlighted_idx,
            state,
        } => {
            let browse = BrowseData {
                plugins,
                selected_plugins,
                highlighted_idx: *highlighted_idx,
            };
            view_plugin_browse(f, marketplace_name, &browse, *state, &filter);
        }
        MarketplacesScreenModel::TargetSelect {
            targets,
            highlighted_idx,
            state,
            ..
        } => {
            view_target_select(f, targets, *highlighted_idx, *state);
        }
        MarketplacesScreenModel::ScopeSelect {
            highlighted_idx,
            state,
            ..
        } => {
            view_scope_select(f, *highlighted_idx, *state);
        }
        MarketplacesScreenModel::Installing {
            plugin_names,
            current_idx,
            total,
            ..
        } => {
            view_installing(f, plugin_names, *current_idx, *total);
        }
        MarketplacesScreenModel::InstallOutcome { summary, .. } => {
            view_install_result(f, summary);
        }
    }
}

/// タブバーを描画
///
/// # Arguments
///
/// * `f` - Ratatui frame to draw into.
/// * `area` - Target rectangle for the tab bar.
fn render_tab_bar(f: &mut Frame, area: Rect) {
    let tab_titles: Vec<&str> = Tab::all().iter().map(|t| t.title()).collect();
    let tabs = Tabs::new(tab_titles)
        .select(Tab::Marketplaces.index())
        .style(Style::default().fg(Color::DarkGray))
        .highlight_style(
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )
        .divider(" | ");
    f.render_widget(tabs, area);
}

/// マーケットプレイス一覧画面を描画
///
/// # Arguments
///
/// * `f` - Ratatui frame to draw into.
/// * `state` - List state used for highlight/selection.
/// * `ctx` - Shared view context (data store + filter state).
/// * `operation_status` - In-flight operation status shown below the list.
/// * `error_message` - Latest error message shown below the list.
fn view_market_list(
    f: &mut Frame,
    mut state: ListState,
    ctx: &ViewCtx<'_>,
    operation_status: &Option<OperationStatus>,
    error_message: &Option<String>,
) {
    let has_status = operation_status.is_some();
    let has_error = error_message.is_some();
    let extra_lines = if has_status { 1 } else { 0 } + if has_error { 1 } else { 0 };

    let outer = outer_rect(f.area());
    f.render_widget(Clear, f.area());

    let [tabs_area, filter_area, content_area, help_area] = framed_layout(outer);

    // タブバー
    render_tab_bar(f, tabs_area);

    // フィルタバー
    render_filter_bar(f, filter_area, ctx.filter_text, ctx.filter_focused);

    // コンテンツ領域を分割（リスト + ステータス/エラー）
    let content_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),              // リスト
            Constraint::Length(extra_lines), // ステータス/エラー
        ])
        .split(content_area);

    // マーケットプレイスリスト
    let title = format!(" Marketplaces ({}) ", ctx.data.marketplaces.len());
    let selected_idx = state.selected();
    let total_items = ctx.data.marketplaces.len() + 1; // +1 = "+ Add new marketplace"
    let mut items: Vec<ListItem> = ctx
        .data
        .marketplaces
        .iter()
        .enumerate()
        .map(|(i, m)| build_marketplaces_list_item(m, outer.width, Some(i) == selected_idx))
        .collect();

    // "+ Add new marketplace" 項目を末尾に追加
    let add_idx = total_items - 1;
    items.push(build_add_marketplace_item(Some(add_idx) == selected_idx));

    let list = selectable_list(items, &title);

    f.render_stateful_widget(list, content_chunks[0], &mut state);

    // ステータス/エラー表示
    if has_status || has_error {
        let mut lines = Vec::new();
        if let Some(status) = operation_status {
            let status_text = match status {
                OperationStatus::Updating(name) => format!(" Updating marketplace '{}'...", name),
                OperationStatus::UpdatingAll => " Updating all marketplaces...".to_string(),
                OperationStatus::Removing(name) => format!(" Removing marketplace '{}'...", name),
                OperationStatus::Adding(name) => format!(" Adding marketplace '{}'...", name),
            };
            lines.push(Line::from(Span::styled(
                status_text,
                Style::default().fg(Color::Yellow),
            )));
        }
        if let Some(error) = error_message {
            lines.push(Line::from(Span::styled(
                format!(" {}", error),
                Style::default().fg(Color::Red),
            )));
        }
        let status_para = Paragraph::new(lines);
        f.render_widget(status_para, content_chunks[1]);
    }

    // ヘルプ
    let help = Paragraph::new(
        " u: update | U: update all | Tab: switch | ↑↓: move | Enter: select | q: quit",
    )
    .style(Style::default().fg(Color::DarkGray));
    f.render_widget(help, help_area);
}

/// マーケットプレイス詳細画面を描画
///
/// # Arguments
///
/// * `f` - Ratatui frame to draw into.
/// * `marketplace_name` - Marketplace whose detail should be shown.
/// * `state` - List state used for action menu highlight.
/// * `ctx` - Shared view context (data store + filter state).
/// * `error_message` - Latest error message shown below the menu.
fn view_market_detail(
    f: &mut Frame,
    marketplace_name: &str,
    mut state: ListState,
    ctx: &ViewCtx<'_>,
    error_message: &Option<String>,
) {
    let outer = outer_rect(f.area());
    f.render_widget(Clear, f.area());

    let has_error = error_message.is_some();
    let error_height = if has_error { 1 } else { 0 };

    let [tabs_area, filter_area, content_area, help_area] = framed_layout(outer);

    // タブバー
    render_tab_bar(f, tabs_area);

    // フィルタバー（read-only）
    render_filter_bar(f, filter_area, ctx.filter_text, ctx.filter_focused);

    // アクションメニュー（先に組み立て、描画行数を算出して area を確保する）
    let actions = DetailAction::all();
    let (items, action_menu_rows) = build_market_action_menu(actions, state.selected());

    // コンテンツ領域を画面固有に再分割（block / error）
    let content_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),               // ダイアログ枠（info + action_menu）
            Constraint::Length(error_height), // エラー
        ])
        .split(content_area);
    let block_area = content_chunks[0];
    let error_area = content_chunks[1];

    // マーケットプレイス情報
    let marketplace = ctx.data.find_marketplace(marketplace_name);
    let title = format!(" {} ", marketplace_name);

    let info_lines = if let Some(m) = marketplace {
        let mut lines = vec![Line::from(vec![
            Span::raw("  Source: "),
            Span::styled(&m.source, Style::default().fg(Color::White)),
        ])];
        if let Some(path) = &m.source_path {
            lines.push(Line::from(vec![
                Span::raw("  Path: "),
                Span::styled(path, Style::default().fg(Color::White)),
            ]));
        }
        lines.push(Line::from(vec![
            Span::raw("  Plugins: "),
            Span::styled(
                m.plugin_count
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "N/A".to_string()),
                Style::default().fg(Color::White),
            ),
        ]));
        lines.push(Line::from(vec![
            Span::raw("  Last updated: "),
            Span::styled(
                m.last_updated.as_deref().unwrap_or("never"),
                Style::default().fg(Color::White),
            ),
        ]));
        lines
    } else {
        vec![Line::from(Span::styled(
            "  Marketplace not found",
            Style::default().fg(Color::Red),
        ))]
    };

    // bordered_block の内側下端にアクションメニューを配置する
    let block = bordered_block(&title);
    let inner_area = block.inner(block_area);
    f.render_widget(block, block_area);

    let inner_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),                   // info
            Constraint::Length(action_menu_rows), // action menu
        ])
        .split(inner_area);

    let info_para = Paragraph::new(info_lines);
    f.render_widget(info_para, inner_chunks[0]);

    let list = menu_list(items);
    f.render_stateful_widget(list, inner_chunks[1], &mut state);

    // エラー表示
    if let Some(error) = error_message {
        let error_para =
            Paragraph::new(format!(" {}", error)).style(Style::default().fg(Color::Red));
        f.render_widget(error_para, error_area);
    }

    // ヘルプ
    let help = Paragraph::new(" ↑↓: move | Enter: select | Esc: back")
        .style(Style::default().fg(Color::DarkGray));
    f.render_widget(help, help_area);
}

/// プラグイン一覧画面を描画
///
/// # Arguments
///
/// * `f` - Ratatui frame to draw into.
/// * `marketplace_name` - Marketplace owning the plugins.
/// * `state` - List state used for plugin selection.
/// * `plugins` - Cached plugin name/description pairs.
/// * `filter` - Filter input context for the read-only filter bar.
fn view_plugin_list(
    f: &mut Frame,
    marketplace_name: &str,
    mut state: ListState,
    plugins: &[(String, Option<String>)],
    filter: &FilterCtx<'_>,
) {
    let outer = outer_rect(f.area());
    f.render_widget(Clear, f.area());

    let [tabs_area, filter_area, content_area, help_area] = framed_layout(outer);

    // タブバー
    render_tab_bar(f, tabs_area);

    // フィルタバー（read-only）
    render_filter_bar(f, filter_area, filter.text, filter.focused);

    // プラグインリスト
    let title = format!(" {} > Plugins ({}) ", marketplace_name, plugins.len());

    if plugins.is_empty() {
        // 空リスト表示
        let msg = "  No cached data. Run update to fetch plugins.";
        let content = Paragraph::new(msg)
            .block(bordered_block(&title))
            .style(Style::default().fg(Color::DarkGray));
        f.render_widget(content, content_area);
    } else {
        let selected_idx = state.selected();
        let items: Vec<ListItem> = plugins
            .iter()
            .enumerate()
            .map(|(i, (name, desc))| {
                build_plugin_list_item(name, desc.as_deref(), outer.width, Some(i) == selected_idx)
            })
            .collect();

        let list = selectable_list(items, &title);

        f.render_stateful_widget(list, content_area, &mut state);
    }

    // ヘルプ
    let help = Paragraph::new(" ↑↓: move | Esc: back").style(Style::default().fg(Color::DarkGray));
    f.render_widget(help, help_area);
}

/// 追加フォーム画面を描画
///
/// # Arguments
///
/// * `f` - Ratatui frame to draw into.
/// * `form` - Current add-form sub-state.
/// * `filter_text` - Current filter input text.
/// * `filter_focused` - Whether the filter bar currently has focus.
fn view_add_form(f: &mut Frame, form: &AddFormModel, filter_text: &str, filter_focused: bool) {
    let outer = outer_rect(f.area());
    f.render_widget(Clear, f.area());

    let [tabs_area, filter_area, content_area, help_area] = framed_layout(outer);

    // タブバー
    render_tab_bar(f, tabs_area);

    // フィルタバー（read-only）
    render_filter_bar(f, filter_area, filter_text, filter_focused);

    // フォームコンテンツ
    match form {
        AddFormModel::Source {
            source_input,
            error_message,
        } => {
            let mut lines = vec![
                Line::raw(""),
                Line::from(vec![Span::raw("  Step 1/3: Enter source")]),
                Line::raw(""),
                Line::from(vec![
                    Span::raw("  Source (owner/repo): "),
                    Span::styled(
                        format!("{}|", source_input),
                        Style::default().fg(Color::White),
                    ),
                ]),
            ];
            if let Some(error) = error_message {
                lines.push(Line::raw(""));
                lines.push(Line::from(Span::styled(
                    format!("  {}", error),
                    Style::default().fg(Color::Red),
                )));
            }
            let content = Paragraph::new(lines).block(bordered_block(" Add Marketplace "));
            f.render_widget(content, content_area);
        }
        AddFormModel::Name {
            source,
            name_input,
            default_name,
            error_message,
        } => {
            let mut lines = vec![
                Line::raw(""),
                Line::from(vec![Span::raw("  Step 2/3: Enter name")]),
                Line::raw(""),
                Line::from(vec![
                    Span::raw("  Source: "),
                    Span::styled(source, Style::default().fg(Color::White)),
                ]),
                Line::from(vec![
                    Span::raw("  Name: "),
                    Span::styled(
                        format!("{}|", name_input),
                        Style::default().fg(Color::White),
                    ),
                ]),
                Line::from(vec![Span::styled(
                    format!("  (Enter for default: {})", default_name),
                    Style::default().fg(Color::DarkGray),
                )]),
            ];
            if let Some(error) = error_message {
                lines.push(Line::raw(""));
                lines.push(Line::from(Span::styled(
                    format!("  {}", error),
                    Style::default().fg(Color::Red),
                )));
            }
            let content = Paragraph::new(lines).block(bordered_block(" Add Marketplace "));
            f.render_widget(content, content_area);
        }
        AddFormModel::Confirm {
            source,
            name,
            error_message,
        } => {
            let mut lines = vec![
                Line::raw(""),
                Line::from(vec![Span::raw("  Step 3/3: Confirm")]),
                Line::raw(""),
                Line::from(vec![
                    Span::raw("  Source: "),
                    Span::styled(source, Style::default().fg(Color::White)),
                ]),
                Line::from(vec![
                    Span::raw("  Name: "),
                    Span::styled(name, Style::default().fg(Color::White)),
                ]),
                Line::raw(""),
                Line::from(vec![Span::styled(
                    "  Press Enter to add, Esc to cancel",
                    Style::default().fg(Color::DarkGray),
                )]),
            ];
            if let Some(error) = error_message {
                lines.push(Line::raw(""));
                lines.push(Line::from(Span::styled(
                    format!("  {}", error),
                    Style::default().fg(Color::Red),
                )));
            }
            let content = Paragraph::new(lines).block(bordered_block(" Add Marketplace "));
            f.render_widget(content, content_area);
        }
    }

    // ヘルプ
    let help = Paragraph::new(" Type to input | Enter: next | Esc: cancel")
        .style(Style::default().fg(Color::DarkGray));
    f.render_widget(help, help_area);
}

/// プラグインブラウズ画面を描画
///
/// # Arguments
///
/// * `f` - Ratatui frame to draw into.
/// * `marketplace_name` - Marketplace being browsed.
/// * `browse` - Browse data (plugin list, current selection, highlight).
/// * `state` - List state used for plugin highlight.
/// * `filter` - Filter input context for the filter bar.
fn view_plugin_browse(
    f: &mut Frame,
    marketplace_name: &str,
    browse: &BrowseData<'_>,
    mut state: ListState,
    filter: &FilterCtx<'_>,
) {
    let outer = outer_rect(f.area());
    f.render_widget(Clear, f.area());

    let [tabs_area, filter_area, content_area, help_area] = framed_layout(outer);

    // タブバー
    render_tab_bar(f, tabs_area);

    // フィルタバー
    render_filter_bar(f, filter_area, filter.text, filter.focused);

    // コンテンツ領域
    let title = format!(" {} > Browse ({}) ", marketplace_name, browse.plugins.len());

    if browse.plugins.is_empty() {
        let msg = Paragraph::new("  No plugins available.")
            .block(bordered_block(&title))
            .style(Style::default().fg(Color::DarkGray));
        f.render_widget(msg, content_area);
    } else if !should_split_layout(content_area.width) {
        // 狭い端末: リストのみ描画
        let items = build_browse_list_items(
            browse.plugins,
            browse.selected_plugins,
            content_area.width,
            state.selected(),
        );
        let list = selectable_list(items, &title);
        f.render_stateful_widget(list, content_area, &mut state);
    } else {
        // 水平分割レイアウト（40% リスト / 60% 詳細）
        let [list_area, detail_area] = split_horizontal(content_area, (40, 60));

        // 左パネル: プラグインリスト
        let items = build_browse_list_items(
            browse.plugins,
            browse.selected_plugins,
            list_area.width,
            state.selected(),
        );
        let list = selectable_list(items, &title);
        f.render_stateful_widget(list, list_area, &mut state);

        // 右パネル: プラグイン詳細（state.selected() から導出して一貫性を保つ）
        let detail_idx = state.selected().unwrap_or(browse.highlighted_idx);
        render_plugin_detail(f, browse.plugins, detail_idx, detail_area);
    }

    // ヘルプ
    let help = Paragraph::new(" Space: select | Enter/i: install | Esc: back | q: quit")
        .style(Style::default().fg(Color::DarkGray));
    f.render_widget(help, help_area);
}

/// ターゲット選択画面を描画
///
/// # Arguments
///
/// * `f` - Ratatui frame to draw into.
/// * `targets` - Target list as `(name, display_name, selected)` tuples.
/// * `_highlighted_idx` - Currently highlighted index (unused; kept for symmetry).
/// * `state` - List state used for target highlight.
fn view_target_select(
    f: &mut Frame,
    targets: &[(String, String, bool)],
    _highlighted_idx: usize,
    mut state: ListState,
) {
    let outer = outer_rect(f.area());
    let modal_area = modal_layout(outer, 100, 100);
    f.render_widget(Clear, f.area());

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),    // コンテンツ
            Constraint::Length(1), // ヘルプ
        ])
        .split(modal_area);

    let items = build_target_list_items(targets, state.selected());

    let list = selectable_list(items, " Select targets ");

    f.render_stateful_widget(list, chunks[0], &mut state);

    let help = Paragraph::new(" ↑↓: move  space: toggle  enter: ok  esc: back")
        .style(Style::default().fg(Color::DarkGray));
    f.render_widget(help, chunks[1]);
}

/// スコープ選択画面を描画
///
/// # Arguments
///
/// * `f` - Ratatui frame to draw into.
/// * `highlighted_idx` - Currently highlighted scope index.
/// * `state` - List state used for scope highlight.
fn view_scope_select(f: &mut Frame, highlighted_idx: usize, mut state: ListState) {
    let outer = outer_rect(f.area());
    let modal_area = modal_layout(outer, 100, 100);
    f.render_widget(Clear, f.area());

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),    // コンテンツ
            Constraint::Length(1), // ヘルプ
        ])
        .split(modal_area);

    let items = build_scope_list_items(highlighted_idx, state.selected());

    let list = selectable_list(items, " Select scope ");

    f.render_stateful_widget(list, chunks[0], &mut state);

    let help = Paragraph::new(" ↑↓: move  enter: select  esc: back")
        .style(Style::default().fg(Color::DarkGray));
    f.render_widget(help, chunks[1]);
}

/// インストール実行中画面を描画
///
/// # Arguments
///
/// * `f` - Ratatui frame to draw into.
/// * `plugin_names` - Plugin names being installed in order.
/// * `current_idx` - Index of the plugin currently being processed.
/// * `total` - Total number of plugins in this install batch.
fn view_installing(f: &mut Frame, plugin_names: &[String], current_idx: usize, total: usize) {
    let outer = outer_rect(f.area());
    let modal_area = modal_layout(outer, 100, 100);
    f.render_widget(Clear, f.area());

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1)])
        .split(modal_area);

    let current_name = plugin_names
        .get(current_idx)
        .map(|s| s.as_str())
        .unwrap_or("...");

    let display_idx = (current_idx + 1).min(total);
    let ratio = if total > 0 {
        (display_idx as f64 / total as f64).min(1.0)
    } else {
        0.0
    };

    let lines = vec![
        Line::raw(""),
        Line::from(format!("  Installing {}...", current_name)),
        Line::raw(""),
    ];

    // Gauge doesn't support mixed content, so render text + gauge separately
    let inner_chunks = installing_inner_layout(chunks[0]);

    let text = Paragraph::new(lines).block(
        Block::default()
            .title(Span::styled(
                " Installing ",
                Style::default().add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::TOP | Borders::LEFT | Borders::RIGHT),
    );
    f.render_widget(text, inner_chunks[0]);

    let gauge = Gauge::default()
        .block(Block::default().borders(Borders::BOTTOM | Borders::LEFT | Borders::RIGHT))
        .gauge_style(Style::default().fg(Color::Green))
        .ratio(ratio)
        .label(format!("{}/{}", display_idx, total));
    f.render_widget(gauge, inner_chunks[1]);
}

/// `view_installing` の内側レイアウトを `[title_text, gauge, padding]` に分割する。
///
/// `Length(4) + Length(3) + Min(0)` 構成。`modal_area.height < 7` の縮退ケースでは
/// `ratatui::Layout` の既定動作で先頭から優先割り当てされ、後続は 0 に縮む。
fn installing_inner_layout(modal_area: Rect) -> [Rect; 3] {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4), // タイトル + Installing テキスト
            Constraint::Length(3), // Gauge（固定 3 行）
            Constraint::Min(0),    // 残り余白（描画なし）
        ])
        .split(modal_area);
    [chunks[0], chunks[1], chunks[2]]
}

/// インストール結果 1 件を描画用の `(行テキスト, 色)` 群に整形する。
///
/// 部分成功は警告行のあとに失敗コンポーネントを箇条書きし、1 行連結で
/// 切り詰めない。
fn format_install_result_lines(result: &PluginInstallOutcome) -> Vec<(String, Color)> {
    let mut lines = Vec::new();
    if result.is_full_success() {
        lines.push((format!("  ✓ {}", result.plugin_name), Color::Green));
    }
    if result.is_partial() {
        let total = result.placed + result.failed;
        lines.push((
            format!(
                "  ⚠ {}: {}/{} components placed, {} failed",
                result.plugin_name, result.placed, total, result.failed
            ),
            Color::Yellow,
        ));
    }
    if lines.is_empty() {
        if result.failure_lines.len() <= 1 {
            let error_msg = result.error.as_deref().unwrap_or("Unknown error");
            return vec![(
                format!("  ✗ {}: {}", result.plugin_name, error_msg),
                Color::Red,
            )];
        }
        lines.push((format!("  ✗ {}", result.plugin_name), Color::Red));
    }
    for detail in &result.failure_lines {
        lines.push((format!("      - {}", detail), Color::Red));
    }
    if let Some(warning) = &result.hook_warning {
        lines.push((format!("      ⚠ {warning}"), Color::Yellow));
    }
    lines
}

/// インストール結果画面を描画
///
/// # Arguments
///
/// * `f` - Ratatui frame to draw into.
/// * `summary` - Aggregated install summary to display.
fn view_install_result(f: &mut Frame, summary: &InstallSummary) {
    let outer = outer_rect(f.area());
    let modal_area = modal_layout(outer, 100, 100);
    f.render_widget(Clear, f.area());

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),    // コンテンツ
            Constraint::Length(1), // ヘルプ
        ])
        .split(modal_area);

    let installed = summary.succeeded + summary.partial;
    let header = if summary.partial > 0 {
        format!(
            "  Installed {}/{} plugins ({} partial)",
            installed, summary.total, summary.partial
        )
    } else {
        format!(
            "  Installed {}/{} plugins",
            summary.succeeded, summary.total
        )
    };

    let mut lines = vec![Line::raw(""), Line::from(header), Line::raw("")];

    for result in &summary.results {
        for (raw, color) in format_install_result_lines(result) {
            lines.push(Line::from(Span::styled(
                truncate_for_paragraph(modal_area.width, raw),
                Style::default().fg(color),
            )));
        }
    }

    lines.push(Line::raw(""));

    let content = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(bordered_block(" Install Result "));
    f.render_widget(content, chunks[0]);

    let help =
        Paragraph::new(" enter/esc: back to browse").style(Style::default().fg(Color::DarkGray));
    f.render_widget(help, chunks[1]);
}

/// 右パネルにプラグイン詳細を描画
///
/// # Arguments
///
/// * `f` - Ratatui frame to draw into.
/// * `plugins` - Browse plugin list the detail panel reads from.
/// * `highlighted_idx` - Index of the plugin whose detail is shown.
/// * `area` - Target rectangle for the detail panel.
fn render_plugin_detail(
    f: &mut Frame,
    plugins: &[BrowsePlugin],
    highlighted_idx: usize,
    area: Rect,
) {
    let detail_block = bordered_block(" Detail ");

    if let Some(plugin) = plugins.get(highlighted_idx) {
        let source_text = match &plugin.source {
            PluginSource::Local(path) => format!("local ({})", path),
            PluginSource::External { source, repo } => format!("{} ({})", source, repo),
        };

        let installed_text = if plugin.installed { "Yes" } else { "No" };

        let lines = vec![
            Line::raw(""),
            Line::from(vec![
                Span::raw("  Name: "),
                Span::styled(&*plugin.name, Style::default().fg(Color::White)),
            ]),
            Line::raw(""),
            Line::from(vec![
                Span::raw("  Description: "),
                Span::styled(
                    plugin.description.as_deref().unwrap_or("N/A"),
                    Style::default().fg(Color::White),
                ),
            ]),
            Line::raw(""),
            Line::from(vec![
                Span::raw("  Version: "),
                Span::styled(
                    plugin.version.as_deref().unwrap_or("N/A"),
                    Style::default().fg(Color::White),
                ),
            ]),
            Line::raw(""),
            Line::from(vec![
                Span::raw("  Source: "),
                Span::styled(source_text, Style::default().fg(Color::White)),
            ]),
            Line::raw(""),
            Line::from(vec![
                Span::raw("  Installed: "),
                Span::styled(installed_text, Style::default().fg(Color::White)),
            ]),
        ];

        let detail = Paragraph::new(lines).block(detail_block);
        f.render_widget(detail, area);
    } else {
        f.render_widget(detail_block, area);
    }
}

/// 水平分割レイアウトを使用すべきかを判定
///
/// 端末幅が60未満の場合はリストのみ表示にフォールバックする。
///
/// # Arguments
///
/// * `width` - Current terminal width in cells.
fn should_split_layout(width: u16) -> bool {
    width >= 60
}

/// ターゲット選択のチェックボックスマークとスタイルを決定
///
/// # Arguments
///
/// * `selected` - Whether the target is currently selected.
fn target_checkbox(selected: bool) -> (&'static str, Style) {
    if selected {
        (CHECKBOX_SELECTED, Style::default().fg(Color::Yellow))
    } else {
        (CHECKBOX_UNSELECTED, Style::default())
    }
}

/// TargetSelect 用のリストアイテムを構築
///
/// # Arguments
///
/// * `targets` - Target list as `(name, display_name, selected)` tuples.
fn build_target_list_items(
    targets: &[(String, String, bool)],
    highlighted: Option<usize>,
) -> Vec<ListItem<'static>> {
    targets
        .iter()
        .enumerate()
        .map(|(i, (_name, display_name, selected))| {
            let (mark, style) = target_checkbox(*selected);
            let line_text = format!("{}{} {}", LIST_ITEM_INDENT, mark, display_name);
            let line = highlight_line(vec![Span::styled(line_text, style)], Some(i) == highlighted);
            ListItem::new(vec![line])
        })
        .collect()
}

/// スコープ選択のラジオボタンマークとスタイルを決定
///
/// # Arguments
///
/// * `is_current` - Whether this scope is the currently highlighted one.
fn scope_radio(is_current: bool) -> (&'static str, Style) {
    if is_current {
        (RADIO_SELECTED, Style::default().fg(Color::Yellow))
    } else {
        (RADIO_UNSELECTED, Style::default())
    }
}

/// ScopeSelect 用のリストアイテムを構築
///
/// # Arguments
///
/// * `highlighted_idx` - Currently highlighted scope index.
fn build_scope_list_items(
    highlighted_idx: usize,
    highlighted: Option<usize>,
) -> Vec<ListItem<'static>> {
    let scopes = [(Scope::Personal, "(~/.plm/)"), (Scope::Project, "(./)")];
    let clamped = highlighted_idx.min(scopes.len() - 1);
    scopes
        .iter()
        .enumerate()
        .map(|(idx, (scope, path))| {
            let is_current = idx == clamped;
            let (mark, style) = scope_radio(is_current);
            let line_text = format!(
                "{}{} {} {}",
                LIST_ITEM_INDENT,
                mark,
                scope.display_name(),
                path
            );
            let line = highlight_line(
                vec![Span::styled(line_text, style)],
                Some(idx) == highlighted,
            );
            ListItem::new(vec![line])
        })
        .collect()
}

/// `view_market_detail` の action メニュー項目を 1 行 ListItem (内容のみ) として構築する。
///
/// `is_selected = true` のとき内容行に `highlight_style()` を適用する。
/// 返される `ListItem` は所有データのみで構成されるため `'static`。
fn build_market_action_item(action: &DetailAction, is_selected: bool) -> ListItem<'static> {
    let line_text = format!("{}{}", LIST_ITEM_INDENT, action.label());
    let spans = vec![Span::styled(line_text, action.style())];
    ListItem::new(vec![highlight_line(spans, is_selected)])
}

/// `view_market_detail` の action メニュー全体を組み立て、`(items, action_menu_rows)` を返す。
///
/// `action_menu_rows` は描画行数（`items.iter().map(ListItem::height).sum()`）。
/// `selected` は現在ハイライト中の論理 index。
fn build_market_action_menu(
    actions: &[DetailAction],
    selected: Option<usize>,
) -> (Vec<ListItem<'static>>, u16) {
    let items: Vec<ListItem<'static>> = actions
        .iter()
        .enumerate()
        .map(|(i, a)| build_market_action_item(a, Some(i) == selected))
        .collect();
    let rows: u16 = items.iter().map(|i| i.height() as u16).sum();
    (items, rows)
}

/// Browse 行の状態ブロックとスタイルを決定（installed / selected / idle の 3 状態）。
///
/// 判定優先度: `installed` > `selected` > `idle`。
///
/// # Arguments
///
/// * `installed` - Whether the plugin is already installed.
/// * `selected` - Whether the plugin is currently selected for install.
fn browse_state_block(installed: bool, selected: bool) -> (&'static str, Style) {
    if installed {
        (MARK_MARKED, Style::default().fg(Color::DarkGray))
    } else if selected {
        (CHECKBOX_SELECTED, Style::default().fg(Color::Yellow))
    } else {
        (CHECKBOX_UNSELECTED, Style::default())
    }
}

/// PluginBrowse 用のリストアイテムを構築
///
/// # Arguments
///
/// * `plugins` - Browse plugin list to render.
/// * `selected_plugins` - Plugin names currently selected for install.
fn build_browse_list_items(
    plugins: &[BrowsePlugin],
    selected_plugins: &HashSet<String>,
    content_width: u16,
    highlighted: Option<usize>,
) -> Vec<ListItem<'static>> {
    plugins
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let selected = selected_plugins.contains(&p.name);
            let (mark, style) = browse_state_block(p.installed, selected);
            let raw = match p.description.as_deref() {
                Some(desc) if !desc.is_empty() => {
                    format!("{}{} {} — {}", LIST_ITEM_INDENT, mark, p.name, desc)
                }
                _ => format!("{}{} {}", LIST_ITEM_INDENT, mark, p.name),
            };
            let line_text = truncate_for_list(content_width, raw).into_owned();
            let line = highlight_line(vec![Span::styled(line_text, style)], Some(i) == highlighted);
            ListItem::new(vec![line, Line::raw("")])
        })
        .collect()
}

/// マーケットプレイス一覧の 1 行ぶんを 2 行 ListItem (内容 + 空行) として構築する。
///
/// 一覧系は spacing を残す方針（`PR #239` で導入）。
fn build_marketplaces_list_item<'a>(
    marketplace: &'a MarketplaceItem,
    outer_width: u16,
    is_selected: bool,
) -> ListItem<'a> {
    let plugin_info = marketplace
        .plugin_count
        .map(|c| format!("{} plugins", c))
        .unwrap_or_else(|| "no cache".to_string());
    let updated_info = marketplace.last_updated.as_deref().unwrap_or("-");
    let source_path_info = marketplace
        .source_path
        .as_ref()
        .map(|p| format!(" ({})", p))
        .unwrap_or_default();

    let raw = format!(
        "{}{}    {}{}    {}    {}",
        LIST_ITEM_INDENT,
        marketplace.name,
        marketplace.source,
        source_path_info,
        plugin_info,
        updated_info
    );
    let line_text = truncate_for_list(outer_width, raw).into_owned();
    let line = highlight_line(vec![Span::raw(line_text)], is_selected);
    ListItem::new(vec![line, Line::raw("")])
}

/// "+ Add new marketplace" 行を 2 行 ListItem (内容 + 空行) として構築する。
fn build_add_marketplace_item(is_selected: bool) -> ListItem<'static> {
    let line = highlight_line(
        vec![Span::styled(
            format!("{}+ Add new marketplace", LIST_ITEM_INDENT),
            Style::default().fg(Color::Cyan),
        )],
        is_selected,
    );
    ListItem::new(vec![line, Line::raw("")])
}

/// プラグイン一覧 (in marketplace) の 1 行ぶんを 2 行 ListItem (内容 + 空行) として構築する。
fn build_plugin_list_item<'a>(
    name: &'a str,
    desc: Option<&'a str>,
    outer_width: u16,
    is_selected: bool,
) -> ListItem<'a> {
    let raw = if let Some(description) = desc {
        format!("{}{} - {}", LIST_ITEM_INDENT, name, description)
    } else {
        format!("{}{}", LIST_ITEM_INDENT, name)
    };
    let line_text = truncate_for_list(outer_width, raw).into_owned();
    let line = highlight_line(vec![Span::raw(line_text)], is_selected);
    ListItem::new(vec![line, Line::raw("")])
}

#[cfg(test)]
#[path = "view_test.rs"]
mod view_test;
