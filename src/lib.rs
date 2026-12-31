//! Name the NVFP4 field and record layout of an f32 stream, pad it, and
//! refuse a silent mixed pack.
//!
//! This crate does not quantize and does not call `nvfp4-codec`. It does
//! not recover dyadic bits. A layout name is not a drift figure.
//!
//! ```
//! use pack_layout::{arrange, Layout, Record};
//!
//! let records = [
//!     Record::xy(1.0, 2.0),
//!     Record::xy(3.0, 4.0),
//! ];
//! let flat = arrange(&records, Layout::Flat).unwrap();
//! assert_eq!(flat.streams.len(), 1);
//! assert_eq!(flat.streams[0].values.len() % 16, 0);
//!
//! let split = arrange(&records, Layout::FieldSplit).unwrap();
//! assert_eq!(split.streams.len(), 2);
//! ```

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;

/// NVFP4 block width. Length after pad is a multiple of this value.
pub const BLOCK: usize = 16;

/// Named packing layout. The name is an argument. It is not inferred.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layout {
    /// Concatenate the named pair across records and pad the tail.
    Flat,
    /// Put one record's named fields in a 16-wide zero block.
    RecordPad,
    /// Emit one stream per field, each padded to 16.
    FieldSplit,
    /// Group by a caller-supplied cell id, tape order within the cell,
    /// then pad that cell stream to 16.
    CellGrouped,
    /// Concatenate `x,y,vx,vy` across records and pad the tail.
    MixedFullFlat,
}

impl Layout {
    /// Parse a layout name. Unknown names are an error. They do not fall
    /// through to [`Layout::Flat`].
    pub fn from_name(name: &str) -> Result<Self, LayoutError> {
        match name {
            "Flat" | "flat" => Ok(Self::Flat),
            "RecordPad" | "record_pad" | "record-pad" => Ok(Self::RecordPad),
            "FieldSplit" | "field_split" | "field-split" => Ok(Self::FieldSplit),
            "CellGrouped" | "cell_grouped" | "cell-grouped" => Ok(Self::CellGrouped),
            "MixedFullFlat" | "mixed_full_flat" | "mixed-full-flat" | "full_flat" => {
                Ok(Self::MixedFullFlat)
            }
            other => Err(LayoutError::UnknownLayout {
                name: other.to_string(),
            }),
        }
    }

    /// Canonical layout name used in [`Streams`].
    pub fn name(self) -> &'static str {
        match self {
            Self::Flat => "Flat",
            Self::RecordPad => "RecordPad",
            Self::FieldSplit => "FieldSplit",
            Self::CellGrouped => "CellGrouped",
            Self::MixedFullFlat => "MixedFullFlat",
        }
    }
}

impl fmt::Display for Layout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// One named f32 field.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedValue {
    /// Field name. Observe sitting names are `x`, `y`, `vx`, and `vy`.
    pub name: String,
    /// Finite f32 value.
    pub value: f32,
}

/// One row of named f32 fields.
///
/// For the observe sitting, fields are `x,y` or `vx,vy`, or mixed
/// `x,y,vx,vy`. [`Layout::CellGrouped`] also needs a caller-supplied
/// `cell_id`.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    fields: Vec<NamedValue>,
    cell_id: Option<i64>,
}

impl Record {
    /// Build a record from named fields. Field order is the insertion order
    /// unless the names are the observe sitting names, which are ordered
    /// `x`, `y`, `vx`, `vy`.
    pub fn from_fields(fields: Vec<NamedValue>) -> Self {
        Self {
            fields,
            cell_id: None,
        }
    }

    /// Position pair `x,y`.
    pub fn xy(x: f32, y: f32) -> Self {
        Self::from_fields(vec![
            NamedValue {
                name: "x".to_string(),
                value: x,
            },
            NamedValue {
                name: "y".to_string(),
                value: y,
            },
        ])
    }

    /// Velocity pair `vx,vy`.
    pub fn vxvy(vx: f32, vy: f32) -> Self {
        Self::from_fields(vec![
            NamedValue {
                name: "vx".to_string(),
                value: vx,
            },
            NamedValue {
                name: "vy".to_string(),
                value: vy,
            },
        ])
    }

