# Security Policy

## Reporting security problems

**DO NOT CREATE A GITHUB ISSUE** to report a security problem.

Instead, use the private
[Report a Vulnerability](https://github.com/hoodieshq/token-authority-handshake/security/advisories/new)
form and provide a helpful title and detailed description of the problem.

Expect a response as fast as possible in the advisory, typically within 72 hours.

If you do not receive a response in the advisory, contact the maintainers
directly with the full URL of the advisory you created. Do not include
attachments or details sufficient for exploitation in that message; only
provide such details in the advisory.

## Scope

Only the on-chain program in [`program`](./program) is in scope. The
`interface`, `clients/rust` and `clients/js` packages are supporting code; issues in
them are still welcome but are not treated as security advisories unless they
lead to an on-chain impact.
