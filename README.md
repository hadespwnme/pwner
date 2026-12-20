# pwner

`pwner` is a Rust command-line client and Ratatui TUI for Hack The Box. It uses the HTB Labs API to browse machines and challenges, manage machine and challenge instances, submit flags, download challenge files and VPN profiles, inspect player activity, and work with seasons and CTF events.

Use it with an account and targets you are authorized to access. `pwner` does not exploit targets or launch a local VPN process; it provides the HTB API controls and downloads the connection profile.

## Features

- Interactive terminal dashboard built with Ratatui, clickable controls, mouse support, and keyboard navigation.
- Machines: browse All, Active, and Retired; filter by status, difficulty, and OS; inspect solve counts and your separate user/root ownership status; start, stop, reset, and submit flags.
- Challenges: browse All, Active, and Retired with API pagination; filter by status, difficulty, and category; inspect descriptions; download attachments; submit flags; and manage supported Docker instances.
- Player profile, activity, global ranking, country, VIP status, blood, and certifications when the API supplies them.
- Seasons, season machine lists and leaderboards, VPN status/server switching/profile downloads, Sherlocks, Fortresses, PwnBox, and global search.
- JSON output for CLI commands, configurable response caching, and an MCP stdio server.

## Screenshots

### Machines

![pwner Machines panel](assets/screenshots/machines.png)

### Challenges

![pwner Challenges panel](assets/screenshots/challenges.png)

### Fortresses

![pwner Fortresses panel](assets/screenshots/fortresses.png)

## Download a release