    /// Mixed observe row `x,y,vx,vy`.
    pub fn observe(x: f32, y: f32, vx: f32, vy: f32) -> Self {
        Self::from_fields(vec![
            NamedValue {
                name: "x".to_string(),
                value: x,
            },
            NamedValue {
                name: "y".to_string(),
                value: y,
            },
            NamedValue {
                name: "vx".to_string(),
                value: vx,
            },
            NamedValue {
                name: "vy".to_string(),
                value: vy,
            },
        ])
    }

    /// Attach the caller-supplied cell id used by [`Layout::CellGrouped`].
    pub fn with_cell_id(mut self, cell_id: i64) -> Self {
        self.cell_id = Some(cell_id);
        self
    }

    /// Named fields in stored order.
    pub fn fields(&self) -> &[NamedValue] {
        &self.fields
    }

    /// Caller-supplied cell id, if any.
    pub fn cell_id(&self) -> Option<i64> {
        self.cell_id
    }
}

/// One slot in a padded stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slot {
    /// A named field from one input record.
    Field {
        /// Zero-based record index in the input tape.
        record: usize,
        /// Field name.
        field: String,
    },
    /// A zero pad slot. Pad is not a record field.
    Pad,
}

/// One padded f32 stream.
#[derive(Clone, Debug, PartialEq)]
pub struct Stream {
    /// Stream name: layout name, field name, `record:N`, or `cell:ID`.
    pub name: String,
    /// f32 values after pad. Length is a multiple of [`BLOCK`].
    pub values: Vec<f32>,
    /// Number of zero pad slots in this stream.
    pub pad_count: usize,
    /// Slot map back to record and field. Same length as `values`.
    pub slots: Vec<Slot>,
}

/// Successful arrange result.
///
/// Names the layout, the f32 values, the pad count, and the slot map back
/// to record and field.
#[derive(Clone, Debug, PartialEq)]
pub struct Streams {
    /// Layout that produced these streams.
    pub layout: Layout,
    /// One or more padded streams.
    pub streams: Vec<Stream>,
    /// Total zero pad slots across all streams.
    pub pad_count: usize,
}

impl Streams {
    /// Sum of stream lengths after pad.
    pub fn total_len(&self) -> usize {
        self.streams.iter().map(|s| s.values.len()).sum()
    }
}

/// Why arrange refused. A refusal returns no streams.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutError {
    /// Layout name is not one of the five named layouts.
    UnknownLayout { name: String },
    /// No records were supplied.
    EmptyRecords,
    /// A field value was NaN or infinite.
    NonFinite { record: usize, field: String },
    /// Caller asked for [`Layout::FieldSplit`] and the pack would mix fields
    /// in one stream.
    MixedPackOnFieldSplit,
    /// A required field is missing.
    MissingField { record: usize, field: String },
    /// Records do not share the same field names.
    FieldMismatch { record: usize },
    /// A record has no named fields.
    EmptyFields { record: usize },
    /// A field name is empty or duplicated on one record.
    BadFieldName { record: usize, field: String },
    /// [`Layout::Flat`] was asked to pack mixed `x,y,vx,vy`. Use
    /// [`Layout::MixedFullFlat`].
    MixedOnFlat,
    /// [`Layout::MixedFullFlat`] requires `x`, `y`, `vx`, and `vy`.
    MixedFullFlatNeedsFourFields,
    /// [`Layout::Flat`] requires a named pair.
    FlatNeedsPair { fields: usize },
    /// [`Layout::CellGrouped`] needs a caller-supplied cell id on every record.
    MissingCellId { record: usize },
    /// [`Layout::RecordPad`] cannot place more than 16 fields in one block.
    RecordTooWide { record: usize, fields: usize },
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownLayout { name } => write!(f, "unknown layout: {name}"),
            Self::EmptyRecords => write!(f, "empty records"),
            Self::NonFinite { record, field } => {
                write!(f, "non-finite field {field} on record {record}")
            }
            Self::MixedPackOnFieldSplit => {
                write!(f, "FieldSplit refused a mixed pack")
            }
            Self::MissingField { record, field } => {
                write!(f, "record {record} missing field {field}")
            }
            Self::FieldMismatch { record } => {
                write!(f, "record {record} field names do not match")
            }
            Self::EmptyFields { record } => write!(f, "record {record} has no fields"),
            Self::BadFieldName { record, field } => {
                write!(f, "record {record} bad field name {field:?}")
            }
            Self::MixedOnFlat => {
                write!(f, "Flat refused mixed x,y,vx,vy; use MixedFullFlat")
            }
            Self::MixedFullFlatNeedsFourFields => {
                write!(f, "MixedFullFlat requires fields x,y,vx,vy")
            }
            Self::FlatNeedsPair { fields } => {
                write!(f, "Flat requires a named pair, got {fields} fields")
            }
            Self::MissingCellId { record } => {
                write!(f, "record {record} missing cell id")
            }
            Self::RecordTooWide { record, fields } => {
                write!(
                    f,
                    "record {record} has {fields} fields; RecordPad block is 16"
                )
            }
        }
    }
}

