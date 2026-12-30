//! Commands that modify the system.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use clap::{ArgGroup, Args, Subcommand};
use optimizer_core::{CoreError, Engine};
use optimizer_shared::{ChangeRecord, GameProfile};

use crate::output::Output;
use crate::{Failure, views};

#[derive(Args)]
#[command(group = ArgGroup::new("what").required(true).multiple(true))]
pub(crate) struct ApplyArgs {
    /// Identifiers shown by `optimizer optimizations`
    #[arg(group = "what")]
    ids: Vec<String>,
    /// Set of optimizations: gaming, performance, battery or privacy
    #[arg(long, group = "what")]
    profile: Option<String>,
    /// Make the changes
    #[arg(long)]
    yes: bool,
}

#[derive(Args)]
#[command(group = ArgGroup::new("what").required(true))]
pub(crate) struct RestoreArgs {
    /// Record shown by `optimizer history`
    #[arg(group = "what")]
    record: Option<String>,
    /// Undo every active change, newest first
    #[arg(long, group = "what")]
    all: bool,
    /// Restore even if something else modified the value later
    #[arg(long)]
    force: bool,
}

#[derive(Args)]
pub(crate) struct CleanArgs {
    /// Kinds of files [default: every kind when looking, not the optional ones when deleting]
    kinds: Vec<String>,
    /// Delete the files permanently
    #[arg(long)]
    yes: bool,
}

#[derive(Subcommand)]
pub(crate) enum StartupAction {
    /// Show the programs that start with the session
    List,
    /// Let a program start with the session
    Enable {
        /// Identifier shown by `optimizer startup list`
        id: String,
    },
    /// Prevent a program from starting with the session
    Disable {
        /// Identifier shown by `optimizer startup list`
        id: String,
    },
}

#[derive(Subcommand)]
pub(crate) enum GamesAction {
    /// Show the configured games
    List,
    /// Add or replace a game
    Add {
        /// Process name, for example game.exe
        process: String,
        /// Optimizations to use [default: those of the gaming profile]
        #[arg(long = "optimization", value_name = "ID")]
        optimizations: Vec<String>,
    },
    /// Remove a game
    Remove {
        /// Process name
        process: String,
    },
    /// Wait for games, and restore the previous values when they end
    Watch,
}

fn profile_members(engine: &Engine, id: &str) -> Result<Vec<String>, CoreError> {
    let profiles = engine.profiles();
    let names: Vec<&str> = profiles.iter().map(|profile| profile.id.as_str()).collect();
    let expected = names.join(", ");
    profiles
        .into_iter()
        .find(|profile| profile.id == id)
        .map(|profile| profile.optimizations)
        .ok_or_else(|| CoreError::InvalidValue {
            setting: "profile".to_owned(),
            value: id.to_owned(),
            expected,
        })
}

fn show_change(out: &mut Output, id: &str, record: Option<&ChangeRecord>) -> Result<(), io::Error> {
    out.show(&record, |text| match record {
        Some(record) => views::changed(text, record),
        None => views::unchanged(text, id),
    })
}

pub(crate) fn apply(
    engine: &Engine,
    arguments: &ApplyArgs,
    out: &mut Output,
) -> Result<(), Failure> {
    let mut ids = match &arguments.profile {
        Some(profile) => profile_members(engine, profile)?,
        None => Vec::new(),
    };
    let from_profile = ids.len();
    for id in &arguments.ids {
        if !ids.contains(id) {
            ids.push(id.clone());
        }
    }
    let known = engine.optimizations()?;
    if let Some(unknown) = ids
        .iter()
        .find(|id| !known.iter().any(|item| item.id == **id))
    {
        return Err(CoreError::unknown_item(unknown).into());
    }
    if !arguments.yes {
        let mut list = known;
        list.retain(|item| ids.contains(&item.id));
        return Ok(out.show(&list, |text| views::preview(text, &list))?);
    }
    let mut failure = None;
    for (index, id) in ids.iter().enumerate() {
        match engine.apply(id) {
            Ok(record) => show_change(out, id, record.as_ref())?,
            // A profile is a suggestion for every machine, so what this one
            // lacks is reported and the rest continues.
            Err(error) if index < from_profile => {
                out.warn(&error.report())?;
                if !error.is_not_supported() {
                    failure = Some(error);
                }
            }
            Err(error) => return Err(error.into()),
        }
    }
    failure.map_or(Ok(()), |error| Err(error.into()))
}

