# Metallium-greeter

[![CI](https://github.com/MetalliumOS/Metallium-greeter/actions/workflows/ci.yml/badge.svg)](https://github.com/MetalliumOS/Metallium-greeter/actions/workflows/ci.yml)

> Part of [MetalliumOS](https://github.com/MetalliumOS). To build the whole system from one clone: `git clone --recursive https://github.com/MetalliumOS/MetalliumOS`.

The greeter for [MetalliumOS](https://github.com/MetalliumOS/Metallium-kernel): the screen shown before a session starts. It unlocks the encrypted data volume, sets up the
first account on a new machine, logs users in, and replaces a forgotten passphrase with the recovery key.

## Screenshots

Captured from QEMU `virt` at 1024×768, on the system as it boots today. The last screen shows the look of whoever logged in last: their theme, accent and text size, kept by the session service because their own settings are sealed until they log in.

<table>
<tr><td align="center"><img src="docs/images/greeter-setup.png" width="300"><br><sub>First boot: make the administrator</sub></td><td align="center"><img src="docs/images/greeter-login.png" width="300"><br><sub>Log in</sub></td><td align="center"><img src="docs/images/greeter-personalised.png" width="300"><br><sub>In the last user's look (here: light theme)</sub></td></tr>
</table>

| Crate | What it is | State |
|---|---|---|
| `crates/greeter-core` | The screens as a state machine: keys in, a description of the screen out, and a `Backend` trait for what the system does (unlock, make an account, log in, recover). No system calls, no drawing | done, host-tested (21 tests) |
| `crates/greeter-ui` | What the greeter draws with: palette and accents, screen metrics, IBM Plex typefaces, page drawing, the system's on-screen keyboard in the greeter's picture, and the packed look word the session service keeps for the login screen. No system calls | done, host-tested |
| `crates/metallium-greeter-boot` | The OS side of the greeter contract (`Metallium-kernel docs/GREETER-INTERFACE.md`): `metallium_greeter_run`. Draws with the `greeter-ui` crate's fonts, palette and keyboard and the last user's look, reads the keyboard driver, talks to the data store and the session service | done, tested end to end under QEMU |

## The screens
* **Unlock**: the data volume is encrypted and locked (a machine whose own secret does not open it): type its passphrase.
* **Welcome** (first boot, no accounts): user name, passphrase (at least 8 characters), again. Makes the **administrator** and shows the **recovery key** once: 26 characters in groups of
  four, to be written on paper. Enter goes on. Nothing keeps the key: it is the only way back into the account's files if the
  passphrase is forgotten.
* **Log in**: user name, passphrase. A wrong name and a wrong passphrase give the same answer. A user who already has a session on another terminal is told so.
* **Recovery** (Ctrl+R on the login screen): user name, recovery key (case, dashes and spaces do not matter; `O` reads as `0`, `I` and `L` as `1`), a new passphrase twice.
* **Damaged volume**: an encrypted volume whose store does not read is never formatted over; the screen says so and stops.

## Look and input
It is drawn with the look of whoever logged in last: their accent, light or dark theme, high contrast and text size. Their own settings are sealed with their files until they log in, so their desktop gives these four values to the session service (`LOOK`, Metallium-kernel `sessiond`), which keeps them in `/data/looks`, and the greeter asks for them (`LAST`, then `LOOK_OF`). With nobody yet it uses what a new account has (dark, the first accent, Large). The text is one size smaller on a screen whose fields would otherwise run into the keyboard (`touch::Layout::fitting`). The greeter has one look on every machine (flat colour on black, IBM Plex type, flat squares, accent colour for what is focused or pressed); its palette, typefaces
and page drawing are the `greeter-ui` crate here, and the four look values are packed as `greeter_ui::look` says. The on-screen keyboard is the system's one
(`metallium_window::keyboard` of Metallium-window-service: letters, symbols, more symbols, every printable ASCII character), the same keys and look as the lock screen and the apps
type with; `greeter_ui::osk` draws it in the greeter's own picture, so a passphrase never passes through another program. Fields and buttons are tappable or clickable; a hardware keyboard works as well. The layout and tap handling are `greeter-core::touch` (host-tested); `metallium-greeter-boot` only draws
the rectangles and feeds pointer events in. Secrets are still never drawn. The log-in screen has **Forgot my passphrase** and **Switch user**; Switch user brings the next terminal's login
to the front (`INPUT_SWITCH` of the input driver) and leaves every session as it is.

## Building into MetalliumOS
```sh
cd ../Metallium-kernel
make run-window GREETER=../Metallium-greeter        # or any target that builds the user image; combine with DESKTOP=
make greeter-test GREETER=../Metallium-greeter      # the end-to-end test under QEMU
```
`make greeter-lib` builds this repository's `metallium-greeter-boot` for the OS target with the OS's own `metallium-driver-rt` and `metallium-gfx` patched in. The `log-key` feature
(used only by the test) prints a new account's recovery key on the console so a harness that cannot read the screen can type it back: **never build an image with it**.

```sh
cargo test -p greeter-core        # the host tests
cargo clippy --workspace --all-targets
```

## Automatic login (development only)
`METALLIUM_AUTOLOGIN=name:passphrase` in the build's environment makes the greeter type the account in itself, as a person would (create it on a machine with no accounts, pass the recovery key
screen, log in). For the phone, which boots from RAM and forgets its accounts, so nobody has to log in on every boot. The pair is stored in the image: never build with it for an image that is given to anyone.

## Notes
* The session service (`sessiond`) is part of the interactive boot (`make run-window GREETER=...`): the greeter makes accounts and logs users in through it, and the first
  login starts the session. See `Metallium-kernel docs/MULTIUSER-PLAN.md` for how sessions, terminals and per-user encryption fit together.
* Where each part comes from: `PROVENANCE.md`.

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.
