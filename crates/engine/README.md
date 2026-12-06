# engine

`engine` is a runtime placeholder. Its only type is `engine::Ref`, an
opaque identity used by generated code. It does not allocate identities yet.

For example, a generated `PostId` wraps an `engine::Ref`. The wrapper
keeps a post identity distinct from an identity of any other set.

Run `cargo test -p examples-app` to compile and exercise generated types
that use `Ref`. See [Identities](../../notes/ssf/08-identities.md) for the
SSF identity rules.
