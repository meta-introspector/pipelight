//! Implementation of `pipelight remote ...`.

mod install;
mod matrix;
mod run;
pub mod transparent;

use crate::types::remote::{Remote, RemoteCommands};
use miette::Result;

pub fn execute(remote: &Remote) -> Result<()> {
    match &remote.commands {
        RemoteCommands::Install(options) => install::execute(options),
        RemoteCommands::Run(options) => run::execute(options),
        RemoteCommands::Generate(options) => matrix::execute(options),
    }
}
