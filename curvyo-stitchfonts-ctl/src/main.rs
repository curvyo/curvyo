//! `curvyo-stitchfonts`: the stitch font converter's command line (ADR 0100 decision 1,
//! `specs/0160-embroidery` EM63). It only reads and writes files; the library converts.
//!
//! ```text
//! curvyo-stitchfonts convert --upstream <dir> --commits <commits.tsv> --review <underlying.toml> --out <dir> [--converter <ref>]
//! curvyo-stitchfonts check --catalogue <dir> --review <underlying.toml> [--upstream <dir>]
//! ```

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use curvyo_stitchfonts_ctl::check::check;
use curvyo_stitchfonts_ctl::convert::{UpstreamFolder, convert};
use curvyo_stitchfonts_ctl::review::read_review;

/// The `--name value` options after the subcommand.
fn options(args: &[String]) -> Result<HashMap<String, String>> {
    let mut out = HashMap::new();
    let mut it = args.iter();
    while let Some(key) = it.next() {
        let Some(name) = key.strip_prefix("--") else {
            bail!("unexpected argument {key}");
        };
        let value = it
            .next()
            .with_context(|| format!("--{name} needs a value"))?;
        out.insert(name.to_owned(), value.clone());
    }
    Ok(out)
}

fn required<'a>(options: &'a HashMap<String, String>, name: &str) -> Result<&'a str> {
    options
        .get(name)
        .map(String::as_str)
        .with_context(|| format!("--{name} is required"))
}

/// Every file below `dir`, by its path relative to `dir` with `/`, sorted.
fn files_below(dir: &Path) -> Result<Vec<(String, Vec<u8>)>> {
    let mut out = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        for item in std::fs::read_dir(dir.join(&rel))? {
            let item = item?;
            let path = rel.join(item.file_name());
            if item.file_type()?.is_dir() {
                stack.push(path);
            } else {
                let name = path.to_string_lossy().replace('\\', "/");
                out.push((name, std::fs::read(dir.join(&path))?));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// The upstream folders below `dir` (hidden ones left out), sorted by name.
fn folder_names(dir: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for item in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let item = item?;
        let name = item.file_name().to_string_lossy().into_owned();
        if item.file_type()?.is_dir() && !name.starts_with('.') {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

/// `commits.tsv`: per line the folder, its last commit and that commit's Unix time.
fn read_commits(text: &str) -> Result<BTreeMap<String, (String, i64)>> {
    let mut out = BTreeMap::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let parts: Vec<&str> = line.split('\t').collect();
        let [folder, commit, time] = parts.as_slice() else {
            bail!("commits.tsv: expected folder, commit and time in {line:?}");
        };
        out.insert(
            (*folder).to_owned(),
            ((*commit).to_owned(), time.trim().parse()?),
        );
    }
    Ok(out)
}

/// The converter's ref: `--converter`, else `tool.toml`'s `commit` in the output.
fn converter_ref(options: &HashMap<String, String>, out: &Path) -> String {
    options.get("converter").cloned().unwrap_or_else(|| {
        std::fs::read_to_string(out.join("tool.toml"))
            .ok()
            .and_then(|t| t.parse::<toml::Table>().ok())
            .and_then(|t| t.get("commit").and_then(|c| c.as_str()).map(str::to_owned))
            .unwrap_or_default()
    })
}

fn run_convert(options: &HashMap<String, String>) -> Result<()> {
    let upstream = Path::new(required(options, "upstream")?);
    let commits = read_commits(&std::fs::read_to_string(required(options, "commits")?)?)?;
    let review = read_review(&std::fs::read_to_string(required(options, "review")?)?)?;
    let out = Path::new(required(options, "out")?);
    let mut folders = Vec::new();
    for id in folder_names(upstream)? {
        let (commit, time) = commits
            .get(&id)
            .cloned()
            .with_context(|| format!("commits.tsv has no line for {id}"))?;
        let files = files_below(&upstream.join(&id))?;
        folders.push(UpstreamFolder {
            id,
            files,
            commit,
            time,
        });
    }
    let written = convert(&folders, &review, &converter_ref(options, out));
    let fonts = out.join("fonts");
    if fonts.exists() {
        std::fs::remove_dir_all(&fonts)?;
    }
    for (path, bytes) in &written {
        let target = out.join(path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&target, bytes)?;
    }
    println!("{} files written", written.len());
    Ok(())
}

fn run_check(options: &HashMap<String, String>) -> Result<()> {
    let catalogue = Path::new(required(options, "catalogue")?);
    let review = read_review(&std::fs::read_to_string(required(options, "review")?)?)?;
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for name in [
        curvyo_stitchfonts_ctl::convert::INDEX,
        curvyo_stitchfonts_ctl::convert::TABLE,
    ] {
        if let Ok(bytes) = std::fs::read(catalogue.join(name)) {
            files.insert(name.to_owned(), bytes);
        }
    }
    if catalogue.join("fonts").is_dir() {
        for (path, bytes) in files_below(&catalogue.join("fonts"))? {
            files.insert(format!("fonts/{path}"), bytes);
        }
    }
    let upstream = options
        .get("upstream")
        .map(|d| folder_names(Path::new(d)))
        .transpose()?;
    let problems = check(&files, &review, upstream.as_deref());
    if problems.is_empty() {
        println!("check passed");
        return Ok(());
    }
    for problem in &problems {
        eprintln!("{problem}");
    }
    bail!("{} problems", problems.len())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = args.split_first() else {
        bail!("usage: curvyo-stitchfonts convert|check --option value ...");
    };
    let options = options(rest)?;
    match command.as_str() {
        "convert" => run_convert(&options),
        "check" => run_check(&options),
        other => bail!("unknown command {other}"),
    }
}
