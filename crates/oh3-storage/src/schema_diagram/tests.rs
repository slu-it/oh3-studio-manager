use super::*;

fn col(name: &str, checks: &[&str]) -> (String, Vec<String>) {
    (name.to_owned(), checks.iter().map(|c| (*c).to_owned()).collect())
}

#[test]
fn a_column_check_keeps_its_nested_parentheses() {
    let got = extract_checks("CREATE TABLE t (id BLOB CHECK (typeof(id) = 'blob' AND length(id) = 16), n TEXT)");
    assert_eq!(
        got.columns,
        vec![col("id", &["typeof(id) = 'blob' AND length(id) = 16"]), col("n", &[])]
    );
    assert_eq!(got.table, Vec::<String>::new());
}

#[test]
fn a_comma_and_a_paren_inside_a_literal_do_not_split_or_close() {
    let got = extract_checks("CREATE TABLE t (s TEXT CHECK (s IN ('a,b', ')')), z INTEGER)");
    assert_eq!(got.columns, vec![col("s", &["s IN ('a,b', ')')"]), col("z", &[])]);
}

#[test]
fn an_escaped_quote_stays_inside_its_literal() {
    let got = extract_checks("CREATE TABLE t (s TEXT CHECK (s <> 'it''s, (x'), z INTEGER)");
    assert_eq!(got.columns, vec![col("s", &["s <> 'it''s, (x'"]), col("z", &[])]);
}

#[test]
fn two_checks_on_one_column_are_both_found() {
    let got = extract_checks("CREATE TABLE t (n INTEGER CHECK (n > 0) CHECK (n < (9)))");
    assert_eq!(got.columns, vec![col("n", &["n > 0", "n < (9)"])]);
}

#[test]
fn a_table_level_check_belongs_to_no_column() {
    let got = extract_checks("CREATE TABLE t (a INTEGER, b INTEGER, CHECK (a IS NULL OR b IS NULL))");
    assert_eq!(got.columns, vec![col("a", &[]), col("b", &[])]);
    assert_eq!(got.table, vec!["a IS NULL OR b IS NULL".to_owned()]);
}

#[test]
fn the_keyword_is_found_in_lower_case() {
    let got = extract_checks("create table t (n integer check (n > 0), check (n < 5))");
    assert_eq!(got.columns, vec![col("n", &["n > 0"])]);
    assert_eq!(got.table, vec!["n < 5".to_owned()]);
}

#[test]
fn other_table_constraints_define_no_column() {
    let got = extract_checks(
        "CREATE TABLE t (a INTEGER, b INTEGER, PRIMARY KEY (a), UNIQUE (b), FOREIGN KEY (a) REFERENCES u (id), \
         CONSTRAINT p PRIMARY KEY (a), CONSTRAINT u UNIQUE (b))",
    );
    assert_eq!(got.columns, vec![col("a", &[]), col("b", &[])]);
    assert_eq!(got.table, Vec::<String>::new());
}

#[test]
fn a_named_table_constraint_check_is_a_table_rule() {
    let got = extract_checks("CREATE TABLE t (a INTEGER, b INTEGER, CONSTRAINT c CHECK (a > b))");
    assert_eq!(got.columns, vec![col("a", &[]), col("b", &[])]);
    assert_eq!(got.table, vec!["a > b".to_owned()]);
}

#[test]
fn a_line_comment_with_an_apostrophe_and_a_comma_is_ignored() {
    let got = extract_checks(
        "CREATE TABLE t (paid INTEGER NOT NULL -- flag, it's not a status\n CHECK (paid IN (0, 1)), n INTEGER)",
    );
    assert_eq!(got.columns, vec![col("paid", &["paid IN (0, 1)"]), col("n", &[])]);
}

#[test]
fn a_block_comment_with_a_comma_a_paren_and_a_quote_is_ignored() {
    let got = extract_checks("CREATE TABLE t (n INTEGER /* , ( ' */ CHECK (n > 0), m INTEGER)");
    assert_eq!(got.columns, vec![col("n", &["n > 0"]), col("m", &[])]);
}

#[test]
fn a_comment_marker_inside_a_literal_is_no_comment() {
    let got = extract_checks("CREATE TABLE t (s TEXT CHECK (s <> '--' AND s <> '/*'), z INTEGER)");
    assert_eq!(got.columns, vec![col("s", &["s <> '--' AND s <> '/*'"]), col("z", &[])]);
}

#[test]
fn a_lone_minus_or_slash_is_no_comment() {
    let got = extract_checks("CREATE TABLE t (a INTEGER CHECK (a - 1 > 0 AND a / 2 < 9), b INTEGER)");
    assert_eq!(got.columns, vec![col("a", &["a - 1 > 0 AND a / 2 < 9"]), col("b", &[])]);
}

