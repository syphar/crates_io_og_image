//! Renders images without avatars, so no network is involved.

use crates_io_og_image::{OgImageAuthorData, OgImageData, OgImageGenerator};
use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use std::cell::Cell;
use std::sync::Arc;
use tokio::runtime::Runtime;
use tokio::task::JoinSet;

const CONCURRENT_IMAGES: u64 = 16;

/// Renders an image with different content for each `seed`.
async fn render(generator: &OgImageGenerator, seed: u32) -> Vec<u8> {
    generator
        .generate(OgImageData {
            name: &format!("example-crate-{seed}"),
            version: &format!("1.2.{seed}"),
            description: Some(&format!(
                "Example crate number {seed}, with a description that is long enough to wrap onto a second line of the image"
            )),
            license: Some("MIT OR Apache-2.0"),
            tags: &["example", "testing", &format!("tag-{seed}")],
            authors: &[
                OgImageAuthorData::new(&format!("alice-{seed}"), None),
                OgImageAuthorData::new(&format!("bob-{seed}"), None),
            ],
            lines_of_code: Some(2000 + seed),
            crate_size: 75_000 + seed,
            releases: 5 + seed,
        })
        .await
        .unwrap()
}

fn crates_io(c: &mut Criterion) {
    let runtime = Runtime::new().unwrap();

    // Typst memoizes across compilations, so rendering the same input again
    // would mostly measure its cache.
    let seed = Cell::new(0);
    let next_seed = || {
        seed.set(seed.get() + 1);
        seed.get()
    };

    let mut group = c.benchmark_group("crates.io");
    group.sample_size(50);

    // Includes loading the fonts, but not a cold Typst cache.
    group.bench_function("new generator", |b| {
        b.to_async(&runtime).iter(|| {
            let seed = next_seed();
            async move { render(&OgImageGenerator::from_environment().unwrap(), seed).await }
        });
    });

    let generator = Arc::new(OgImageGenerator::from_environment().unwrap());
    group.bench_function("reused generator", |b| {
        b.to_async(&runtime)
            .iter(|| render(&generator, next_seed()));
    });

    #[cfg(feature = "oxipng")]
    {
        let generator = OgImageGenerator::from_environment().unwrap().with_oxipng();
        group.bench_function("reused generator, oxipng", |b| {
            b.to_async(&runtime)
                .iter(|| render(&generator, next_seed()));
        });
    }

    group.throughput(Throughput::Elements(CONCURRENT_IMAGES));
    group.bench_function(format!("{CONCURRENT_IMAGES} images at once"), |b| {
        b.to_async(&runtime).iter(|| {
            let mut tasks = JoinSet::new();
            for _ in 0..CONCURRENT_IMAGES {
                let generator = generator.clone();
                let seed = next_seed();
                tasks.spawn_on(
                    async move { render(&generator, seed).await },
                    runtime.handle(),
                );
            }
            tasks.join_all()
        });
    });

    group.finish();
}

criterion_group!(benches, crates_io);
criterion_main!(benches);
