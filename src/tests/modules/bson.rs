use std::{
    collections::HashSet,
    convert::TryFrom,
    time::{Duration, SystemTime},
};

use crate::{
    Binary,
    Bson,
    DateTime,
    Document,
    JavaScriptCodeWithScope,
    Regex,
    Timestamp,
    base64,
    cstr,
    oid::ObjectId,
    spec::BinarySubtype,
    tests::LOCK,
};

#[test]
#[cfg(feature = "serde_json-1")]
fn to_json() {
    let _guard = LOCK.run_concurrently();
    let mut doc = Document::new();
    doc.insert(
        "_id",
        Bson::ObjectId(ObjectId::from_bytes(*b"abcdefghijkl")),
    );
    doc.insert("first", Bson::Int32(1));
    doc.insert("second", Bson::String("foo".to_owned()));
    doc.insert("alphanumeric", Bson::String("bar".to_owned()));
    let data: serde_json::Value = Bson::Document(doc).into();

    assert!(data.is_object());
    let obj = data.as_object().unwrap();

    let id = obj.get("_id").unwrap();
    assert!(id.is_object());
    let id_val = id.get("$oid").unwrap();
    assert!(id_val.is_string());
    assert_eq!(id_val, "6162636465666768696a6b6c");

    let first = obj.get("first").unwrap();
    assert!(first.is_number());
    assert_eq!(first.as_i64().unwrap(), 1);

    let second = obj.get("second").unwrap();
    assert!(second.is_string());
    assert_eq!(second.as_str().unwrap(), "foo");

    let alphanumeric = obj.get("alphanumeric").unwrap();
    assert!(alphanumeric.is_string());
    assert_eq!(alphanumeric.as_str().unwrap(), "bar");
}

#[test]
#[cfg(feature = "serde_json-1")]
fn canonical_extjson_subnormal_double() {
    let _guard = LOCK.run_concurrently();

    // Subnormal doubles are neither zero nor "normal" in the IEEE 754 sense; they still need the
    // `$numberDouble` wrapper in canonical extended JSON.
    for value in [
        f64::from_bits(1),
        -f64::from_bits(1),
        f64::MIN_POSITIVE / 2.0,
        -f64::MIN_POSITIVE / 2.0,
    ] {
        assert!(value.is_subnormal());

        let json = Bson::Double(value).into_canonical_extjson();
        assert_eq!(
            json,
            serde_json::json!({ "$numberDouble": value.to_string() })
        );
        assert_eq!(Bson::try_from(json).unwrap(), Bson::Double(value));

        // A document field goes through the same conversion.
        let doc = Bson::Document(crate::doc! { "d": value }).into_canonical_extjson();
        assert_eq!(
            doc,
            serde_json::json!({ "d": { "$numberDouble": value.to_string() } })
        );
    }
}

#[test]
fn bson_default() {
    let _guard = LOCK.run_concurrently();
    let bson1 = Bson::default();
    assert_eq!(bson1, Bson::Null);
}

#[test]
fn test_display_timestamp_type() {
    let x = Timestamp {
        time: 100,
        increment: 200,
    };
    let output = "Timestamp(100, 200)";
    assert_eq!(format!("{}", x), output);
    assert_eq!(format!("{}", Bson::from(x)), output);
}

#[test]
fn regex_escape() {
    assert_eq!(Regex::escape("").as_str(), "");
    assert_eq!(Regex::escape("café\0f").as_str(), r"café\x00f");
    for ch in "\\.^$|?*+()[]{}# \t\n\u{200e}".chars() {
        assert_eq!(Regex::escape(&ch.to_string()).as_str(), format!("\\{ch}"));
    }
}

#[test]
fn test_display_regex_type() {
    let x = Regex {
        pattern: cstr!("pattern").into(),
        options: cstr!("options").into(),
    };
    let output = "/pattern/options";
    assert_eq!(format!("{}", x), output);
    assert_eq!(format!("{}", Bson::from(x)), output);
}

#[test]
fn test_display_jscodewithcontext_type() {
    let x = JavaScriptCodeWithScope {
        code: String::from("code"),
        scope: doc! {"x": 2},
    };
    let output = "code";
    assert_eq!(format!("{}", x), output);
    assert_eq!(format!("{}", Bson::from(x)), output);
}

