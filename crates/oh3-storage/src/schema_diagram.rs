//! Generates `docs/diagrams/database-schema.md` and the Mermaid ER diagram it links to,
//! `docs/diagrams/database-schema.mmd`, from a freshly opened database and checks that both files are current.
//! Test-only: nothing of it ships in the app.

use std::fmt::Write as _;

use rusqlite::Connection;

/// The CHECK rules found in one `CREATE TABLE` statement.
#[derive(Debug, Default, PartialEq, Eq)]
struct Checks {
    /// Column name and the expressions of its column-level CHECKs, for every column that has a definition.
    columns: Vec<(String, Vec<String>)>,
    /// The expressions of the table-level CHECKs.
    table: Vec<String>,
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Splits at top-level commas, outside parentheses and `'…'` literals (`''` is an escaped quote).
fn split_top_level(body: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start, mut in_literal) = (0usize, 0, false);
    for (i, c) in body.char_indices() {
        match c {
            '\'' => in_literal = !in_literal, // a doubled quote closes and reopens: same state afterwards
            '(' if !in_literal => depth += 1,
            ')' if !in_literal => depth = depth.saturating_sub(1),
            ',' if !in_literal && depth == 0 => {
                parts.push(&body[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&body[start..]);
    parts
}

/// The expressions of every `CHECK (…)` in `part`, keyword in any case, outside literals.
fn checks_in(part: &str) -> Vec<String> {
    let mut found = Vec::new();
    let (mut in_literal, mut i) = (false, 0);
    let bytes = part.as_bytes();
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'\'' {
            in_literal = !in_literal;
        } else if !in_literal && bytes.get(i..i + 5).is_some_and(|w| w.eq_ignore_ascii_case(b"check")) {
            let before_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            let rest = part[i + 5..].trim_start();
            if before_ok && rest.starts_with('(') {
                let open = part.len() - rest.len();
                if let Some(close) = matching_paren(part, open) {
                    found.push(collapse(&part[open + 1..close]));
                    i = close;
                }
            }
        }
        i += 1;
    }
    found
}

/// The index of the `)` that closes the `(` at `open`, skipping literals.
fn matching_paren(text: &str, open: usize) -> Option<usize> {
    let (mut depth, mut in_literal) = (0usize, false);
    for (i, c) in text[open..].char_indices() {
        match c {
            '\'' => in_literal = !in_literal,
            '(' if !in_literal => depth += 1,
            ')' if !in_literal => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + i);
                }
            }
            _ => {}
        }
    }
    None
}

fn unquote(name: &str) -> String {
    name.trim_matches(|c| matches!(c, '"' | '`' | '[' | ']')).to_owned()
}

/// `text` without its `-- …` and `/* … */` comments (each becomes one space), literals left alone.
fn strip_comments(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    let mut in_literal = false;
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_literal = !in_literal;
                out.push(c);
            }
            '-' if !in_literal && chars.peek() == Some(&'-') => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        break;
                    }
                }
                out.push(' ');
            }
            '/' if !in_literal && chars.peek() == Some(&'*') => {
                chars.next();
                let mut last = ' ';
                for n in chars.by_ref() {
                    if last == '*' && n == '/' {
                        break;
                    }
                    last = n;
                }
                out.push(' ');
            }
            _ => out.push(c),
        }
    }
    out
}

/// Quoted identifiers that contain spaces or quotes are not supported; the project's SQL uses plain identifiers.
fn extract_checks(sql: &str) -> Checks {
    let sql = strip_comments(sql);
    let sql = sql.as_str();
    let mut checks = Checks::default();
    let Some(open) = sql.find('(') else { return checks };
    let Some(close) = matching_paren(sql, open) else {
        return checks;
    };
    for part in split_top_level(&sql[open + 1..close]) {
        let part = part.trim();
        let word = part.split_whitespace().next().unwrap_or_default();
        match word.to_ascii_uppercase().as_str() {
            "" | "PRIMARY" | "UNIQUE" | "FOREIGN" => {}
            // `CONSTRAINT name CHECK (…)` is a table rule; `CONSTRAINT name PRIMARY KEY (…)` has no CHECK.
            "CONSTRAINT" => checks.table.extend(checks_in(part)),
            w if w.starts_with("CHECK") && part[5..].trim_start().starts_with('(') => {
                checks.table.extend(checks_in(part));
            }
            _ => checks.columns.push((unquote(word), checks_in(part))),
        }
    }
    checks
}

/// Makes a comment safe for a Mermaid attribute: no `"` (panics), a space after `<` before a letter or `/`, and after
/// the `#` or `&` of a `#word;` / `&word;` sequence.
fn mermaid_safe(text: &str) -> String {
    assert!(
        !text.contains('"'),
        "a double quote in a schema comment would break the Mermaid diagram: {text}"
    );
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        out.push(c);
        let next = chars.get(i + 1).copied();
        let breaks = match c {
            '<' => next.is_some_and(|n| n.is_alphabetic() || n == '/'),
            '#' | '&' => {
                let word: String = chars[i + 1..]
                    .iter()
                    .take_while(|c| c.is_alphanumeric() || **c == '_')
                    .collect();
                !word.is_empty() && chars.get(i + 1 + word.chars().count()) == Some(&';')
            }
            _ => false,
        };
        if breaks {
            out.push(' ');
        }
    }
    out
}

struct Column {
    name: String,
    ty: String,
    not_null: bool,
    default: Option<String>,
    pk: bool,
}

