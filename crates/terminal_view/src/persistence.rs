use anyhow::Result;
use async_recursion::async_recursion;
use collections::HashSet;
use futures::future::join_all;
use gpui::{AppContext as _, AsyncWindowContext, Axis, Entity, Task, WeakEntity};
use project::Project;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use ui::{App, Window, px};
use util::ResultExt as _;

use db::{
    query,
    sqlez::{domain::Domain, statement::Statement, thread_safe_connection::ThreadSafeConnection},
    sqlez_macros::sql,
};
use workspace::{
    ItemId, Member, Pane, PaneAxis, PaneGroup, SerializableItem as _, Workspace, WorkspaceDb,
    WorkspaceId,
};

use crate::{
    TerminalView, default_working_directory,
    terminal_panel::{TerminalGroup, TerminalPanel, new_terminal_pane},
};

pub(crate) fn serialize_terminal_groups(
    groups: &[TerminalGroup],
    active_group_index: usize,
    cx: &mut App,
) -> SerializedItems {
    let mut serialized_groups = Vec::new();
    let mut active_group = 0;
    for (index, group) in groups.iter().enumerate() {
        let serialized = build_serialized_pane_group(&group.center.root, &group.active_pane, cx);
        // Task terminals aren't restored, so a group of them would come back as an empty shell.
        if !serialized.has_terminals() {
            continue;
        }
        if index <= active_group_index {
            active_group = serialized_groups.len();
        }
        serialized_groups.push(serialized);
    }
    SerializedItems::WithGroups {
        groups: serialized_groups,
        active_group,
    }
}

fn build_serialized_pane_group(
    pane_group: &Member,
    active_pane: &Entity<Pane>,
    cx: &mut App,
) -> SerializedPaneGroup {
    match pane_group {
        Member::Axis(PaneAxis {
            axis,
            members,
            flexes,
            bounding_boxes: _,
        }) => SerializedPaneGroup::Group {
            axis: SerializedAxis(*axis),
            children: members
                .iter()
                .map(|member| build_serialized_pane_group(member, active_pane, cx))
                .collect::<Vec<_>>(),
            flexes: Some(flexes.lock().clone()),
        },
        Member::Pane(pane_handle) => {
            SerializedPaneGroup::Pane(serialize_pane(pane_handle, pane_handle == active_pane, cx))
        }
    }
}

fn serialize_pane(pane: &Entity<Pane>, active: bool, cx: &mut App) -> SerializedPane {
    let mut items_to_serialize = HashSet::default();
    let pane = pane.read(cx);
    let children = pane
        .items()
        .filter_map(|item| {
            let terminal_view = item.act_as::<TerminalView>(cx)?;
            if terminal_view.read(cx).terminal().read(cx).task().is_some() {
                None
            } else {
                let id = item.item_id().as_u64();
                items_to_serialize.insert(id);
                Some(id)
            }
        })
        .collect::<Vec<_>>();
    let active_item = pane
        .active_item()
        .map(|item| item.item_id().as_u64())
        .filter(|active_id| items_to_serialize.contains(active_id));

    SerializedPane {
        active,
        children,
        active_item,
    }
}

