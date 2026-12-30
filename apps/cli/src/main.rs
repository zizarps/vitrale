//! Command line interface. It only presents what `optimizer-core` provides.

mod changes;
mod output;
mod views;

use std::io::{self, Write};
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::Duration;

use clap::{Args, Parser, Subcommand, ValueEnum};
use optimizer_core::{Catalog, CoreError, Engine, Locale, ProcessSort, build_tree, init_logging};
use tracing::level_filters::LevelFilter;

use crate::output::Output;

/// Exit code for failures of the core. Clap uses 2 for wrong arguments.
const FAILURE: u8 = 1;

#[derive(Parser)]
#[command(name = "optimizer", version, about, arg_required_else_help = true)]
struct Cli {
    /// Print JSON instead of text
    #[arg(long, global = true)]
    json: bool,
    /// Print diagnostic messages to standard error (-vv for more)
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    verbose: u8,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Describe the operating system and hardware
    Info,
    /// Measure resource usage once
    Status(Window),
    /// Measure resource usage periodically until interrupted
    Monitor(MonitorArgs),
    /// List running processes
    Processes(ProcessArgs),
    /// Show what this machine is able to measure
    Capabilities(Window),
    /// Report problems found in real measurements
    Diagnose(Window),
    /// List optimizations, their state and what they would change
    Optimizations,
    /// Apply optimizations. Without --yes, only show what would change
    Apply(changes::ApplyArgs),
    /// Undo changes made by this program
    Restore(changes::RestoreArgs),
    /// List the changes made by this program
    History,
    /// Delete old temporary files. Without --yes, only show what would be deleted
    Clean(changes::CleanArgs),
    /// List or change the programs that start with the session
    Startup {
        #[command(subcommand)]
        action: changes::StartupAction,
    },
    /// List installed applications
    Apps,
    /// Apply optimizations only while a game runs
    Games {
        #[command(subcommand)]
        action: changes::GamesAction,
    },
    /// Read or change the configuration
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
}

#[derive(Args, Clone, Copy)]
struct Window {
    /// Milliseconds to observe before reporting rates
    #[arg(long = "window", value_name = "MS", default_value_t = 1_000,
          value_parser = clap::value_parser!(u64).range(200..=60_000))]
    milliseconds: u64,
}

impl Window {
    const fn duration(self) -> Duration {
        Duration::from_millis(self.milliseconds)
    }
}

#[derive(Args)]
struct MonitorArgs {
    /// Milliseconds between samples [default: monitoring.interval_ms]
    #[arg(long, value_name = "MS", value_parser = clap::value_parser!(u64).range(250..=60_000))]
    interval: Option<u64>,
    /// Stop after this many samples
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    count: Option<u64>,
}