impl std::error::Error for LayoutError {}

const OBSERVE_ORDER: [&str; 4] = ["x", "y", "vx", "vy"];

/// Arrange named f32 records under a named layout.
///
/// Success names the layout, the f32 values, the pad count, and the slot
/// map. Pad uses zeros. Length after pad is a multiple of 16.
///
/// Unknown layout is handled by [`arrange_named`]. Empty records, a
/// non-finite field, or a mixed pack when the caller named
/// [`Layout::FieldSplit`] return [`LayoutError`] and no streams. A refusal
/// does not fall through to [`Layout::Flat`].
pub fn arrange(records: &[Record], layout: Layout) -> Result<Streams, LayoutError> {
    let prepared = prepare(records)?;
    let streams = match layout {
        Layout::Flat => arrange_flat(&prepared)?,
        Layout::RecordPad => arrange_record_pad(&prepared)?,
        Layout::FieldSplit => arrange_field_split(&prepared)?,
        Layout::CellGrouped => arrange_cell_grouped(&prepared)?,
        Layout::MixedFullFlat => arrange_mixed_full_flat(&prepared)?,
    };
    if layout == Layout::FieldSplit {
        refuse_mixed_field_split(&prepared, &streams)?;
    }
    let pad_count = streams.iter().map(|s| s.pad_count).sum();
    Ok(Streams {
        layout,
        streams,
        pad_count,
    })
}

/// Parse a layout name, then [`arrange`]. An unknown name is an error and
/// does not fall through to [`Layout::Flat`].
pub fn arrange_named(records: &[Record], name: &str) -> Result<Streams, LayoutError> {
    let layout = Layout::from_name(name)?;
    arrange(records, layout)
}

struct PreparedRecord {
    values: BTreeMap<String, f32>,
    order: Vec<String>,
    cell_id: Option<i64>,
}

fn prepare(records: &[Record]) -> Result<Vec<PreparedRecord>, LayoutError> {
    if records.is_empty() {
        return Err(LayoutError::EmptyRecords);
    }
    let mut prepared = Vec::with_capacity(records.len());
    let mut expected: Option<Vec<String>> = None;
    for (index, record) in records.iter().enumerate() {
        if record.fields.is_empty() {
            return Err(LayoutError::EmptyFields { record: index });
        }
        let mut values = BTreeMap::new();
        let mut names = Vec::with_capacity(record.fields.len());
        for field in &record.fields {
            if field.name.is_empty() {
                return Err(LayoutError::BadFieldName {
                    record: index,
                    field: field.name.clone(),
                });
            }
            if !field.value.is_finite() {
                return Err(LayoutError::NonFinite {
                    record: index,
                    field: field.name.clone(),
                });
            }
            if values.insert(field.name.clone(), field.value).is_some() {
                return Err(LayoutError::BadFieldName {
                    record: index,
                    field: field.name.clone(),
                });
            }
            names.push(field.name.clone());
        }
        let order = canonical_order(&names);
        match &expected {
            None => expected = Some(order.clone()),
            Some(want) => {
                if want.len() != order.len() || want.iter().any(|n| !values.contains_key(n)) {
                    return Err(LayoutError::FieldMismatch { record: index });
                }
            }
        }
        prepared.push(PreparedRecord {
            values,
            order,
            cell_id: record.cell_id,
        });
    }
    Ok(prepared)
}