#[test]
fn test_display_binary_type() {
    let encoded_bytes = "aGVsbG8gd29ybGQ=";
    let bytes = base64::decode(encoded_bytes).unwrap();
    let x = Binary {
        subtype: BinarySubtype::Generic,
        bytes,
    };
    let output = format!("Binary(0x0, {})", encoded_bytes);
    assert_eq!(format!("{}", x), output);
    assert_eq!(format!("{}", Bson::from(x)), output);
}

#[test]
fn document_default() {
    let _guard = LOCK.run_concurrently();
    let doc1 = Document::default();
    assert_eq!(doc1.keys().count(), 0);
    assert_eq!(doc1, Document::new());
}

#[test]
fn from_impls() {
    let _guard = LOCK.run_concurrently();
    assert_eq!(Bson::from(1.5f32), Bson::Double(1.5));
    assert_eq!(Bson::from(2.25f64), Bson::Double(2.25));
    assert_eq!(Bson::from("data"), Bson::String(String::from("data")));
    assert_eq!(
        Bson::from(String::from("data")),
        Bson::String(String::from("data"))
    );
    assert_eq!(Bson::from(doc! {}), Bson::Document(Document::new()));
    assert_eq!(Bson::from(false), Bson::Boolean(false));
    assert_eq!(
        Bson::from(Regex {
            pattern: cstr!("\\s+$").into(),
            options: cstr!("i").into(),
        }),
        Bson::RegularExpression(Regex {
            pattern: cstr!("\\s+$").into(),
            options: cstr!("i").into(),
        })
    );
    assert_eq!(
        Bson::from(JavaScriptCodeWithScope {
            code: String::from("alert(\"hi\");"),
            scope: doc! {}
        }),
        Bson::JavaScriptCodeWithScope(JavaScriptCodeWithScope {
            code: String::from("alert(\"hi\");"),
            scope: doc! {}
        })
    );
    //
    assert_eq!(
        Bson::from(Binary {
            subtype: BinarySubtype::Generic,
            bytes: vec![1, 2, 3]
        }),
        Bson::Binary(Binary {
            subtype: BinarySubtype::Generic,
            bytes: vec![1, 2, 3]
        })
    );
    assert_eq!(Bson::from(-48i32), Bson::Int32(-48));
    assert_eq!(Bson::from(-96i64), Bson::Int64(-96));
    assert_eq!(Bson::from(152u32), Bson::Int32(152));

    let oid = ObjectId::new();
    assert_eq!(
        Bson::from(b"abcdefghijkl"),
        Bson::ObjectId(ObjectId::from_bytes(*b"abcdefghijkl"))
    );
    assert_eq!(Bson::from(oid), Bson::ObjectId(oid));
    assert_eq!(
        Bson::from(vec![1, 2, 3]),
        Bson::Array(vec![Bson::Int32(1), Bson::Int32(2), Bson::Int32(3)])
    );
    #[cfg(all(feature = "serde", feature = "serde_json-1"))]
    assert_eq!(
        Bson::try_from(serde_json::json!({"_id": {"$oid": oid.to_hex()}, "name": ["bson-rs"]}))
            .unwrap(),
        Bson::Document(doc! {"_id": &oid, "name": ["bson-rs"]})
    );

    // References
    assert_eq!(Bson::from(&24i32), Bson::Int32(24));
    #[allow(clippy::unnecessary_fallible_conversions)]
    {
        assert_eq!(
            Bson::try_from(&String::from("data")).unwrap(),
            Bson::String(String::from("data"))
        );
    }
    assert_eq!(Bson::from(&oid), Bson::ObjectId(oid));
    assert_eq!(
        Bson::from(&doc! {"a": "b"}),
        Bson::Document(doc! {"a": "b"})
    );

    // Optionals
    assert_eq!(Bson::from(Some(4)), Bson::Int32(4));
    assert_eq!(
        Bson::from(Some(String::from("data"))),
        Bson::String(String::from("data"))
    );
    assert_eq!(Bson::from(None::<i32>), Bson::Null);
    assert_eq!(Bson::from(None::<String>), Bson::Null);
    assert_eq!(doc! {"x": Some(4)}, doc! {"x": 4});
    assert_eq!(doc! {"x": None::<i32>}, doc! {"x": Bson::Null});

    #[cfg(all(feature = "serde", feature = "serde_json-1"))]
    {
        let db_pointer = Bson::try_from(serde_json::json!({
            "$dbPointer": {
                "$ref": "db.coll",
                "$id": { "$oid": "507f1f77bcf86cd799439011" },
            }
        }))
        .unwrap();
        let db_pointer = db_pointer.as_db_pointer().unwrap();
        assert_eq!(Bson::from(db_pointer), Bson::DbPointer(db_pointer.clone()));
    }
}

