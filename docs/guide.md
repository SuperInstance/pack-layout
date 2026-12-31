# pack-layout guide

## Why the layout is a named argument

NVFP4 block scales are local to 16 values. The same observe fields packed as a flat pair, as one record in a 16-wide block, as split fields, as cell groups, or as mixed `x,y,vx,vy` are different streams. `nvfp4-codec` quantizes a caller buffer. It does not name those record layouts. This crate names the layout, pads the f32 stream, and refuses a silent mixed pack.

This crate does not quantize. It does not call `nvfp4-codec`. Pad is still f32 zeros. A later codec call is the caller's job.

## Records

A record is a row of named f32 fields. For the observe sitting, fields are `x,y` or `vx,vy`, or mixed `x,y,vx,vy`. Observe names are packed in that order. Other names keep insertion order.

Every record in one call must share the same field names. A missing name, a duplicate name, or an empty field list is a refusal.

`CellGrouped` also needs a caller-supplied `cell_id` on every record. This crate does not compute a spasim cell from `x` and `y`.

## Pad

Pad uses zeros. Length after pad is a multiple of 16. A stream whose unpadded length is already a multiple of 16 keeps pad count 0. Pad slots are `Slot::Pad`. They are not record fields.

## Layouts

`Flat` concatenates the named pair across records and pads the tail. Two `x,y` records become `x0,y0,x1,y1` and then zeros. `Flat` refuses mixed `x,y,vx,vy`. That mixed pack is `MixedFullFlat`.

`RecordPad` puts one record's named fields in a 16-wide zero block. Two fields occupy slots 0 and 1. The other 14 slots are zeros. Total length is `records * 16`. A 16-block does not cross a record.

`FieldSplit` emits one stream per field, each padded to 16. Two-field records yield two streams. Mixed `x,y,vx,vy` records yield four streams. If the caller asked for `FieldSplit` and the pack would emit one mixed stream, arrange returns `LayoutError` and no streams.

`CellGrouped` groups by the caller-supplied cell id. Cells appear in first-seen tape order. Records inside a cell keep tape order. Each record's named fields are concatenated, then that cell stream is padded to 16.

`MixedFullFlat` concatenates `x,y,vx,vy` across records and pads the tail. It requires those four names.

## Success record

`Streams` names:

- `layout`
- `streams`, each with `name`, f32 `values`, `pad_count`, and `slots`
- total `pad_count`

Each field slot names the record index and the field name.

## Refusals

Unknown layout, empty records, or a non-finite field returns `LayoutError` and no streams. The crate does not fall through to `Flat`.

`arrange_named` parses the layout name. Names `Flat`, `RecordPad`, `FieldSplit`, `CellGrouped`, and `MixedFullFlat` are accepted, plus the sitting spellings `flat`, `record_pad`, `field_split`, `cell_grouped`, and `full_flat`. Any other name is `UnknownLayout`.

## What this crate does not do

It does not quantize, decode, recover dyadic bits, subtract an origin, launch a GPU kernel, or report a drift figure. A layout name is not a drift figure. A successful pad is not a reconstruction.