fn canonical_order(names: &[String]) -> Vec<String> {
    let observe: Vec<String> = OBSERVE_ORDER
        .iter()
        .filter(|name| names.iter().any(|n| n == *name))
        .map(|name| (*name).to_string())
        .collect();
    if observe.len() == names.len() {
        observe
    } else {
        names.to_vec()
    }
}

fn field_names(prepared: &[PreparedRecord]) -> &[String] {
    &prepared[0].order
}

fn is_named_pair(names: &[String]) -> bool {
    names.len() == 2
}

fn is_mixed_full(names: &[String]) -> bool {
    names.len() == 4 && names[0] == "x" && names[1] == "y" && names[2] == "vx" && names[3] == "vy"
}

fn arrange_flat(prepared: &[PreparedRecord]) -> Result<Vec<Stream>, LayoutError> {
    let names = field_names(prepared);
    if is_mixed_full(names) {
        return Err(LayoutError::MixedOnFlat);
    }
    if !is_named_pair(names) {
        return Err(LayoutError::FlatNeedsPair {
            fields: names.len(),
        });
    }
    Ok(vec![concat_records(prepared, names, "Flat")?])
}

fn arrange_record_pad(prepared: &[PreparedRecord]) -> Result<Vec<Stream>, LayoutError> {
    let names = field_names(prepared);
    if names.len() > BLOCK {
        return Err(LayoutError::RecordTooWide {
            record: 0,
            fields: names.len(),
        });
    }
    let mut streams = Vec::with_capacity(prepared.len());
    for (index, record) in prepared.iter().enumerate() {
        if record.order.len() > BLOCK {
            return Err(LayoutError::RecordTooWide {
                record: index,
                fields: record.order.len(),
            });
        }
        let mut values = Vec::with_capacity(BLOCK);
        let mut slots = Vec::with_capacity(BLOCK);
        for name in names {
            values.push(record.values[name]);
            slots.push(Slot::Field {
                record: index,
                field: name.clone(),
            });
        }
        let pad_count = BLOCK - values.len();
        values.resize(BLOCK, 0.0);
        slots.resize(BLOCK, Slot::Pad);
        streams.push(Stream {
            name: format!("record:{index}"),
            values,
            pad_count,
            slots,
        });
    }
    Ok(streams)
}

fn arrange_field_split(prepared: &[PreparedRecord]) -> Result<Vec<Stream>, LayoutError> {
    let names = field_names(prepared);
    let mut streams = Vec::with_capacity(names.len());
    for name in names {
        let mut values = Vec::with_capacity(prepared.len());
        let mut slots = Vec::with_capacity(prepared.len());
        for (index, record) in prepared.iter().enumerate() {
            values.push(record.values[name]);
            slots.push(Slot::Field {
                record: index,
                field: name.clone(),
            });
        }
        streams.push(pad_stream(name.clone(), values, slots));
    }
    Ok(streams)
}

fn arrange_cell_grouped(prepared: &[PreparedRecord]) -> Result<Vec<Stream>, LayoutError> {
    let names = field_names(prepared);
    let mut groups: Vec<(i64, Vec<usize>)> = Vec::new();
    for (index, record) in prepared.iter().enumerate() {
        let Some(cell_id) = record.cell_id else {
            return Err(LayoutError::MissingCellId { record: index });
        };
        if let Some((_, idxs)) = groups.iter_mut().find(|(id, _)| *id == cell_id) {
            idxs.push(index);
        } else {
            groups.push((cell_id, vec![index]));
        }
    }
    let mut streams = Vec::with_capacity(groups.len());
    for (cell_id, idxs) in groups {
        let mut values = Vec::new();
        let mut slots = Vec::new();
        for index in idxs {
            let record = &prepared[index];
            for name in names {
                values.push(record.values[name]);
                slots.push(Slot::Field {
                    record: index,
                    field: name.clone(),
                });
            }
        }
        streams.push(pad_stream(format!("cell:{cell_id}"), values, slots));
    }
    Ok(streams)
}