#[derive(Args)]
struct ProcessArgs {
    #[command(flatten)]
    window: Window,
    /// Order of the list
    #[arg(long, value_enum, default_value_t = Sort::Cpu)]
    sort: Sort,
    /// Show at most this many processes
    #[arg(long, value_name = "N", conflicts_with = "tree")]
    limit: Option<usize>,
    /// Only processes whose name contains this text, or with this exact pid
    #[arg(long, value_name = "TEXT", conflicts_with = "tree")]
    filter: Option<String>,
    /// Show parents and children
    #[arg(long)]
    tree: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum Sort {
    Cpu,
    Memory,
    Disk,
    Name,
}

impl From<Sort> for ProcessSort {
    fn from(sort: Sort) -> Self {
        match sort {
            Sort::Cpu => Self::Cpu,
            Sort::Memory => Self::Memory,
            Sort::Disk => Self::Disk,
            Sort::Name => Self::Name,
        }
    }
}

#[derive(Subcommand)]
enum ConfigAction {
    /// Print the current configuration
    Show,
    /// Print where data is stored
    Path,
    /// Change one setting, for example: config set monitoring.interval_ms 500
    Set {
        /// Setting name
        name: String,
        /// New value
        value: String,
    },
}

/// Failure of a command.
enum Failure {
    Core(CoreError),
    Output(io::Error),
}

impl From<CoreError> for Failure {
    fn from(error: CoreError) -> Self {
        Self::Core(error)
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Output(error)
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        // The reader closed the pipe, for example `optimizer processes | head`.
        Err(Failure::Output(error)) if error.kind() == io::ErrorKind::BrokenPipe => {
            ExitCode::SUCCESS
        }
        Err(Failure::Output(error)) => {
            let _ = writeln!(io::stderr(), "{error}");
            ExitCode::from(FAILURE)
        }
        Err(Failure::Core(error)) => {
            // The engine may not exist, so the language comes from the system.
            let locale = Engine::open().map_or(Locale::English, |engine| engine.locale());
            let _ = output::print_error(&error.report(), locale, cli.json);
            ExitCode::from(FAILURE)
        }
    }
}

fn run(cli: &Cli) -> Result<(), Failure> {
    let mut engine = Engine::open()?;
    init_logging(
        &engine,
        match cli.verbose {
            0 => LevelFilter::ERROR,
            1 => LevelFilter::INFO,
            _ => LevelFilter::DEBUG,
        },
    )?;
    let mut out = Output::new(cli.json, Catalog::load(engine.locale())?);

    match &cli.command {
        Command::Info => {
            let info = engine.system_info()?;
            out.show(&info, |text| views::info(text, &info))?;
        }
        Command::Status(window) => {
            let snapshot = engine.snapshot(window.duration())?;
            out.show(&snapshot, |text| views::snapshot(text, &snapshot))?;
        }
        Command::Monitor(arguments) => monitor(&engine, arguments, &mut out)?,
        Command::Processes(arguments) => processes(&engine, arguments, &mut out)?,
        Command::Capabilities(window) => {
            let capabilities = engine.capabilities(window.duration())?;
            out.show(&capabilities, |text| {
                views::capabilities(text, &capabilities);
            })?;
        }
        Command::Diagnose(window) => {
            let findings = engine.diagnose(window.duration())?;
            out.show(&findings, |text| views::findings(text, &findings))?;
        }
        Command::Optimizations => {
            let list = engine.optimizations()?;
            out.show(&list, |text| views::optimizations(text, &list))?;
        }
        Command::Apply(arguments) => changes::apply(&engine, arguments, &mut out)?,
        Command::Restore(arguments) => changes::restore(&engine, arguments, &mut out)?,
        Command::History => {
            let history = engine.history()?;
            out.show(&history, |text| views::history(text, &history))?;
        }
        Command::Clean(arguments) => changes::clean(&engine, arguments, &mut out)?,
        Command::Startup { action } => changes::startup(&engine, action, &mut out)?,
        Command::Apps => {
            let apps = engine.installed_apps();
            out.show(&apps, |text| views::apps(text, &apps))?;
        }
        Command::Games { action } => changes::games(&engine, action, &mut out)?,
        Command::Config { action } => match action {
            ConfigAction::Show => out.show(engine.config(), |text| {
                views::config(text, engine.config());
            })?,
            ConfigAction::Path => out.show(engine.paths(), |text| {
                views::paths(text, engine.paths());
            })?,
            ConfigAction::Set { name, value } => {
                engine.set_setting(name, value)?;
                out.show(engine.config(), |text| views::saved(text, name, value))?;
            }
        },
    }
    Ok(())
}

fn monitor(engine: &Engine, arguments: &MonitorArgs, out: &mut Output) -> Result<(), Failure> {
    // One slot: if the terminal is slow, samples wait instead of piling up.
    let (sender, receiver) = mpsc::sync_channel(1);
    let monitor = engine.start_monitor(
        arguments.interval.map(Duration::from_millis),
        move |snapshot| {
            // Fails only while shutting down, when nobody needs the sample.
            let _ = sender.send(snapshot);
        },
    )?;
    let mut remaining = arguments.count;
    let mut result = Ok(());
    while remaining != Some(0) {
        let Ok(snapshot) = receiver.recv() else {
            break;
        };
        result = out.show(&snapshot, |text| views::snapshot(text, &snapshot));
        if result.is_err() {
            break;
        }
        remaining = remaining.map(|count| count - 1);
    }
    // The receiver goes first so that a blocked sender can finish.
    drop(receiver);
    drop(monitor);
    result.map_err(Failure::from)
}

fn processes(engine: &Engine, arguments: &ProcessArgs, out: &mut Output) -> Result<(), Failure> {
    let mut list = engine.processes(arguments.window.duration())?;
    if let Some(filter) = &arguments.filter {
        let filter = filter.to_lowercase();
        list.retain(|process| {
            process.name.to_lowercase().contains(&filter) || process.pid.to_string() == filter
        });
    }
    optimizer_core::sort_processes(&mut list, arguments.sort.into());
    if arguments.tree {
        let tree = build_tree(list);
        out.show(&tree, |text| views::process_tree(text, &tree))?;
    } else {
        list.truncate(arguments.limit.unwrap_or(usize::MAX));
        out.show(&list, |text| views::process_list(text, &list))?;
    }
    Ok(())
}
