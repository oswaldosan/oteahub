<p align="center">
  <img src="docs/banner.png" alt="OTEA HUB" width="720">
</p>

<p align="center">
  <strong>A lightweight hub for your code agents.</strong><br>
  Run many Claude Code sessions across projects and accounts, and see at a glance which one needs you.
</p>

<p align="center">
  <a href="https://github.com/oswaldosan/oteahub/actions/workflows/build.yml"><img src="https://github.com/oswaldosan/oteahub/actions/workflows/build.yml/badge.svg" alt="Build"></a>
  <img src="https://img.shields.io/badge/platform-macOS-0A0D12" alt="macOS">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20egui-3FD6A6" alt="Rust and egui">
</p>

<p align="center">
  <img src="docs/main.png" alt="OTEA HUB main window: projects on the left, a Claude Code session on the right" width="900">
</p>

*Otear* is Spanish for keeping watch from a high place. That is what OTEA HUB does for your agents: a native desktop app that organizes your projects, runs a real Claude Code terminal for each chat, and tells you when one is working, finished or waiting for permission.

It is written in Rust with egui. There is no embedded browser, and the binary is about 10 MB.

## Highlights

- **Many chats per project.** Each chat is a real `claude` session in a built-in terminal, optionally in its own git worktree.
- **One Claude account per project.** Switch between accounts such as `work` and `personal` without logging out. Add more from the account menu: type a name and sign in.
- **Needs you.** Chats that ask for permission or finish while you look elsewhere rise to the top, with a macOS notification.
- **Lead bots.** Give a bot your tickets and it splits them across your projects, then follows up on each task.
- **Sessions that survive.** Close or update the app and Claude keeps working. Reopen it and everything reconnects.
- **Light on memory.** Idle terminals close on their own and resume where they left off.
- **English and Spanish**, 8 terminal themes, and an interface that takes its colors from the theme.

## Install (macOS)