#[test]
fn timestamp_ordering() {
    let _guard = LOCK.run_concurrently();
    let ts1 = Timestamp {
        time: 0,
        increment: 1,
    };
    let ts2 = Timestamp {
        time: 0,
        increment: 2,
    };
    let ts3 = Timestamp {
        time: 1,
        increment: 0,
    };
    assert!(ts1 < ts2);
    assert!(ts1 < ts3);
    assert!(ts2 < ts3);
}

#[test]
fn from_external_datetime() {
    use time::macros::datetime;

    let _guard = LOCK.run_concurrently();

    fn assert_millisecond_precision(dt: DateTime) {
        assert!(dt.to_time_0_3().microsecond() % 1000 == 0);
    }
    fn assert_subsec_millis(dt: DateTime, millis: u32) {
        assert_eq!(dt.to_time_0_3().millisecond() as u32, millis)
    }

    let now = time::OffsetDateTime::now_utc();
    let dt = DateTime::from_time_0_3(now);
    assert_millisecond_precision(dt);

    #[cfg(feature = "time-0_3")]
    {
        let bson = Bson::from(now);
        assert_millisecond_precision(bson.as_datetime().unwrap().to_owned());

        let from_time = DateTime::from(now);
        assert_millisecond_precision(from_time);
    }
    #[cfg(feature = "chrono-0_4")]
    {
        let now = chrono::Utc::now();
        let bson = Bson::from(now);
        assert_millisecond_precision(bson.as_datetime().unwrap().to_owned());

        let from_chrono = DateTime::from(now);
        assert_millisecond_precision(from_chrono);
    }
    #[cfg(feature = "jiff-0_2")]
    {
        let now = jiff::Timestamp::now();
        let bson = Bson::from(now);
        assert_millisecond_precision(bson.as_datetime().unwrap().to_owned());

        let from_jiff = DateTime::from(now);
        assert_millisecond_precision(from_jiff);
    }
    #[cfg(feature = "jiff-1")]
    {
        let now = jiff_1::Timestamp::now();
        let bson = Bson::from(now);
        assert_millisecond_precision(bson.as_datetime().unwrap().to_owned());

        let from_jiff = DateTime::from(now);
        assert_millisecond_precision(from_jiff);
    }

    let no_subsec_millis = datetime!(2014-11-28 12:00:09 UTC);
    let dt = DateTime::from_time_0_3(no_subsec_millis);
    assert_millisecond_precision(dt);
    assert_subsec_millis(dt, 0);

    #[cfg(feature = "time-0_3")]
    {
        let bson = Bson::from(dt);
        assert_millisecond_precision(bson.as_datetime().unwrap().to_owned());
        assert_subsec_millis(bson.as_datetime().unwrap().to_owned(), 0);
    }
    #[cfg(feature = "chrono-0_4")]
    {
        let no_subsec_millis: chrono::DateTime<chrono::Utc> =
            "2014-11-28T12:00:09Z".parse().unwrap();
        let dt = DateTime::from(no_subsec_millis);
        assert_millisecond_precision(dt);
        assert_subsec_millis(dt, 0);

        let bson = Bson::from(dt);
        assert_millisecond_precision(bson.as_datetime().unwrap().to_owned());
        assert_subsec_millis(bson.as_datetime().unwrap().to_owned(), 0);
    }
    #[cfg(feature = "jiff-0_2")]
    {
        let no_subsec_millis: jiff::Timestamp = "2014-11-28T12:00:09Z".parse().unwrap();
        let dt = DateTime::from(no_subsec_millis);
        assert_millisecond_precision(dt);
        assert_subsec_millis(dt, 0);

        let bson = Bson::from(dt);
        assert_millisecond_precision(bson.as_datetime().unwrap().to_owned());
        assert_subsec_millis(bson.as_datetime().unwrap().to_owned(), 0);
    }
    #[cfg(feature = "jiff-1")]
    {
        let no_subsec_millis: jiff_1::Timestamp = "2014-11-28T12:00:09Z".parse().unwrap();
        let dt = DateTime::from(no_subsec_millis);
        assert_millisecond_precision(dt);
        assert_subsec_millis(dt, 0);

        let bson = Bson::from(dt);
        assert_millisecond_precision(bson.as_datetime().unwrap().to_owned());
        assert_subsec_millis(bson.as_datetime().unwrap().to_owned(), 0);
    }

    for s in &[
        "2014-11-28T12:00:09.123Z",
        "2014-11-28T12:00:09.123456Z",
        "2014-11-28T12:00:09.123456789Z",
    ] {
        let time_dt =
            time::OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339).unwrap();
        let dt = DateTime::from_time_0_3(time_dt);
        assert_millisecond_precision(dt);
        assert_subsec_millis(dt, 123);

        #[cfg(feature = "time-0_3")]
        {
            let bson = Bson::from(time_dt);
            assert_millisecond_precision(bson.as_datetime().unwrap().to_owned());
            assert_subsec_millis(bson.as_datetime().unwrap().to_owned(), 123);
        }
        #[cfg(feature = "chrono-0_4")]
        {
            let chrono_dt: chrono::DateTime<chrono::Utc> = s.parse().unwrap();
            let dt = DateTime::from(chrono_dt);
            assert_millisecond_precision(dt);
            assert_subsec_millis(dt, 123);

            let bson = Bson::from(chrono_dt);
            assert_millisecond_precision(bson.as_datetime().unwrap().to_owned());
            assert_subsec_millis(bson.as_datetime().unwrap().to_owned(), 123);
        }
        #[cfg(feature = "jiff-0_2")]
        {
            let jiff_ts: jiff::Timestamp = s.parse().unwrap();
            let dt = DateTime::from(jiff_ts);
            assert_millisecond_precision(dt);
            assert_subsec_millis(dt, 123);

            let bson = Bson::from(jiff_ts);
            assert_millisecond_precision(bson.as_datetime().unwrap().to_owned());
            assert_subsec_millis(bson.as_datetime().unwrap().to_owned(), 123);
        }
        #[cfg(feature = "jiff-1")]
        {
            let jiff_ts: jiff_1::Timestamp = s.parse().unwrap();
            let dt = DateTime::from(jiff_ts);
            assert_millisecond_precision(dt);
            assert_subsec_millis(dt, 123);

            let bson = Bson::from(jiff_ts);
            assert_millisecond_precision(bson.as_datetime().unwrap().to_owned());
            assert_subsec_millis(bson.as_datetime().unwrap().to_owned(), 123);
        }
    }

    #[cfg(feature = "time-0_3")]
    {
        let max = time::PrimitiveDateTime::MAX.assume_utc();
        let bdt = DateTime::from(max);
        assert_eq!(
            bdt.to_time_0_3().unix_timestamp_nanos() / 1_000_000, // truncate to millis
            max.unix_timestamp_nanos() / 1_000_000
        );

        let min = time::PrimitiveDateTime::MIN.assume_utc();
        let bdt = DateTime::from(min);
        assert_eq!(
            bdt.to_time_0_3().unix_timestamp_nanos() / 1_000_000,
            min.unix_timestamp_nanos() / 1_000_000
        );

        let bdt = DateTime::MAX;
        assert_eq!(bdt.to_time_0_3(), max);

        let bdt = DateTime::MIN;
        assert_eq!(bdt.to_time_0_3(), min);
    }
    #[cfg(feature = "chrono-0_4")]
    {
        use chrono::Utc;

        let bdt = DateTime::from(chrono::DateTime::<Utc>::MAX_UTC);
        assert_eq!(
            bdt.to_chrono().timestamp_millis(),
            chrono::DateTime::<Utc>::MAX_UTC.timestamp_millis()
        );

        let bdt = DateTime::from(chrono::DateTime::<Utc>::MIN_UTC);
        assert_eq!(
            bdt.to_chrono().timestamp_millis(),
            chrono::DateTime::<Utc>::MIN_UTC.timestamp_millis()
        );

        let bdt = DateTime::MAX;
        assert_eq!(bdt.to_chrono(), chrono::DateTime::<Utc>::MAX_UTC);

        let bdt = DateTime::MIN;
        assert_eq!(bdt.to_chrono(), chrono::DateTime::<Utc>::MIN_UTC);
    }
    #[cfg(feature = "jiff-0_2")]
    {
        let bdt = DateTime::from(jiff::Timestamp::MAX);
        assert_eq!(
            bdt.to_jiff().as_millisecond(),
            jiff::Timestamp::MAX.as_millisecond()
        );

        let bdt = DateTime::from(jiff::Timestamp::MIN);
        assert_eq!(
            bdt.to_jiff().as_millisecond(),
            jiff::Timestamp::MIN.as_millisecond()
        );

        let bdt = DateTime::MAX;
        assert_eq!(bdt.to_jiff(), jiff::Timestamp::MAX);

        let bdt = DateTime::MIN;
        assert_eq!(bdt.to_jiff(), jiff::Timestamp::MIN);
    }
    #[cfg(feature = "jiff-1")]
    {
        let bdt = DateTime::from(jiff_1::Timestamp::MAX);
        assert_eq!(
            bdt.to_jiff_1().as_millisecond(),
            jiff_1::Timestamp::MAX.as_millisecond()
        );

        let bdt = DateTime::from(jiff_1::Timestamp::MIN);
        assert_eq!(
            bdt.to_jiff_1().as_millisecond(),
            jiff_1::Timestamp::MIN.as_millisecond()
        );

        let bdt = DateTime::MAX;
        assert_eq!(bdt.to_jiff_1(), jiff_1::Timestamp::MAX);

        let bdt = DateTime::MIN;
        assert_eq!(bdt.to_jiff_1(), jiff_1::Timestamp::MIN);

        // jiff 0.2 saturates this to `Timestamp::MAX`: it rejects milliseconds in the last second
        // of its range, jiff 1 accepts them.
        let bdt = DateTime::from_millis(253_402_207_200_500);
        assert_eq!(bdt.to_jiff_1().as_millisecond(), 253_402_207_200_500);
    }
}

