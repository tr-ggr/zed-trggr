use gpui::{
    Action as _, Anchor, Context, DragMoveEvent, Empty, Entity, Focusable as _, MouseButton,
    Pixels, Render, SharedString, Window,
};
use ui::{
    ContextMenu, Divider, DividerColor, FluentBuilder, PopoverMenu, Tab, Tooltip, prelude::*,
    right_click_menu,
};
use workspace::{
    ActivateItem, ActivateLastItem, ActivateNextItem, ActivatePreviousItem, CloseActiveItem,
    CloseAllItems, CloseCleanItems, CloseItemsToTheLeft, CloseItemsToTheRight, CloseOtherItems,
    DraggedTab, ItemHandle, Pane, SplitDirection, SplitDown, SplitLeft, SplitMode, SplitRight,
    SplitUp, SwapItemLeft, SwapItemRight, TogglePinTab, ToggleZoom, UnpinAllTabs,
    dock::{DockPosition, Panel},
    item::TabContentParams,
};

use crate::{RenameTerminal, TerminalView, terminal_panel::TerminalPanel};

pub(crate) const DEFAULT_TABS_WIDTH: Pixels = px(120.);
const NARROW_TABS_WIDTH: Pixels = px(46.);
const MIN_WIDE_TABS_WIDTH: Pixels = px(80.);
/// Dragging the divider past this point switches between icons only and icons with titles.
const TABS_WIDTH_MIDPOINT: Pixels = px(63.);
const DIVIDER_HANDLE_SIZE: Pixels = px(6.);

pub(crate) struct DraggedTabsDivider;

impl Render for DraggedTabsDivider {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

pub(crate) fn clamp_tabs_width(width: Pixels, available_width: Pixels) -> Pixels {
    if width < TABS_WIDTH_MIDPOINT {
        NARROW_TABS_WIDTH
    } else {
        width.min(available_width / 2.).max(MIN_WIDE_TABS_WIDTH)
    }
}

fn split_mark(index: usize, group_len: usize) -> Option<&'static str> {
    if group_len < 2 {
        None
    } else if index == 0 {
        Some("┌")
    } else if index + 1 == group_len {
        Some("└")
    } else {
        Some("├")
    }
}

impl TerminalPanel {
    pub(crate) fn should_show_tabs(&self, _: &App) -> bool {
        self.panes().len() > 1
    }

    fn split_terminal(&mut self, pane: &Entity<Pane>, window: &mut Window, cx: &mut Context<Self>) {
        let direction = match self.position(window, cx) {
            DockPosition::Bottom => SplitDirection::Right,
            DockPosition::Left | DockPosition::Right => SplitDirection::Down,
        };
        pane.update(cx, |pane, cx| {
            pane.split(direction, SplitMode::ClonePane, window, cx)
        });
    }

    fn rename_terminal(
        &mut self,
        pane: &Entity<Pane>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(terminal_view) = pane
            .read(cx)
            .active_item()
            .and_then(|item| item.downcast::<TerminalView>())
        else {
            return;
        };
        // Finishing the rename focuses the terminal, so it has to be visible by then.
        self.activate_pane(pane, false, window, cx);
        terminal_view.update(cx, |terminal_view, cx| {
            terminal_view.rename_terminal(&RenameTerminal, window, cx)
        });
    }

    fn move_to_editor_area(
        &mut self,
        pane: &Entity<Pane>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        let Some(item_id) = pane.read(cx).active_item().map(|item| item.item_id()) else {
            return;
        };
        let destination = workspace.read(cx).active_pane().clone();
        let destination_index = destination.read(cx).items_len();
        workspace::move_item(
            pane,
            &destination,
            item_id,
            destination_index,
            true,
            window,
            cx,
        );
    }

    fn activate_adjacent_group(
        &mut self,
        forward: bool,
        wrap_around: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let group_count = self.groups().len();
        let current = self.active_group_index();
        let next = if forward {
            if current + 1 < group_count {
                current + 1
            } else if wrap_around {
                0
            } else {
                return;
            }
        } else if let Some(previous) = current.checked_sub(1) {
            previous
        } else if wrap_around {
            group_count - 1
        } else {
            return;
        };
        self.activate_group(next, true, window, cx);
    }

