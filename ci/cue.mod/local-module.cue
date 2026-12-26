// Interim, until github.com/pyrlyn/ci@v0.1.0 is published to GHCR: use a checkout of
// pyrlyn/ci at the commit pinned in ci/workflows.cue (_ciSha), which scripts/cue-ci.sh
// fetches into ci/.deps. The same approach as pyrlyn/rust-crates.
deps: {
	"cue.dev/x/githubactions@v0": {}
	"github.com/pyrlyn/ci@v0": replaceWith: "./.deps/pyrlyn-ci"
}
