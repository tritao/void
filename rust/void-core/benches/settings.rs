use criterion::{black_box, criterion_group, criterion_main, Criterion};

use void_core::settings::{Settings, DEFAULT_GAME_PROPERTIES};

fn parse_default_game_properties(c: &mut Criterion) {
    c.bench_function("parse default game.properties", |b| {
        b.iter(|| {
            let settings = Settings::load_from_str(black_box(DEFAULT_GAME_PROPERTIES)).unwrap();
            black_box(settings.len());
        })
    });
}

criterion_group!(benches, parse_default_game_properties);
criterion_main!(benches);
