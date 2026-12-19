#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use comemo::Track as _;
use comemo::testing::last_was_hit;
use typst::World as _;
use typst::engine::{Route, Sink, Traced};
use typst::foundations::Value;
use typst_world::{BytesProvider, SourceSnapshot, World, root_file_id};

fn out_of(world: &World) -> Value {
    let world_dyn: &dyn typst::World = world;
    let source = world.source(world.main()).unwrap();
    let mut sink = Sink::new();
    let module = typst_eval::eval(
        world_dyn.track(),
        world.library(),
        Traced::default().track(),
        sink.track_mut(),
        Route::default().track(),
        &source,
    )
    .unwrap();
    module.scope().get("out").unwrap().read().clone()
}

#[test]
fn comemo_tracks_date_reads_and_revalidates_each_offset() {
    let main = root_file_id("clock/main.typ").unwrap();
    let dates = root_file_id("clock/dates.typ").unwrap();
    let sources = SourceSnapshot::new();
    let world_at = |seconds| {
        let files = BytesProvider::new()
            .with_file(main, b"#import \"dates.typ\": out")
            .with_file(
                dates,
                br#"#let out = (
                    datetime.today(offset: duration(minutes: -30)).display(),
                    datetime.today(offset: 0).display(),
                    datetime.today().display(),
                ).join(",")"#,
            );
        World::with_provider(main, PathBuf::from("/virtual"), Box::new(files))
            .with_shared_sources(&sources)
            .with_fixed_timestamp(seconds)
            .unwrap()
    };

    let epoch = world_at(0);
    let expected = Value::Str("1969-12-31,1970-01-01,1970-01-01".into());
    assert!(!epoch.today_was_read());
    assert_eq!(out_of(&epoch), expected);
    assert!(epoch.today_was_read());

    let mut same_date = world_at(60);
    assert!(!same_date.today_was_read());
    assert_eq!(out_of(&same_date), expected);
    assert!(last_was_hit());
    assert!(same_date.today_was_read());

    same_date.reset_time();
    assert!(!same_date.today_was_read());
    assert_eq!(out_of(&same_date), expected);
    assert!(last_was_hit());
    assert!(same_date.today_was_read());

    let later = world_at(30 * 60);
    assert_eq!(
        out_of(&later),
        Value::Str("1970-01-01,1970-01-01,1970-01-01".into())
    );
    assert!(!last_was_hit());
    assert!(later.today_was_read());

    let tomorrow = world_at(24 * 60 * 60);
    assert_eq!(
        out_of(&tomorrow),
        Value::Str("1970-01-01,1970-01-02,1970-01-02".into())
    );
    assert!(!last_was_hit());
    assert!(tomorrow.today_was_read());
}

#[test]
fn unevaluated_date_expression_does_not_mark_a_read() {
    let main = root_file_id("clock/unused.typ").unwrap();
    let world = World::with_main_source(
        main,
        PathBuf::from("/virtual"),
        "#let out = if false { datetime.today() } else { 42 }",
    );
    assert_eq!(out_of(&world), Value::Int(42));
    assert!(!world.today_was_read());
}

#[test]
fn system_date_can_be_read_again_after_reset() {
    let main = root_file_id("clock/system.typ").unwrap();
    let mut world = World::with_main_source(main, PathBuf::from("/virtual"), "");
    assert!(world.today(None).is_some());
    assert!(world.today_was_read());
    world.reset_time();
    assert!(!world.today_was_read());
    assert!(world.today(None).is_some());
    assert!(world.today_was_read());
}

#[test]
fn fixed_timestamp_rejects_out_of_range_values() {
    let main = root_file_id("clock/invalid.typ").unwrap();
    let world = World::with_main_source(main, PathBuf::from("/virtual"), "");
    assert!(world.with_fixed_timestamp(i64::MAX).is_err());
}
