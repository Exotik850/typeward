//! A small SQL grammar built from typeward parser combinators.

use typeward::prelude::*;

typeward::define_tokens! {
    pub macro SqlTokens in (crate);
    SELECT => SelectToken,
    FROM => FromToken,
    WHERE => WhereToken,
    ORDER => OrderToken,
    BY => ByToken,
    LIMIT => LimitToken,
    ASC => AscToken,
    DESC => DescToken,
    '\'' => SingleQuote,
}

type SelectKeyword = Ws<Kw<SqlTokens![SELECT]>>;
type FromKeyword = Ws<Kw<SqlTokens![FROM]>>;
type WhereKeyword = Ws<Kw<SqlTokens![WHERE]>>;
type OrderKeyword = Ws<Kw<SqlTokens![ORDER]>>;
type ByKeyword = Ws<Kw<SqlTokens![BY]>>;
type LimitKeyword = Ws<Kw<SqlTokens![LIMIT]>>;
type AscKeyword = Ws<Kw<SqlTokens![ASC]>>;
type DescKeyword = Ws<Kw<SqlTokens![DESC]>>;
type SqlIdentifier = Ws<Identifier>;
type SqlString =
    DelimitedExact<Ws<SqlTokens!['\'']>, Ws<SqlTokens!['\'']>, TakeTillToken<SqlTokens!['\'']>>;

#[derive(Debug, Clone, PartialEq, Parse)]
pub enum SqlValue {
    Null(Ignore<Ws<KwNull>>),
    Boolean(#[parse(flag(Ws<KwTrue>))] bool),
    BooleanFalse(#[parse(flag(Ws<KwFalse>))] bool),
    Number(#[parse(ws)] i64),
    String(#[parse(from(SqlString))] String),
}

#[derive(Debug, Clone, PartialEq, Parse)]
pub enum SelectItem {
    Wildcard(Ignore<Ws<Star>>),
    Column(#[parse(from(SqlIdentifier))] String),
}

#[derive(Debug, Clone, PartialEq, Parse)]
pub struct WhereClause {
    _where: Ignore<WhereKeyword>,
    #[parse(from(SqlIdentifier))]
    pub column: String,
    _equals: Ignore<Ws<Eq>>,
    pub value: SqlValue,
}

#[derive(Debug, Clone, PartialEq, Parse)]
pub enum OrderDirection {
    Asc(Ignore<AscKeyword>),
    Desc(Ignore<DescKeyword>),
}

#[derive(Debug, Clone, PartialEq, Parse)]
pub struct OrderClause {
    _order: Ignore<OrderKeyword>,
    _by: Ignore<ByKeyword>,
    #[parse(from(SqlIdentifier))]
    pub column: String,
    pub direction: Option<OrderDirection>,
}

#[derive(Debug, Clone, PartialEq, Parse)]
pub struct LimitClause {
    _limit: Ignore<LimitKeyword>,
    #[parse(ws)]
    pub count: u64,
}

#[derive(Debug, Clone, PartialEq, Parse)]
pub struct SqlQuery {
    _select: Ignore<SelectKeyword>,
    pub projection: Separated<SelectItem, Ws<Comma>>,
    _from: Ignore<FromKeyword>,
    #[parse(from(SqlIdentifier))]
    pub table: String,
    pub where_clause: Option<WhereClause>,
    pub order_by: Option<OrderClause>,
    pub limit: Option<LimitClause>,
    _semicolon: Ignore<Option<Ws<Semi>>>,
}

pub fn parse_sql(input: &str) -> ParseResult<SqlQuery> {
    parse_complete::<SqlQuery>(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_select_query() {
        let query = parse_sql(
            "SELECT id, name FROM users WHERE active = true ORDER BY name DESC LIMIT 10;",
        )
        .unwrap();

        assert_eq!(query.table, "users");
        assert_eq!(
            query.projection.items,
            vec![
                SelectItem::Column("id".into()),
                SelectItem::Column("name".into()),
            ]
        );
        assert_eq!(query.where_clause.unwrap().column, "active");
        assert_eq!(query.order_by.unwrap().column, "name");
        assert_eq!(query.limit.unwrap().count, 10);
    }

    #[test]
    fn rejects_query_without_table() {
        assert!(parse_sql("SELECT * FROM").is_err());
    }
}

fn main() {
    let query = "SELECT id, name FROM users WHERE active = true ORDER BY name DESC LIMIT 10;";

    match parse_sql(query) {
        Ok(query) => println!("Parsed SQL: {query:#?}"),
        Err(error) => eprintln!("Failed to parse SQL: {error}"),
    }
}