fn columns(conn: &Connection, table: &str) -> Vec<Column> {
    let mut stmt = conn
        .prepare("SELECT name, type, \"notnull\", dflt_value, pk FROM pragma_table_xinfo(?1) ORDER BY cid")
        .unwrap();
    stmt.query_map([table], |row| {
        Ok(Column {
            name: row.get(0)?,
            ty: row
                .get::<_, String>(1)
                .map(|ty| if ty.is_empty() { "ANY".to_owned() } else { ty })?,
            not_null: row.get::<_, i64>(2)? == 1,
            default: row.get(3)?,
            pk: row.get::<_, i64>(4)? > 0,
        })
    })
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

/// Table, column, parent table of every foreign key.
fn foreign_keys(conn: &Connection, table: &str) -> Vec<(String, String)> {
    let mut stmt = conn
        .prepare("SELECT \"from\", \"table\" FROM pragma_foreign_key_list(?1)")
        .unwrap();
    stmt.query_map([table], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// One Markdown list line per created index (`origin = 'c'`), sorted by index name.
fn index_lines(conn: &Connection, tables: &[(String, String)]) -> String {
    let mut indexes = Vec::new();
    for (table, _) in tables {
        let mut stmt = conn
            .prepare("SELECT name FROM pragma_index_list(?1) WHERE origin = 'c'")
            .unwrap();
        let names: Vec<String> = stmt
            .query_map([table], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        for name in names {
            let mut stmt = conn
                .prepare("SELECT name FROM pragma_index_info(?1) ORDER BY seqno")
                .unwrap();
            // An index on an expression has a NULL column name.
            let cols: Vec<String> = stmt
                .query_map([&name], |row| row.get::<_, Option<String>>(0))
                .unwrap()
                .map(|col| col.unwrap().unwrap_or_else(|| "(expression)".to_owned()))
                .collect();
            let line = format!("- `{name}`: {table} ({})\n", cols.join(", "));
            indexes.push((name, line));
        }
    }
    indexes.sort();
    indexes.into_iter().map(|(_, line)| line).collect()
}

/// The two generated files.
#[derive(Debug, PartialEq, Eq)]
struct Rendered {
    /// `database-schema.md`: header, link to the diagram, table rules, indexes.
    markdown: String,
    /// `database-schema.mmd`: the ER diagram, pure Mermaid.
    mermaid: String,
}

const REGENERATE: &str = "OH3_UPDATE_DIAGRAMS=1 .claude/scripts/verify.sh oh3-storage -E 'test(schema_diagram)'";
const GENERATED_BY: &str =
    "Generated by the schema_diagram test in crates/oh3-storage/src/schema_diagram.rs. Do not edit.";

fn render(conn: &Connection) -> Rendered {
    let tables: Vec<(String, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT name, sql FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
            )
            .unwrap();
        stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0)).unwrap();

    let mut entities = String::new();
    let mut relations = Vec::new(); // (child, column, parent, optional)
    let mut rules = String::new();
    for (table, sql) in &tables {
        let checks = extract_checks(sql);
        let fks = foreign_keys(conn, table);
        writeln!(entities, "    {table} {{").unwrap();
        for column in columns(conn, table) {
            let is_fk = fks.iter().any(|(from, _)| *from == column.name);
            let keys = match (column.pk, is_fk) {
                (true, true) => " PK, FK",
                (true, false) => " PK",
                (false, true) => " FK",
                (false, false) => "",
            };
            let mut parts = Vec::new();
            if column.not_null {
                parts.push("NOT NULL".to_owned());
            }
            if let Some(default) = &column.default {
                parts.push(format!("DEFAULT {default}"));
            }
            if let Some((_, own)) = checks.columns.iter().find(|(name, _)| *name == column.name) {
                parts.extend(own.iter().map(|c| format!("CHECK ({c})")));
            }
            let comment = if parts.is_empty() {
                String::new()
            } else {
                format!(" \"{}\"", mermaid_safe(&parts.join("; ")))
            };
            writeln!(entities, "        {} {}{keys}{comment}", column.ty, column.name).unwrap();
            if let Some((_, parent)) = fks.iter().find(|(from, _)| *from == column.name) {
                relations.push((table.clone(), column.name.clone(), parent.clone(), !column.not_null));
            }
        }
        entities.push_str("    }\n");
        for rule in &checks.table {
            writeln!(rules, "- `{table}`: `CHECK ({})`", mermaid_safe(rule)).unwrap();
        }
    }
    relations.sort();
    for (child, column, parent, optional) in &relations {
        let left = if *optional { "|o" } else { "||" };
        writeln!(entities, "    {parent} {left}--o{{ {child} : {column}").unwrap();
    }

    let indexes = index_lines(conn, &tables);

    // The diagram type comes first and the `%%` comments after it, so every Mermaid tool detects an `erDiagram`.
    let mermaid = format!(
        "erDiagram\n    %% {GENERATED_BY}\n    %% Regenerate: {REGENERATE}\n    \
         %% Schema version {version}. Table rules and indexes: database-schema.md\n{entities}"
    );
    let none = |text: String| if text.is_empty() { "None.\n".to_owned() } else { text };
    let markdown = format!(
        "# Database schema\n\n\
         <!-- {GENERATED_BY} -->\n\
         <!-- Regenerate: {REGENERATE} -->\n\n\
         The tables a new database gets (schema version {version}). Rules and their reasons: \
         [Data storage](../features/data-storage.md).\n\n\
         The ER diagram is in [database-schema.mmd](database-schema.mmd): every column with its type, PK/FK, NOT NULL, \
         DEFAULT and CHECK, and every reference with its cardinality. Open it in a Mermaid editor such as \
         mermaid.live or in an IDE with a Mermaid plugin.\n\n\
         ## Table rules\n\n{}\n## Indexes\n\n{}",
        none(rules),
        none(indexes)
    );
    Rendered { markdown, mermaid }
}

#[cfg(test)]
mod tests;