pub(crate) fn restore(
    engine: &Engine,
    arguments: &RestoreArgs,
    out: &mut Output,
) -> Result<(), Failure> {
    if let Some(id) = &arguments.record {
        let record = engine.restore(id, arguments.force)?;
        return Ok(show_change(out, id, Some(&record))?);
    }
    let mut failure = None;
    for record in engine.history()? {
        if !record.status.is_active() {
            continue;
        }
        match engine.restore(&record.id, arguments.force) {
            Ok(record) => show_change(out, &record.id, Some(&record))?,
            Err(error) => {
                out.warn(&error.report())?;
                failure = Some(error);
            }
        }
    }
    failure.map_or(Ok(()), |error| Err(error.into()))
}

pub(crate) fn clean(
    engine: &Engine,
    arguments: &CleanArgs,
    out: &mut Output,
) -> Result<(), Failure> {
    let reports = if arguments.yes {
        engine.clean(&arguments.kinds)?
    } else {
        engine.scan_cleanup(&arguments.kinds)?
    };
    Ok(out.show(&reports, |text| {
        views::cleanup(text, &reports, arguments.yes);
    })?)
}

pub(crate) fn startup(
    engine: &Engine,
    action: &StartupAction,
    out: &mut Output,
) -> Result<(), Failure> {
    let (id, enabled) = match action {
        StartupAction::List => {
            let entries = engine.startup_entries();
            return Ok(out.show(&entries, |text| views::startup(text, &entries))?);
        }
        StartupAction::Enable { id } => (id, true),
        StartupAction::Disable { id } => (id, false),
    };
    let record = engine.set_startup(id, enabled)?;
    Ok(show_change(out, id, record.as_ref())?)
}

pub(crate) fn games(
    engine: &Engine,
    action: &GamesAction,
    out: &mut Output,
) -> Result<(), Failure> {
    match action {
        GamesAction::List => {
            let games = engine.games()?;
            out.show(&games, |text| views::games(text, &games))?;
        }
        GamesAction::Add {
            process,
            optimizations,
        } => {
            let optimizations = if optimizations.is_empty() {
                profile_members(engine, "gaming")?
            } else {
                optimizations.clone()
            };
            let game = GameProfile {
                process: process.clone(),
                optimizations,
            };
            engine.set_game(game.clone())?;
            out.show(&game, |text| {
                views::message(text, "games.saved", "process", process);
            })?;
        }
        GamesAction::Remove { process } => {
            engine.remove_game(process)?;
            out.show(&engine.games()?, |text| {
                views::message(text, "games.removed", "process", process);
            })?;
        }
        GamesAction::Watch => watch(engine, out)?,
    }
    Ok(())
}

fn watch(engine: &Engine, out: &mut Output) -> Result<(), Failure> {
    let stop = Arc::new(AtomicBool::new(false));
    let signal = Arc::clone(&stop);
    ctrlc::set_handler(move || signal.store(true, Ordering::Relaxed)).map_err(io::Error::other)?;
    if !out.is_json() {
        out.show(&(), |text| {
            text.line(&text.tr("games.watching"));
        })?;
    }
    let mut result = Ok(());
    engine.watch_games(&stop, |event| {
        if result.is_ok() {
            result = out.show(&event, |text| views::game_event(text, &event));
            if result.is_err() {
                // Nobody is listening: stop, which also restores the values.
                stop.store(true, Ordering::Relaxed);
            }
        }
    })?;
    Ok(result?)
}
