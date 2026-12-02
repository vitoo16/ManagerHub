use managerhub_domain::drafts::{
    DraftBook, DraftEntity, DraftError, DraftInput, DraftKey, DraftValue, MAX_DRAFT_FIELDS,
    MAX_HISTORY_TRANSACTIONS, MAX_TRANSACTION_FIELDS, registry,
};

fn number(kind: DraftEntity, uid: i32, field: &str, value: i32) -> DraftInput {
    DraftInput {
        kind,
        uid,
        field: field.into(),
        value: DraftValue::Number(value),
    }
}
fn base(key: DraftKey) -> Option<DraftValue> {
    key.spec()
        .range()
        .map(|[min, max]| DraftValue::Number(min + (max - min) / 2))
}
fn error(book: &DraftBook, inputs: Vec<DraftInput>, expected: DraftError) {
    assert!(matches!(book.preview(inputs, base), Err(err) if err == expected));
}
#[test]
fn registry_validates_each_field_and_preserves_aliases() {
    let book = DraftBook::default();
    for kind in [
        DraftEntity::Player,
        DraftEntity::Staff,
        DraftEntity::Club,
        DraftEntity::Stadium,
    ] {
        for (field, spec) in registry(kind) {
            let key = DraftKey::resolve(kind, 1, field).unwrap();
            assert!(key.spec().canonical());
            assert!(!spec.path().is_empty());
            if let Some([min, max]) = spec.range() {
                for value in [min, max] {
                    let preview = book.preview(vec![number(kind, 1, field, value)], |key| {
                        Some(DraftValue::Number(if key.field == "capacity" {
                            500_000
                        } else {
                            0
                        }))
                    });
                    assert!(preview.is_ok(), "{kind:?}:{field}:{value}");
                }
                error(
                    &book,
                    vec![number(kind, 1, field, min - 1)],
                    DraftError::InvalidValue,
                );
                error(
                    &book,
                    vec![number(kind, 1, field, max + 1)],
                    DraftError::InvalidValue,
                );
            } else {
                for (date, valid) in [
                    ("2000-02-29", true),
                    ("2013-02-29", false),
                    ("1900-02-29", false),
                    ("2201-01-01", false),
                    ("1850-01-01", true),
                    ("2013-13-01", false),
                    ("2013-01-00", false),
                    ("2013-1-01", false),
                ] {
                    let input = DraftInput {
                        kind,
                        uid: 1,
                        field: field.clone(),
                        value: DraftValue::Date(date.into()),
                    };
                    assert_eq!(
                        book.preview(vec![input], |_| Some(DraftValue::Date("2014-01-01".into())))
                            .is_ok(),
                        valid
                    );
                }
            }
        }
    }
    use DraftEntity::Player;
    let a = number(Player, 1, "attributes.punching", 17);
    let b = number(Player, 1, "attributes.tendencyToPunch", 17);
    assert_eq!(
        book.preview(vec![a.clone(), b.clone()], base)
            .unwrap()
            .changes()
            .len(),
        1
    );
    error(
        &book,
        vec![
            a,
            DraftInput {
                value: DraftValue::Number(18),
                ..b
            },
        ],
        DraftError::ConflictingFields,
    );
    error(
        &book,
        vec![number(Player, 1, "unknown", 5)],
        DraftError::InvalidField,
    );
    assert!(matches!(
        book.preview(vec![number(Player, 1, "actualCa", 130)], |_| None),
        Err(DraftError::Unavailable)
    ));
}
#[test]
fn multi_field_transaction_is_atomic_and_history_is_bounded() {
    let mut book = DraftBook::default();
    use DraftEntity::{Player, Stadium};
    let capacity = |value| number(Stadium, 3, "capacity", value);
    let seats = |value| number(Stadium, 3, "seatingCapacity", value);
    let read = |key: DraftKey| {
        Some(DraftValue::Number(if key.field == "capacity" {
            30_000
        } else {
            20_000
        }))
    };
    assert!(matches!(
        book.preview(vec![capacity(10_000)], read),
        Err(DraftError::InvalidCapacity)
    ));
    let preview = book
        .preview(vec![capacity(10_000), seats(9_000)], read)
        .unwrap();
    assert_eq!(preview.changes().len(), 2);
    assert!(!book.has_work());
    assert!(book.apply(preview));
    assert!(book.undo());
    assert_eq!(book.status().changed_fields, 0);
    assert!(book.redo());
    assert_eq!(book.status().changed_fields, 2);
    book.discard();
    assert!(!book.has_work());
    for uid in 0..(MAX_HISTORY_TRANSACTIONS + 1) as i32 {
        let prepared = book
            .preview(vec![number(Player, uid, "actualCa", 110)], base)
            .unwrap();
        assert!(book.apply(prepared));
    }
    assert!(book.status().history_truncated);
    assert_eq!(book.status().undo_count, MAX_HISTORY_TRANSACTIONS);
    for _ in 0..MAX_HISTORY_TRANSACTIONS {
        assert!(book.undo());
    }
    assert_eq!(book.status().changed_fields, 1);
    assert!(!book.undo());
    assert_eq!(book.status().redo_count, MAX_HISTORY_TRANSACTIONS);
    let prepared = book
        .preview(vec![number(Player, 999, "actualCa", 111)], base)
        .unwrap();
    assert!(book.apply(prepared));
    assert!(!book.redo());
    assert!(book.changes(0, 101).is_none());
    assert_eq!(book.changes(0, 1).unwrap().len(), 1);
}
#[test]
fn overlay_and_delta_limits_are_independent() {
    use DraftEntity::Player;
    let mut book = DraftBook::default();
    for start in (0..MAX_DRAFT_FIELDS).step_by(MAX_TRANSACTION_FIELDS) {
        let inputs = (start..(start + MAX_TRANSACTION_FIELDS).min(MAX_DRAFT_FIELDS))
            .map(|uid| number(Player, uid as i32, "actualCa", 135))
            .collect();
        let prepared = book.preview(inputs, base).unwrap();
        assert!(book.apply(prepared));
    }
    assert_eq!(book.status().changed_fields, MAX_DRAFT_FIELDS);
    error(
        &book,
        vec![number(Player, MAX_DRAFT_FIELDS as i32, "actualCa", 135)],
        DraftError::Limit,
    );
    for value in [136, 137, 138] {
        for start in (0..MAX_DRAFT_FIELDS).step_by(MAX_TRANSACTION_FIELDS) {
            let prepared = book
                .preview(
                    (start..(start + MAX_TRANSACTION_FIELDS).min(MAX_DRAFT_FIELDS))
                        .map(|uid| number(Player, uid as i32, "actualCa", value))
                        .collect(),
                    base,
                )
                .unwrap();
            book.apply(prepared);
        }
    }
    assert!(book.status().history_truncated);
    assert_eq!(book.status().changed_fields, MAX_DRAFT_FIELDS);
    let prepared = book
        .preview(vec![number(Player, 0, "actualCa", 138)], base)
        .unwrap();
    assert!(!book.apply(prepared));
    assert_eq!(book.changes(MAX_DRAFT_FIELDS - 1, 100).unwrap().len(), 1);
}
