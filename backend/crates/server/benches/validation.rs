//! Micro-benchmarks for the hot validation and search helpers.
//!
//! Run with: `cargo bench -p server --bench validation -- --quick`

use criterion::{criterion_group, criterion_main, Criterion};
use server::util::like_pattern;
use server::validate;
use std::hint::black_box;

fn validation(c: &mut Criterion) {
    let mut group = c.benchmark_group("validation");

    group.bench_function("valid product name", |b| {
        b.iter(|| validate::name(black_box("Milk 1L"), "name").unwrap())
    });
    group.bench_function("digits-only rejection", |b| {
        b.iter(|| validate::name(black_box("12345"), "name").unwrap_err())
    });
    group.bench_function("e-mail normalisation", |b| {
        b.iter(|| validate::email(black_box("  AYSE@Example.COM "), "email").unwrap())
    });
    group.bench_function("price range check", |b| {
        b.iter(|| validate::price_minor(black_box(2_499_999), "price_minor").unwrap())
    });

    group.finish();
}

fn search(c: &mut Criterion) {
    c.bench_function("like_pattern escaping", |b| {
        b.iter(|| like_pattern(black_box("Milk 100%_fresh")))
    });
}

criterion_group!(benches, validation, search);
criterion_main!(benches);