#[test]
fn non_ascii_text_in_a_comment_does_not_break_the_scan() {
    let got = extract_checks("CREATE TABLE t (n INTEGER -- Größe\n CHECK (n > 0))");
    assert_eq!(got.columns, vec![col("n", &["n > 0"])]);
}

#[test]
fn a_non_ascii_quoted_identifier_is_a_column() {
    let got = extract_checks("CREATE TABLE t (\"größe\" INTEGER CHECK (größe > 0), \"ä\" TEXT)");
    assert_eq!(got.columns, vec![col("größe", &["größe > 0"]), col("ä", &[])]);
}

#[test]
fn a_column_that_starts_like_a_keyword_is_still_a_column() {
    let got = extract_checks(
        "CREATE TABLE t (checked INTEGER CHECK (checked IN (0, 1)), primary_x INTEGER, unique_code TEXT, \
         n INTEGER DEFAULT (xcheck(1)))",
    );
    assert_eq!(
        got.columns,
        vec![
            col("checked", &["checked IN (0, 1)"]),
            col("primary_x", &[]),
            col("unique_code", &[]),
            col("n", &[])
        ]
    );
    assert_eq!(got.table, Vec::<String>::new());
}

#[test]
fn a_multi_line_definition_has_its_whitespace_collapsed() {
    let got = extract_checks("CREATE TABLE t (\n    n INTEGER\n        CHECK (n >  0\n  AND n < 5)\n) WITHOUT ROWID");
    assert_eq!(got.columns, vec![col("n", &["n > 0 AND n < 5"])]);
}

#[test]
fn a_less_than_before_a_letter_gets_a_space() {
    assert_eq!(mermaid_safe("a<b"), "a< b");
    assert_eq!(mermaid_safe("x </y"), "x < /y");
}

#[test]
fn less_or_equal_and_spaced_less_than_stay() {
    assert_eq!(mermaid_safe("a <= b AND c < d"), "a <= b AND c < d");
}

#[test]
fn an_entity_sequence_gets_a_space_after_the_hash() {
    assert_eq!(mermaid_safe("x #35; y"), "x # 35; y");
    assert_eq!(mermaid_safe("n #1 and # 2"), "n #1 and # 2");
}

#[test]
fn an_underscore_counts_as_a_word_character_of_an_entity() {
    assert_eq!(mermaid_safe("#a_b;"), "# a_b;");
    assert_eq!(mermaid_safe("&a_b;"), "& a_b;");
}

#[test]
fn a_named_ampersand_sequence_gets_a_space_after_the_ampersand() {
    assert_eq!(mermaid_safe("a &lt; b &amp; c"), "a & lt; b & amp; c");
    assert_eq!(mermaid_safe("a && b; & c"), "a && b; & c");
}

#[test]
#[should_panic(expected = "double quote")]
fn a_double_quote_panics() {
    mermaid_safe("a \"b\"");
}

fn mem(sql: &str) -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(sql).unwrap();
    conn
}

const SMALL: &str = "
    CREATE TABLE parent (id INTEGER PRIMARY KEY, name TEXT NOT NULL DEFAULT 'x' CHECK (length(name) > 0), \
        note TEXT, code TEXT UNIQUE) ;
    CREATE TABLE child (
        id INTEGER PRIMARY KEY,
        parent_id INTEGER NOT NULL REFERENCES parent (id),
        maybe_id INTEGER REFERENCES parent (id),
        plain TEXT
    );
    CREATE TABLE link (child_id INTEGER PRIMARY KEY REFERENCES child (id), CHECK (child_id > 0));
    CREATE INDEX child_by_parent ON child (parent_id, maybe_id);
    PRAGMA user_version = 3;
";

#[test]
fn a_not_null_foreign_key_is_one_to_many_and_a_nullable_one_is_optional() {
    let out = render(&mem(SMALL)).mermaid;
    assert!(out.contains("    parent ||--o{ child : parent_id\n"), "{out}");
    assert!(out.contains("    parent |o--o{ child : maybe_id\n"), "{out}");
}

#[test]
fn a_primary_key_that_is_a_foreign_key_is_marked_with_both() {
    let out = render(&mem(SMALL)).mermaid;
    assert!(out.contains("        INTEGER child_id PK, FK\n"), "{out}");
    assert!(out.contains("        INTEGER parent_id FK \"NOT NULL\"\n"), "{out}");
}

#[test]
fn the_comment_lists_not_null_default_and_check_and_is_left_out_when_empty() {
    let out = render(&mem(SMALL)).mermaid;
    assert!(
        out.contains("        TEXT name \"NOT NULL; DEFAULT 'x'; CHECK (length(name) > 0)\"\n"),
        "{out}"
    );
    assert!(out.contains("        TEXT plain\n"), "{out}");
}