fn arrange_mixed_full_flat(prepared: &[PreparedRecord]) -> Result<Vec<Stream>, LayoutError> {
    let names = field_names(prepared);
    if !is_mixed_full(names) {
        return Err(LayoutError::MixedFullFlatNeedsFourFields);
    }
    for (index, record) in prepared.iter().enumerate() {
        for name in OBSERVE_ORDER {
            if !record.values.contains_key(name) {
                return Err(LayoutError::MissingField {
                    record: index,
                    field: name.to_string(),
                });
            }
        }
    }
    Ok(vec![concat_records(prepared, names, "MixedFullFlat")?])
}

fn concat_records(
    prepared: &[PreparedRecord],
    names: &[String],
    stream_name: &str,
) -> Result<Stream, LayoutError> {
    let mut values = Vec::with_capacity(prepared.len() * names.len());
    let mut slots = Vec::with_capacity(prepared.len() * names.len());
    for (index, record) in prepared.iter().enumerate() {
        for name in names {
            let Some(value) = record.values.get(name) else {
                return Err(LayoutError::MissingField {
                    record: index,
                    field: name.clone(),
                });
            };
            values.push(*value);
            slots.push(Slot::Field {
                record: index,
                field: name.clone(),
            });
        }
    }
    Ok(pad_stream(stream_name.to_string(), values, slots))
}

fn pad_stream(name: String, mut values: Vec<f32>, mut slots: Vec<Slot>) -> Stream {
    let pad_count = if values.len() % BLOCK == 0 {
        0
    } else {
        BLOCK - (values.len() % BLOCK)
    };
    values.resize(values.len() + pad_count, 0.0);
    slots.resize(slots.len() + pad_count, Slot::Pad);
    Stream {
        name,
        values,
        pad_count,
        slots,
    }
}

