use zst_tokens::define_tokens;

define_tokens! {
    macro Base in (crate);
    fn => FnKeyword,
}

define_tokens! {
    macro Extended in (crate), fallback = Base;
    let => LetKeyword,
}

pub type Missing = Extended![while];

fn main() {}
