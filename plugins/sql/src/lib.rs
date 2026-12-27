//! `openidea.custom-sql` — Custom SQL syntax highlighting, outline, and folding.

use openidea_plugin::syntax::{
    Fold, FoldKind, Highlight, Symbol, SymbolKind, SyntaxProvider, Token,
};
use openidea_plugin::{Context, Error, Invocation, LogLevel, Plugin, host, register_plugin};
use sql_core::lexer::{TokenCategory, lex_sql};

#[derive(Default)]
pub struct SqlPlugin;

fn map_highlight(cat: TokenCategory) -> Highlight {
    match cat {
        TokenCategory::Keyword => Highlight::Keyword,
        TokenCategory::String => Highlight::String,
        TokenCategory::Number => Highlight::Number,
        TokenCategory::Comment => Highlight::Comment,
        TokenCategory::FunctionCall => Highlight::FunctionCall,
        TokenCategory::Type => Highlight::Type,
        TokenCategory::Variable => Highlight::Variable,
        TokenCategory::Operator => Highlight::Operator,
        TokenCategory::Punctuation => Highlight::Punctuation,
    }
}

impl Plugin for SqlPlugin {
    fn activate(&mut self, _ctx: &Context) -> Result<(), Error> {
        host::log(LogLevel::Info, "custom-sql: activated");
        Ok(())
    }

    fn run_command(
        &mut self,
        id: &str,
        _ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        Err(Error::NotFound(format!("unknown SQL command {id}")))
    }
}

impl SyntaxProvider for SqlPlugin {
    fn highlights(&mut self, language: &str, text: &str) -> Vec<Token> {
        let tokens: Vec<Token> = lex_sql(text)
            .into_iter()
            .map(|t| Token {
                range: t.range,
                kind: map_highlight(t.category),
            })
            .collect();
        host::log(
            LogLevel::Info,
            &format!(
                "custom-sql: highlights lang={language} len={} tokens={}",
                text.len(),
                tokens.len()
            ),
        );
        tokens
    }

    fn outline(&mut self, _language: &str, text: &str) -> Vec<Symbol> {
        let mut symbols = Vec::new();
        let mut offset = 0usize;

        for line in text.split_inclusive('\n') {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !trimmed.starts_with("--") && !trimmed.starts_with("/*") {
                let upper = trimmed.to_ascii_uppercase();
                let is_stmt = [
                    "SELECT ", "INSERT ", "UPDATE ", "DELETE ", "CREATE ", "ALTER ", "DROP ",
                    "WITH ",
                ]
                .iter()
                .any(|kw| upper.starts_with(kw));
                if is_stmt {
                    let start = offset;
                    let end = offset + line.trim_end_matches(['\r', '\n']).len();
                    let label: String = trimmed.chars().take(60).collect();
                    symbols.push(Symbol {
                        name: label,
                        detail: None,
                        kind: SymbolKind::Function,
                        range: start..end,
                        name_range: start..end,
                        parent: None,
                    });
                }
            }
            offset += line.len();
        }
        symbols
    }

    fn folding(&mut self, _language: &str, text: &str) -> Vec<Fold> {
        let mut folds = Vec::new();
        let mut paren_stack: Vec<u32> = Vec::new();
        let mut in_block_comment: Option<u32> = None;

        for (line_idx, line) in text.lines().enumerate() {
            let line_no = line_idx as u32;
            let bytes = line.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if let Some(start_line) = in_block_comment {
                    if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
                        if line_no > start_line {
                            folds.push(Fold {
                                start_line,
                                end_line: line_no,
                                kind: FoldKind::Comment,
                            });
                        }
                        in_block_comment = None;
                        i += 2;
                        continue;
                    }
                    i += 1;
                    continue;
                }
                if bytes[i] == b'-' && bytes.get(i + 1) == Some(&b'-') {
                    break;
                }
                if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
                    in_block_comment = Some(line_no);
                    i += 2;
                    continue;
                }
                if bytes[i] == b'(' {
                    paren_stack.push(line_no);
                } else if bytes[i] == b')'
                    && let Some(start_line) = paren_stack.pop()
                    && line_no > start_line
                {
                    folds.push(Fold {
                        start_line,
                        end_line: line_no,
                        kind: FoldKind::Region,
                    });
                }
                i += 1;
            }
        }
        folds
    }
}

/// One identifier the semantic colouring marks: its byte range, an LSP token
/// kind, and an optional modifier — both in the WIT's kebab-case vocabulary.
struct SemanticRole {
    range: std::ops::Range<usize>,
    kind: &'static str,
    modifier: Option<&'static str>,
}

