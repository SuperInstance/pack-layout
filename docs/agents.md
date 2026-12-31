# pack-layout agent contract

## Call

```rust
pack_layout::arrange(records, layout) -> Result<Streams, LayoutError>
pack_layout::arrange_named(records, name) -> Result<Streams, LayoutError>
```

`layout` is `Flat`, `RecordPad`, `FieldSplit`, `CellGrouped`, or `MixedFullFlat`.

`records` are rows of named f32 fields. For the observe sitting, fields are `x,y` or `vx,vy`, or mixed `x,y,vx,vy`. `CellGrouped` needs a caller-supplied `cell_id` on every record.

This crate does not quantize. It does not call `nvfp4-codec`. Do not treat a layout name as a drift figure.

## Success

`Streams` names:

- `layout`
- `streams[].values`: f32 values after pad
- `pad_count`: total zero pad slots
- `streams[].slots`: slot map back to record and field

Pad uses zeros. Length after pad is a multiple of 16.

| Layout | Streams |
|---|---|
| `Flat` | One stream. Named pair across records, pad the tail. |
| `RecordPad` | One 16-wide stream per record. Total length is `records * 16`. |
| `FieldSplit` | One stream per field, each padded to 16. Two-field records yield two streams. |
| `CellGrouped` | One stream per cell id. Tape order within the cell, then pad to 16. |
| `MixedFullFlat` | One stream. Concatenate `x,y,vx,vy`, pad the tail. |

## Failure

A refused call returns one `LayoutError` and no streams. Do not fall through to `Flat`.

| Reason | When |
|---|---|
| `UnknownLayout` | Layout name is not one of the five named layouts. |
| `EmptyRecords` | No records were supplied. |
| `NonFinite` | A field is NaN or infinite. |
| `MixedPackOnFieldSplit` | Caller named `FieldSplit` and the pack would emit one mixed stream. |
| `MixedOnFlat` | `Flat` was asked to pack mixed `x,y,vx,vy`. |
| `MixedFullFlatNeedsFourFields` | `MixedFullFlat` did not receive `x,y,vx,vy`. |
| `MissingCellId` | `CellGrouped` record has no caller-supplied cell id. |
| `FieldMismatch` | Records do not share field names. |
| `FlatNeedsPair` | `Flat` did not receive a named pair. |
| `RecordTooWide` | `RecordPad` record has more than 16 fields. |

## Invariants

- Layout is a named argument.
- `Flat` concatenates `x,y` or `vx,vy` across records and pads the tail.
- `RecordPad` puts one record's named fields in a 16-wide zero block.
- `FieldSplit` emits one stream per field.
- `CellGrouped` groups by caller-supplied cell id.
- `MixedFullFlat` concatenates position and velocity in one stream.
- Pad uses zeros. Length after pad is a multiple of 16.
- A `FieldSplit` request does not return one mixed stream.
- This crate does not quantize.
- A layout name is not a drift figure.

## Out of scope

NVFP4 quantize (`nvfp4-codec`), origin subtract (`origin-tile`), occupancy codes (`tile-splat`), residual recovery, dyadic bit recovery, GPU launch, rate claims, and treating a layout name as a drift figure.

## Does not prove

A successful arrange does not prove that any layout recovered dyadic bits.

A successful arrange does not prove that a layout change is a better reconstruction.

A layout name is not a drift figure.

A `FieldSplit` success does not prove that a mixed pack is legal.

This crate does not prove that MXFP4 unpack works on `nvfp4-codec` 0.1.0.

This crate does not quantize and does not recover dyadic bits.
