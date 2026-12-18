use crate::desktop::http_codec::escape_json;
use rusqlite::types::{Value, ValueRef};
use rusqlite::{Connection, params_from_iter};
use std::collections::HashMap;
use std::fmt::Write as _;

/// Strongly-typed SQL bind parameter forwarded to `rusqlite`.
#[derive(Debug, Clone, PartialEq)]
pub enum SqlParam {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
}

impl SqlParam {
    fn to_rusqlite_value(&self) -> Value {
        match self {
            Self::Null => Value::Null,
            Self::Integer(v) => Value::Integer(*v),
            Self::Real(v) => Value::Real(*v),
            Self::Text(v) => Value::Text(v.clone()),
        }
    }
}

/// Parses a JSON array of primitive SQL bind values (`null`, `bool`, numbers, strings).
pub fn parse_json_params(raw_array: &str) -> Result<Vec<SqlParam>, String> {
    let trimmed = raw_array.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let Some(mut rest) = trimmed.strip_prefix('[') else {
        return Err(String::from("SQL params must be a JSON array"));
    };
    let mut params = Vec::new();
    let mut expect_value_or_end = true;
    loop {
        rest = rest.trim_start();
        if let Some(after_end) = rest.strip_prefix(']') {
            if !after_end.trim().is_empty() {
                return Err(String::from("Trailing characters after SQL params array"));
            }
            return Ok(params);
        }
        if !expect_value_or_end {
            let Some(after_comma) = rest.strip_prefix(',') else {
                return Err(String::from("Expected ',' or ']' in SQL params array"));
            };
            rest = after_comma.trim_start();
        }
        expect_value_or_end = false;
        if let Some(after) = rest.strip_prefix("null") {
            params.push(SqlParam::Null);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("true") {
            params.push(SqlParam::Integer(1));
            rest = after;
        } else if let Some(after) = rest.strip_prefix("false") {
            params.push(SqlParam::Integer(0));
            rest = after;
        } else if rest.starts_with('"') {
            let (s, used) = parse_json_param_string(rest)?;
            params.push(SqlParam::Text(s));
            rest = &rest[used..];
        } else {
            let token_end = rest
                .find(|c: char| c.is_ascii_whitespace() || matches!(c, ',' | ']'))
                .unwrap_or(rest.len());
            let token = &rest[..token_end];
            if token.is_empty() {
                return Err(String::from("Invalid SQL param token in JSON array"));
            }
            if token.contains('.') || token.contains('e') || token.contains('E') {
                let f = token
                    .parse::<f64>()
                    .map_err(|_| format!("Invalid float SQL param '{token}'"))?;
                params.push(SqlParam::Real(f));
            } else if let Ok(i) = token.parse::<i64>() {
                params.push(SqlParam::Integer(i));
            } else {
                let f = token
                    .parse::<f64>()
                    .map_err(|_| format!("Invalid numeric SQL param '{token}'"))?;
                params.push(SqlParam::Real(f));
            }
            rest = &rest[token_end..];
        }
    }
}

fn parse_json_param_string(input: &str) -> Result<(String, usize), String> {
    crate::desktop::json::parse_json_string_at(input)
}

fn write_json_column_value(value: ValueRef<'_>, out: &mut String) {
    match value {
        ValueRef::Null => out.push_str("null"),
        ValueRef::Integer(val) => {
            let _ = write!(out, "{val}");
        }
        ValueRef::Real(val) => {
            if val.is_finite() {
                let _ = write!(out, "{val}");
            } else {
                out.push_str("null");
            }
        }
        ValueRef::Blob(bytes) => {
            out.push('"');
            if !bytes.is_empty() {
                out.push_str(&encode_base64(bytes));
            }
            out.push('"');
        }
        ValueRef::Text(bytes) => {
            out.push('"');
            if !bytes.is_empty() {
                let text = String::from_utf8_lossy(bytes);
                out.push_str(&escape_json(&text));
            }
            out.push('"');
        }
    }
}

fn value_ref_to_string(value: ValueRef<'_>) -> String {
    match value {
        ValueRef::Null => String::new(),
        ValueRef::Integer(val) => val.to_string(),
        ValueRef::Real(val) => val.to_string(),
        ValueRef::Text(bytes) | ValueRef::Blob(bytes) => {
            String::from_utf8_lossy(bytes).into_owned()
        }
    }
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = usize::from(chunk[0]);
        let b1 = usize::from(*chunk.get(1).unwrap_or(&0));
        let b2 = usize::from(*chunk.get(2).unwrap_or(&0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(char::from(TABLE[(triple >> 18) & 0x3F]));
        out.push(char::from(TABLE[(triple >> 12) & 0x3F]));
        out.push(if chunk.len() > 1 {
            char::from(TABLE[(triple >> 6) & 0x3F])
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            char::from(TABLE[triple & 0x3F])
        } else {
            '='
        });
    }
    out
}

/// Cross-platform OS target metadata for `NativeSqliteDatabase`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsSqliteBackend {
    /// Linux `libsqlite3.so.0`.
    LinuxLibSqlite3,
    /// Windows `winsqlite3.dll` (built into Windows 10/11).
    WindowsWinSqlite3,
    /// macOS `libsqlite3.dylib` (built into macOS SDK).
    MacOsLibSqlite3,
}

impl OsSqliteBackend {
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::WindowsWinSqlite3
        } else if cfg!(target_os = "macos") {
            Self::MacOsLibSqlite3
        } else {
            Self::LinuxLibSqlite3
        }
    }

    pub const fn library_name(self) -> &'static str {
        match self {
            Self::LinuxLibSqlite3 => "libsqlite3.so.0",
            Self::WindowsWinSqlite3 => "winsqlite3.dll",
            Self::MacOsLibSqlite3 => "libsqlite3.dylib",
        }
    }
}