/// The identifiers of `text` worth colouring: relations and aliases in the
/// theme's type colour, columns in its variable colour, calls in its function
/// colour. Keywords, literals and punctuation keep the grammar's own colours.
fn semantic_roles(text: &str) -> Vec<SemanticRole> {
    lex_sql(text)
        .into_iter()
        .filter_map(|t| {
            let (kind, modifier) = match t.category {
                TokenCategory::Type => ("type", None),
                // `global` both selects the variable colour (red) and keeps the
                // column out of the rainbow the theme gives local variables.
                TokenCategory::Variable => ("variable", Some("global")),
                TokenCategory::FunctionCall => ("function", None),
                _ => return None,
            };
            Some(SemanticRole {
                range: t.range,
                kind,
                modifier,
            })
        })
        .collect()
}

register_plugin!(SqlPlugin, syntax);

/// The `semantic-tokens` export. The SDK's own export builds its tokens from
/// the closed `TokenModifier` enum, which has no `global` — and that modifier
/// is what colours a column — so the interface is implemented here over the
/// same [`semantic_roles`] the outline and highlights use.
#[cfg(target_arch = "wasm32")]
const _: () = {
    use openidea_plugin::semantic_bindings::exports::openidea::plugin::semantic_tokens_provider::{
        Document, Guest, SemanticToken,
    };
    use openidea_plugin::{Range, host};

    #[derive(Default)]
    struct SqlSemanticTokens;

    impl Guest for SqlSemanticTokens {
        fn semantic_tokens(doc: Document) -> Vec<SemanticToken> {
            let tokens: Vec<SemanticToken> = semantic_roles(&doc.text)
                .iter()
                .map(|role| SemanticToken {
                    range: host::__range_to(Range::new(
                        openidea_plugin::text::position(&doc.text, role.range.start),
                        openidea_plugin::text::position(&doc.text, role.range.end),
                    )),
                    kind: role.kind.to_string(),
                    modifiers: role.modifier.iter().map(|m| m.to_string()).collect(),
                })
                .collect();
            host::log(
                LogLevel::Info,
                &format!(
                    "custom-sql: semantic-tokens lang={} path={} tokens={}",
                    doc.language,
                    doc.path,
                    tokens.len()
                ),
            );
            tokens
        }
    }

    openidea_plugin::semantic_bindings::__export_semantic_tokens_world!(
        SqlSemanticTokens with_types_in openidea_plugin::semantic_bindings
    );
};

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    #[test]
    fn highlights_and_outline_work() {
        let _host = MockHost::install();
        let mut plugin = SqlPlugin;
        let sql = "SELECT t3.emp_no\nFROM ttadattendance t\nWHERE t.company_id = 35077";
        let tokens = plugin.highlights("sql-custom", sql);
        assert!(!tokens.is_empty());
        assert!(tokens.iter().any(|t| t.kind == Highlight::Keyword));
        assert!(tokens.iter().any(|t| t.kind == Highlight::Variable));
        assert!(tokens.iter().any(|t| t.kind == Highlight::Number));

        let outline = plugin.outline("sql-custom", sql);
        assert_eq!(outline.len(), 1);
    }

    #[test]
    fn semantic_roles_colour_relations_columns_and_calls() {
        let sql = "\
SELECT t3.emp_no,
       sfattstatusdetail(t.attend_id) AS lstattendsts
FROM ttadattendance t";
        let roles = semantic_roles(sql);
        let find = |needle: &str| {
            let start = sql.find(needle).unwrap();
            roles
                .iter()
                .find(|r| r.range == (start..start + needle.len()))
                .unwrap_or_else(|| panic!("missing semantic role for {needle:?}"))
        };

        assert_eq!(find("t3").kind, "type");
        assert_eq!(find("ttadattendance").kind, "type");
        assert_eq!(find("lstattendsts").kind, "type");
        // The table's alias: the last ` t` before the line end.
        let alias = sql.rfind(" t").unwrap() + 1;
        assert_eq!(
            roles
                .iter()
                .find(|r| r.range == (alias..alias + 1))
                .map(|r| r.kind),
            Some("type")
        );

        let column = find("emp_no");
        assert_eq!(column.kind, "variable");
        assert_eq!(column.modifier, Some("global"));
        assert_eq!(find("attend_id").modifier, Some("global"));

        assert_eq!(find("sfattstatusdetail").kind, "function");
        assert_eq!(find("sfattstatusdetail").modifier, None);

        // Keywords, strings and numbers stay with the grammar's own colours.
        assert!(!roles
            .iter()
            .any(|r| sql[r.range.clone()].eq_ignore_ascii_case("select")));
    }
}
