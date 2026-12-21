# Working on Meridian

The product owner is the optical designer. A contributor or coding agent owns design, implementation, verification, documentation and handoff. Explain product tradeoffs with visible examples. Resolve routine engineering choices in the repository.

## Start a session

1. Inspect Git status and current branch. Preserve existing edits. Read DEVELOPMENT_STATE.md, README.md, ROADMAP.md and TRACKER.md. Start with the user's current goal and the first ready prerequisite.
2. Check open review issues for owner feedback before changing the user workflow. Respect active sessions and avoid a second writer.
3. Set the row to Active when starting work. Use new permanent task IDs when splitting a task or tracking a defect. Keep the parent open until the child acceptance checks pass. Give independent agents disjoint file ownership. Ask a second reviewer to derive a reference separately for changes to physics.
4. Keep TRACKER.md authoritative even if a remote issue tracker is added. Include the task ID in issues and commits. The generated HTML is a snapshot. Edit tools/board.html for presentation changes.

## Verify a change

Use the [test triage skill](.agents/skills/meridian-test-triage/SKILL.md)
for failing checks. Run `make precommit` on the staged changes. For Python
changes run [`make lint-python`](docs/development.md) with the pinned Ruff.

- Reproduce the bug or add the acceptance fixture first. Keep units, coordinate signs, tolerances and sources explicit. Include pathological inputs. Never update a golden value solely to match a new result.
- For UI changes, exercise keyboard and pointer workflows on representative sizes. Verify cancellation and stale-result handling where applicable. For the offline page check Ready, search, the two focus presets and arrow keys. With Playwright available, [`make check-browser`](docs/development.md#offline-browser-checks) runs those checks plus the file and comparison workflows.
- Run `make preview` after roadmap gate, tracker, template or sample changes. Include any changed README progress graphic and offline pages. Run `make check` for every handoff and `cargo test --workspace --release --locked` for numerical changes. Record OS, limitations and remaining hardware checks. See docs/third-party.md before updating dependencies.
- Check licenses before incorporating dependencies, data, assets or sample prescriptions. Keep local paths, secrets, private designs and build artifacts out of commits.

## Finish or pause

Update DEVELOPMENT_STATE.md, tracker state and evidence in the same change. Use Blocked for a specific unmet external need and name the next action. Update the relevant milestone or decision document if scope changes. Summarize the working user scenario, remaining limitations and next ready ID. Commit coherent increments. Configure a remote only once the owner supplies it. Release publication and signing require their own authorization.