#[test]
#[cfg(feature = "jiff-1")]
fn jiff_1_pre_epoch_sub_millisecond() {
    for (s, millis) in [
        ("1969-12-31T23:59:59.9995Z", 0),
        ("1969-12-31T23:59:58.7654321Z", -1234),
        ("1960-01-01T00:00:00.000000001Z", -315_619_199_999),
        ("1970-01-01T00:00:00.0009Z", 0),
        ("2014-11-28T12:00:09.123999Z", 1_417_176_009_123),
    ] {
        let ts: jiff_1::Timestamp = s.parse().unwrap();
        let dt = DateTime::from_jiff_1(ts);
        assert_eq!(dt.timestamp_millis(), millis, "{s}");
        assert_eq!(dt.to_jiff_1().as_millisecond(), millis, "{s}");

        #[cfg(feature = "jiff-0_2")]
        {
            let ts_0_2: jiff::Timestamp = s.parse().unwrap();
            assert_eq!(DateTime::from_jiff(ts_0_2), dt, "{s}");
            assert_eq!(
                dt.to_jiff().as_nanosecond(),
                dt.to_jiff_1().as_nanosecond(),
                "{s}"
            );
        }
    }
}

#[test]
fn from_datetime_builder() {
    {
        let dt = DateTime::builder()
            .year(2022)
            .month(9)
            .day(15)
            .minute(2)
            .millisecond(1)
            .build();
        assert!(dt.is_ok());
        assert_eq!(
            DateTime::from_time_0_3(time::macros::datetime!(2022 - 09 - 15 00:02:00.001 UTC)),
            dt.unwrap()
        );
    }

    {
        let dt = DateTime::builder()
            .year(2022)
            .month(18)
            .day(15)
            .minute(2)
            .millisecond(1)
            .build();
        assert!(dt.is_err());
    }

    {
        let dt = DateTime::builder()
            .year(2022)
            .day(15)
            .month(18)
            .minute(83)
            .millisecond(1)
            .build();
        assert!(dt.is_err());
    }
}

