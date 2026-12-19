# Ideas

Not approved yet.

- `#[widen]` in more positions: struct-literal fields (`S { f: e }` and shorthand), method-call arguments, typed `const`s and return positions. Left out of T28 to fit the task size.

- Bug: a `#[dyn]` trait declared inside a fn body fails with "cannot find trait" (found during T33).
- Reverse sugar: convert `rc ~T` / `iter ~T` at group starts and in tuple elements (e.g. `(Rc<RefCell<Box<dyn A + Send + Sync>>>, u8)` to `(rc ~A, u8)`); today only the inner `~A` converts there (found during T19.13).
- Reverse sugar: move the multi-place rules (T19.6 `into T`, T19.8 parameter defaults, T19.9 inline bounds, T19.12 field defaults) onto the driver's edit groups from T19.7, so other rules' edits inside their spans are no longer dropped; then add the test T19.11 planned, with `into T` and inline bounds converting in the same fn.

## Candidate syntax gaps

The current catalog already covers `throws`, `throw`, error conversions with
`#[from]`, explicit closure capture lists, and return-lifetime shorthand.
Prefer ordinary Rust where it already solves the problem: `let ... else` for
diverging match failures, labels and `break 'label value` for local early exit,
and normal lifetime elision or `#[borrows]` for the supported lifetime cases.
These ideas are for `sugar!` only: invalid Rust tokens cannot be introduced
through attribute macros that require the surrounding item to parse as Rust.

### Context on one propagated error

Candidate: `read(path)? with (|err| LoadError::read(path, err))`.

Equivalent: `(read(path)).map_err(|err| LoadError::read(path, err))?`. This
covers per-call context, not the blanket conversion already expressible with
`From` or the return wrapper supplied by `throws`. Reserve only the complete
suffix shape; ordinary `?` stays unchanged. Start with the usual Result
pattern and let Rust resolve the method and check closure captures and the
enclosing return type; do not try to infer the receiver type in the macro or
generalize to `Option` or custom residuals. Require an explicit mapper; no
implicit allocation, formatting, boxing, or eager evaluation on success.
The candidate should evaluate its receiver once and preserve the compiler's
normal borrowing and temporary-drop behavior. If parsing cannot preserve
Rust's existing valid forms, keep the ordinary `map_err` spelling.

Acceptance cases: a successful receiver never invokes the mapper; a failed
receiver invokes it once and preserves the source error; evaluation order,
borrowed context and chained calls match the expansion; plain `?`,
`Option`, and closure-local propagation are not rewritten accidentally.
See [Rust's question-mark expression](https://doc.rust-lang.org/reference/expressions/operator-expr.html#the-question-mark-operator)
and [Result::map_err](https://doc.rust-lang.org/std/result/enum.Result.html#method.map_err).

### Block-exit cleanup with explicit captures

Candidate: `defer (move || release(handle));`. Lower a single explicit
`()`-returning closure to a hygienic hidden local RAII guard; no implicit
captures, no control-flow transform outside the closure, and no extra
dependency. A non-`move` closure borrows exactly as a normal stored closure
would; a borrow held by the guard can prevent later use of the resource.
Guard lifetime is the declaring block, not the function. Cleanup follows
ordinary reverse declaration order and runs on normal exit and unwinding,
not process abort. Do not special-case `return`, `break`, or `?` inside
the cleanup: they do not become exits from the surrounding function, and
non-unit cleanup is rejected. Defer async cleanup and error-returning
cleanup; a destructor cannot await or report errors back into normal flow.

Acceptance cases: nested blocks, reverse order, exactly-once cleanup on
fallthrough and early `return`/`?`, unwind without a second panic, and
compile-fail tests for invalid captures and non-unit cleanup. Verify drop
ordering against explicit guards; never add a guard to ordinary Rust.
See [Rust's destructor and drop-scope rules](https://doc.rust-lang.org/reference/destructors.html).
