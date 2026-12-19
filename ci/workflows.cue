// Workflow source. Edit this file and run mise run ci:gen.
package ci

#Step: {
	name?:  string
	if?:    string
	id?:    string
	shell?: string
	with?: [string]: _
	({uses: string, run?: _|_} | {run: string, uses?: _|_})
}

#Job: {
	({steps: [...#Step], "runs-on": string, uses?: _|_} | {uses: string, steps?: _|_})
	...
}

#Workflow: {
	name: string
	on: [string]:          _
	jobs: [string]:        #Job
	permissions: [string]: "read" | "write" | "none"
	concurrency: {group: string, "cancel-in-progress": bool | string}
}

// Only the action bootstrap is pinned here. The shared pipeline keeps its existing gate.
#Mise: {
	"uses": "jdx/mise-action@6be3c7ed4c21d4f76b208d351d95aac273ebb76d"
	"with": {
		"version": "2026.12.5"
	}
}

workflows: {
	ci: #Workflow & {
		"name": "CI"
		"on": {
			"push": {
				"branches": [
					"main"
				]
			}
			"pull_request": null
		}
		"permissions": {
			"contents": "read"
		}
		"concurrency": {
			"group":              "ci-${{ github.event.pull_request.number || github.ref }}"
			"cancel-in-progress": "${{ github.event_name == 'pull_request' }}"
		}
		"jobs": {
			"macos-runner": {
				"runs-on":         "ubuntu-latest"
				"timeout-minutes": 5
				"outputs": {
					"value": "${{ steps.r.outputs.value }}"
				}
				"steps": [
					{
						"id":   "r"
						"uses": "pyrlyn/ci/.github/actions/macos-runner@main"
						"with": {
							"runner": "${{ vars.MACOS_RUNNER }}"
							"value":  "[\"macos-latest\"]"
						}
					}
				]
			}
			"check": {
				"timeout-minutes": 60
				"strategy": {
					"fail-fast": false
					"matrix": {
						"os": "${{ fromJSON(vars.MACOS_CI_DISABLED == 'true' && '[\"ubuntu-latest\", \"windows-latest\"]' || '[\"ubuntu-latest\", \"macos-latest\", \"windows-latest\"]') }}"
					}
				}
				"needs":   "macos-runner"
				"runs-on": "${{ startsWith(matrix.os, 'macos') && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name == github.repository) && fromJSON(needs.macos-runner.outputs.value)[0] || matrix.os }}"
				"steps": [
					{
						"uses": "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1"
						"with": {
							"persist-credentials": false
						}
					},
					#Mise,
					{
						"uses": "Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0"
					},
					{
						"run": "mise exec -- cargo fmt --all --check"
					},
					{
						"run": "mise exec -- cargo fmt --manifest-path boilerless/Cargo.toml --all --check"
					},
					{
						"run": "mise exec -- cargo clippy --workspace --all-targets -- -D warnings"
					},
					{
						"run": "mise exec -- cargo clippy --manifest-path boilerless/Cargo.toml --workspace --all-targets -- -D warnings"
					},
					{
						"name": "tests skipped (SKIP_CI_TESTS)"
						"if":   "vars.SKIP_CI_TESTS == 'true' || env.SKIP_CI_TESTS == 'true'"
						"run":  "echo \"::notice title=SKIP_CI_TESTS::tests skipped by SKIP_CI_TESTS\""
					},
					{
						"if":  "vars.SKIP_CI_TESTS != 'true' && env.SKIP_CI_TESTS != 'true'"
						"run": "mise exec -- cargo nextest run --workspace"
					},
					{
						"if":  "vars.SKIP_CI_TESTS != 'true' && env.SKIP_CI_TESTS != 'true'"
						"run": "mise exec -- cargo test --workspace --doc"
					},
					{
						"if":  "vars.SKIP_CI_TESTS != 'true' && env.SKIP_CI_TESTS != 'true'"
						"run": "mise exec -- cargo test --manifest-path boilerless/Cargo.toml --workspace"
					},
					{
						"run": "mise exec -- python -m unittest discover boilerless/tools/ra-macros/tests"
					},
				]
			}
			"msrv": {
				"runs-on":         "ubuntu-latest"
				"timeout-minutes": 30
				"steps": [
					{
						"uses": "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1"
						"with": {
							"persist-credentials": false
						}
					},
					#Mise,
					{
						"uses": "Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0"
					},
					{
						"name":  "Check workspace at the declared MSRV"
						"shell": "bash"
						"run":   "msrv=\"$(mise exec -- python -c 'import tomllib; print(tomllib.load(open(\"Cargo.toml\", \"rb\"))[\"workspace\"][\"package\"][\"rust-version\"])')\"\nmise install \"rust@$msrv\"\nmise exec \"rust@$msrv\" -- cargo check --workspace"
					},
				]
			}
			"workflow-consistency": {
				"runs-on":         "ubuntu-latest"
				"timeout-minutes": 10
				"steps": [
					{
						"uses": "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1"
						"with": {
							"persist-credentials": false
						}
					},
					#Mise,
					{
						"run": "mise run ci:check"
					},
				]
			}
		}
	}
	pipeline: #Workflow & {
		"name": "pipeline"
		"on": {
			"push": {
				"branches": [
					"main"
				]
			}
			"pull_request": {
				"branches": [
					"main"
				]
				"types": [
					"opened",
					"synchronize",
					"reopened",
					"ready_for_review",
				]
			}
			"schedule": [
				{
					"cron": "17 4 * * 1"
				}
			]
			"workflow_dispatch": null
		}
		"concurrency": {
			"group":              "pipeline-${{ github.event.pull_request.number || github.ref }}"
			"cancel-in-progress": "${{ github.event_name == 'pull_request' }}"
		}
		"permissions": {
			"contents": "read"
		}
		"jobs": {
			"pipeline": {
				"uses": "pyrlyn/ci/.github/workflows/ci.yml@main"
				"permissions": {
					"contents":        "read"
					"security-events": "write"
					"pull-requests":   "read"
					"actions":         "write"
					"issues":          "write"
				}
				"secrets": {
					"SNYK_TOKEN":  "${{ secrets.SNYK_TOKEN }}"
					"SONAR_TOKEN": "${{ secrets.SONAR_TOKEN }}"
				}
			}
		}
	}
}