#[test]
fn system_time() {
    let _guard = LOCK.run_concurrently();

    let st = SystemTime::now();
    let bt_into: crate::DateTime = st.into();
    let bt_from = crate::DateTime::from_system_time(st);

    assert_eq!(bt_into, bt_from);
    assert_eq!(
        bt_into.timestamp_millis(),
        st.duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
    );

    let st = SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_millis(1234))
        .unwrap();
    let bt = crate::DateTime::from_system_time(st);
    assert_eq!(bt.timestamp_millis(), 1234);
    assert_eq!(bt.to_system_time(), st);

    assert_eq!(
        crate::DateTime::MAX.to_system_time(),
        SystemTime::UNIX_EPOCH + Duration::from_millis(i64::MAX as u64)
    );
    assert_eq!(
        crate::DateTime::MIN.to_system_time(),
        SystemTime::UNIX_EPOCH - Duration::from_millis((i64::MIN as i128).unsigned_abs() as u64)
    );

    assert_eq!(
        crate::DateTime::from_system_time(SystemTime::UNIX_EPOCH).timestamp_millis(),
        0
    );
}

#[test]
fn debug_print() {
    let oid = ObjectId::parse_str("000000000000000000000000").unwrap();

    let doc = doc! {
        "oid": oid,
        "arr": Bson::Array(vec! [
            Bson::Null,
            Bson::Timestamp(Timestamp { time: 1, increment: 1 }),
        ]),
        "doc": doc! { "a": 1, "b": "data"},
    };
    let normal_print = "Document({\"oid\": ObjectId(\"000000000000000000000000\"), \"arr\": \
                        Array([Null, Timestamp { time: 1, increment: 1 }]), \"doc\": \
                        Document({\"a\": Int32(1), \"b\": String(\"data\")})})";
    let pretty_print = "Document({
    \"oid\": ObjectId(
        \"000000000000000000000000\",
    ),
    \"arr\": Array([
        Null,
        Timestamp {
            time: 1,
            increment: 1,
        },
    ]),
    \"doc\": Document({
        \"a\": Int32(
            1,
        ),
        \"b\": String(
            \"data\",
        ),
    }),
})";

    assert_eq!(format!("{:?}", doc), normal_print);
    assert_eq!(format!("{:#?}", doc), pretty_print);
}

