---
title: Windows & Projects
description: "How Zed opens projects in windows, and how to open several folders side by side."
---

# Windows & Projects

Each Zed window holds one project. Opening another folder either replaces the project in the current window or opens a new window.

## How Projects Open

With the default settings:

| Action                        | Result                                                                                  |
| ----------------------------- | --------------------------------------------------------------------------------------- |
| File > Open                   | Replaces the project in the current window                                              |
| File > Open Recent            | Replaces the project in the current window                                              |
| Drag a folder onto the editor | Adds the folder to the current project                                                  |
| `zed ~/project`               | Focuses the window that already has the project open, or opens the project in a new one |

If the current project has unsaved changes, Zed may ask what to do with them before replacing it.

## Opening in a New Window

### From Open Recent

When using File > Open Recent ({#kb projects::OpenRecent}):

- **Enter** or **click** opens the project in the current window
- **Cmd+Enter** or **Cmd+click** (macOS) / **Ctrl+Enter** or **Ctrl+click** (Linux/Windows) opens it in a new window

Setting `default_open_behavior` to `new_window` swaps the two.

### From the CLI

Use the `-n` flag to force a new window:

```sh
zed -n ~/projects/other-project
```

Other CLI options for controlling window behavior:

| Flag               | Behavior                                                |
| ------------------ | ------------------------------------------------------- |
| `-n`, `--new`      | Always open in a new window                             |
| `-a`, `--add`      | Add to an already open project                          |
| `-r`, `--reuse`    | Replace the current project in an existing window       |
| `-e`, `--existing` | Prefer an existing window, as the default behavior does |

See [CLI Reference](./reference/cli.md) for full details.

### Via Settings

You can change the default behavior by setting `cli_default_open_behavior`, which controls CLI opens, and `default_open_behavior`, which controls projects opened from Zed's UI and external open requests, such as macOS Finder's `Open With > Zed`.

To use separate windows, open the Settings Editor and search for `CLI Default Open Behavior` or `Default Open Behavior`, setting either or both to `new_window`. Or add this to your settings.json:

```json [settings]
{
  "default_open_behavior": "new_window",
  "cli_default_open_behavior": "new_window"
}
```

Both settings accept the same values:

- `existing_window` (default): Projects opened from Zed's UI replace the project in the current window. For external or CLI opens, files outside any open project can open in an existing window, while a folder that isn't open yet gets a new window.
- `new_window`: Prefer a new window. For external or CLI file opens, a non-ignored file inside an already-open project opens in that project's window while an unrelated file opens in a new window.

Explicit flags override the CLI setting. In particular, `-n` forces a new window even when a path matches an open project.

## Adding Folders to a Project

If you want to add a folder to your current project, you have several options:

- **File menu**: File > Add Folder to Project
- **[Project panel](./project-panel.md)**: Right-click in the project panel and choose "Add Folders to Project"
- **Open Recent**: Select a recent project and click the "Add Folder to this Project" button
- **CLI**: Run `zed --add ~/projects/other-folder`

This adds the folder as an additional root in your current project's file tree, similar to VS Code's multi-root workspaces.

## See Also

- [Getting Started](./getting-started.md): Essential commands and setup
- [VS Code Migration](./migrate/vs-code.md): How Zed's project model differs from VS Code
