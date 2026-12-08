# Security

Please report security problems privately through
[the advisory form](https://github.com/TachyonConcepts/NanoClock/security/advisories/new),
not in a public issue. Only the latest release gets fixes.

What counts: a panic or an out-of-bounds access on any input, unsound
`unsafe` (there is a little in `src/clock.rs`, for the OS clock calls), or a
`Date` header that is malformed in a way a client or a cache could trip over.

"It is only twice as fast on my machine" is not a security problem. Please
open a normal issue for that one.
