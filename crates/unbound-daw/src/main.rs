fn greeting() -> &'static str {
    "hello unbound-daw"
}

fn main() {
    println!("{}", greeting());
}

#[cfg(test)]
mod tests {
    use super::greeting;

    #[test]
    fn greeting_returns_expected_message() {
        assert_eq!(greeting(), "hello unbound-daw");
    }
}
