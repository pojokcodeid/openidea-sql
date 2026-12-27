//! Fast, single-pass SQL lexer for custom OpenIDEA syntax highlighting.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenCategory {
    Keyword,
    String,
    Number,
    Comment,
    FunctionCall,
    Type,
    Variable,
    Operator,
    Punctuation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LexToken {
    pub range: Range<usize>,
    pub category: TokenCategory,
}

/// SQL keywords coloured as [`TokenCategory::Keyword`]. Sorted for binary search.
const SQL_KEYWORDS: &[&str] = &[
    "abort", "abs", "absolute", "access", "action", "add", "after", "all", "allocate", "alter",
    "analyse", "analyze", "and", "any", "are", "array", "as", "asc", "asensitive", "assertion",
    "asymmetric", "at", "atomic", "authorization", "avg", "before", "begin", "between", "bigint",
    "binary", "bit", "blob", "boolean", "both", "breadth", "by", "call", "called", "cascade",
    "cascaded", "case", "cast", "catalog", "char", "character", "check", "clob", "close",
    "coalesce", "collate", "collation", "column", "commit", "committed", "condition", "connect",
    "connection", "constraint", "constraints", "constructor", "contains", "continue", "convert",
    "corresponding", "count", "create", "cross", "cube", "current", "current_date",
    "current_default_transform_group", "current_path", "current_role", "current_time",
    "current_timestamp", "current_transform_group_for_type", "current_user", "cursor", "cycle",
    "data", "database", "date", "datetime", "day", "deallocate", "dec", "decimal", "declare",
    "default", "deferrable", "deferred", "delete", "dense_rank", "depth", "deref", "desc",
    "describe", "descriptor", "deterministic", "diagnostics", "disconnect", "distinct", "do",
    "domain", "double", "drop", "dynamic", "each", "else", "elseif", "elsif", "end", "equals",
    "escape", "except", "exception", "exec", "execute", "exists", "exit", "explain", "external",
    "extract", "false", "fetch", "filter", "first", "float", "following", "for", "foreign",
    "found", "free", "from", "full", "function", "general", "generated", "get", "global", "go",
    "goto", "grant", "group", "grouping", "groups", "handle", "having", "hold", "hour",
    "identity", "if", "ilike", "immediate", "in", "index", "indicator", "initially", "inner",
    "inout", "input", "insensitive", "insert", "int", "integer", "intersect", "interval", "into",
    "is", "isnull", "isolation", "join", "json", "jsonb", "key", "lag", "language", "large",
    "last", "lateral", "lead", "leading", "leave", "left", "level", "like", "limit", "local",
    "localtime", "localtimestamp", "locator", "loop", "lower", "map", "match", "max", "merge",
    "method", "min", "minute", "modifies", "module", "month", "names", "national", "natural",
    "nchar", "nclob", "nesting", "new", "next", "no", "none", "not", "notnull", "null", "nullif",
    "number", "numeric", "nvarchar", "object", "of", "offset", "old", "on", "only", "open",
    "option", "or", "order", "ordinality", "out", "outer", "output", "over", "overlaps", "pad",
    "parameter", "partial", "partition", "path", "percent", "placing", "plan", "position",
    "preceding", "precision", "prepare", "preserve", "primary", "prior", "privileges",
    "procedure", "public", "qualify", "range", "rank", "read", "reads", "real", "recursive",
    "redo", "ref", "references", "referencing", "relative", "release", "rename", "repeat",
    "replace", "resignal", "restrict", "result", "return", "returning", "returns", "revoke",
    "right", "role", "rollback", "rollup", "routine", "row", "row_number", "rows", "savepoint",
    "schema", "scroll", "search", "second", "section", "select", "sensitive", "sequence",
    "session", "session_user", "set", "sets", "show", "signal", "similar", "size", "smallint",
    "some", "space", "specific", "specifictype", "sql", "sqlexception", "sqlstate", "sqlwarning",
    "start", "state", "static", "stddev", "substring", "sum", "symmetric", "system",
    "system_user", "table", "temp", "temporary", "text", "then", "time", "timestamp",
    "timezone_hour", "timezone_minute", "tinyint", "to", "top", "trailing", "transaction",
    "translate", "translation", "treat", "trigger", "trim", "true", "truncate", "type",
    "unbounded", "under", "undo", "union", "unique", "unknown", "unnest", "until", "update",
    "upper", "usage", "use", "user", "using", "uuid", "value", "values", "varchar", "varchar2",
    "varying", "view", "when", "whenever", "where", "while", "window", "with", "within",
    "without", "work", "write", "year", "zone",
];

/// Keywords that introduce a table/relation name immediately after them.
const SQL_TABLE_OPEN: &[&str] = &[
    "from", "index", "into", "join", "merge", "table", "truncate", "update", "view",
];

