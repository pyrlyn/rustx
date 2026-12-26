// `#[dyn]` inside a function body cannot resolve in dynosaur's generated module.

rustx::sugar! {
    fn f() {
        #[dyn]
        trait Local {
            async fn run(&self);
        }
    }
}

fn main() {}
