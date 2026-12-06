use typeward::Token;

#[test]
fn builtin_tokens_are_available_through_the_lookup_macro() {
    let _: Token![true] = typeward::literals::True;
    let _: Token![null] = typeward::literals::Null;
    let _: Token![!] = typeward::literals::Bang;
    let _: Token![-] = typeward::literals::Minus;
    let _: Token![$] = typeward::literals::Dollar;
    let _: Token!['('] = typeward::literals::LParen;
    let _: Token!["\r\n"] = typeward::literals::CrLf;
}
