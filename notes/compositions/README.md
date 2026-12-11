# Compositions

Compositions connect an app's concepts. The `.app` file supplies concept
instances and their parameter bindings. In `.composition` files, requests
define what callers can ask for, reactions connect successful actions to
other actions, and views describe reads. Code generation compiles these
declarations to Rust.

Start with the [application file](01-application-file.md). The
[composition language](02-language.md) describes the declarations and how
a flow runs. For source locations and crate responsibilities, see
[Names, files, and crates](03-naming-and-crates.md). For programs that act
outside a flow, see [Effects and drivers](../engine/10-effects-and-drivers.md).
