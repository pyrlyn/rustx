rustx::sugar! {
    fn add(a: i32, b: i32) -> i32 { a + b }

    fn f(x: i32) -> i32 {
        x |> add(_, _)
    }
}

fn main() {}
