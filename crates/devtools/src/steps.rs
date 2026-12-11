//! What happens in the level before a snapshot, in the order given.

use clap::{Arg, ArgAction, ArgMatches, Args, Command, FromArgMatches};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SnapshotStep {
    /// Runs this many world tics.
    Tics(u32),
    /// Triggers the walk-over action of this line, crossed from its front.
    Cross(usize),
    /// Triggers the use action of this line, from its front.
    Use(usize),
}

/// `--tics`, `--cross` and `--use`, each repeatable, in command-line order.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SnapshotSteps(pub Vec<SnapshotStep>);

impl FromArgMatches for SnapshotSteps {
    fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
        let mut steps = Vec::new();
        collect(matches, "tics", SnapshotStep::Tics, &mut steps);
        collect(matches, "cross", SnapshotStep::Cross, &mut steps);
        collect(matches, "use", SnapshotStep::Use, &mut steps);
        steps.sort_by_key(|&(index, _)| index);
        Ok(Self(steps.into_iter().map(|(_, step)| step).collect()))
    }

    fn update_from_arg_matches(
        &mut self,
        matches: &ArgMatches,
    ) -> Result<(), clap::Error> {
        *self = Self::from_arg_matches(matches)?;
        Ok(())
    }
}

impl Args for SnapshotSteps {
    fn augment_args(command: Command) -> Command {
        command
            .arg(
                Arg::new("tics")
                    .long("tics")
                    .value_name("N")
                    .value_parser(clap::value_parser!(u32))
                    .action(ArgAction::Append)
                    .help("Run N world tics first; repeatable, in order"),
            )
            .arg(
                Arg::new("cross")
                    .long("cross")
                    .value_name("LINE")
                    .value_parser(clap::value_parser!(usize))
                    .action(ArgAction::Append)
                    .help("Trigger LINE's walk-over action first; repeatable"),
            )
            .arg(
                Arg::new("use")
                    .long("use")
                    .value_name("LINE")
                    .value_parser(clap::value_parser!(usize))
                    .action(ArgAction::Append)
                    .help("Trigger LINE's use action first; repeatable"),
            )
    }

    fn augment_args_for_update(command: Command) -> Command {
        Self::augment_args(command)
    }
}

fn collect<T: Copy + Send + Sync + 'static>(
    matches: &ArgMatches,
    id: &str,
    step: fn(T) -> SnapshotStep,
    out: &mut Vec<(usize, SnapshotStep)>,
) {
    if let (Some(values), Some(indices)) =
        (matches.get_many::<T>(id), matches.indices_of(id))
    {
        out.extend(indices.zip(values.copied().map(step)));
    }
}
