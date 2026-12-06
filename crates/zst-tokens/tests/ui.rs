#[test]
fn duplicate_tokens_are_rejected() {
    let tests = trybuild::TestCases::new();
    tests.compile_fail("tests/ui/duplicate_token.rs");
}

#[test]
fn malformed_definitions_are_rejected() {
    let tests = trybuild::TestCases::new();
    tests.compile_fail("tests/ui/malformed_definition.rs");
}

#[test]
fn unknown_tokens_are_rejected() {
    let tests = trybuild::TestCases::new();
    tests.compile_fail("tests/ui/unknown_token.rs");
}

#[test]
fn unknown_tokens_are_rejected_through_fallbacks() {
    let tests = trybuild::TestCases::new();
    tests.compile_fail("tests/ui/unknown_token_fallback.rs");
}

#[test]
fn quoted_keys_are_rejected() {
    let tests = trybuild::TestCases::new();
    tests.compile_fail("tests/ui/quoted_key.rs");
}
