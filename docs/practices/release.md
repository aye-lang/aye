# Releases

## Each release updates the changelog

[`CHANGELOG.md`](../../CHANGELOG.md) follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Every
user-visible change (language, std, a command, the framework, a release
artifact) adds a line under `## [Unreleased]` in the PR that makes it.

Check the [core compatibility promise](../../README.md#core-compatibility)
when selecting the version. Include a migration for each change that
requires edits to documented source.

To release version X.Y.Z:

1. Set the version in `Cargo.toml` (`cargo build` updates `Cargo.lock`)
   and in `editors/vscode/package.json` and its lock file: the extension's
   version follows the compiler's.
2. Look for what the changelog leaves out: go through
   `git log v<last>..HEAD -- src std framework kit`. Five changes of 0.2.0
   had no line.
3. Find what needs an edit from users by trying it. Build the last tag,
   run `aye check` with both compilers on the programs under its `tests/`,
   and compare `aye doc --signatures std`. A program that only the old
   compiler accepts, or a std declaration that is gone, needs a line under
   `### Upgrading from <last>`.
4. Rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD`, add a fresh empty
   `## [Unreleased]` above it, and update the link references at the
   bottom of the file. The section becomes the release notes, where a
   relative link does not work: write whole URLs.
5. Commit and merge. Wait until every job of the CI run has passed on that
   content, macOS included (a cancelled job has not), then push an
   annotated tag on that commit:

   ```sh
   git tag -a vX.Y.Z -m "Aye X.Y.Z" <commit> && git push origin vX.Y.Z
   ```

   A person does this step: a cloud agent session may push branches only,
   and may not create or change a Release.

   Do not create the Release on GitHub's website instead. That makes the
   tag, but the empty Release is the latest one at once: `install.sh` fails
   for everyone, and `release.yml` cannot publish under a name that is
   taken. If it happened (0.2.0), delete the Release, keep the tag, and let
   `release.yml` finish. Re-run its publish job if that has failed already.
6. [`release.yml`](../../.github/workflows/release.yml) builds the tarballs
   and publishes the release. Its notes are the matching `## [X.Y.Z]`
   section ([`scripts/release/notes.sh`](../../scripts/release/notes.sh));
   with no such section the tag message is used instead.
7. If a pull request was merged between the version and the tag, the tag has
   it: move its line from `## [Unreleased]` to the version's section.
8. Deploy the website ([`site/README.md`](../../site/README.md)). Until then
   ayelang.dev serves the `install.sh` and the std reference it had.
