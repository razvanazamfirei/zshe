// Copyright 2022 Ethan Kinnear
//
// Licensed under the Apache License, Version 2.0, <LICENSE-APACHE or
// http://apache.org/licenses/LICENSE-2.0> or the MIT license <LICENSE-MIT or
// http://opensource.org/licenses/MIT>, at your option. This file may not be
// copied, modified, or distributed except according to those terms.
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Defines the CLI interface for Zshe.

use clap::{ArgGroup, Parser, ValueEnum, ValueHint};
use clap_verbosity_flag::{Verbosity, WarnLevel};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(version, about = env!("CARGO_PKG_DESCRIPTION"))]
#[command(after_long_help = concat!(
    "Documentation: ", env!("CARGO_PKG_REPOSITORY"), "/tree/main/docs",
    "\nSource: ", env!("CARGO_PKG_REPOSITORY"),
))]
#[command(arg_required_else_help = true, group = ArgGroup::new("mode").multiple(false))]
pub struct Cli {
    /// Shell to generate assignments for
    #[arg(value_enum, index = 1)]
    pub shell: Shell,

    /// Read TOML from FILE (use - for standard input)
    ///
    /// Defaults to $ZSHE_CONFIG or to zshe.toml in $XDG_CONFIG_HOME (usually ~/.config).
    #[arg(short, long, value_name = "FILE", value_hint = ValueHint::FilePath)]
    #[arg(group = "mode")]
    pub file: Option<PathBuf>,

    /// Read TOML from the supplied string
    #[arg(short, long, value_name = "TOML", value_hint = ValueHint::Other)]
    #[arg(visible_alias = "toml", group = "mode")]
    pub text: Option<String>,

    /// Read TOML from standard input
    #[arg(short, long)]
    #[arg(alias = "stdin", group = "mode")]
    pub pipe: bool,

    #[command(flatten)]
    pub verbose: Verbosity<WarnLevel>,
}

#[derive(ValueEnum, Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Shell {
    Bash,
    Fish,
    Zsh,
}