/// Keywords that close a table expression so subsequent identifiers are columns again.
const SQL_TABLE_CLOSE: &[&str] = &[
    "and", "as", "by", "case", "cross", "end", "except", "first", "full", "group", "having",
    "inner", "intersect", "left", "limit", "natural", "offset", "on", "or", "order", "outer",
    "over", "partition", "qualify", "returning", "right", "rows", "select", "set", "then",
    "union", "using", "values", "when", "where", "window",
];

fn is_keyword(word: &str) -> bool {
    if word
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b == b'_' || b.is_ascii_digit())
    {
        SQL_KEYWORDS.binary_search(&word).is_ok()
    } else {
        let lower = word.to_ascii_lowercase();
        SQL_KEYWORDS.binary_search(&lower.as_str()).is_ok()
    }
}

fn is_word_start(b: u8) -> bool {
    b == b'_' || b.is_ascii_alphabetic() || b >= 0x80
}

fn skip_word(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && (is_word_start(bytes[i]) || bytes[i].is_ascii_digit()) {
        i += 1;
    }
    i
}

fn skip_number(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() {
        let b = bytes[i];
        let is_part = b.is_ascii_digit() || b == b'_' || b.is_ascii_alphabetic();
        let is_fraction = b == b'.' && bytes.get(i + 1).is_some_and(u8::is_ascii_digit);
        if is_part || is_fraction {
            i += 1;
        } else {
            break;
        }
    }
    i
}

fn skip_quoted(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == quote {
            if bytes.get(i + 1) == Some(&quote) {
                i += 2;
                continue;
            }
            return i + 1;
        }
        if bytes[i] == b'\\' && quote == b'\'' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        i += 1;
    }
    bytes.len()
}

fn two_char_operator(a: u8, b: Option<u8>) -> bool {
    matches!(
        (a, b),
        (b'<', Some(b'>'))
            | (b'<', Some(b'='))
            | (b'>', Some(b'='))
            | (b'!', Some(b'='))
            | (b'|', Some(b'|'))
            | (b':', Some(b':'))
            | (b'-', Some(b'>'))
    )
}

fn single_char_operator(b: u8) -> bool {
    matches!(
        b,
        b'=' | b'<' | b'>' | b'+' | b'-' | b'*' | b'/' | b'%' | b'&' | b'|' | b'^' | b'~'
    )
}

