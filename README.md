<div align="center">

<img src="docs/icon.png" width="112" alt="TurtleBoot icon: a turtle in a power ring">

# TurtleBoot

**All your Roblox accounts in one Windows app.**
Select accounts, press one game, and all of them join.

[![Release](https://img.shields.io/github/v/release/Turtlemaxx/TurtleBoot?label=release&color=a78bfa)](https://github.com/Turtlemaxx/TurtleBoot/releases/latest)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-555)
![Built with](https://img.shields.io/badge/built%20with-Rust-dea584)

<a href="https://github.com/Turtlemaxx/TurtleBoot/releases/latest"><b>Download for Windows</b></a>

<br><br>

<img src="docs/games.png" width="820" alt="Games tab: four accounts are selected and joining DOORS">

</div>

## Features

- **Any number of accounts.** Sign in on the real Roblox page, or paste one or many cookies.
- **One press, everyone joins.** Selected accounts start one after another in the same server.
- **Any game.** Search, favorites, game links, private servers and server IDs.
- **Pick a server.** See the public servers of a game with player avatars, free spots and ping, and join one with everyone.
- **Sort Windows.** Fits every Roblox window on one screen, as large as possible.
- **Close All.** Ends every open Roblox at once.
- **Keep order.** Nicknames, groups, and who is in which game.
- **Works with your launcher.** Starts through the one you have set up, or Roblox directly.

| Home | Accounts |
| --- | --- |
| <img src="docs/home.png" alt="Home tab with the last game and account status"> | <img src="docs/accounts.png" alt="Accounts tab with groups"> |

<div align="center"><img src="docs/servers.png" width="820" alt="Server list with avatars, player count, ping and a Join button for each server"></div>

<sub>All accounts and players in the pictures are made up.</sub>

## Install

1. Download `TurtleBoot.exe` from the [latest release](https://github.com/Turtlemaxx/TurtleBoot/releases/latest).
2. Put it in any folder and open it. There is nothing to install.

The exe is not signed, so Windows may warn you the first time. Signing in needs Microsoft WebView2, which Windows 11 already has.

## Your accounts stay yours

- Sign-ins are encrypted by Windows for your user. Copied to another PC, the file is useless.
- TurtleBoot never sees your password. You type it on the Roblox page.
- It only talks to Roblox. No server of its own, no tracking.
- Never give anyone a cookie. It opens your account without a password.

## Good to know

Roblox does not support several windows at once. TurtleBoot works around that, so a Roblox update can break it. Use it at your own risk.

Before each start it also ends the hidden Roblox process next to the clock, because that would block the launch.

## Build it yourself

You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```powershell
cargo build --release
```

`cargo test` runs everything against a stand-in for Roblox. It needs no account.

## Credits

Inspired by [Roblox Account Manager](https://github.com/ic3w0lf22/Roblox-Account-Manager), written from scratch. Font: [Geist](https://github.com/vercel/geist-font) (OFL). Icons: [Lucide](https://lucide.dev) (ISC). Interface: [egui](https://github.com/emilk/egui).

Not made by or connected to Roblox Corporation.
