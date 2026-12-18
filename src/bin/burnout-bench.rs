use burnout::{Index, Preferences};
use std::{hint::black_box, time::Instant};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("Usage: burnout-bench <fixture Codex home>")?;
    let path = std::path::Path::new(&path);
    let mut prefs = Preferences::default();
    prefs.approved.insert("/fixture/Project".into());
    let mut idx = Index::default();
    for name in ["first", "unchanged", "unchanged"] {
        let now = Instant::now();
        let snapshot = black_box(idx.scan(path, &prefs)?);
        let tokens = snapshot
            .projects
            .values()
            .flatten()
            .map(|s| s.total())
            .sum::<u64>();
        println!(
            "{name}: {:.2} ms; {} files, {} parsed, {} errors, {tokens} tokens",
            now.elapsed().as_secs_f64() * 1000.,
            snapshot.files,
            snapshot.reparsed,
            snapshot.errors
        );
    }
    Ok(())
}