/// Native `SQLite3` database engine backed by bundled `rusqlite` with automatic WAL journaling
/// and JSON serialization for reactive `@ng-desktop/desktop` queries.
pub struct NativeSqliteDatabase {
    backend: OsSqliteBackend,
    conn: Option<Connection>,
    open_error: Option<String>,
}

impl Default for NativeSqliteDatabase {
    fn default() -> Self {
        Self::new_in_memory()
    }
}

impl NativeSqliteDatabase {
    pub fn new_in_memory() -> Self {
        Self::open_path(":memory:")
    }

    pub fn open_path(path: &str) -> Self {
        let open_result = if path.trim() == ":memory:" {
            Connection::open_in_memory()
        } else {
            Connection::open(path)
        };
        match open_result {
            Ok(conn) => {
                let _ = conn.execute_batch("PRAGMA busy_timeout=5000;");
                if path.trim() != ":memory:" {
                    let _ =
                        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;");
                }
                Self {
                    backend: OsSqliteBackend::current(),
                    conn: Some(conn),
                    open_error: None,
                }
            }
            Err(err) => Self {
                backend: OsSqliteBackend::current(),
                conn: None,
                open_error: Some(err.to_string()),
            },
        }
    }

    pub const fn backend(&self) -> OsSqliteBackend {
        self.backend
    }

    pub const fn is_native_loaded(&self) -> bool {
        self.conn.is_some()
    }

    pub fn open_error(&self) -> Option<&str> {
        self.open_error.as_deref()
    }

    fn unavailable_error(&self) -> String {
        self.open_error
            .clone()
            .unwrap_or_else(|| String::from("Native SQLite3 handle is unavailable"))
    }

    pub fn execute(&mut self, sql: &str) -> Result<(), String> {
        self.execute_params(sql, &[])
    }

