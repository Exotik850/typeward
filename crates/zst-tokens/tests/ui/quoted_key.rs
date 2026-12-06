use zst_tokens::define_tokens;

define_tokens! {
    macro Tokens in (crate);
    fn => FnKeyword,
}

pub type Missing = Tokens!["fn"];

fn main() {}
