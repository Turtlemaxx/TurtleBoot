<div align="center">

<img src="docs/icon.png" width="112" alt="TurtleBoot icon: a turtle in a power ring">

# TurtleBoot

**All your Roblox accounts in one app, for Windows and Mac.**
Select accounts, press one game, and all of them join.

[![Release](https://img.shields.io/github/v/release/Turtlemaxx/TurtleBoot?label=release&color=a78bfa)](https://github.com/Turtlemaxx/TurtleBoot/releases/latest)
![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS-555)
![Built with](https://img.shields.io/badge/built%20with-Rust-dea584)

<a href="https://github.com/Turtlemaxx/TurtleBoot/releases/latest/download/TurtleBoot.exe"><b>Download for Windows</b></a> · <a href="https://github.com/Turtlemaxx/TurtleBoot/releases/latest/download/TurtleBoot-mac.dmg"><b>Download for Mac</b></a>

<br><br>

<img src="docs/games.png" width="820" alt="Games tab: four accounts are selected and joining DOORS">

</div>

## Features

- **Any number of accounts.** Sign in on the real Roblox page, or paste one or many cookies.
- **One press, everyone joins.** Selected accounts start one after another in the same server.
- **Any game.** Search, favorites, game links, private servers and server IDs.
- **Pick a server.** See the public servers of a game with player avatars, free spots and ping, and join one with everyone.
- **Friends.** Load the friends of one account and join them with everyone you selected. Only one account has to know them.
- **Open in website.** A small window with roblox.com, signed in as the account you picked.
- **Sort Windows.** Fits every Roblox window on one screen, as large as possible.
- **Close All.** Ends every open Roblox at once.
- **Export and import.** Move your accounts to another computer in a file that only opens with your password.
- **Keep order.** Nicknames, groups, and who is in which game.
- **Works with your launcher.** Starts through the one you have set up, or Roblox directly.

| Home | Accounts |
| --- | --- |
| <img src="docs/home.png" alt="Home tab with the last game and account status"> | <img src="docs/accounts.png" alt="Accounts tab with groups"> |

<div align="center"><img src="docs/friends.png" width="820" alt="Friends tab: who is in which game, with a button to join them with three accounts"></div>

<div align="center"><img src="docs/servers.png" width="820" alt="Server list with avatars, player count, ping and a Join button for each server"></div>

<sub>All accounts, friends and players in the pictures are made up.</sub>

## Install

**Windows 10 and 11**

1. Download `TurtleBoot.exe` from the [latest release](https://github.com/Turtlemaxx/TurtleBoot/releases/latest).
2. Put it in any folder and open it. There is nothing to install.

The exe is not signed, so Windows may warn you the first time. Signing in needs Microsoft WebView2, which Windows 11 already has.

**macOS 11 and newer, Intel and Apple chips**

1. Download `TurtleBoot-mac.dmg` from the [latest release](https://github.com/Turtlemaxx/TurtleBoot/releases/latest), open it and drag TurtleBoot to Applications.
2. Open it. macOS says it cannot check the app, because it is not signed by Apple.
3. Go to System Settings, Privacy & Security, and press **Open Anyway** at the bottom. You only do this once per version.

The Mac version is new. It is tested on GitHub's Macs with a stand-in for Roblox, but not yet with Roblox itself. Please [report](https://github.com/Turtlemaxx/TurtleBoot/issues) what does not work.

- Sort Windows needs your permission under Privacy & Security, Accessibility.
- After an update macOS may ask again whether TurtleBoot may use its keychain entry.
- Start every account from TurtleBoot. A Play button in the browser can close the open Roblox.

## Your accounts stay yours

- Sign-ins are encrypted for your user, by Windows or with a key in the keychain of your Mac. Copied to another computer, the file is useless.
- An export file is locked with your password (Argon2id, XChaCha20-Poly1305). Never send anyone the file and the password.
- TurtleBoot never sees your password. You type it on the Roblox page.
- It only talks to Roblox. No server of its own, no tracking.
- Never give anyone a cookie or an export. It opens your account without a password.

## Good to know

Roblox does not support several windows at once. TurtleBoot works around that, so a Roblox update can break it. Use it at your own risk.

On Windows it also ends the hidden Roblox process next to the clock before each start, because that would block the launch.

## Build it yourself

You need [Rust](https://rustup.rs), and the Visual Studio C++ build tools or Xcode. `tools/mac.sh` makes the Mac app.

```powershell
cargo build --release
```

`cargo test` runs everything against a stand-in for Roblox. It needs no account.

## Credits

Inspired by [Roblox Account Manager](https://github.com/ic3w0lf22/Roblox-Account-Manager), written from scratch. Font: [Geist](https://github.com/vercel/geist-font) (OFL). Icons: [Lucide](https://lucide.dev) (ISC). Interface: [egui](https://github.com/emilk/egui).

Not made by or connected to Roblox Corporation.