pub(crate) fn deserialize_terminal_panel(
    workspace: WeakEntity<Workspace>,
    project: Entity<Project>,
    database_id: WorkspaceId,
    serialized_panel: SerializedTerminalPanel,
    terminal_panel: WeakEntity<TerminalPanel>,
    window: &mut Window,
    cx: &mut App,
) -> Task<anyhow::Result<usize>> {
    window.spawn(cx, async move |cx| {
        let SerializedTerminalPanel {
            items,
            active_item_id,
            tabs_width,
        } = serialized_panel;
        // Before splits existed, the restored terminals were added behind the ones opened meanwhile.
        let prefers_interim_terminal = matches!(items, SerializedItems::NoSplits(_));
        let (serialized_groups, active_group) = items.into_groups(active_item_id);
        let active_serialized_group = active_group.min(serialized_groups.len().saturating_sub(1));

        let deserialized_groups = join_all(serialized_groups.iter().map(|serialized_group| {
            let workspace = workspace.clone();
            let project = project.clone();
            let terminal_panel = terminal_panel.clone();
            let mut cx = cx.clone();
            async move {
                deserialize_pane_group(
                    workspace,
                    project,
                    terminal_panel,
                    database_id,
                    serialized_group,
                    &mut cx,
                )
                .await
            }
        }))
        .await;

        terminal_panel.update_in(cx, |terminal_panel, window, cx| {
            if let Some(tabs_width) = tabs_width {
                terminal_panel.tabs_width = px(tabs_width);
            }

            let mut groups = Vec::new();
            let mut active_group_index = 0;
            for (index, (root, active_pane)) in deserialized_groups
                .into_iter()
                .enumerate()
                .filter_map(|(index, group)| Some((index, group?)))
            {
                if index <= active_serialized_group {
                    active_group_index = groups.len();
                }
                let center = PaneGroup::with_root(root);
                let active_pane = active_pane.unwrap_or_else(|| center.first_pane());
                groups.push(TerminalGroup {
                    center,
                    active_pane,
                });
            }
            let restored_items = groups
                .iter()
                .flat_map(|group| group.center.panes())
                .map(|pane| pane.read(cx).items_len())
                .sum::<usize>();
            if groups.is_empty() {
                return restored_items;
            }

            let interim_pane = terminal_panel.active_pane().clone();
            let keep_interim_active = interim_pane.read(cx).items_len() > 0
                && (prefers_interim_terminal || interim_pane.read(cx).has_focus(window, cx));
            groups.extend(terminal_panel.take_non_empty_groups(cx));
            if keep_interim_active
                && let Some(index) = groups
                    .iter()
                    .position(|group| group.contains(&interim_pane))
            {
                active_group_index = index;
            }
            terminal_panel.set_groups(groups, active_group_index, cx);
            restored_items
        })
    })
}

#[async_recursion(?Send)]
async fn deserialize_pane_group(
    workspace: WeakEntity<Workspace>,
    project: Entity<Project>,
    panel: WeakEntity<TerminalPanel>,
    workspace_id: WorkspaceId,
    serialized: &SerializedPaneGroup,
    cx: &mut AsyncWindowContext,
) -> Option<(Member, Option<Entity<Pane>>)> {
    match serialized {
        SerializedPaneGroup::Group {
            axis,
            flexes,
            children,
        } => {
            let mut current_active_pane = None;
            let mut members = Vec::new();
            for child in children {
                if let Some((new_member, active_pane)) = deserialize_pane_group(
                    workspace.clone(),
                    project.clone(),
                    panel.clone(),
                    workspace_id,
                    child,
                    cx,
                )
                .await
                {
                    members.push(new_member);
                    current_active_pane = current_active_pane.or(active_pane);
                }
            }

            if members.is_empty() {
                return None;
            }

            if members.len() == 1 {
                return Some((members.remove(0), current_active_pane));
            }

            Some((
                Member::Axis(PaneAxis::load(axis.0, members, flexes.clone())),
                current_active_pane,
            ))
        }
        SerializedPaneGroup::Pane(serialized_pane) => {
            let active = serialized_pane.active;

            let pane = panel
                .update_in(cx, |terminal_panel, window, cx| {
                    new_terminal_pane(
                        workspace.clone(),
                        project.clone(),
                        terminal_panel.active_pane().read(cx).is_zoomed(),
                        window,
                        cx,
                    )
                })
                .log_err()?;
            let new_items = deserialize_terminal_views(
                workspace_id,
                project.clone(),
                workspace.clone(),
                serialized_pane.children.as_slice(),
                cx,
            );
            cx.spawn({
                let pane = pane.downgrade();
                async move |cx| {
                    let new_items = new_items.await;

                    let items = pane.update_in(cx, |pane, window, cx| {
                        for item in new_items {
                            pane.add_item(Box::new(item), false, false, None, window, cx);
                        }
                        pane.items_len()
                    });
                    // Avoid blank panes in splits
                    if items.is_ok_and(|items| items == 0) {
                        let working_directory = workspace
                            .update(cx, |workspace, cx| default_working_directory(workspace, cx))
                            .ok()
                            .flatten();
                        let terminal = project
                            .update(cx, |project, cx| {
                                project.create_terminal_shell(working_directory, cx)
                            })
                            .await
                            .log_err();
                        let Some(terminal) = terminal else {
                            return;
                        };
                        pane.update_in(cx, |pane, window, cx| {
                            let terminal_view = Box::new(cx.new(|cx| {
                                TerminalView::new(
                                    terminal,
                                    workspace.clone(),
                                    Some(workspace_id),
                                    project.downgrade(),
                                    window,
                                    cx,
                                )
                            }));
                            pane.add_item(terminal_view, true, false, None, window, cx);
                        })
                        .ok();
                    }
                }
            })
            .await;
            Some((Member::Pane(pane.clone()), active.then_some(pane)))
        }
    }
}