    fn activate_adjacent_row(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let panes = self.panes();
        let Some(current) = panes.iter().position(|pane| *pane == self.active_pane()) else {
            return;
        };
        let next = if forward {
            Some(current + 1)
        } else {
            current.checked_sub(1)
        };
        if let Some(pane) = next.and_then(|index| panes.get(index)).copied().cloned() {
            self.activate_pane(&pane, false, window, cx);
        }
    }

    fn kill_groups(
        &mut self,
        should_kill: impl Fn(usize) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let panes = self
            .groups()
            .iter()
            .enumerate()
            .filter(|(index, _)| should_kill(*index))
            .flat_map(|(_, group)| group.center.panes())
            .cloned()
            .collect();
        self.kill_panes(panes, window, cx);
    }

    /// Pane actions that address tabs are captured before the focused pane gets them, because a
    /// pane only knows about its own terminal.
    pub(crate) fn register_tab_actions<E: InteractiveElement>(
        &self,
        element: E,
        cx: &mut Context<Self>,
    ) -> E {
        element
            .capture_action(cx.listener(|panel, action: &ActivateNextItem, window, cx| {
                cx.stop_propagation();
                panel.activate_adjacent_group(true, action.wrap_around, window, cx);
            }))
            .capture_action(
                cx.listener(|panel, action: &ActivatePreviousItem, window, cx| {
                    cx.stop_propagation();
                    panel.activate_adjacent_group(false, action.wrap_around, window, cx);
                }),
            )
            .capture_action(cx.listener(|panel, action: &ActivateItem, window, cx| {
                cx.stop_propagation();
                let last_index = panel.groups().len() - 1;
                panel.activate_group(action.0.min(last_index), true, window, cx);
            }))
            .capture_action(cx.listener(|panel, _: &ActivateLastItem, window, cx| {
                cx.stop_propagation();
                panel.activate_group(panel.groups().len() - 1, true, window, cx);
            }))
            .capture_action(cx.listener(|panel, _: &SwapItemLeft, _, cx| {
                cx.stop_propagation();
                let index = panel.active_group_index();
                panel.move_group(index, index.saturating_sub(1), cx);
            }))
            .capture_action(cx.listener(|panel, _: &SwapItemRight, _, cx| {
                cx.stop_propagation();
                let index = panel.active_group_index();
                panel.move_group(index, index + 1, cx);
            }))
            .capture_action(cx.listener(|panel, _: &CloseOtherItems, window, cx| {
                cx.stop_propagation();
                let active_pane = panel.active_pane().clone();
                let panes = panel
                    .panes()
                    .into_iter()
                    .filter(|pane| **pane != active_pane)
                    .cloned()
                    .collect();
                panel.kill_panes(panes, window, cx);
            }))
            .capture_action(cx.listener(|panel, _: &CloseItemsToTheLeft, window, cx| {
                cx.stop_propagation();
                let active = panel.active_group_index();
                panel.kill_groups(|index| index < active, window, cx);
            }))
            .capture_action(cx.listener(|panel, _: &CloseItemsToTheRight, window, cx| {
                cx.stop_propagation();
                let active = panel.active_group_index();
                panel.kill_groups(|index| index > active, window, cx);
            }))
            .capture_action(cx.listener(|panel, _: &CloseCleanItems, window, cx| {
                cx.stop_propagation();
                let panes = panel
                    .panes()
                    .into_iter()
                    .filter(|pane| !pane.read(cx).items().any(|item| item.is_dirty(cx)))
                    .cloned()
                    .collect();
                panel.kill_panes(panes, window, cx);
            }))
            .capture_action(cx.listener(|panel, _: &CloseAllItems, window, cx| {
                cx.stop_propagation();
                panel.kill_groups(|_| true, window, cx);
            }))
            .capture_action(cx.listener(|_, _: &TogglePinTab, _, cx| cx.stop_propagation()))
            .capture_action(cx.listener(|_, _: &UnpinAllTabs, _, cx| cx.stop_propagation()))
    }

    pub(crate) fn resize_tabs(
        &mut self,
        event: &DragMoveEvent<DraggedTabsDivider>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let width = clamp_tabs_width(
            event.bounds.right() - event.event.position.x,
            event.bounds.size.width,
        );
        if self.tabs_width != width {
            self.tabs_width = width;
            self.serialize(cx);
            cx.notify();
        }
    }

