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

use std::borrow::Cow;

use indexmap::IndexMap;
use toml::Spanned;
use toml::de::{DeArray, DeTable, DeValue};

type Table<'a, T> = IndexMap<Cow<'a, str>, T>;
type Node<'a> = Spanned<DeValue<'a>>;
type Values<'a> = Table<'a, EnvVariableValue<'a>>;
pub(crate) type EnvironmentVariables<'a> = Table<'a, EnvVariableOption<'a>>;

#[derive(Debug)]
pub(crate) struct ConfigFile<'a> {
    pub(crate) vars: EnvironmentVariables<'a>,
    pub(crate) shell: Option<Table<'a, Values<'a>>>,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum EnvVariableOption<'a> {
    General(EnvVariableValue<'a>),
    Specific(Values<'a>),
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum EnvVariableValue<'a> {
    Path(Vec<Cow<'a, str>>),
    Array(Vec<Cow<'a, str>>),
    Set(bool),
    String(Cow<'a, str>),
}

impl<'a> ConfigFile<'a> {
    pub(crate) fn parse(source: &'a str) -> Result<Self, String> {
        let mut document = DeTable::parse(source)
            .map_err(|e| e.to_string())?
            .into_inner();
        let values = |node| decode_map(as_table(source, node)?, |node| decode_value(source, node));
        let shell = document
            .remove("shell")
            .map(|node| decode_map(as_table(source, node)?, values))
            .transpose()
            .map_err(|e| format!("shell: {e}"))?;

        let vars = decode_map(document, |node| {
            if node.get_ref().is_table() {
                values(node).map(EnvVariableOption::Specific)
            } else {
                decode_value(source, node).map(EnvVariableOption::General)
            }
        })?;
        Ok(Self { vars, shell })
    }
}

fn decode_map<'a, T>(
    table: DeTable<'a>,
    decode: impl Fn(Node<'a>) -> Result<T, String>,
) -> Result<Table<'a, T>, String> {
    let mut result = Table::with_capacity(table.len());
    for (key, node) in table {
        let key = key.into_inner();
        let value = decode(node).map_err(|e| format!("{key}: {e}"))?;
        result.insert(key, value);
    }
    Ok(result)
}

fn as_table<'a>(source: &str, node: Node<'a>) -> Result<DeTable<'a>, String> {
    let offset = node.span().start;
    match node.into_inner() {
        DeValue::Table(table) => Ok(table),
        other => Err(type_error(source, offset, "a table", &other)),
    }
}

fn decode_value<'a>(source: &str, node: Node<'a>) -> Result<EnvVariableValue<'a>, String> {
    let offset = node.span().start;
    match node.into_inner() {
        DeValue::String(text) => Ok(EnvVariableValue::String(text)),
        DeValue::Boolean(flag) => Ok(EnvVariableValue::Set(flag)),
        DeValue::Array(items) => decode_array(source, items),
        other => Err(type_error(
            source,
            offset,
            "a string, boolean, or array",
            &other,
        )),
    }
}

fn decode_array<'a>(source: &str, items: DeArray<'a>) -> Result<EnvVariableValue<'a>, String> {
    // [] is a path. [[]] is a fish list with zero elements.
    let nested = items.first().is_some_and(|item| item.get_ref().is_array());
    let mut values = Vec::with_capacity(items.len());
    for item in items {
        if nested {
            let offset = item.span().start;
            let group = match item.into_inner() {
                DeValue::Array(group) => group,
                other => return Err(type_error(source, offset, "an array of strings", &other)),
            };
            for element in group {
                values.push(array_string(source, element)?);
            }
        } else {
            values.push(array_string(source, item)?);
        }
    }
    Ok(if nested {
        EnvVariableValue::Array(values)
    } else {
        EnvVariableValue::Path(values)
    })
}

fn array_string<'a>(source: &str, node: Node<'a>) -> Result<Cow<'a, str>, String> {
    let offset = node.span().start;
    match node.into_inner() {
        DeValue::String(text) => Ok(text),
        other => Err(type_error(source, offset, "a string", &other)),
    }
}

fn type_error(source: &str, offset: usize, expected: &str, actual: &DeValue<'_>) -> String {
    let (line, column) = line_column(source, offset);
    format!(
        "expected {expected}, found {} at line {line}, column {column}",
        actual.type_str()
    )
}

pub(crate) fn line_column(source: &str, offset: usize) -> (usize, usize) {
    let prefix = &source[..offset];
    let line = prefix.bytes().filter(|&c| c == b'\n').count() + 1;
    let column = prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    (line, column)
}
