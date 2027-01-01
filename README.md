# pack-layout

[Source](https://github.com/SuperInstance/pack-layout) · [API docs](https://docs.rs/pack-layout) · [crates.io](https://crates.io/crates/pack-layout)

`pack-layout` names the NVFP4 field and record layout of an f32 stream, pads that stream, and refuses a silent mixed pack.

This crate does not quantize. It does not call `nvfp4-codec`. It does not recover dyadic bits. A layout name is not a drift figure.

Library name: `pack_layout`. This is an independent crate. There is no workspace manifest.

## Install

```sh
cargo add pack-layout
```

To run the tests from a clone:

```sh
cargo test
```

## Level 1 — arrange a named pair

```rust
use pack_layout::{arrange, Layout, Record};

let records = [Record::xy(1.0, 2.0), Record::xy(3.0, 4.0)];
let flat = arrange(&records, Layout::Flat).unwrap();
assert_eq!(flat.streams.len(), 1);
assert_eq!(flat.pad_count, 12);

let split = arrange(&records, Layout::FieldSplit).unwrap();
assert_eq!(split.streams.len(), 2);
```

`Flat` concatenates the named pair across records and pads the tail with zeros. `FieldSplit` emits one stream per field. A `FieldSplit` request that would emit one mixed stream is `LayoutError` and no streams.

## Level 2 — five named layouts

| Layout | Pack |
|---|---|
| `Flat` | Named pair across records, pad the tail. |
| `RecordPad` | One record's named fields in a 16-wide zero block. Length is `records * 16`. |
| `FieldSplit` | One stream per field, each padded to 16. |
| `CellGrouped` | Group by a caller-supplied cell id, tape order within the cell, pad that cell stream to 16. |
| `MixedFullFlat` | Concatenate `x,y,vx,vy` and pad the tail. |

Records are rows of named f32 fields. For the observe sitting, fields are `x,y` or `vx,vy`, or mixed `x,y,vx,vy`. Success names the layout, the f32 values, the pad count, and a slot map back to record and field. Length after pad is a multiple of 16.

## Level 3 — refusals

Unknown layout, empty records, or a non-finite field is an error and no streams. A refusal does not fall through to `Flat`. `Flat` refuses mixed `x,y,vx,vy`; that pack is `MixedFullFlat`.

## Level 4 — what a pass does not prove

A successful arrange does not prove that any layout recovered dyadic bits. It does not prove that a layout change is a better reconstruction. A layout name is not a drift figure. This crate does not quantize.

Read [docs/guide.md](docs/guide.md) for the pack rules and [docs/agents.md](docs/agents.md) for the call contract.

## Related crates

- [`nvfp4-codec`](https://crates.io/crates/nvfp4-codec): does the NVFP4 quantizing this crate does not
- [`tile-splat`](https://crates.io/crates/tile-splat): builds tiles in the matching GPU shape

## License

MIT OR Apache-2.0.
