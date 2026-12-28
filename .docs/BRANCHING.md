# Branching Model

FormRig is developed by a small team with one owner who does all pushing. `main` is the release branch; short-lived work branches land on it through a reviewed pull request merged with a merge commit. The root `BRANCHING.md` holds the same rules in short form.

## The branches

```
main ──────●──────────●──────────●──────── always releasable, tagged vX.Y.Z by formcompiler's release
            \        /  \        /
             feat/[topic]  fix/[topic]        work branches, short-lived, deleted after merge
```

| Branch | Role | Rules |
|---|---|---|
| `main` | Stable, releasable at any commit | Receives pull requests only. A release is the version bump commit on `main` plus its `compile_vX.Y.Z` branch. |
| `feat/[topic]` | New capability | Branch from `main`, pull request back to `main`. |
| `fix/[topic]` | Bug fix | Branch from `main`, pull request back to `main`. |
| `docs/[topic]` | README, wiki, user docs only | Branch from `main`, pull request back to `main`. |
| `chore/[topic]` | Tooling, scripts, dependencies, CI | Branch from `main`, pull request back to `main`. |
| `compile_vX.Y.Z` | Release trigger for formcompiler | Created or moved only by `formai-build`; never pushed by hand. |

## Workflow

1. `git switch main && git pull`, then `git switch -c feat/[topic]`.
2. Commit in small steps in Conventional Commits form (`feat(engine): retarget foot planting (0.14.0)`), with no attribution trailers and no emoji. nodemode-ai's own work is authored and committed as `nodemode-ai <mackin@nodemode.ai>`; a contributor, and any chat or agent working for one, commits under the contributor's own name and GitHub email, and nobody else's commits are re-authored, re-signed, squashed or rebased.
3. Open the pull request with `fpush`, which signs the commits and merges with a merge commit once CI passes. Never squash.
4. Delete the branch after the merge.

## Releases and versioning

Semver: patch for fixes, minor for features, major for milestones. Versions and tags read `v` then three dot-separated integers (`v0.17.1`), never underscores or hyphens. The version bump is the last commit of a release and changes every site listed on the wiki's Releasing page. After it lands on `main`, `formai-build` creates `compile_vX.Y.Z`, CI runs on it, and formcompiler builds the macOS, Windows and Linux bundles (and the experimental Android APK) and drafts the release `vX.Y.Z` for the owner to publish. Tags live on `main` only.

## Keeping branches healthy

- Merge `main` into a work branch when it drifts; resolve conflicts on the branch.
- Branches live days, not weeks.
- The wiki is edited only in `.docs/wiki`; `.github/workflows/wiki.yml` publishes it after a merge to `main`.
