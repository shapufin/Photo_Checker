//! Command-line surface. Contract for the GUI: every command supports
//! `--progress json` and prints one JSON object per line on stdout.
//! Exit codes (stable, the GUI branches on them):
//!   0 ok, 1 unexpected error, 2 bad usage, 3 guard refused, 4 partial failure.

use clap::{Parser, Subcommand};
use pd_core::Config;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "pd",
    version,
    about = "Non-destructive photo deduplication and integrity scanner"
)]
struct Cli {
    /// Config file. Defaults to ./config/default.toml then ~/.config/pd/config.toml
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    #[arg(long, global = true, default_value = "text")]
    progress: String,
    #[arg(long, global = true)]
    quiet: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Initialize an output directory and its database.
    Init { outdir: PathBuf },
    /// Discover files and build the inventory (stage 0). No decoding.
    Scan {
        #[arg(required = true)]
        roots: Vec<PathBuf>,
        #[arg(long, default_value = "pd.db")]
        db: PathBuf,
        #[arg(long)]
        resume: bool,
    },
    /// Compute fingerprints. Safe to interrupt; re-running resumes.
    Fingerprint {
        #[arg(long, default_value = "pd.db")]
        db: PathBuf,
        #[arg(long)]
        only_missing: bool,
        #[arg(long)]
        limit: Option<usize>,
    },
    /// Check integrity / find damaged files.
    Integrity {
        #[arg(long, default_value = "pd.db")]
        db: PathBuf,
        #[arg(long)]
        deep: bool,
    },
    /// Group into clusters. Writes clusters, changes nothing on disk.
    Group {
        #[arg(long, default_value = "pd.db")]
        db: PathBuf,
        #[arg(long, default_value = "visual")]
        mode: String,
    },
    /// Write a plan file. Read-only with respect to user data.
    Plan {
        #[arg(long, default_value = "pd.db")]
        db: PathBuf,
        #[arg(long, default_value = "./plans")]
        out: PathBuf,
    },
    /// Execute a plan.
    Apply {
        plan: PathBuf,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        yes: bool,
    },
    /// Reverse an applied journal.
    Undo {
        journal: PathBuf,
        #[arg(long)]
        dry_run: bool,
    },
    /// Export a report (html, json, csv).
    Report {
        #[arg(long, default_value = "pd.db")]
        db: PathBuf,
        #[arg(long, default_value = "report.html")]
        out: PathBuf,
    },
    /// Accuracy harness against a labelled corpus.
    Eval {
        #[arg(long)]
        root: PathBuf,
        #[arg(long)]
        labels: PathBuf,
    },
}

fn load_config(p: Option<PathBuf>) -> anyhow::Result<Config> {
    let path = p.or_else(|| {
        let local = PathBuf::from("config/default.toml");
        let candidate = local.exists().then_some(local).or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config/pd/config.toml"))
        });
        candidate.filter(|path| path.exists())
    });
    match path {
        Some(p) => {
            let text = std::fs::read_to_string(&p)?;
            Ok(toml::from_str(&text)?)
        }
        None => Ok(Config::default()),
    }
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let cfg = load_config(cli.config)?;
    cfg.validate().map_err(anyhow::Error::msg)?;
    match cli.cmd {
        Cmd::Init { outdir } => {
            std::fs::create_dir_all(&outdir)?;
            pd_scan::db::Db::open(&outdir.join("index.sqlite"), cfg.scan.db_busy_timeout_ms)?;
        }
        Cmd::Scan { roots, db, resume } => {
            let mut sink = pd_scan::NullSink;
            for r in &roots {
                pd_scan::run(r, &cfg, &db, &mut sink)?;
            }
            let _ = resume;
        }
        Cmd::Fingerprint { .. } => anyhow::bail!("not implemented: milestone M2"),
        Cmd::Integrity { .. } => anyhow::bail!("not implemented: milestone M3"),
        Cmd::Group { .. } => anyhow::bail!("not implemented: milestone M5"),
        Cmd::Plan { .. } => anyhow::bail!("not implemented: milestone M6"),
        Cmd::Apply { plan, dry_run, yes } => {
            if !yes && !dry_run {
                anyhow::bail!("refusing to apply without --yes (or use --dry-run)");
            }
            let r = pd_apply::apply_plan(&plan, dry_run)?;
            println!(
                "created={} skipped={} failed={}",
                r.created, r.skipped, r.failed
            );
        }
        Cmd::Undo { journal, dry_run } => {
            println!(
                "undone={}",
                pd_apply::undo::undo_journal(&journal, dry_run)?
            );
        }
        Cmd::Report { .. } => anyhow::bail!("not implemented: milestone M8"),
        Cmd::Eval { .. } => anyhow::bail!("not implemented: milestone M9"),
    }
    Ok(())
}