#[test]
fn test_hashable() {
    let mut map = std::collections::HashMap::new();
    map.insert(bson!({"a":1, "b": 2}), 1);
    map.insert(Bson::Null, 2);
    map.insert(Bson::Undefined, 3);

    let key = bson!({"b": 2, "a":1});
    assert_eq!(map.remove(&key), Some(1));
    assert_eq!(map.remove(&Bson::Undefined), Some(3));
    assert_eq!(map.remove(&Bson::Null), Some(2));

    assert!(map.is_empty());
}

#[test]
fn test_hash_set_to_bson() {
    let mut set1 = HashSet::new();
    let mut set2 = HashSet::new();

    set1.insert(1);
    set1.insert(2);
    set1.insert(3);
    set2.insert(&1);
    set2.insert(&2);
    set2.insert(&3);

    let d1 = doc! {
        "foo": set1,
    };
    let d2 = doc! {
        "foo": set2,
    };
    let a1: Vec<_> = d1
        .get_array("foo")
        .unwrap()
        .iter()
        .map(|v| v.as_i32().unwrap())
        .collect();
    let a2: Vec<_> = d2
        .get_array("foo")
        .unwrap()
        .iter()
        .map(|v| v.as_i32().unwrap())
        .collect();

    assert_eq!(a1.len(), 3);
    assert_eq!(a2.len(), 3);
    assert!(a1.contains(&1));
    assert!(a1.contains(&2));
    assert!(a1.contains(&3));
    assert!(a2.contains(&1));
    assert!(a2.contains(&2));
    assert!(a2.contains(&3));
}
