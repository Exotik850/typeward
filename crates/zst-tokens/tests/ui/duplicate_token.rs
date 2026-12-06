use zst_tokens::define_tokens;

define_tokens! {
    macro Tokens in (crate);
    fn => FnKeyword,
    fn => FnKeywordAgain,
}

pub type Fn = Tokens![fn];

fn main() {}
