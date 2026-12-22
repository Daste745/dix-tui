use std::fs;

use misstep::Result;
use pound::Parse;

use crate::profile::Profile;

mod diff;
mod profile;
mod tui;
mod widgets;

#[derive(Parse)]
struct Cli {}

const PROFILES_DIR: &str = "/nix/var/nix/profiles";

fn main() -> Result<()> {
    let _ = Cli::parse();

    let paths = fs::read_dir(PROFILES_DIR)?;
    let mut profiles: Vec<Profile> = paths
        .flatten()
        .filter(|p| p.path().is_symlink())
        .filter(|p| !(p.file_name().to_string_lossy() == "system"))
        .filter(|p| !(p.file_name().to_string_lossy() == "default"))
        .flat_map(|p| Profile::try_from(p.path()))
        .collect();
    profiles.sort_by_key(|p| p.generation);

    let terminal = ratatui::init();
    let mut state = tui::TuiState::new(profiles);
    let result = tui::run(terminal, &mut state);
    ratatui::restore();
    result
}