    pub(crate) fn render_header(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active_pane = self.active_pane().clone();
        let active_item = active_pane.read(cx).active_item();
        let title = match active_item {
            Some(item) if !self.should_show_tabs(cx) => item.tab_content(
                TabContentParams {
                    detail: Some(0),
                    selected: true,
                    ..Default::default()
                },
                window,
                cx,
            ),
            _ => Label::new("Terminal").into_any_element(),
        };
        let zoomed = active_pane.read(cx).is_zoomed();
        let focus_handle = active_pane.focus_handle(cx);

        h_flex()
            .id("terminal-panel-header")
            .flex_none()
            .w_full()
            .h(Tab::container_height(cx))
            .px_2()
            .gap_2()
            .justify_between()
            .bg(cx.theme().colors().tab_bar_background)
            .border_b_1()
            .border_color(cx.theme().colors().border)
            .child(
                h_flex()
                    .id("terminal-panel-title")
                    .min_w_0()
                    .overflow_hidden()
                    .on_click(cx.listener(|panel, event: &gpui::ClickEvent, window, cx| {
                        let pane = panel.active_pane().clone();
                        if event.click_count() > 1 {
                            panel.rename_terminal(&pane, window, cx);
                        } else {
                            panel.activate_pane(&pane, true, window, cx);
                        }
                    }))
                    .child(title),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap(DynamicSpacing::Base02.rems(cx))
                    .child(
                        IconButton::new("new-terminal", IconName::Plus)
                            .icon_size(IconSize::Small)
                            .tooltip(|_, cx| {
                                Tooltip::for_action(
                                    "New Terminal",
                                    &workspace::NewTerminal::default(),
                                    cx,
                                )
                            })
                            .on_click({
                                let focus_handle = focus_handle.clone();
                                move |_, window, cx| {
                                    focus_handle.dispatch_action(
                                        &workspace::NewTerminal::default(),
                                        window,
                                        cx,
                                    );
                                }
                            }),
                    )
                    .child(
                        PopoverMenu::new("terminal-panel-launch-menu")
                            .trigger_with_tooltip(
                                IconButton::new("terminal-launch", IconName::ChevronDown)
                                    .icon_size(IconSize::XSmall),
                                Tooltip::text("New…"),
                            )
                            .anchor(Anchor::TopRight)
                            .menu(move |window, cx| {
                                let focus_handle = focus_handle.clone();
                                // The menu acts on the terminal, so that focus returns there once
                                // e.g. the task modal is dismissed.
                                Some(ContextMenu::build(window, cx, |menu, _, _| {
                                    menu.context(focus_handle)
                                        .action(
                                            "New Terminal",
                                            workspace::NewTerminal::default().boxed_clone(),
                                        )
                                        .action(
                                            "Spawn Task",
                                            zed_actions::Spawn::modal().boxed_clone(),
                                        )
                                        .separator()
                                        .action("Split Right", SplitRight::default().boxed_clone())
                                        .action("Split Left", SplitLeft::default().boxed_clone())
                                        .action("Split Up", SplitUp::default().boxed_clone())
                                        .action("Split Down", SplitDown::default().boxed_clone())
                                }))
                            }),
                    )
                    .child(
                        IconButton::new("split-terminal", IconName::Split)
                            .icon_size(IconSize::Small)
                            .tooltip(Tooltip::text("Split Terminal"))
                            .on_click(cx.listener(|panel, _, window, cx| {
                                let pane = panel.active_pane().clone();
                                panel.split_terminal(&pane, window, cx);
                            })),
                    )
                    .child(
                        IconButton::new("kill-terminal", IconName::Trash)
                            .icon_size(IconSize::Small)
                            .tooltip(Tooltip::text("Kill Terminal"))
                            .on_click(cx.listener(|panel, _, window, cx| {
                                let pane = panel.active_pane().clone();
                                panel.kill_panes(vec![pane], window, cx);
                            })),
                    )
                    .child(Divider::vertical().color(DividerColor::Border))
                    .child(
                        IconButton::new("toggle-zoom", IconName::Maximize)
                            .icon_size(IconSize::Small)
                            .toggle_state(zoomed)
                            .selected_icon(IconName::Minimize)
                            .tooltip(move |_, cx| {
                                Tooltip::for_action(
                                    if zoomed { "Zoom Out" } else { "Zoom In" },
                                    &ToggleZoom,
                                    cx,
                                )
                            })
                            .on_click(cx.listener(|panel, _, window, cx| {
                                panel.active_pane().clone().update(cx, |pane, cx| {
                                    pane.toggle_zoom(&ToggleZoom, window, cx)
                                });
                            })),
                    ),
            )
    }

