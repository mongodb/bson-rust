use std::time::Duration;

use crate::tests::LOCK;

#[test]
fn rfc3339_to_datetime() {
    let _guard = LOCK.run_concurrently();

    let rfc = "2020-06-09T10:58:07.095Z";
    let date =
        time::OffsetDateTime::parse(rfc, &time::format_description::well_known::Rfc3339).unwrap();
    let parsed = crate::DateTime::parse_rfc3339_str(rfc).unwrap();
    assert_eq!(parsed, crate::DateTime::from_time_0_3(date));
    assert_eq!(crate::DateTime::try_to_rfc3339_string(parsed).unwrap(), rfc);
}

#[test]
fn invalid_rfc3339_to_datetime() {
    let _guard = LOCK.run_concurrently();

    let a = "2020-06-09T10:58:07-095Z";
    let b = "2020-06-09T10:58:07.095";
    let c = "2020-06-09T10:62:07.095Z";
    assert!(crate::DateTime::parse_rfc3339_str(a).is_err());
    assert!(crate::DateTime::parse_rfc3339_str(b).is_err());
    assert!(crate::DateTime::parse_rfc3339_str(c).is_err());
}

#[test]
fn datetime_to_rfc3339() {
    assert_eq!(
        crate::DateTime::from_millis(0)
            .try_to_rfc3339_string()
            .unwrap(),
        "1970-01-01T00:00:00Z"
    );
}

#[test]
#[cfg(feature = "large_dates")]
fn invalid_datetime_to_rfc3339() {
    assert!(crate::DateTime::MAX.try_to_rfc3339_string().is_err());
}

#[test]
fn duration_since() {
    let _guard = LOCK.run_concurrently();

    let date1 = crate::DateTime::from_millis(100);
    let date2 = crate::DateTime::from_millis(1000);

    assert_eq!(
        date2.checked_duration_since(date1),
        Some(Duration::from_millis(900))
    );
    assert_eq!(
        date2.saturating_duration_since(date1),
        Duration::from_millis(900)
    );
    assert!(date1.checked_duration_since(date2).is_none());
    assert_eq!(date1.saturating_duration_since(date2), Duration::ZERO);
}

#[test]
fn duration_since_full_range() {
    let _guard = LOCK.run_concurrently();

    let max_diff = Duration::from_millis(u64::MAX);
    assert_eq!(
        crate::DateTime::MAX.checked_duration_since(crate::DateTime::MIN),
        Some(max_diff)
    );
    assert_eq!(
        crate::DateTime::MAX.saturating_duration_since(crate::DateTime::MIN),
        max_diff
    );
    assert_eq!(
        crate::DateTime::from_millis(0).checked_duration_since(crate::DateTime::MIN),
        Some(Duration::from_millis(1 << 63))
    );
}

// The first millisecond after year 9999, which `time` can't represent without `large_dates`.
#[cfg(feature = "serde")]
const Y10K_MILLIS: i64 = 253_402_300_800_000;

#[test]
#[cfg(feature = "serde")]
fn deserialize_from_document_past_year_9999() {
    let _guard = LOCK.run_concurrently();

    #[derive(serde::Deserialize)]
    struct Data {
        date: crate::DateTime,
    }

    for date in [
        crate::DateTime::from_millis(Y10K_MILLIS - 1),
        crate::DateTime::from_millis(Y10K_MILLIS),
        crate::DateTime::MAX,
    ] {
        let data: Data = crate::deserialize_from_document(doc! { "date": date }).unwrap();
        assert_eq!(data.date.timestamp_millis(), date.timestamp_millis());
    }
}

#[test]
#[cfg(feature = "serde_json-1")]
fn relaxed_extjson_past_year_9999() {
    let _guard = LOCK.run_concurrently();

    let last = crate::Bson::DateTime(crate::DateTime::from_millis(Y10K_MILLIS - 1));
    assert_eq!(
        last.into_relaxed_extjson(),
        serde_json::json!({ "$date": "9999-12-31T23:59:59.999Z" })
    );

    for millis in [Y10K_MILLIS, i64::MAX] {
        let date = crate::Bson::DateTime(crate::DateTime::from_millis(millis));
        let json = date.clone().into_relaxed_extjson();
        assert_eq!(
            json,
            serde_json::json!({ "$date": { "$numberLong": millis.to_string() } })
        );
        assert_eq!(crate::Bson::try_from(json).unwrap(), date);
    }
}