fn refuse_mixed_field_split(
    prepared: &[PreparedRecord],
    streams: &[Stream],
) -> Result<(), LayoutError> {
    let names = field_names(prepared);
    if names.len() > 1 && streams.len() == 1 {
        return Err(LayoutError::MixedPackOnFieldSplit);
    }
    if streams.len() != names.len() {
        return Err(LayoutError::MixedPackOnFieldSplit);
    }
    for stream in streams {
        let mut seen: Option<&str> = None;
        for slot in &stream.slots {
            if let Slot::Field { field, .. } = slot {
                match seen {
                    None => seen = Some(field.as_str()),
                    Some(name) if name != field.as_str() => {
                        return Err(LayoutError::MixedPackOnFieldSplit);
                    }
                    Some(_) => {}
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_xy() -> Vec<Record> {
        vec![Record::xy(1.0, 2.0), Record::xy(3.0, 4.0)]
    }

    #[test]
    fn flat_of_two_field_records_yields_one_stream() {
        let streams = arrange(&two_xy(), Layout::Flat).unwrap();
        assert_eq!(streams.layout, Layout::Flat);
        assert_eq!(streams.streams.len(), 1);
        assert_eq!(streams.streams[0].values.len() % BLOCK, 0);
    }

    #[test]
    fn field_split_of_two_field_records_yields_two_streams() {
        let streams = arrange(&two_xy(), Layout::FieldSplit).unwrap();
        assert_eq!(streams.layout, Layout::FieldSplit);
        assert_eq!(streams.streams.len(), 2);
        assert_ne!(
            streams.streams.len(),
            1,
            "a FieldSplit request that returns one mixed stream fails the test"
        );
    }

    #[test]
    fn field_split_mixed_stream_is_refused() {
        let mixed = vec![Stream {
            name: "mixed".to_string(),
            values: vec![1.0, 2.0, 3.0, 4.0],
            pad_count: 0,
            slots: vec![
                Slot::Field {
                    record: 0,
                    field: "x".to_string(),
                },
                Slot::Field {
                    record: 0,
                    field: "y".to_string(),
                },
                Slot::Field {
                    record: 1,
                    field: "x".to_string(),
                },
                Slot::Field {
                    record: 1,
                    field: "y".to_string(),
                },
            ],
        }];
        let prepared = prepare(&two_xy()).unwrap();
        let err = refuse_mixed_field_split(&prepared, &mixed).unwrap_err();
        assert_eq!(err, LayoutError::MixedPackOnFieldSplit);
    }

    #[test]
    fn record_pad_length_is_records_times_16() {
        let records = two_xy();
        let streams = arrange(&records, Layout::RecordPad).unwrap();
        assert_eq!(streams.total_len(), records.len() * BLOCK);
        for stream in &streams.streams {
            assert_eq!(stream.values.len(), BLOCK);
        }
    }

    #[test]
    fn non_finite_field_refuses() {
        let records = vec![Record::xy(1.0, f32::NAN)];
        let err = arrange(&records, Layout::Flat).unwrap_err();
        assert!(matches!(err, LayoutError::NonFinite { .. }));
        let inf = vec![Record::xy(f32::INFINITY, 2.0)];
        assert!(matches!(
            arrange(&inf, Layout::FieldSplit).unwrap_err(),
            LayoutError::NonFinite { .. }
        ));
    }

    #[test]
    fn tiny_fixture_pad_count() {
        let streams = arrange(&two_xy(), Layout::Flat).unwrap();
        assert_eq!(streams.streams[0].values[..4], [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(streams.pad_count, 12);
        assert_eq!(streams.streams[0].values.len(), 16);
        assert!(streams.streams[0].values[4..].iter().all(|v| *v == 0.0));
    }

    #[test]
    fn empty_records_refuse() {
        let err = arrange(&[], Layout::Flat).unwrap_err();
        assert_eq!(err, LayoutError::EmptyRecords);
    }

    #[test]
    fn unknown_layout_does_not_fall_through_to_flat() {
        let err = arrange_named(&two_xy(), "sideways").unwrap_err();
        assert!(matches!(err, LayoutError::UnknownLayout { .. }));
    }

    #[test]
    fn mixed_full_flat_concatenates_xyvxvy() {
        let records = vec![
            Record::observe(1.0, 2.0, 3.0, 4.0),
            Record::observe(5.0, 6.0, 7.0, 8.0),
        ];
        let streams = arrange(&records, Layout::MixedFullFlat).unwrap();
        assert_eq!(streams.streams.len(), 1);
        assert_eq!(
            streams.streams[0].values[..8],
            [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]
        );
        assert_eq!(streams.pad_count, 8);
    }

    #[test]
    fn flat_refuses_mixed_records() {
        let records = vec![Record::observe(1.0, 2.0, 3.0, 4.0)];
        let err = arrange(&records, Layout::Flat).unwrap_err();
        assert_eq!(err, LayoutError::MixedOnFlat);
    }

    #[test]
    fn cell_grouped_keeps_tape_order_within_cell() {
        let records = vec![
            Record::xy(1.0, 2.0).with_cell_id(7),
            Record::xy(3.0, 4.0).with_cell_id(3),
            Record::xy(5.0, 6.0).with_cell_id(7),
        ];
        let streams = arrange(&records, Layout::CellGrouped).unwrap();
        assert_eq!(streams.streams.len(), 2);
        assert_eq!(streams.streams[0].name, "cell:7");
        assert_eq!(streams.streams[0].values[..4], [1.0, 2.0, 5.0, 6.0]);
        assert_eq!(streams.streams[1].name, "cell:3");
        assert_eq!(streams.streams[1].values[..2], [3.0, 4.0]);
        assert_eq!(streams.streams[0].values.len() % BLOCK, 0);
        assert_eq!(streams.streams[1].values.len() % BLOCK, 0);
    }

    #[test]
    fn slot_map_names_record_and_field() {
        let streams = arrange(&two_xy(), Layout::Flat).unwrap();
        assert_eq!(
            streams.streams[0].slots[0],
            Slot::Field {
                record: 0,
                field: "x".to_string()
            }
        );
        assert_eq!(
            streams.streams[0].slots[1],
            Slot::Field {
                record: 0,
                field: "y".to_string()
            }
        );
        assert_eq!(streams.streams[0].slots[4], Slot::Pad);
    }
}
