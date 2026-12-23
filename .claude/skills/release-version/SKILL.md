---
name: release-version
description: "Trigger: publish, release, publicar, sacar versión, tag, nueva versión. Pick the next semver tag from the last tag and the commits since, then prepare it for the user to push."
license: PolyForm-Noncommercial-1.0.0
metadata:
  author: "Palpid"
  version: "1.0"
---

## Activation Contract

Use when the user asks to publish or release a new version of GastosFamiliares.
A `v*` tag push is outward-facing: it builds the 4 agent binaries, publishes them to the GitHub Release, and deploys the control plane to production.

## Hard Rules

- Never push the tag. Create it locally and hand the user the push command.
- Never choose a version silently: propose it with the reasoning, ask once, and stop.
- Do not release from a dirty tree, from a branch other than `main`, or when local `main` differs from `origin/main`.
- Do not release when the latest `agent-build` run on `main` is not `success`.
- Never add Co-Authored-By or AI attribution to tag messages.

## Decision Gates

Tags are `vMAJOR.MINOR.PATCH`. Classify the commits since the last tag by Conventional Commit type:

| Commits since last tag | Bump |
|------------------------|------|
| `!` after type or `BREAKING CHANGE:` footer | MAJOR (while `0.x`: MINOR) |
| at least one `feat` | MINOR |
| only `fix`, `perf`, `refactor` | PATCH |
| only `docs`, `ci`, `chore`, `test`, `build` | nothing user-facing: ask whether to release anyway as PATCH |
| no commits | stop, nothing to release |
| no previous tag | ask the user for the first version; do not invent one |

## Execution Steps

1. Run `git fetch --tags`, then verify branch, clean tree and sync with `origin/main`.
2. Run `gh run list --workflow agent-build.yml --branch main --limit 1 --json conclusion,headSha` and compare `headSha` with `HEAD`.
3. Get the last tag: `git describe --tags --abbrev=0 --match 'v[0-9]*'`.
4. List commits: `git log <tag>..HEAD --format='%h %s'`.
5. Apply the table, then present: last tag, proposed tag, bump reason, and the commit subjects grouped by type.
6. After the user confirms, run `git tag -a vX.Y.Z -m "vX.Y.Z"`.
7. Give the user this command to run themselves: `! git push origin vX.Y.Z`.

## Output Contract

Return the proposal (last tag, next tag, why) and ask one confirmation question. After confirmation, return the created tag and the push command, plus a reminder that the push triggers the production deploy and the public Release.

## References

- `.github/workflows/agent-build.yml` — `release` job runs only on `v*` tags.
- `.github/workflows/control-plane-deploy.yml` — dispatched by the `release` job.
