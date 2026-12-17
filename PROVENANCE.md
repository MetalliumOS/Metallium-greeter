# Provenance

Everything in this repository is written for the Metallium-OS greeter, by its author; the table says what came from the author's other repositories.

| Source | What was taken | How |
|---|---|---|
| [Metallium-kernel](https://github.com/MetalliumOS/Metallium-kernel) (Apache-2.0 OR MIT, same author) | The greeter contract (`docs/GREETER-INTERFACE.md`), the data store's lock protocol (`proto::volume` in `libs/metallium-driver-rt`), the session service's protocol (`programs/src/bin/sessiond.rs`), the input and display driver protocols, the 5x9 bitmap font (`libs/metallium-gfx`) | Interfaces as documented; `metallium-driver-rt` and `metallium-gfx` are git dependencies |
| Eclipse-ui (the project's earlier toolkit, since removed; Apache-2.0 OR MIT, same author) | `crates/greeter-ui`: the palette and accents (`theme`), screen metrics, typefaces (`fonts`), page drawing (`metro`), the on-screen keyboard (`osk`), and the appearance setting keys with the look word (`look`, from `eclipse-proto::setting`) | Copied when the desktop moved to Metallium-window-service, so the greeter no longer depends on Eclipse-ui; changed since only in comments |
| Crockford's base 32 alphabet (public domain description) | The recovery key's character set (no I, L, O, U; look-alikes read as digits) | The idea only; the encoder and decoder are written here |
