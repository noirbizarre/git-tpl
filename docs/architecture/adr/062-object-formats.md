# ADR-062: Template and project repositories may use SHA-1 or SHA-256

**Status:** Accepted

## Context

Git can create repositories whose object IDs are SHA-256 (`git init --object-format=sha256`).
git-tpl stored every object ID in 20 bytes, so it could not use such a repository
([#272](https://github.com/noirbizarre/git-tpl/issues/272)).

libgit2 2.0 makes SHA-256 support stable, and [git2 0.22](https://github.com/rust-lang/git2-rs/blob/master/CHANGELOG.md)
exposes it without the experimental `unstable-sha256` feature of earlier releases.

## Decision

Upgrade to git2 0.22 with libgit2 2.0.

Each object ID records its format, and each repository reports the one it uses.
The template repository and the project repository may use different formats,
because rendering copies file content into the project and never copies object IDs.

Template commit IDs in trailers and project configuration are 40 or 64 hexadecimal characters.
Existing SHA-1 records remain valid.

In a SHA-256 repository, 40 hexadecimal characters are an abbreviation rather than a full ID.

`git tpl init --create` creates SHA-1 repositories.
A user who wants a SHA-256 project creates it with `git init --object-format=sha256` first.

The backend rejects an ID of the wrong format before passing it to libgit2,
because libgit2 writes past the end of a buffer when it receives one
([git2-rs#1356](https://github.com/rust-lang/git2-rs/issues/1356)).

A source cache is created as SHA-1, and recreated when the source refuses the fetch because it uses SHA-256.
This avoids a second connection for SHA-1 sources.
A cached source that later changes format fails with `tpl::git::object_format`,
because another process may still be reading the existing cache.

## Consequences

- libgit2 2.0 refreshes index data during status checks by default, so git-tpl turns that off
  to keep `update` from writing the index.
- macOS builds use the bundled OpenSSL for HTTPS instead of Secure Transport.