    /// Executes a SQL statement with bound `SqlParam` values (`?` placeholders).
    pub fn execute_params(&mut self, sql: &str, params: &[SqlParam]) -> Result<(), String> {
        let Some(ref conn) = self.conn else {
            return Err(self.unavailable_error());
        };
        if params.is_empty() {
            conn.execute_batch(sql).map_err(|e| e.to_string())
        } else {
            let values: Vec<Value> = params.iter().map(SqlParam::to_rusqlite_value).collect();
            conn.execute(sql, params_from_iter(values))
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    }

    pub fn query(&self, sql: &str) -> Result<Vec<HashMap<String, String>>, String> {
        let Some(ref conn) = self.conn else {
            return Err(self.unavailable_error());
        };
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let col_names: Vec<String> = stmt.column_names().map(ToOwned::to_owned).collect();
        let mut rows_iter = stmt.query([]).map_err(|e| e.to_string())?;
        let mut rows = Vec::new();
        while let Some(row) = rows_iter.next().map_err(|e| e.to_string())? {
            let mut map = HashMap::with_capacity(col_names.len());
            for (idx, col_name) in col_names.iter().enumerate() {
                let val_ref = row.get_ref(idx).map_err(|e| e.to_string())?;
                map.insert(col_name.clone(), value_ref_to_string(val_ref));
            }
            rows.push(map);
        }
        Ok(rows)
    }

    pub fn query_json(&self, sql: &str) -> Result<String, String> {
        self.query_json_params(sql, &[])
    }

    /// Queries SQL with bound `SqlParam` values and streams natively-typed JSON rows.
    pub fn query_json_params(&self, sql: &str, params: &[SqlParam]) -> Result<String, String> {
        let Some(ref conn) = self.conn else {
            return Err(self.unavailable_error());
        };
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let col_names: Vec<String> = stmt.column_names().map(ToOwned::to_owned).collect();
        let mut sorted_cols: Vec<(usize, &str)> = col_names
            .iter()
            .enumerate()
            .map(|(i, name)| (i, name.as_str()))
            .collect();
        sorted_cols.sort_by(|a, b| a.1.cmp(b.1));

        let values: Vec<Value> = params.iter().map(SqlParam::to_rusqlite_value).collect();
        let mut rows_iter = stmt
            .query(params_from_iter(values))
            .map_err(|e| e.to_string())?;

        let mut out = String::from("[");
        let mut first_row = true;
        while let Some(row) = rows_iter.next().map_err(|e| e.to_string())? {
            if !first_row {
                out.push(',');
            }
            first_row = false;
            out.push('{');
            for (field_idx, &(col, col_name)) in sorted_cols.iter().enumerate() {
                if field_idx > 0 {
                    out.push(',');
                }
                let _ = write!(out, "\"{}\":", escape_json(col_name));
                let val_ref = row.get_ref(col).map_err(|e| e.to_string())?;
                write_json_column_value(val_ref, &mut out);
            }
            out.push('}');
        }
        out.push(']');
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::NativeSqliteDatabase;

    #[test]
    fn executes_crud_and_serializes_rows_with_native_sqlite() {
        let mut db = NativeSqliteDatabase::new_in_memory();
        if !db.is_native_loaded() {
            assert!(db.open_error().is_some());
            return;
        }
        db.execute("CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT NOT NULL, note TEXT);")
            .unwrap();
        db.execute(
            "INSERT INTO items (id, name, note) VALUES (25, 'Widget', 'Active');
             INSERT INTO items (id, name, note) VALUES (1, 'Anchor', 'Pinned');",
        )
        .unwrap();

        let rows = db
            .query("SELECT id, name, note FROM items ORDER BY id ASC;")
            .unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].get("id").map(String::as_str), Some("1"));
        assert_eq!(rows[0].get("name").map(String::as_str), Some("Anchor"));
        assert_eq!(rows[1].get("name").map(String::as_str), Some("Widget"));

        db.execute("UPDATE items SET note = 'Primary' WHERE id = 25;")
            .unwrap();
        db.execute("DELETE FROM items WHERE id = 1;").unwrap();

        let json = db
            .query_json("SELECT id, name, note FROM items ORDER BY id ASC;")
            .unwrap();
        assert_eq!(json, r#"[{"id":25,"name":"Widget","note":"Primary"}]"#);

        let timeout_rows = db.query("PRAGMA busy_timeout;").unwrap();
        assert_eq!(
            timeout_rows[0].get("timeout").map(String::as_str),
            Some("5000")
        );
    }

    #[test]
    fn binds_parameterized_queries_and_emits_typed_json_rows() {
        let mut db = NativeSqliteDatabase::new_in_memory();
        if !db.is_native_loaded() {
            assert!(db.open_error().is_some());
            return;
        }
        db.execute(
            "CREATE TABLE records (id INTEGER PRIMARY KEY, score REAL, label TEXT, extra TEXT);",
        )
        .unwrap();
        let params = vec![
            super::SqlParam::Integer(42),
            super::SqlParam::Real(9.5),
            super::SqlParam::Text(String::from("O'Reilly'; DROP TABLE records; --")),
            super::SqlParam::Null,
        ];
        db.execute_params(
            "INSERT INTO records (id, score, label, extra) VALUES (?, ?, ?, ?);",
            &params,
        )
        .unwrap();

        let lookup = super::parse_json_params("[42]").unwrap();
        let json = db
            .query_json_params(
                "SELECT id, score, label, extra FROM records WHERE id = ?;",
                &lookup,
            )
            .unwrap();
        assert_eq!(
            json,
            r#"[{"extra":null,"id":42,"label":"O'Reilly'; DROP TABLE records; --","score":9.5}]"#
        );
    }

    #[test]
    fn decodes_utf16_surrogates_preserves_blobs_with_nuls_and_fails_loudly_on_open_error() {
        let parsed = super::parse_json_params(r#"["Pokédex \uD83D\uDE80"]"#).unwrap();
        assert_eq!(
            parsed,
            vec![super::SqlParam::Text(String::from("Pokédex 🚀"))]
        );

        let mut bad_db =
            NativeSqliteDatabase::open_path("/nonexistent/ng_native_missing_dir/test.db");
        assert!(!bad_db.is_native_loaded());
        assert!(bad_db.open_error().is_some());
        assert!(bad_db.execute("SELECT 1;").is_err());
        assert!(bad_db.query("SELECT 1;").is_err());
        assert!(bad_db.query_json("SELECT 1;").is_err());

        let mut db = NativeSqliteDatabase::new_in_memory();
        if !db.is_native_loaded() {
            return;
        }
        db.execute("CREATE TABLE blobs (id INTEGER PRIMARY KEY, payload BLOB);")
            .unwrap();
        db.execute("INSERT INTO blobs (id, payload) VALUES (1, X'410042');")
            .unwrap();
        let json = db
            .query_json("SELECT id, payload FROM blobs WHERE id = 1;")
            .unwrap();
        assert_eq!(json, r#"[{"id":1,"payload":"QQBC"}]"#);
    }
}