    pub(crate) fn render_tabs(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut rows = Vec::new();
        for (group_index, group) in self.groups().iter().enumerate() {
            let panes = group.center.panes();
            for (index, pane) in panes.iter().enumerate() {
                let Some(item) = pane.read(cx).active_item() else {
                    continue;
                };
                rows.push(self.render_tab_row(
                    group_index,
                    split_mark(index, panes.len()),
                    pane,
                    item,
                    window,
                    cx,
                ));
            }
        }

        let divider_handle = gpui::deferred(
            div()
                .id("terminal-tabs-divider")
                .absolute()
                .top_0()
                .left(-DIVIDER_HANDLE_SIZE / 2.)
                .h_full()
                .w(DIVIDER_HANDLE_SIZE)
                .cursor_col_resize()
                .occlude()
                .on_drag(DraggedTabsDivider, |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.new(|_| DraggedTabsDivider)
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|panel, event: &gpui::ClickEvent, _, cx| {
                    if event.click_count() > 1 {
                        panel.tabs_width = DEFAULT_TABS_WIDTH;
                        panel.serialize(cx);
                        cx.notify();
                    }
                })),
        );

        div()
            .relative()
            .flex_none()
            .h_full()
            .w(self.tabs_width)
            .border_l_1()
            .border_color(cx.theme().colors().border)
            .bg(cx.theme().colors().panel_background)
            .child(
                v_flex()
                    .id("terminal-tabs")
                    .key_context("TerminalTabs menu")
                    .track_focus(&self.tabs_focus_handle)
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.tabs_scroll_handle)
                    .on_action(cx.listener(|panel, _: &menu::SelectNext, window, cx| {
                        panel.activate_adjacent_row(true, window, cx);
                    }))
                    .on_action(cx.listener(|panel, _: &menu::SelectPrevious, window, cx| {
                        panel.activate_adjacent_row(false, window, cx);
                    }))
                    .on_action(cx.listener(|panel, _: &menu::SelectFirst, window, cx| {
                        if let Some(pane) = panel.panes().first().copied().cloned() {
                            panel.activate_pane(&pane, false, window, cx);
                        }
                    }))
                    .on_action(cx.listener(|panel, _: &menu::SelectLast, window, cx| {
                        if let Some(pane) = panel.panes().last().copied().cloned() {
                            panel.activate_pane(&pane, false, window, cx);
                        }
                    }))
                    .on_action(cx.listener(|panel, _: &menu::Confirm, window, cx| {
                        let pane = panel.active_pane().clone();
                        panel.activate_pane(&pane, true, window, cx);
                    }))
                    .on_action(cx.listener(|panel, _: &RenameTerminal, window, cx| {
                        let pane = panel.active_pane().clone();
                        panel.rename_terminal(&pane, window, cx);
                    }))
                    .on_action(cx.listener(|panel, _: &CloseActiveItem, window, cx| {
                        let pane = panel.active_pane().clone();
                        panel.kill_panes(vec![pane], window, cx);
                    }))
                    .on_action(cx.listener(|panel, action: &SplitRight, window, cx| {
                        panel.split_active_pane(SplitDirection::Right, action.mode, window, cx);
                    }))
                    .on_action(cx.listener(|panel, action: &SplitLeft, window, cx| {
                        panel.split_active_pane(SplitDirection::Left, action.mode, window, cx);
                    }))
                    .on_action(cx.listener(|panel, action: &SplitUp, window, cx| {
                        panel.split_active_pane(SplitDirection::Up, action.mode, window, cx);
                    }))
                    .on_action(cx.listener(|panel, action: &SplitDown, window, cx| {
                        panel.split_active_pane(SplitDirection::Down, action.mode, window, cx);
                    }))
                    .on_action(cx.listener(|panel, action: &ToggleZoom, window, cx| {
                        panel
                            .active_pane()
                            .clone()
                            .update(cx, |pane, cx| pane.toggle_zoom(action, window, cx));
                    }))
                    .children(rows)
                    .child(
                        div()
                            .id("terminal-tabs-empty-space")
                            .flex_1()
                            .min_h(Tab::content_height(cx))
                            .on_click(|event, window, cx| {
                                if event.click_count() > 1 {
                                    window.dispatch_action(
                                        workspace::NewTerminal::default().boxed_clone(),
                                        cx,
                                    );
                                }
                            })
                            .drag_over::<DraggedTab>(|style, _, _, cx| {
                                style.bg(cx.theme().colors().drop_target_background)
                            })
                            .on_drop(cx.listener(|panel, tab: &DraggedTab, window, cx| {
                                panel.move_dragged_terminal(tab, usize::MAX, window, cx);
                            })),
                    ),
            )
            .child(divider_handle)
    }

    fn split_active_pane(
        &mut self,
        direction: SplitDirection,
        mode: SplitMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_pane()
            .clone()
            .update(cx, |pane, cx| pane.split(direction, mode, window, cx));
    }

    fn render_tab_row(
        &self,
        group_index: usize,
        split_mark: Option<&'static str>,
        pane: &Entity<Pane>,
        item: Box<dyn ItemHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors();
        let (selected_background, hover_background, active_border, drop_background) = (
            colors.ghost_element_selected,
            colors.ghost_element_hover,
            colors.text_accent,
            colors.drop_target_background,
        );
        let is_active = pane == self.active_pane();
        let actions_background = colors.panel_background.blend(if is_active {
            selected_background
        } else {
            hover_background
        });
        let is_narrow = self.tabs_width < TABS_WIDTH_MIDPOINT;
        let is_split = split_mark.is_some();
        let row_id = pane.entity_id();
        let group_name = SharedString::from(format!("terminal-tab-{row_id}"));
        let terminal_view = item.downcast::<TerminalView>();
        let can_rename = terminal_view
            .as_ref()
            .is_some_and(|view| view.read(cx).terminal().read(cx).task().is_none());

        let content = if is_narrow {
            match &terminal_view {
                Some(view) => view.read(cx).render_tab_icon(cx),
                None => Icon::new(IconName::Warning)
                    .color(Color::Warning)
                    .into_any_element(),
            }
        } else {
            // `selected` stays on for every row: otherwise the title would track the terminal's own
            // focus handle and clicking it would focus a terminal that isn't shown.
            item.tab_content(
                TabContentParams {
                    detail: Some(0),
                    selected: true,
                    deemphasized: !is_active,
                    ..Default::default()
                },
                window,
                cx,
            )
        };
        let tooltip = item.tab_content_text(0, cx);

        let row = h_flex()
            .id(("terminal-tab", row_id))
            .group(group_name.clone())
            .relative()
            .flex_none()
            .w_full()
            .h(Tab::content_height(cx))
            .px_2()
            .gap_1()
            .overflow_hidden()
            .border_l_2()
            .border_color(gpui::transparent_black())
            .when(is_narrow, |row| row.justify_center().px_0())
            .when(is_active, |row| {
                row.bg(selected_background).border_color(active_border)
            })
            .when(!is_active, |row| {
                row.hover(move |style| style.bg(hover_background))
            })
            .tooltip(Tooltip::text(tooltip))
            .on_click(cx.listener({
                let pane = pane.clone();
                move |panel, event: &gpui::ClickEvent, window, cx| {
                    panel.activate_pane(&pane, event.click_count() > 1, window, cx);
                }
            }))
            .on_aux_click(cx.listener({
                let pane = pane.clone();
                move |panel, event: &gpui::ClickEvent, window, cx| {
                    if event.is_middle_click() {
                        cx.stop_propagation();
                        panel.kill_panes(vec![pane.clone()], window, cx);
                    }
                }
            }))
            .on_drag(
                DraggedTab {
                    pane: pane.clone(),
                    item,
                    ix: 0,
                    detail: 0,
                    is_active,
                },
                |tab, _, _, cx| cx.new(|_| tab.clone()),
            )
            .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(drop_background))
            .on_drop(cx.listener(move |panel, tab: &DraggedTab, window, cx| {
                panel.move_dragged_terminal(tab, group_index, window, cx);
            }))
            .when_some(split_mark, |row, mark| {
                row.child(Label::new(mark).color(Color::Muted))
            })
            .child(
                div()
                    .when(!is_narrow, |this| this.flex_1())
                    .min_w_0()
                    .overflow_hidden()
                    .child(content),
            )
            .when(!is_narrow, |row| {
                // Drawn over the title, so that the hidden buttons don't take its space.
                row.child(
                    h_flex()
                        .absolute()
                        .right_0()
                        .h_full()
                        .px_1()
                        .bg(actions_background)
                        .visible_on_hover(group_name)
                        .child(
                            IconButton::new("split", IconName::Split)
                                .icon_size(IconSize::XSmall)
                                .tooltip(Tooltip::text("Split Terminal"))
                                .on_click(cx.listener({
                                    let pane = pane.clone();
                                    move |panel, _, window, cx| {
                                        cx.stop_propagation();
                                        panel.split_terminal(&pane, window, cx);
                                    }
                                })),
                        )
                        .child(
                            IconButton::new("kill", IconName::Trash)
                                .icon_size(IconSize::XSmall)
                                .tooltip(Tooltip::text("Kill Terminal"))
                                .on_click(cx.listener({
                                    let pane = pane.clone();
                                    move |panel, _, window, cx| {
                                        cx.stop_propagation();
                                        panel.kill_panes(vec![pane.clone()], window, cx);
                                    }
                                })),
                        ),
                )
            });

        let panel = cx.entity();
        let pane = pane.clone();
        right_click_menu(("terminal-tab-menu", row_id))
            .trigger(move |_, _, _| row)
            .menu(move |window, cx| {
                let panel = panel.clone();
                let pane = pane.clone();
                ContextMenu::build(window, cx, move |menu, window, _| {
                    menu.entry(
                        "Split Terminal",
                        None,
                        window.handler_for(&panel, {
                            let pane = pane.clone();
                            move |panel, window, cx| panel.split_terminal(&pane, window, cx)
                        }),
                    )
                    .entry(
                        "Move into Editor Area",
                        None,
                        window.handler_for(&panel, {
                            let pane = pane.clone();
                            move |panel, window, cx| panel.move_to_editor_area(&pane, window, cx)
                        }),
                    )
                    .separator()
                    .when(can_rename, |menu| {
                        menu.entry(
                            "Rename…",
                            Some(RenameTerminal.boxed_clone()),
                            window.handler_for(&panel, {
                                let pane = pane.clone();
                                move |panel, window, cx| panel.rename_terminal(&pane, window, cx)
                            }),
                        )
                    })
                    .when(is_split, |menu| {
                        menu.entry(
                            "Unsplit Terminal",
                            None,
                            window.handler_for(&panel, {
                                let pane = pane.clone();
                                move |panel, _, cx| panel.unsplit_pane(&pane, cx)
                            }),
                        )
                    })
                    .separator()
                    .entry(
                        "Kill Terminal",
                        None,
                        window.handler_for(&panel, {
                            move |panel, window, cx| {
                                panel.kill_panes(vec![pane.clone()], window, cx)
                            }
                        }),
                    )
                })
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_marks() {
        assert_eq!(split_mark(0, 1), None);
        assert_eq!(split_mark(0, 2), Some("┌"));
        assert_eq!(split_mark(1, 2), Some("└"));
        assert_eq!(split_mark(1, 3), Some("├"));
    }

    #[test]
    fn test_clamp_tabs_width() {
        let available = px(1000.);
        assert_eq!(clamp_tabs_width(px(10.), available), NARROW_TABS_WIDTH);
        assert_eq!(clamp_tabs_width(px(70.), available), MIN_WIDE_TABS_WIDTH);
        assert_eq!(clamp_tabs_width(px(200.), available), px(200.));
        assert_eq!(clamp_tabs_width(px(900.), available), px(500.));
        assert_eq!(clamp_tabs_width(px(100.), px(100.)), MIN_WIDE_TABS_WIDTH);
    }
}
