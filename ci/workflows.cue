// GitHub Actions CI of rustx. .github/workflows/{ci,ci-command}.yml are generated from this
// file with `mise run ci:gen`; `mise run ci:check` fails when they differ from the committed
// files. Edit this file, never the YAML. The release workflow is hand-written.
//
// Order: the linters and other checks, then the Linux tests, then macOS and Windows. A failed
// job stops the rest. A pull request starts CI once, when it is opened or marked ready for
// review; drafts and later pushes start nothing. Comment `/ci` or `run ci` on the pull request
// to run it for the last commit; `manual-result` copies the result of such a run to the commit.
package ci

import (
	"cue.dev/x/githubactions"
	shared "github.com/pyrlyn/ci/steps"
)

// Action pins that the shared github.com/pyrlyn/ci module (package steps) does not carry yet.
_pins: {
	rustCache:     {repo: "Swatinem/rust-cache", sha: "d1527c8f67ef9af357290475d4af4b0fab8f12e0", tag: "v2"}
	codeqlInit:    {repo: "github/codeql-action/init", sha: "24c54180a607b1449ed407dd24f251e4e9147c8d", tag: "v4.38.3"}
	codeqlAnalyze: {repo: "github/codeql-action/analyze", sha: "24c54180a607b1449ed407dd24f251e4e9147c8d", tag: "v4.38.3"}
	uploadSarif:   {repo: "github/codeql-action/upload-sarif", sha: "24c54180a607b1449ed407dd24f251e4e9147c8d", tag: "v4.38.3"}
}
_uses: {for k, p in _pins {(k): "\(p.repo)@\(p.sha)"}}

_semgrepImage: "semgrep/semgrep@sha256:acaac22ffc7b7cc5926de0751b223bce0b2491c33d18422fa72f632c78d81198"

// pyrlyn/ci at one commit: its shared workflows and stop action, and the CUE module that
// scripts/cue-ci.sh fetches (the script reads this line).
_ciSha: "6ef9d2e4bb1b1e1bcd3b33fad962d0de7e29d106"

// Draft pull requests skip every job until marked ready (the trigger lists ready_for_review).
_notDraft: "github.event_name != 'pull_request' || !github.event.pull_request.draft"

// Last step of a job that has others beside it: a failure cancels the whole run. The job needs
// `actions: write`.
_stopRun: {
	if:   "failure()"
	uses: "pyrlyn/ci/.github/actions/stop-run@\(_ciSha)"
}
_stopPermissions: {
	contents: "read"
	actions:  "write"
}

// SKIP_CI_TESTS=true skips only the steps that run tests (a notice says so).
_testsSkipped: "vars.SKIP_CI_TESTS == 'true' || env.SKIP_CI_TESTS == 'true'"
_testsRun:     "vars.SKIP_CI_TESTS != 'true' && env.SKIP_CI_TESTS != 'true'"

// The runner of a test job. The variable MACOS_RUNNER sends macOS to a self-hosted Mac (unset or
// `hosted`: the hosted image); pull requests from forks always use the hosted image.
_testRunner: "${{ startsWith(matrix.os, 'macos') && vars.MACOS_RUNNER != '' && vars.MACOS_RUNNER != 'hosted' && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name == github.repository) && vars.MACOS_RUNNER || matrix.os }}"

// macOS and Windows; the variable MACOS_CI_DISABLED=true leaves macOS out.
_desktop: "${{ fromJSON(vars.MACOS_CI_DISABLED == 'true' && '[\"windows-latest\"]' || '[\"macos-latest\", \"windows-latest\"]') }}"

// What a test job does first. mise reads Rust from rust-toolchain.toml.
_testSetup: [
	shared.#Checkout & {with: "persist-credentials": false},
	shared.#MiseInstall & {with: install_args: "rust python cargo:cargo-nextest"},
	{uses: _uses.rustCache},
]

_clippy: [
	"mise exec -- cargo clippy --workspace --all-targets -- -D warnings",
	"mise exec -- cargo clippy --manifest-path boilerless/Cargo.toml --workspace --all-targets -- -D warnings",
]

