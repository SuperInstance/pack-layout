use pack_layout::{arrange, arrange_named, Layout, LayoutError, Record, Slot, BLOCK};

fn two_xy() -> Vec<Record> {
    vec![Record::xy(1.0, 2.0), Record::xy(3.0, 4.0)]
}

#[test]
fn flat_of_two_field_records_yields_one_stream() {
    let streams = arrange(&two_xy(), Layout::Flat).expect("flat");
    assert_eq!(streams.streams.len(), 1);
    assert_eq!(streams.layout, Layout::Flat);
}

#[test]
fn field_split_yields_two_streams() {
    let streams = arrange(&two_xy(), Layout::FieldSplit).expect("field split");
    assert_eq!(
        streams.streams.len(),
        2,
        "a FieldSplit request that returns one mixed stream fails the test"
    );
    assert_eq!(streams.streams[0].name, "x");
    assert_eq!(streams.streams[1].name, "y");
    for stream in &streams.streams {
        let mut fields = stream.slots.iter().filter_map(|slot| match slot {
            Slot::Field { field, .. } => Some(field.as_str()),
            Slot::Pad => None,
        });
        let first = fields.next().expect("field slot");
        assert!(
            fields.all(|name| name == first),
            "a FieldSplit request that returns one mixed stream fails the test"
        );
    }
}

#[test]
fn record_pad_length_is_records_times_16() {
    let records = vec![
        Record::vxvy(0.5, -0.25),
        Record::vxvy(1.5, 2.25),
        Record::vxvy(0.0, 1.0),
    ];
    let streams = arrange(&records, Layout::RecordPad).expect("record pad");
    assert_eq!(streams.total_len(), records.len() * 16);
    assert_eq!(streams.streams.len(), records.len());
    for (i, stream) in streams.streams.iter().enumerate() {
        assert_eq!(stream.values.len(), BLOCK);
        assert_eq!(stream.pad_count, 14);
        assert_eq!(stream.values[0], records[i].fields()[0].value);
        assert_eq!(stream.values[1], records[i].fields()[1].value);
        assert!(stream.values[2..].iter().all(|v| *v == 0.0));
    }
}

#[test]
fn non_finite_field_refuses_and_returns_no_streams() {
    let nan = vec![Record::xy(1.0, f32::NAN), Record::xy(3.0, 4.0)];
    let err = arrange(&nan, Layout::Flat).unwrap_err();
    assert!(matches!(
        err,
        LayoutError::NonFinite {
            record: 0,
            field
        } if field == "y"
    ));

    let ninf = vec![Record::observe(1.0, 2.0, f32::NEG_INFINITY, 4.0)];
    assert!(arrange(&ninf, Layout::MixedFullFlat).is_err());
}

#[test]
fn tiny_fixture_pad_count() {
    let streams = arrange(&two_xy(), Layout::Flat).expect("flat");
    assert_eq!(streams.pad_count, 12);
    assert_eq!(streams.streams[0].values.len(), 16);
    assert_eq!(&streams.streams[0].values[..4], &[1.0, 2.0, 3.0, 4.0]);
    assert!(streams.streams[0].values.iter().skip(4).all(|v| *v == 0.0));
}

#[test]
fn empty_records_refuse() {
    assert_eq!(
        arrange(&[], Layout::RecordPad).unwrap_err(),
        LayoutError::EmptyRecords
    );
}

#[test]
fn unknown_layout_does_not_fall_through_to_flat() {
    let err = arrange_named(&two_xy(), "unknown").unwrap_err();
    assert!(matches!(err, LayoutError::UnknownLayout { name } if name == "unknown"));
}

#[test]
fn mixed_full_flat_is_not_field_split() {
    let records = vec![
        Record::observe(1.0, 2.0, 0.5, -0.5),
        Record::observe(3.0, 4.0, 1.5, -1.5),
    ];
    let mixed = arrange(&records, Layout::MixedFullFlat).expect("mixed");
    assert_eq!(mixed.streams.len(), 1);
    assert_eq!(
        &mixed.streams[0].values[..8],
        &[1.0, 2.0, 0.5, -0.5, 3.0, 4.0, 1.5, -1.5]
    );

    let split = arrange(&records, Layout::FieldSplit).expect("split mixed names");
    assert_eq!(split.streams.len(), 4);
    assert_ne!(
        split.streams.len(),
        1,
        "a FieldSplit request that returns one mixed stream fails the test"
    );
}

#[test]
fn cell_grouped_requires_caller_cell_id() {
    let records = two_xy();
    assert!(matches!(
        arrange(&records, Layout::CellGrouped).unwrap_err(),
        LayoutError::MissingCellId { record: 0 }
    ));
}

#[test]
fn length_after_pad_is_multiple_of_16() {
    let records = two_xy();
    for layout in [
        Layout::Flat,
        Layout::RecordPad,
        Layout::FieldSplit,
        Layout::CellGrouped,
    ] {
        let input = if layout == Layout::CellGrouped {
            vec![
                Record::xy(1.0, 2.0).with_cell_id(1),
                Record::xy(3.0, 4.0).with_cell_id(1),
            ]
        } else {
            records.clone()
        };
        let streams = arrange(&input, layout).unwrap();
        for stream in &streams.streams {
            assert_eq!(stream.values.len() % 16, 0);
            assert_eq!(stream.values.len(), stream.slots.len());
        }
    }
}