/// Lexes an SQL document into non-overlapping [`LexToken`]s sorted by byte offset.
pub fn lex_sql(text: &str) -> Vec<LexToken> {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut tokens = Vec::new();
    let mut i = 0;

    let mut table_pending = false;
    let mut alias_pending = false;
    let mut after_as = false;
    let mut after_dot = false;

    while i < len {
        let b = bytes[i];

        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }

        // Line comment: -- ...
        if b == b'-' && bytes.get(i + 1) == Some(&b'-') {
            let end = text[i..].find('\n').map_or(len, |n| i + n);
            tokens.push(LexToken {
                range: i..end,
                category: TokenCategory::Comment,
            });
            i = end;
            after_dot = false;
            continue;
        }

        // Block comment: /* ... */
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            let end = text[i + 2..].find("*/").map_or(len, |n| i + 2 + n + 2);
            tokens.push(LexToken {
                range: i..end,
                category: TokenCategory::Comment,
            });
            i = end;
            after_dot = false;
            continue;
        }

        // Single-quoted string literal
        if b == b'\'' {
            let end = skip_quoted(bytes, i);
            tokens.push(LexToken {
                range: i..end,
                category: TokenCategory::String,
            });
            i = end;
            after_dot = false;
            after_as = false;
            alias_pending = false;
            continue;
        }

        // Quoted identifier ("col", `col`)
        if b == b'"' || b == b'`' {
            let end = skip_quoted(bytes, i);
            let category = if after_dot {
                TokenCategory::Variable
            } else {
                TokenCategory::Type
            };
            tokens.push(LexToken {
                range: i..end,
                category,
            });
            i = end;
            after_dot = false;
            after_as = false;
            alias_pending = false;
            continue;
        }

        // Bind parameter (:name, @name, $1, ?name)
        if matches!(b, b':' | b'@' | b'$' | b'?') && bytes.get(i + 1) != Some(&b':') {
            let word_start = i + 1;
            if word_start < len
                && (is_word_start(bytes[word_start]) || bytes[word_start].is_ascii_digit())
            {
                let word_end = skip_word(bytes, word_start);
                tokens.push(LexToken {
                    range: i..word_end,
                    category: TokenCategory::Variable,
                });
                i = word_end;
            } else {
                tokens.push(LexToken {
                    range: i..i + 1,
                    category: TokenCategory::Punctuation,
                });
                i += 1;
            }
            after_dot = false;
            after_as = false;
            alias_pending = false;
            continue;
        }

        // Numeric literal
        if b.is_ascii_digit() {
            let end = skip_number(bytes, i);
            tokens.push(LexToken {
                range: i..end,
                category: TokenCategory::Number,
            });
            i = end;
            after_dot = false;
            after_as = false;
            alias_pending = false;
            continue;
        }

        // Multi-char and single-char operators
        if two_char_operator(b, bytes.get(i + 1).copied()) {
            let end = if b == b'-' && bytes.get(i + 1) == Some(&b'>') && bytes.get(i + 2) == Some(&b'>') {
                i + 3
            } else {
                i + 2
            };
            tokens.push(LexToken {
                range: i..end,
                category: TokenCategory::Operator,
            });
            i = end;
            after_dot = false;
            after_as = false;
            alias_pending = false;
            continue;
        }

        if single_char_operator(b) {
            tokens.push(LexToken {
                range: i..i + 1,
                category: TokenCategory::Operator,
            });
            i += 1;
            after_dot = false;
            after_as = false;
            alias_pending = false;
            continue;
        }

        // Punctuation
        if matches!(b, b'(' | b')' | b',' | b';' | b'.') {
            tokens.push(LexToken {
                range: i..i + 1,
                category: TokenCategory::Punctuation,
            });
            if b == b'.' {
                after_dot = true;
            } else {
                after_dot = false;
                if b != b',' {
                    table_pending = false;
                }
                alias_pending = false;
                after_as = false;
            }
            i += 1;
            continue;
        }

        // Words: keywords, functions, tables, qualifiers, aliases, columns
        if is_word_start(b) {
            let word_start = i;
            let word_end = skip_word(bytes, i);
            let word = &text[word_start..word_end];
            let before_dot = bytes.get(word_end) == Some(&b'.');
            let before_paren = bytes.get(word_end) == Some(&b'(');
            let was_dot = after_dot;
            after_dot = false;
            i = word_end;

            if !was_dot && !before_dot && is_keyword(word) {
                tokens.push(LexToken {
                    range: word_start..word_end,
                    category: TokenCategory::Keyword,
                });
                let opens_table = SQL_TABLE_OPEN.iter().any(|w| w.eq_ignore_ascii_case(word));
                if opens_table {
                    table_pending = true;
                    alias_pending = false;
                } else if SQL_TABLE_CLOSE.iter().any(|w| w.eq_ignore_ascii_case(word)) {
                    table_pending = false;
                    alias_pending = false;
                } else {
                    alias_pending = false;
                }
                after_as = word.eq_ignore_ascii_case("as");
                continue;
            }

            let category = if before_paren {
                alias_pending = false;
                after_as = false;
                TokenCategory::FunctionCall
            } else if before_dot {
                alias_pending = false;
                after_as = false;
                TokenCategory::Type
            } else if table_pending {
                table_pending = false;
                alias_pending = true;
                after_as = false;
                TokenCategory::Type
            } else if alias_pending || after_as {
                alias_pending = false;
                after_as = false;
                TokenCategory::Type
            } else {
                TokenCategory::Variable
            };

            tokens.push(LexToken {
                range: word_start..word_end,
                category,
            });
            continue;
        }

        // Any other character
        i += text[i..].chars().next().map_or(1, char::len_utf8);
        after_dot = false;
        after_as = false;
        alias_pending = false;
    }

    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_sample_query_like_harapan() {
        let sql = "\
SELECT t3.emp_no,
       sfattstatusdetail(t.attend_id, t.company_id) AS lstattendsts
FROM ttadattendance t
    INNER JOIN ttadattstatusdetail t2 ON (t.attend_id = t2.attend_id)
WHERE t2.attend_code IN ('SWC', 'SCL')
  AND t.company_id = 35077";

        let toks = lex_sql(sql);
        let find = |needle: &str| {
            let start = sql.find(needle).unwrap();
            let end = start + needle.len();
            toks.iter()
                .find(|t| t.range == (start..end))
                .map(|t| t.category)
                .unwrap_or_else(|| panic!("missing token for {needle:?}"))
        };

        assert_eq!(find("SELECT"), TokenCategory::Keyword);
        assert_eq!(find("t3"), TokenCategory::Type);
        assert_eq!(find("emp_no"), TokenCategory::Variable);
        assert_eq!(find("sfattstatusdetail"), TokenCategory::FunctionCall);
        assert_eq!(find("attend_id"), TokenCategory::Variable);
        assert_eq!(find("AS"), TokenCategory::Keyword);
        assert_eq!(find("lstattendsts"), TokenCategory::Type);
        assert_eq!(find("FROM"), TokenCategory::Keyword);
        assert_eq!(find("ttadattendance"), TokenCategory::Type);
        assert_eq!(find("INNER"), TokenCategory::Keyword);
        assert_eq!(find("JOIN"), TokenCategory::Keyword);
        assert_eq!(find("ttadattstatusdetail"), TokenCategory::Type);
        assert_eq!(find("WHERE"), TokenCategory::Keyword);
        assert_eq!(find("'SWC'"), TokenCategory::String);
        assert_eq!(find("35077"), TokenCategory::Number);
        assert_eq!(find("="), TokenCategory::Operator);
    }
}
