# neoteletext-renderer-regis

A renderer for DEC ReGIS, the vector graphics language of the VT125, VT240,
VT330 and VT340 terminals, written from scratch in Rust. It is the third
NeoTeletext renderer, beside the World System Teletext engine and the
NAPLPS renderer.

Bytes go in; colour-map addresses come out on a 960 by 540 screen of
sixteen colours that the caller owns: NeoTeletext's own screen (DEC-7789),
wider than the VT340's 800 by 480, whose top-left corner it matches at
default addressing. The library (`crates/regis`) is
`no_std`, uses no other crate, does no input or output and no floating
point.

```sh
cargo run --release -p regis-render -- picture.regis picture.png
cargo run --release -p regis-minify -- picture.regis shorter.regis
cargo run --release -p regis-render -- convert --report report.txt vt340.regis widened.regis
```

`regis-render convert` (the library's `regis::widen`) converts a picture
drawn for the VT340's 800 by 480 screen to the 960 by 540 one through
ReGIS's own display addressing: `S(A[-27,0][825,479])` at its start, its
own addressing composed with it, and the 30-pixel side bands cleared at
its end (DEC-7792 items 1 to 5). It refuses, for re-authoring, numbered
drawings, scrolling, a macrograph that sets addressing or scrolls, and a
picture the renderer stops at its work limit.

`regis-minify` (`crates/regis-minify`) rewrites ReGIS shorter without
changing what it draws, and proves it by drawing both.

- `docs/guide.html`: how to use the library and the tool.
- `docs/reference.html`: every command, limit and difference from a VT340.
- `docs/integration-browser.html`, `docs/integration-server.html`: the plans
  for the NeoTeletext browser and server. Nothing in them is built.
- `scripts/check.sh commit|push|full`: the local gate.
- `SOLVEDSECURITYISSUES/`, `UNSOLVEDSECURITYISSUES/`: the security record.

Requirements and decisions are kept in rdm, not in files.
