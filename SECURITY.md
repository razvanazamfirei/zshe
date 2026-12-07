# Security policy

## Report a vulnerability

[Send a private vulnerability report] to the Zshe maintainers through GitHub. Keep the details in the private report while the issue is being investigated.

Include the output of `zshe --version`, your operating system, and the shell and version involved. Describe what you expected, what happened, and the impact. If configuration matters, include the smallest example you can with invented values. Generated scripts, trace logs, and crash reports can contain environment values and personal paths. Redact these before sharing.

## Shell configuration

Zshe reads TOML and writes a script to standard output. Run `zshe bash`, `zshe zsh`, or `zshe fish` to inspect the script. When you source the output, the shell evaluates it with your account’s permissions. An explicit command substitution such as `$(uname -s)` runs at that point. Only source output from a configuration you trust.

Report cases where literal text or the value of an expanded environment variable unexpectedly executes as shell code. Also report parsing or validation failures that write a partial script to standard output, where a startup file might source it.

## Release integrity

Use the same private channel if the code in a published crate or release binary appears to differ from its source tag, or if someone can publish through the release workflow without authorization. Include the version, the download URL, and the affected platform so the maintainers can identify the artifact.

[Send a private vulnerability report]: https://github.com/razvanazamfirei/zshe/security/advisories/new