Linux x86_64 release archives are attached to [GitHub Releases](https://github.com/hadespwnme/pwner/releases). Download the latest archive and checksum:

```bash
curl -LO https://github.com/hadespwnme/pwner/releases/latest/download/pwner-linux-x86_64.tar.gz
curl -LO https://github.com/hadespwnme/pwner/releases/latest/download/pwner-linux-x86_64.tar.gz.sha256
sha256sum -c pwner-linux-x86_64.tar.gz.sha256
tar -xzf pwner-linux-x86_64.tar.gz
sudo install -m 0755 pwner /usr/local/bin/pwner
```

The archive includes the executable, this README, and the MIT license. The binary is built for Linux x86_64; use the Cargo install instructions below to build on another supported platform.

## Build and install

Requirements: Rust 1.97 or newer and Cargo.

Install the latest source from GitHub:

```bash
cargo install --git https://github.com/hadespwnme/pwner.git
```

Or build the checkout:

```bash
cargo build --release
sudo install -m 0755 target/release/pwner /usr/local/bin/pwner
```

Run `pwner` without arguments to open the TUI. Run `pwner --help` or `pwner <command> --help` for all options.

## Authentication

Create an HTB App Token from [HTB account settings](https://app.hackthebox.com/account-settings), then authenticate interactively:

```bash
pwner auth login
pwner auth status
```

The token is saved in `~/.htb-cli/.token` with owner-only permissions on Unix. The directory name is kept for compatibility with existing installations. Log out and remove the saved token with:

```bash
pwner auth logout
```

CTF events use a separate token, stored in `~/.htb-cli/.ctf-token`:

```bash
pwner ctf auth login
pwner ctf auth status
```

## TUI

```bash
pwner
```

The dashboard has Machines, Challenges, Seasons, VPN, Search, PwnBox, and Fortresses panels. Click tabs and buttons with the mouse, or use the keyboard:

| Key | Action |
| --- | --- |
| `F1`–`F7`, `Tab` | Switch panels |
| `1`, `2`, `3` | Select All, Active, or Retired in Machines and Challenges |
| `←` / `→` | Move between the current panel's tabs |
| `↑` / `↓`, `j` / `k` | Move through the selected list |
| `PageUp` / `PageDown`, `[` / `]` | Previous/next Challenge page |
| `/` | Open the Machine or Challenge filter panel |
| `Space` | Toggle a filter option |
| `Enter` | Apply filters or confirm the current input |
| `Esc` | Cancel input or close a modal; in normal mode, exit |
| `q` | Exit in normal mode; remains a normal typed character during input |
| `Ctrl+C` | Exit from any mode |
| `s`, `r`, `f`, `d` | Machine spawn/stop, reset, flag entry, or relevant download action |
| `a` | Toggle focus on the full player activity list |
| `R` | Refresh the dashboard |

Machine filters are Status, Difficulty, and OS. Challenge filters are Status, Difficulty, and Category. Challenge pages load 10 records at a time; selecting a Challenge filter scans API pages in small batches and retains matching rows. Challenge attachments and VPN downloads ask for a save path. VPN download offers UDP and TCP profiles. Machine Control shows spawn/stop/reset and user/root flag controls based on machine state. Challenge Docker controls appear when the challenge supports an instance.

## CLI examples

All commands accept `--json` for JSON output and `--no-color` to disable colors. Global options include `--config <PATH>`, `--verbose`, and `--no-cache`.

### Machines

```bash
pwner machines list
pwner machines list --os linux --difficulty easy
pwner machines list --all
pwner machines info Bedside
pwner machines start Bedside
pwner machines stop Bedside
pwner machines reset Bedside
pwner machines submit Bedside 'HTB{flag_here}'
pwner machines active
pwner machines extend
pwner machines todo
pwner machines todo add Bedside
pwner machines todo remove Bedside
```

### Challenges

```bash
pwner challenges list --state active
pwner challenges list --category Web --keyword nmap --page 2
pwner challenges categories
pwner challenges info Poly
pwner challenges start Poly
pwner challenges stop Poly
pwner challenges submit 112 'HTB{flag_here}'
pwner challenges download Poly
pwner challenges writeup Poly
```

### Sherlocks

```bash
pwner sherlocks list --category DFIR
pwner sherlocks categories
pwner sherlocks info Brutus
pwner sherlocks download Brutus
pwner sherlocks tasks Brutus
pwner sherlocks submit 123 456 'answer_here'
```

### Seasons and rankings

```bash
pwner seasons list
pwner seasons rank
pwner seasons machines <season-id>
pwner seasons leaderboard <season-id>
pwner rankings users
```

### VPN

```bash
pwner vpn status
pwner vpn list
pwner vpn switch 1
pwner vpn download                 # UDP by default
pwner vpn download --protocol tcp
pwner vpn download 1 --protocol udp
```

Download saves an `.ovpn` profile; it does not connect the local machine. Install OpenVPN and run the profile yourself:

```bash
sudo openvpn --config lab-vpn-1-udp.ovpn
```

### User, search, PwnBox, and cache

```bash
pwner user me
pwner user info 1234567
pwner user activity
pwner search nmap
pwner pwnbox usage
pwner pwnbox status
pwner cache clear
```

### CTF events

Authenticate with the separate CTF token, then select an event. The selected event is saved in the config.

```bash
pwner ctf auth login
pwner ctf events
pwner ctf events --all
pwner ctf use 1434
pwner ctf info ctf-try-out-1434
pwner ctf challenges
pwner ctf challenges 1434 --difficulty easy
pwner ctf associate 31855
pwner ctf progress 31855 in-progress
pwner ctf start 31855
pwner ctf download 31855
pwner ctf submit 31855 'HTB{flag_here}'
pwner ctf stop 31855
pwner ctf scoreboard
pwner ctf solves
pwner ctf challenge-solves 31855
pwner ctf team
pwner ctf auth logout
```

Use `--event <id>` on CTF start/download/stop commands to override the saved event for that command. Team coordination commands include `associate`, `disassociate`, `team`, and `progress`.

## Configuration and cache

Optional configuration file: `~/.htb-cli/config.toml`.

```toml
output = "table" # or "json"
vpn_server = 1
no_color = false

[cache]
enabled = true
```

CLI responses are cached by default. Use `--no-cache` for a command or `pwner cache clear` to remove cached responses.

## MCP server

Run the stdio server with:

```bash
pwner --mcp-stdio
```

Example MCP client configuration:

```json
{
  "mcpServers": {
    "pwner": {
      "command": "pwner",
      "args": ["--mcp-stdio"]
    }
  }
}
```

## Benchmark

The benchmark measures repeated `pwner --help` process startup on the build host; it does not contact HTB or measure network/API latency. Reproduce it after building:

```bash
python3 benchmarks/startup.py target/release/pwner --runs 30
```

Latest Linux x86_64 WSL2 sample (30 runs, Rust 1.98.1): median **6.03 ms**, minimum **5.18 ms**, maximum **10.78 ms**, mean **6.31 ms**. See [`benchmarks/latest-linux-x86_64.txt`](benchmarks/latest-linux-x86_64.txt) for the recorded environment and result. Startup timings vary by hardware, OS, and filesystem cache.

## License and references

Licensed under the MIT License; see [LICENSE](LICENSE). The API/model/CLI implementation is adapted from [Saturate/HTB-CLI](https://github.com/Saturate/HTB-CLI). The TUI layout is inspired by [its-sarin/HTBtui](https://github.com/its-sarin/HTBtui), with filters also informed by [htbpanel](https://github.com/scmanjarrez/htbpanel).