// The jobs of the first stage.
_linters: ["fmt", "clippy", "msrv", "cue", "codeql", "semgrep"]

// Tests per system, and clippy where the `clippy` job did not run it: the systems compile
// different code.
_test: {
	name:              "test / ${{ matrix.os }}"
	"runs-on":         _testRunner
	"timeout-minutes": 60
	steps: [
		for step in _testSetup {step},
		for command in _clippy {if: "matrix.os != 'ubuntu-latest'", run: command},
		{
			name: "tests skipped (SKIP_CI_TESTS)"
			if:   _testsSkipped
			run:  "echo \"::notice title=SKIP_CI_TESTS::tests skipped by SKIP_CI_TESTS\""
		},
		{if: _testsRun, run: "mise exec -- cargo nextest run --workspace"},
		{if: _testsRun, run: "mise exec -- cargo test --workspace --doc"},
		{if: _testsRun, run: "mise exec -- cargo test --manifest-path boilerless/Cargo.toml --workspace"},
		{run: "mise exec -- python -m unittest discover boilerless/tools/ra-macros/tests"},
	]
	...
}

workflows: ci: githubactions.#Workflow & {
	name: "CI"
	on: {
		push: branches:      ["main"]
		pull_request: types: ["opened", "reopened", "ready_for_review"]
		schedule:          [{cron: "17 4 * * 1"}]
		workflow_dispatch: {}
	}
	// A pull request and the manual runs of its branch share a group. Runs of main wait in a queue.
	concurrency: {
		group:                "ci-${{ github.event.pull_request.head.label || format('{0}:{1}', github.repository_owner, github.ref_name) }}"
		"cancel-in-progress": "${{ github.ref != 'refs/heads/main' }}"
	}
	env: {
		CARGO_TERM_COLOR: "always"
		// mise installs only what each job names; nothing else from mise.toml on demand.
		MISE_AUTO_INSTALL: "false"
	}
	permissions: contents: "read"

	jobs: {
		fmt: {
			name:              "fmt"
			if:                _notDraft
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 15
			permissions:       _stopPermissions
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				shared.#MiseInstall & {with: install_args: "rust"},
				{run: "mise exec -- cargo fmt --all --check"},
				{run: "mise exec -- cargo fmt --manifest-path boilerless/Cargo.toml --all --check"},
				_stopRun,
			]
		}

		// clippy on Linux, before any test starts.
		clippy: {
			name:              "clippy"
			if:                _notDraft
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 30
			permissions:       _stopPermissions
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				shared.#MiseInstall & {with: install_args: "rust"},
				{uses: _uses.rustCache},
				for command in _clippy {run: command},
				_stopRun,
			]
		}

		msrv: {
			name:              "msrv"
			if:                _notDraft
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 30
			permissions:       _stopPermissions
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				shared.#MiseInstall & {with: install_args: "rust python"},
				{uses: _uses.rustCache},
				{
					name: "Check workspace at the declared MSRV"
					run: """
						msrv="$(mise exec -- python -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["rust-version"])')"
						mise install "rust@$msrv"
						mise exec "rust@$msrv" -- cargo check --workspace
						"""
				},
				_stopRun,
			]
		}

		// The generated YAML must match this file.
		cue: {
			name:              "cue"
			if:                _notDraft
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 10
			permissions:       _stopPermissions
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				shared.#MiseInstall & {with: install_args: "cue"},
				{
					name: "Vet the CUE and check the generated workflows"
					env: MISE_TASK_RUN_AUTO_INSTALL: "false"
					run: "mise run ci:check"
				},
				_stopRun,
			]
		}

		// Actions covers the workflows; Rust is extracted from source (build-mode none).
		codeql: {
			name:              "codeql / ${{ matrix.language }}"
			if:                _notDraft
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 60
			permissions: {
				contents:          "read"
				actions:           "write"
				"security-events": "write"
			}
			strategy: {
				"fail-fast": true
				matrix: language: ["actions", "rust"]
			}
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				{
					uses: _uses.codeqlInit
					with: {
						languages:    "${{ matrix.language }}"
						"build-mode": "none"
						queries:      "security-and-quality"
					}
				},
				{uses: _uses.codeqlAnalyze, with: category: "/language:${{ matrix.language }}"},
				_stopRun,
			]
		}

		semgrep: {
			name:              "semgrep"
			if:                _notDraft
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 30
			permissions: {
				contents:          "read"
				actions:           "write"
				"security-events": "write"
			}
			container: image: _semgrepImage
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				{name: "Semgrep scan", run: "semgrep scan --config p/default --sarif --output semgrep.sarif --metrics off"},
				{
					// Code scanning shows suppressed results as open alerts; drop them before upload.
					name: "Drop nosemgrep-suppressed results"
					if:   "always() && hashFiles('semgrep.sarif') != ''"
					run: """
						python3 - <<'PY'
						import json

						with open("semgrep.sarif", encoding="utf-8") as f:
						    sarif = json.load(f)
						dropped = 0
						for run in sarif.get("runs", []):
						    results = run.get("results", [])
						    kept = [r for r in results if not r.get("suppressions")]
						    dropped += len(results) - len(kept)
						    run["results"] = kept
						with open("semgrep.sarif", "w", encoding="utf-8") as f:
						    json.dump(sarif, f)
						print(f"dropped {dropped} nosemgrep-suppressed result(s)")
						PY
						"""
				},
				{
					uses: _uses.uploadSarif
					if:   "always() && hashFiles('semgrep.sarif') != ''"
					with: {
						sarif_file: "semgrep.sarif"
						category:   "semgrep"
					}
				},
				_stopRun,
			]
		}

		linux: _test & {
			needs: _linters
			if:    _notDraft
			strategy: {
				"fail-fast": true
				matrix: os: ["ubuntu-latest"]
			}
		}

		// macOS and Windows, only after Linux passed.
		desktop: _test & {
			needs: ["linux"]
			if:    _notDraft
			strategy: {
				"fail-fast": true
				matrix: os: _desktop
			}
		}

		// The check name the old shared pipeline reported. GitHub counts a skipped job as passed,
		// so this job fails unless every job above succeeded.
		gate: {
			name:              "pipeline / gate"
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 5
			needs:             [for j in _linters {j}, "linux", "desktop"]
			if:                "always() && (\(_notDraft))"
			steps: [{
				name: "Required jobs passed"
				env: NEEDS: "${{ toJSON(needs) }}"
				run: """
					bad=$(jq -r 'to_entries[] | select(.value.result != "success") | "\\(.key): \\(.value.result)"' <<<"$NEEDS")
					if [ -n "$bad" ]; then
					  echo "$bad"
					  echo "::error::a required job did not succeed"
					  exit 1
					fi
					"""
			}]
		}

		"manual-result": {
			name:  "manual result"
			needs: [for j in _linters {j}, "linux", "desktop", "gate"]
			if:    "always() && github.event_name == 'workflow_dispatch'"
			permissions: statuses: "write"
			uses: "pyrlyn/ci/.github/workflows/ci-report.yml@\(_ciSha)"
			with: {
				needs:    "${{ toJSON(needs) }}"
				required: "pipeline / gate=gate"
			}
		}
	}
}

// Comment `/ci`, `run ci` or `запусти ci` on a pull request to run ci.yml for its last commit.
// Needs write access to the repository. GitHub starts this workflow from the default branch. The
// shared workflow checks the author's access and never runs code of the pull request.
workflows: "ci-command": githubactions.#Workflow & {
	name: "CI command"
	on: issue_comment: types: ["created"]
	permissions: {}
	// One group per comment, so that a later comment never drops the command.
	concurrency: {
		group:                "ci-command-${{ github.event.comment.id }}"
		"cancel-in-progress": true
	}
	jobs: command: {
		permissions: {
			actions:         "write"
			contents:        "read"
			"pull-requests": "write"
			statuses:        "write"
		}
		uses: "pyrlyn/ci/.github/workflows/ci-command.yml@\(_ciSha)"
	}
}
