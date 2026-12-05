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

//! Defines the structure of the TOML configuration file.

use indexmap::IndexMap;
use serde::Deserialize;
use std::collections::HashMap;

pub(crate) type EnvironmentVariables = IndexMap<String, EnvVariableOption>;

/// The TOML file to load environment variables from.
#[derive(Deserialize, Debug, Eq, PartialEq)]
pub(crate) struct ConfigFile {
    #[serde(flatten)]
    pub(crate) vars: EnvironmentVariables,

    // Deprecated
    pub(crate) shell: Option<HashMap<String, IndexMap<String, EnvVariableValue>>>,
}

#[derive(Deserialize, Debug, Eq, PartialEq)]
#[serde(untagged)]
pub(crate) enum EnvVariableOption {
    General(EnvVariableValue),
    Specific(IndexMap<String, EnvVariableValue>),
}

/// Enum of possible environment variable value types.
#[derive(Deserialize, Debug, Eq, PartialEq)]
#[serde(untagged)]
pub(crate) enum EnvVariableValue {
    // An empty TOML array matches both variants. Treat [] as a path and [[]] as a list.
    Path(Vec<String>),
    Array(Vec<Vec<String>>),
    Set(bool),
    String(String),
}