#[test]
fn the_markdown_has_header_version_link_rules_and_indexes_and_no_diagram() {
    let out = render(&mem(SMALL)).markdown;
    assert!(
        out.starts_with("# Database schema\n\n<!-- Generated by the schema_diagram test"),
        "{out}"
    );
    assert!(out.contains("(schema version 3)"), "{out}");
    assert!(out.contains("[database-schema.mmd](database-schema.mmd)"), "{out}");
    assert!(!out.contains("```"), "{out}");
    assert!(!out.contains("erDiagram"), "{out}");
    assert!(
        out.contains(".\n\n## Table rules\n\n- `link`: `CHECK (child_id > 0)`\n\n## Indexes\n"),
        "{out}"
    );
    assert!(
        out.ends_with("- `child_by_parent`: child (parent_id, maybe_id)\n"),
        "{out}"
    );
}

#[test]
fn the_mermaid_file_starts_with_the_diagram_type_then_comments_then_the_tables() {
    let out = render(&mem(SMALL)).mermaid;
    assert!(
        out.starts_with("erDiagram\n    %% Generated by the schema_diagram test"),
        "{out}"
    );
    let version = out.find("    %% Schema version 3.").expect(&out);
    let first_table = out.find("\n    child {\n        INTEGER id PK\n").expect(&out);
    assert!(version < first_table, "{out}");
    assert!(out.contains("    }\n    link {\n"), "{out}");
    assert!(out.ends_with("    child |o--o{ link : child_id\n"), "{out}");
    assert!(
        out.lines().skip(1).all(|line| line.starts_with("    ")),
        "every line after the type is indented: {out}"
    );
    assert!(!out.contains("```"), "{out}");
    assert!(!out.contains("## "), "{out}");
}

#[test]
fn no_table_level_check_says_none() {
    let out = render(&mem("CREATE TABLE a (x INTEGER);")).markdown;
    assert!(
        out.contains("## Table rules\n\nNone.\n\n## Indexes\n\nNone.\n"),
        "{out}"
    );
}

#[test]
fn an_auto_index_is_not_listed_and_a_created_one_is() {
    let out = render(&mem(SMALL)).markdown;
    assert!(!out.contains("autoindex"), "{out}");
    assert!(
        out.contains("- `child_by_parent`: child (parent_id, maybe_id)\n"),
        "{out}"
    );
}

#[test]
fn an_expression_index_is_written_as_expression() {
    let out = render(&mem(
        "CREATE TABLE a (x TEXT, y TEXT); CREATE INDEX a_lower ON a (lower(x), y);",
    ))
    .markdown;
    assert!(out.ends_with("- `a_lower`: a ((expression), y)\n"), "{out}");
}

#[test]
fn indexes_are_sorted_by_name_not_by_line() {
    let out = render(&mem(
        "CREATE TABLE a (x TEXT); CREATE INDEX ix_b ON a (x); CREATE INDEX ix ON a (x);",
    ))
    .markdown;
    assert!(out.ends_with("- `ix`: a (x)\n- `ix_b`: a (x)\n"), "{out}");
}

#[test]
fn a_column_without_a_declared_type_is_any() {
    let out = render(&mem("CREATE TABLE a (x, y TEXT);")).mermaid;
    assert!(out.contains("        ANY x\n        TEXT y\n"), "{out}");
}

#[test]
fn two_renders_are_identical() {
    let conn = mem(SMALL);
    assert_eq!(render(&conn), render(&conn));
}

const DOC_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/diagrams");

#[test]
fn the_schema_diagram_in_docs_is_up_to_date() {
    let dir = tempfile::tempdir().unwrap();
    let db = crate::test_support::open(&dir);
    let rendered = render(db.connection());
    let files = [
        ("database-schema.md", rendered.markdown),
        ("database-schema.mmd", rendered.mermaid),
    ];
    let docs = std::path::Path::new(DOC_DIR);
    if std::env::var("OH3_UPDATE_DIAGRAMS").as_deref() == Ok("1") {
        std::fs::create_dir_all(docs).unwrap();
        for (name, generated) in &files {
            std::fs::write(docs.join(name), generated).unwrap();
        }
        return;
    }
    for (name, generated) in &files {
        let stored = std::fs::read_to_string(docs.join(name)).ok();
        assert!(
            stored.as_deref() == Some(generated.as_str()),
            "docs/diagrams/{name} is missing or out of date. Regenerate it with:\n  {REGENERATE}\n\
             first differing line: {:?}\n--- stored ---\n{}\n--- generated ---\n{generated}",
            stored
                .as_deref()
                .unwrap_or_default()
                .lines()
                .zip(generated.lines())
                .find(|(a, b)| a != b),
            stored.as_deref().unwrap_or("(file missing)")
        );
    }
}
