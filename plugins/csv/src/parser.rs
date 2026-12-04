use anyhow::anyhow;
use logos::Logos;
use pact_models::matchingrules::expressions::{MatchingRuleDefinition, parse_matcher_def};
use prost_types::value::Kind;
use either::Either;
use either::Either::{Left, Right};

#[derive(Logos, Debug, PartialEq)]
#[logos(skip r"[ \t\n\f]+")]
enum FieldToken {
  #[token("column")]
  Column,

  #[token(":")]
  Colon,

  #[regex("[a-zA-Z]+")]
  Text,

  #[regex("[0-9]+", |lex| lex.slice().parse().ok())]
  Int(i64)
}

// field -> "column" : int | text
pub(crate) fn parse_field(s: &str) -> anyhow::Result<Either<usize, String>> {
  let mut lex = FieldToken::lexer(s);
  let first = lex.next();
  if first == Some(Ok(FieldToken::Column)) {
    let second = lex.next();
    if second == Some(Ok(FieldToken::Colon)) {
      // Everything after "column:" is the column. It is a column number
      // only when it is all digits, otherwise it is the full column name
      // (names may contain digits, underscores, hyphens, spaces, ...).
      // Previously only the first run of letters or digits was kept, so
      // "column:order_id" silently became "order" and "column:2nd"
      // silently became column 2.
      let rest = lex.remainder().trim();
      if rest.is_empty() {
        Err(anyhow!("'{}' is not a valid field definition, expected an integer or a column name, got '{}'", s, rest))
      } else if rest.bytes().all(|b| b.is_ascii_digit()) {
        match rest.parse::<i64>() {
          Ok(i) if i >= 1 => Ok(Left(i as usize)),
          Ok(i) => Err(anyhow!("'{}' is not a valid field definition, expected an integer >= 1, got {}", s, i)),
          Err(_) => Err(anyhow!("'{}' is not a valid field definition, expected an integer >= 1, got '{}'", s, rest))
        }
      } else {
        Ok(Right(rest.to_string()))
      }
    } else {
      Err(anyhow!("'{}' is not a valid field definition, expected ':', got '{}'", s, lex.remainder()))
    }
  } else {
    Err(anyhow!("'{}' is not a valid field definition, expected 'column', got '{}'", s, lex.remainder()))
  }
}

pub(crate) fn parse_value(v: &prost_types::Value) -> anyhow::Result<MatchingRuleDefinition> {
  if let Some(kind) = &v.kind {
    match kind {
      Kind::StringValue(s) => parse_matcher_def(&s),
      Kind::NullValue(_) => Err(anyhow!("Null is not a valid value definition value")),
      Kind::NumberValue(_) => Err(anyhow!("Number is not a valid value definition value")),
      Kind::BoolValue(_) => Err(anyhow!("Bool is not a valid value definition value")),
      Kind::StructValue(_) => Err(anyhow!("Struct is not a valid value definition value")),
      Kind::ListValue(_) => Err(anyhow!("List is not a valid value definition value")),
    }
  } else {
    Err(anyhow!("Not a valid value definition (missing value)"))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn parse_field_keeps_full_column_name_with_underscore() {
    assert_eq!(parse_field("column:order_id").unwrap(), Right("order_id".to_string()));
  }

  #[test]
  fn parse_field_keeps_name_with_trailing_digits() {
    assert_eq!(parse_field("column:H3").unwrap(), Right("H3".to_string()));
  }

  #[test]
  fn parse_field_keeps_name_with_hyphen() {
    assert_eq!(parse_field("column:unit-price").unwrap(), Right("unit-price".to_string()));
  }

  #[test]
  fn parse_field_keeps_name_with_space() {
    assert_eq!(parse_field("column:Unit Price").unwrap(), Right("Unit Price".to_string()));
  }

  #[test]
  fn parse_field_treats_name_starting_with_digit_as_name() {
    assert_eq!(parse_field("column:2nd").unwrap(), Right("2nd".to_string()));
  }

  #[test]
  fn parse_field_keeps_names_with_common_prefix_distinct() {
    assert_eq!(parse_field("column:line1").unwrap(), Right("line1".to_string()));
    assert_eq!(parse_field("column:line2").unwrap(), Right("line2".to_string()));
  }

  #[test]
  fn parse_field_still_parses_plain_names_and_numbers() {
    assert_eq!(parse_field("column:Date").unwrap(), Right("Date".to_string()));
    assert_eq!(parse_field("column:Name").unwrap(), Right("Name".to_string()));
    assert_eq!(parse_field("column:1").unwrap(), Left(1));
    assert_eq!(parse_field("column:12").unwrap(), Left(12));
  }

  #[test]
  fn parse_field_rejects_missing_or_invalid_field() {
    assert!(parse_field("column:").is_err());
    assert!(parse_field("column:0").is_err());
    assert!(parse_field("column").is_err());
    assert!(parse_field("foo:Name").is_err());
  }
}