fn deserialize_terminal_views(
    workspace_id: WorkspaceId,
    project: Entity<Project>,
    workspace: WeakEntity<Workspace>,
    item_ids: &[u64],
    cx: &mut AsyncWindowContext,
) -> impl Future<Output = Vec<Entity<TerminalView>>> + use<> {
    let deserialized_items = join_all(item_ids.iter().filter_map(|item_id| {
        cx.update(|window, cx| {
            TerminalView::deserialize(
                project.clone(),
                workspace.clone(),
                workspace_id,
                *item_id,
                window,
                cx,
            )
        })
        .ok()
    }));
    async move {
        deserialized_items
            .await
            .into_iter()
            .filter_map(|item| item.log_err())
            .collect()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct SerializedTerminalPanel {
    pub items: SerializedItems,
    // A deprecated field, kept for backwards compatibility for the code before terminal splits were introduced.
    pub active_item_id: Option<u64>,
    #[serde(default)]
    pub tabs_width: Option<f32>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum SerializedItems {
    // The data stored before terminal splits were introduced.
    NoSplits(Vec<u64>),
    // The data stored when every pane had its own tabs.
    WithSplits(SerializedPaneGroup),
    WithGroups {
        groups: Vec<SerializedPaneGroup>,
        active_group: usize,
    },
}

impl SerializedItems {
    /// Converts any stored format to groups whose panes hold at most one terminal, and the index of
    /// the active group.
    fn into_groups(self, active_item_id: Option<u64>) -> (Vec<SerializedPaneGroup>, usize) {
        let (groups, active_group) = match self {
            SerializedItems::NoSplits(item_ids) => {
                let active_group = item_ids
                    .iter()
                    .position(|item_id| Some(*item_id) == active_item_id)
                    .unwrap_or(0);
                let groups = item_ids
                    .into_iter()
                    .map(SerializedPaneGroup::single_terminal)
                    .collect();
                (groups, active_group)
            }
            SerializedItems::WithSplits(group) => (vec![group], 0),
            SerializedItems::WithGroups {
                groups,
                active_group,
            } => (groups, active_group),
        };

        let mut normalized_groups = Vec::new();
        let mut normalized_active_group = 0;
        for (index, mut group) in groups.into_iter().enumerate() {
            if index == active_group {
                normalized_active_group = normalized_groups.len();
            }
            let mut background_tabs = Vec::new();
            group.take_background_tabs(&mut background_tabs);
            normalized_groups.push(group);
            normalized_groups.extend(
                background_tabs
                    .into_iter()
                    .map(SerializedPaneGroup::single_terminal),
            );
        }
        (normalized_groups, normalized_active_group)
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) enum SerializedPaneGroup {
    Pane(SerializedPane),
    Group {
        axis: SerializedAxis,
        flexes: Option<Vec<f32>>,
        children: Vec<SerializedPaneGroup>,
    },
}

impl SerializedPaneGroup {
    fn single_terminal(item_id: u64) -> Self {
        SerializedPaneGroup::Pane(SerializedPane {
            active: true,
            children: vec![item_id],
            active_item: Some(item_id),
        })
    }

    fn has_terminals(&self) -> bool {
        match self {
            SerializedPaneGroup::Pane(pane) => !pane.children.is_empty(),
            SerializedPaneGroup::Group { children, .. } => {
                children.iter().any(SerializedPaneGroup::has_terminals)
            }
        }
    }

    /// Leaves every pane with the terminal that was visible in it, and collects the others.
    fn take_background_tabs(&mut self, background_tabs: &mut Vec<u64>) {
        match self {
            SerializedPaneGroup::Pane(pane) => {
                let visible_item = pane
                    .active_item
                    .filter(|item_id| pane.children.contains(item_id))
                    .or_else(|| pane.children.first().copied());
                background_tabs.extend(
                    pane.children
                        .iter()
                        .copied()
                        .filter(|item_id| Some(*item_id) != visible_item),
                );
                pane.children = visible_item.into_iter().collect();
            }
            SerializedPaneGroup::Group { children, .. } => {
                for child in children {
                    child.take_background_tabs(background_tabs);
                }
            }
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct SerializedPane {
    pub active: bool,
    pub children: Vec<u64>,
    pub active_item: Option<u64>,
}

#[derive(Debug)]
pub(crate) struct SerializedAxis(pub Axis);

impl Serialize for SerializedAxis {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self.0 {
            Axis::Horizontal => serializer.serialize_str("horizontal"),
            Axis::Vertical => serializer.serialize_str("vertical"),
        }
    }
}

impl<'de> Deserialize<'de> for SerializedAxis {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        match s.as_str() {
            "horizontal" => Ok(SerializedAxis(Axis::Horizontal)),
            "vertical" => Ok(SerializedAxis(Axis::Vertical)),
            invalid => Err(serde::de::Error::custom(format!(
                "Invalid axis value: '{invalid}'"
            ))),
        }
    }
}

pub struct TerminalDb(ThreadSafeConnection);

impl Domain for TerminalDb {
    const NAME: &str = stringify!(TerminalDb);

    const MIGRATIONS: &[&str] = &[
        sql!(
            CREATE TABLE terminals (
                workspace_id INTEGER,
                item_id INTEGER UNIQUE,
                working_directory BLOB,
                PRIMARY KEY(workspace_id, item_id),
                FOREIGN KEY(workspace_id) REFERENCES workspaces(workspace_id)
                ON DELETE CASCADE
            ) STRICT;
        ),
        // Remove the unique constraint on the item_id table
        // SQLite doesn't have a way of doing this automatically, so
        // we have to do this silly copying.
        sql!(
            CREATE TABLE terminals2 (
                workspace_id INTEGER,
                item_id INTEGER,
                working_directory BLOB,
                PRIMARY KEY(workspace_id, item_id),
                FOREIGN KEY(workspace_id) REFERENCES workspaces(workspace_id)
                ON DELETE CASCADE
            ) STRICT;

            INSERT INTO terminals2 (workspace_id, item_id, working_directory)
            SELECT workspace_id, item_id, working_directory FROM terminals;

            DROP TABLE terminals;

            ALTER TABLE terminals2 RENAME TO terminals;
        ),
        sql! (
            ALTER TABLE terminals ADD COLUMN working_directory_path TEXT;
            UPDATE terminals SET working_directory_path = CAST(working_directory AS TEXT);
        ),
        sql! (
            ALTER TABLE terminals ADD COLUMN custom_title TEXT;
        ),
    ];
}

db::static_connection!(TerminalDb, [WorkspaceDb]);

impl TerminalDb {
    query! {
       pub async fn update_workspace_id(
            new_id: WorkspaceId,
            old_id: WorkspaceId,
            item_id: ItemId
        ) -> Result<()> {
            UPDATE terminals
            SET workspace_id = ?
            WHERE workspace_id = ? AND item_id = ?
        }
    }

    pub async fn save_working_directory(
        &self,
        item_id: ItemId,
        workspace_id: WorkspaceId,
        working_directory: PathBuf,
    ) -> Result<()> {
        log::debug!(
            "Saving working directory {working_directory:?} for item {item_id} in workspace {workspace_id:?}"
        );
        let query =
            "INSERT INTO terminals(item_id, workspace_id, working_directory, working_directory_path)
            VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT DO UPDATE SET
                item_id = ?1,
                workspace_id = ?2,
                working_directory = ?3,
                working_directory_path = ?4"
        ;
        self.write(move |conn| {
            let mut statement = Statement::prepare(conn, query)?;
            let mut next_index = statement.bind(&item_id, 1)?;
            next_index = statement.bind(&workspace_id, next_index)?;
            next_index = statement.bind(&working_directory, next_index)?;
            statement.bind(
                &working_directory.to_string_lossy().into_owned(),
                next_index,
            )?;
            statement.exec()
        })
        .await
    }

    query! {
        pub fn get_working_directory(item_id: ItemId, workspace_id: WorkspaceId) -> Result<Option<PathBuf>> {
            SELECT working_directory
            FROM terminals
            WHERE item_id = ? AND workspace_id = ?
        }
    }

    pub async fn save_custom_title(
        &self,
        item_id: ItemId,
        workspace_id: WorkspaceId,
        custom_title: Option<String>,
    ) -> Result<()> {
        log::debug!(
            "Saving custom title {:?} for item {} in workspace {:?}",
            custom_title,
            item_id,
            workspace_id
        );
        self.write(move |conn| {
            let query = "INSERT INTO terminals (item_id, workspace_id, custom_title)
                VALUES (?1, ?2, ?3)
                ON CONFLICT (workspace_id, item_id) DO UPDATE SET
                    custom_title = excluded.custom_title";
            let mut statement = Statement::prepare(conn, query)?;
            let mut next_index = statement.bind(&item_id, 1)?;
            next_index = statement.bind(&workspace_id, next_index)?;
            statement.bind(&custom_title, next_index)?;
            statement.exec()
        })
        .await
    }

    query! {
        pub fn get_custom_title(item_id: ItemId, workspace_id: WorkspaceId) -> Result<Option<String>> {
            SELECT custom_title
            FROM terminals
            WHERE item_id = ? AND workspace_id = ?
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group_items(group: &SerializedPaneGroup) -> Vec<Vec<u64>> {
        match group {
            SerializedPaneGroup::Pane(pane) => vec![pane.children.clone()],
            SerializedPaneGroup::Group { children, .. } => {
                children.iter().flat_map(group_items).collect()
            }
        }
    }

    fn load_groups(json: serde_json::Value) -> (Vec<Vec<Vec<u64>>>, usize) {
        let panel: SerializedTerminalPanel = serde_json::from_value(json).unwrap();
        let (groups, active_group) = panel.items.into_groups(panel.active_item_id);
        (groups.iter().map(group_items).collect(), active_group)
    }

    #[test]
    fn test_loads_layout_without_splits() {
        assert_eq!(
            load_groups(serde_json::json!({ "items": [1, 2, 3], "active_item_id": 2 })),
            (vec![vec![vec![1]], vec![vec![2]], vec![vec![3]]], 1)
        );
    }

    #[test]
    fn test_loads_layout_with_tabs_in_splits() {
        let layout = serde_json::json!({
            "items": {
                "Group": {
                    "axis": "horizontal",
                    "flexes": [1.0, 1.0],
                    "children": [
                        { "Pane": {
                            "active": false, "children": [1, 2], "active_item": 2, "pinned_count": 1
                        } },
                        { "Pane": { "active": true, "children": [3, 4], "active_item": null } },
                    ]
                }
            },
            "active_item_id": null
        });
        assert_eq!(
            load_groups(layout),
            (
                vec![vec![vec![2], vec![3]], vec![vec![1]], vec![vec![4]]],
                0
            )
        );
    }

    #[test]
    fn test_loads_groups() {
        let serialized = SerializedTerminalPanel {
            items: SerializedItems::WithGroups {
                groups: vec![
                    SerializedPaneGroup::single_terminal(1),
                    SerializedPaneGroup::single_terminal(2),
                ],
                active_group: 1,
            },
            active_item_id: None,
            tabs_width: Some(120.),
        };
        let json = serde_json::to_value(&serialized).unwrap();
        assert_eq!(load_groups(json), (vec![vec![vec![1]], vec![vec![2]]], 1));
    }
}
