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

//! # Xshe
//! Set **Sh**ell **E**nvironment variables across multiple shells.
//! View the README (`README.md`) for more information.
//!
//! ## License
//!
//! Licensed under either of
//!
//! * Apache License, Version 2.0 (`LICENSE-APACHE` or <http://www.apache.org/licenses/LICENSE-2.0>)
//! * MIT license (`LICENSE-MIT` or <http://opensource.org/licenses/MIT>)
//!
//! at your option.

#![forbid(unsafe_code)]

mod cli;
mod convert;
mod structure;

use clap::Parser;
use human_panic::setup_panic;
use log::{debug, error, info, warn};
use std::io::{self, ErrorKind, Read, Write, stdin};
use std::path::{Path, PathBuf};
use std::{env, fs, process::exit};

use crate::cli::Cli;
use crate::structure::ConfigFile;

fn main() {
    setup_panic!();
    let cli_options = Cli::parse();

    env_logger::Builder::new()
        .filter_level(cli_options.verbose.log_level_filter())
        .format_timestamp(None)
        .format_module_path(false)
        .format_target(false)
        .format_indent(Some(8)) // Aligns the first line with the other lines
        .init();

    // Explicit input modes take precedence over the configured default file.
    let file = cli_options.file.or_else(|| {
        env::var_os("XSHE_CONFIG")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
    });
    let (toml_string, file_name) = if let Some(text) = cli_options.text {
        (text, String::from("<STRING>"))
    } else if cli_options.pipe || file.as_deref() == Some(Path::new("-")) {
        (read_stdin(), String::from("<STDIN>"))
    } else {
        read_config_file(file)
    };
    info!("Reading file data from {file_name}");
    let file_data = ConfigFile::parse(&toml_string).unwrap_or_else(|err| {
        error!("{file_name}: {err}");
        exit(exitcode::CONFIG);
    });

    // Deprecation warning
    if file_data.shell.is_some() {
        warn!(
            "Using [shell.SHELL] notation is deprecated\n\
            See https://github.com/superatomic/xshe/issues/30\n\
            To be removed in release v1.0.0"
        );
    }

    let script = convert::to_shell_source(&file_data, cli_options.shell).unwrap_or_else(|err| {
        error!("{file_name}: {}", err.message);
        exit(err.code);
    });
    let mut stdout = io::stdout().lock();
    if let Err(err) = stdout
        .write_all(script.as_bytes())
        .and_then(|()| stdout.flush())
        && err.kind() != ErrorKind::BrokenPipe
    {
        error!("Could not write shell script: {err}");
        exit(exitcode::IOERR);
    }
}

fn read_config_file(file: Option<PathBuf>) -> (String, String) {
    let custom_location = file.is_some();
    let file = file.unwrap_or_else(get_file_path_default);

    // Read the contents of the file.
    // Exit with an error message and exit code if an error occurs.
    let toml_string = match fs::read_to_string(&file) {
        Ok(string) => string,
        Err(e) => exit_with_file_error(e.kind(), &file.to_string_lossy(), custom_location),
    };
    (toml_string, file.display().to_string())
}

fn exit_with_file_error(kind: ErrorKind, file_name: &str, file_option_set: bool) -> ! {
    //! Displays an error message and exits with a specific exit code.
    let exit_code: i32 = match kind {
        // The file doesn't exist!
        ErrorKind::NotFound => {
            // Select an informative help message.
            let help_msg = match file_option_set {
                false => {
                    "Make sure that you have a xshe.toml file in the default location\n\
                    or try setting --file to point to a custom location"
                }
                true => "Is --file or $XSHE_CONFIG set correctly?",
            };

            error!("The file {:?} does not exist\n{}", file_name, help_msg);
            exitcode::NOINPUT
        }

        ErrorKind::IsADirectory => {
            error!("{file_name:?} is a directory");
            exitcode::DATAERR
        }

        // Permission Error!
        ErrorKind::PermissionDenied => {
            error!("Can't access {:?}: Permission denied", file_name);
            exitcode::NOPERM
        }

        // Not UTF-8
        ErrorKind::InvalidData => {
            error!(
                "The file {:?} is not a UTF-8 text file\n\
                Did you specify a file with a different encoding by accident?",
                file_name,
            );
            exitcode::DATAERR
        }

        // Other. Just display the name, and exit.
        _ => {
            error!("Error while trying to access {:?}: {:?}", file_name, kind);
            exitcode::UNAVAILABLE
        }
    };
    exit(exit_code);
}

fn get_file_path_default() -> PathBuf {
    //! Gets the default file path for `xshe.toml` if the `-f`/`--file` option is not set.

    // Get the directory where the file is located.
    // If `$XDG_CONFIG_HOME` is set, use that,
    // otherwise use the default location determined by the XDG Base Directory Specification.
    // Spec: https://specifications.freedesktop.org/basedir-spec/basedir-spec-latest.html
    let xdg_config_home: PathBuf = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| {
            dirs::home_dir()
                .unwrap_or_else(|| {
                    error!("Could not determine the location of the home directory");
                    exit(exitcode::NOUSER);
                })
                .join(".config")
        });

    info!(
        "Using default xshe.toml location: {}",
        xdg_config_home.to_string_lossy(),
    );

    xdg_config_home.join("xshe.toml")
}

fn read_stdin() -> String {
    //! Read all text from stdin.
    let mut buffer = String::new();
    stdin()
        .lock()
        .read_to_string(&mut buffer)
        .unwrap_or_else(|e| {
            // If something went wrong,
            // display a nice error message instead of panicking.
            error!("The following error occurred while reading from standard input:");
            exit_with_file_error(e.kind(), "<STDIN>", false);
        });
    debug!("The following input was read from stdin:\n{buffer}");
    buffer
}
