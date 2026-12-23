// Problem 24: `#[variants]` inside `sugar!`, as standalone `#[rustx::variants]`, and with `#[borrows]`.

#[rustx::variants(all)]
#[derive(Debug, PartialEq)]
pub enum Event {
    Click { x: u32, y: u32 },
    KeyPress(char),
    Quit,
}

rustx::sugar! {
    #[borrows]
    #[variants(into)]
    #[derive(Debug, PartialEq)]
    pub enum Token {
        Word(&str),
        Number(u64),
        Eof,
    }
}

fn main() {
    let mut click = Event::Click { x: 1, y: 2 };
    assert!(click.is_click());
    assert!(!click.is_quit());
    assert_eq!(click.as_click(), Some((&1, &2)));
    if let Some((x, y)) = click.as_click_mut() {
        *x += 9;
        *y += 18;
    }
    assert_eq!(click.into_click(), Some((10, 20)));

    let key = Event::KeyPress('q');
    assert!(key.is_key_press());
    assert_eq!(key.as_key_press(), Some(&'q'));
    assert_eq!(key.into_key_press(), Some('q'));
    assert!(Event::Quit.is_quit());

    let tok = Token::Word("hello");
    assert!(tok.is_word());
    assert_eq!(tok.as_word(), Some(&"hello"));
    assert_eq!(tok.into_word(), Some("hello"));
    assert!(Token::Eof.is_eof());
}