**[Download OteaHub.dmg](https://github.com/oswaldosan/oteahub/releases/latest/download/OteaHub.dmg)** (Apple Silicon and Intel), open it and drag OteaHub to Applications. All versions are on the [releases page](https://github.com/oswaldosan/oteahub/releases).

You need [Claude Code](https://docs.claude.com/en/docs/claude-code/overview) installed and signed in. The [GitHub CLI](https://cli.github.com) is optional, for pull requests.

If macOS says it could not verify the app, that release is not notarized by Apple. Open **System Settings > Privacy & Security**, find the message about OteaHub and choose **Open Anyway**. You only do this once.

### Build from source

```bash
git clone https://github.com/oswaldosan/oteahub
cd oteahub
./install.sh
```

The script installs Rust if it is missing, builds the app and creates `~/Applications/OteaHub.app`.

### Coming from tonycode

OTEA HUB is the new name of tonycode. Update from inside the app as usual: it installs `OteaHub.app` and opens it. Your settings are copied to `~/.oteahub` and nothing is deleted.

**Do not delete `~/.tonycode`.** The worktrees and bots you already had still live there. Claude stores each conversation by folder, so moving them would make them impossible to resume. macOS will ask again for notification and microphone permissions, and you will need to pin the new icon to the Dock.

## Chat states

| Icon | State | Meaning |
|---|---|---|
| Yellow arc | Working | Claude is running |
| Red disc | Needs permission | Waiting for your answer |
| Green check | Finished | Done, not reviewed yet |
| Gray dot | Idle | Open, nothing running |
| Empty ring | Resting | Terminal closed, resumes when you open it |

States come from Claude Code hooks (`UserPromptSubmit`, `PostToolUse`, `Stop`, `Notification`), passed with `--settings` only to sessions started by the app. Your own Claude settings are not modified.

## Features

<p align="center">
  <img src="docs/changes.png" alt="Changes panel with a diff next to the terminal" width="440">
  <img src="docs/search.png" alt="Search box to jump to a project or chat" width="440">
</p>

**Projects and chats**
- Projects live in groups. Hover a project to reorder it or start a chat; right-click for its account, group and icon.
- The arrow next to `+ Chat` opens a plain shell, or turns on worktrees for new chats. Worktree branches are named `oteahub/chat-N-xxxx`.
- Project icons are detected from the favicon or app icon. You can also pick an image or a robot.
- Subagents launched by Claude appear under their chat and above the terminal.

**Files, changes and pull requests**
- **Files:** folder tree and a simple editor with syntax colors. Cmd+S saves.
- **Changes:** diff per file, commit and revert.
- **PR:** on chats with their own branch, push and create the pull request, check its state, and clean up the worktree when you are done.
- **GitHub accounts:** reads the GitHub hosts in `~/.ssh/config` and applies the one you choose to the project with `git config core.sshCommand`.

**Terminal**
- Real bold and italics, clickable links and files, image paste, drag and drop, and accents.
- A general terminal opens at the bottom with Cmd+J.
- Themes: Catppuccin Mocha (default), Dracula, Tokyo Night, One Dark, Nord, Gruvbox Dark, Solarized Dark and OteaHub.

**Voice**
- OTEA HUB can read a short summary aloud when Claude finishes, using the macOS voices.
- For dictation, type `/voice tap` once in Claude for each account.

## Memory

A terminal you are not looking at closes after 15 minutes without activity, which frees its Claude process. Open the chat and it resumes with `claude --resume`.

It never closes a chat that is working, asking for permission, holding unsent text or running something in the background. A chat you only opened to look at closes after 3 minutes. A shell closes only when nothing runs in it, and reopens in the project folder. This applies while the app is open.

Change the time, turn it off, or close idle terminals right away in **OTEA HUB menu > Memory**.

## Lead bots

A bot is a Claude session that coordinates your projects. Tell it "we have DNG-2395, DNG-2400 and DNG-2410" and it decides which repo each ticket belongs to and delegates it.

Create one with the `+` next to **Bots**: choose its name, its Claude account, the projects it can delegate to, whether each task gets its own worktree, and whether it can answer permission prompts (off by default).

The bot works from its own folder with a small command, `./tc`:

| Command | What it does |
|---|---|
| `./tc projects` | List the projects it can use |
| `./tc delegate <project> --title "..." --prompt "..."` | Create a chat there and start it |
| `./tc status` | State of each task and its last lines |
| `./tc tail <id>` / `./tc send <id> "..."` | Read or write to a task |
| `./tc diff <id>` | Files changed and diff |
| `./tc wait [ids] [--timeout s]` | Wait until tasks stop working |

## Shortcuts

| Shortcut | Action |
|---|---|
| Cmd+K | Go to a project or chat |
| Cmd+T | New chat in the current project |
| Cmd+1 to Cmd+9 | Go to chat 1 to 9 of the project |
| Cmd+Shift+[ and ] | Previous and next chat |
| Cmd+J or Ctrl+` | General terminal |
| Cmd+F | Search the conversation |
| Cmd+S | Save the file in the editor |
| Cmd+click | Open a link or file |
| Cmd+plus and Cmd+minus | Terminal text size |
| Shift+PgUp and Shift+PgDn | Scroll the history |
| Cmd+. | Stop the voice |

## Updates

The app checks when it opens and every 30 minutes, and installs new versions from the status bar. Open sessions keep working during an update.

- **Downloaded app:** follows the [releases](https://github.com/oswaldosan/oteahub/releases).
- **Built from source:** follows `master`. Each push publishes an Apple Silicon build; if it is not ready yet, or on Intel, the app compiles from source.

## Configuration

Everything is stored in `~/.oteahub/oteahub.toml`:

```toml
claude_cmd = "claude"     # binary name or path
login_shell = true        # start claude from your login shell to inherit PATH
notify = true             # macOS notifications
lang = "en"               # "en" or "es"
idle_minutes = 15         # close idle terminals, 0 = never
term_theme = "Catppuccin Mocha"
term_font = "auto"
term_size = 14.0
term_cursor = "bar"       # bar | block | underline

[[accounts]]              # add as many Claude accounts as you need
name = "work"
config_dir = "~/.claude-work"

[[gh_identities]]         # optional: commit identity per GitHub host
host = "github.com-work"
user = "your-user"
email = "you@example.com"
```

## Troubleshooting

**OTEA HUB menu > Diagnostics** copies the version, system, session service state and recent log, ready to paste into an issue. The full log is `~/.oteahub/logs/oteahub.log`.

## Development

```bash
cargo run            # debug build
cargo test           # unit tests
./install.sh         # release build, installed in ~/Applications
```

To publish a release, run `scripts/release.sh 0.3.0` on an up-to-date `master`. It sets the version, tags it and pushes; GitHub Actions builds the universal app, the DMG and the release.

To sign and notarize releases, add these repository secrets. Without them the app is signed ad hoc.

| Secret | Value |
|---|---|
| `MACOS_CERT_P12` | "Developer ID Application" certificate with its key, exported as .p12 and encoded in base64 |
| `MACOS_CERT_PASSWORD` | Password of the .p12 |
| `APPLE_ID` | Apple account email |
| `APPLE_APP_PASSWORD` | App-specific password for that account |
| `APPLE_TEAM_ID` | Developer team ID |

| Path | Contents |
|---|---|
| `src/theme.rs` | Design tokens: colors, sizes, spacing |
| `src/kit.rs` | Interface components and vector icons |
| `src/app/` | Screens, menus and dialogs |
| `src/term.rs` | Terminal emulator view |
| `src/daemon.rs` | Background service that owns the sessions |
| `src/idle.rs` | Decides which idle terminals can close |
| `src/bots.rs` | Lead bots and the `tc` command |

Embedded fonts and their licenses are listed in [`assets/FONTS-LICENSE.txt`](assets/FONTS-LICENSE.txt).

---

<p align="center">
  <img src="assets/icon.png" alt="" width="48"><br>
  Part of <strong>OTEA</strong>. OTEA HUB is an independent project and is not affiliated with Anthropic.
</p>
