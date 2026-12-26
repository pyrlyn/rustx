// Problem 22: string interpolation with expressions, format specs, raw strings, and inner sugar.

rustx::sugar! {
    struct Item {
        name: String,
        price_cents: u32,
    }

    fn double(n: u32) -> u32 {
        n * 2
    }

    fn describe(item: &Item, qty: u32) -> String {
        $"{{ok}} x{qty} {item.name}: ${item.price_cents * qty / 100}.{item.price_cents * qty % 100:02}"
    }

    fn with_inner_sugar(raw: &str) -> String {
        $r#"parsed "{raw}" => {raw.parse<u32>().unwrap_or(0) |> double:04}"#
    }

    fn with_special_chars() -> String {
        let brace = '}';
        $"{brace:?} {42:}>5} {u8::MAX:x}"
    }
}

fn main() {
    let item = Item {
        name: String::from("tea"),
        price_cents: 250,
    };
    assert_eq!(describe(&item, 3), "{ok} x3 tea: $7.50");
    assert_eq!(with_inner_sugar("21"), "parsed \"21\" => 0042");
    assert_eq!(with_special_chars(), "'}' }}}42 ff");
}
