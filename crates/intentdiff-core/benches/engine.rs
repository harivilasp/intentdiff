use criterion::{criterion_group, criterion_main, Criterion};
use intentdiff_core::{
    analyze_changes, normalize_text, tokenize, AnalysisOptions, DiffSource, FileStatus, Language, NormalizationMode, RawFileChange,
    TokenMode,
};
use std::hint::black_box;
use std::path::PathBuf;

fn sample_change() -> RawFileChange {
    RawFileChange {
        old_path: Some(PathBuf::from("src/lib.rs")),
        new_path: Some(PathBuf::from("src/lib.rs")),
        old_content: Some(b"fn value() -> i32 {\n    5\n}\n".to_vec()),
        new_content: Some(b"fn value() -> i32 {\n    10\n}\n".to_vec()),
        status: FileStatus::Modified,
        git_similarity: None,
    }
}

fn bench_normalization(c: &mut Criterion) {
    let input = "fn value(\n  ) -> i32 {\n      5,\n}\n".repeat(100);
    c.bench_function("textual normalization", |b| {
        b.iter(|| normalize_text(Language::Rust, black_box(&input), NormalizationMode::Formatting))
    });
}

fn bench_tokenization(c: &mut Criterion) {
    let input = "fn value() -> i32 { let timeout = 5; timeout + 1 }\n".repeat(100);
    c.bench_function("tokenization", |b| {
        b.iter(|| tokenize(Language::Rust, black_box(&input), TokenMode::Code))
    });
}

fn bench_full_report(c: &mut Criterion) {
    c.bench_function("full report small rust file", |b| {
        b.iter(|| {
            analyze_changes(
                DiffSource::Synthetic { name: "bench".to_string() },
                vec![sample_change()],
                &AnalysisOptions::default(),
            )
        })
    });
}

criterion_group!(benches, bench_normalization, bench_tokenization, bench_full_report);
criterion_main!(benches);
