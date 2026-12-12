//! SQLite-backed clipboard history. The data directory is injected so tests use a temp dir.
//! Never log item content.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Text,
    Link,
    Image,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Link => "link",
            Kind::Image => "image",
        }
    }
    fn parse(s: &str) -> Kind {
        match s {
            "link" => Kind::Link,
            "image" => Kind::Image,
            _ => Kind::Text,
        }
    }
}

#[derive(Clone, Debug)]
pub struct NewItem {
    pub kind: Kind,
    pub text: Option<String>,
    /// PNG bytes for images.
    pub image: Option<Vec<u8>>,
    pub thumb: Option<Vec<u8>>,
    pub source_app: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Item {
    pub id: i64,
    pub kind: Kind,
    pub text: Option<String>,
    pub image_path: Option<String>,
    pub thumb_path: Option<String>,
    pub source_app: Option<String>,
    pub pinned: bool,
    pub created_at: i64,
}

pub struct Store {
    conn: Mutex<Connection>,
    dir: PathBuf,
}

pub fn hash_bytes(b: &[u8]) -> String {
    let d = Sha256::digest(b);
    d.iter().map(|x| format!("{x:02x}")).collect()
}

fn restrict(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
}

const COLS: &str = "id, kind, text, image_path, thumb_path, source_app, pinned, created_at";

fn row_to_item(r: &rusqlite::Row) -> rusqlite::Result<Item> {
    Ok(Item {
        id: r.get(0)?,
        kind: Kind::parse(&r.get::<_, String>(1)?),
        text: r.get(2)?,
        image_path: r.get(3)?,
        thumb_path: r.get(4)?,
        source_app: r.get(5)?,
        pinned: r.get::<_, i64>(6)? != 0,
        created_at: r.get(7)?,
    })
}

impl Store {
    /// Open (or create) the store under `dir` (`dir/clipboard.db`, `dir/images/`).
    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir.join("images"))?;
        restrict(dir, 0o700);
        restrict(&dir.join("images"), 0o700);
        let db = dir.join("clipboard.db");
        let conn = Connection::open(&db)?;
        restrict(&db, 0o600);
        // Deleted rows must not linger in free pages of the db file: zero them on delete.
        conn.execute_batch("PRAGMA secure_delete = ON;")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                kind TEXT NOT NULL,
                text TEXT,
                image_path TEXT,
                thumb_path TEXT,
                source_app TEXT,
                pinned INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                hash TEXT NOT NULL UNIQUE
            );
            CREATE INDEX IF NOT EXISTS idx_items_created ON items(created_at DESC);",
        )?;
        Ok(Self { conn: Mutex::new(conn), dir: dir.to_path_buf() })
    }

    fn now() -> i64 {
        chrono::Utc::now().timestamp_millis()
    }

    /// Insert, or bump the existing identical item to the top. Prunes to `limit` (pinned kept).
    pub fn insert(&self, item: NewItem, limit: usize) -> Result<i64> {
        let hash = match (&item.image, &item.text) {
            (Some(img), _) => hash_bytes(img),
            (None, Some(t)) => hash_bytes(t.as_bytes()),
            _ => anyhow::bail!("empty item"),
        };
        let now = Self::now();
        let id = {
            let conn = self.conn.lock().unwrap();
            if let Some(id) = conn
                .query_row("SELECT id FROM items WHERE hash = ?1", [&hash], |r| r.get::<_, i64>(0))
                .optional()?
            {
                // Strictly increasing so ordering stays stable within one millisecond.
                conn.execute(
                    "UPDATE items SET created_at = MAX(?1, (SELECT MAX(created_at) FROM items) + 1) WHERE id = ?2",
                    params![now, id],
                )?;
                id
            } else {
                let (mut image_path, mut thumb_path) = (None, None);
                if let Some(img) = &item.image {
                    let p = self.dir.join("images").join(format!("{hash}.png"));
                    fs::write(&p, img)?;
                    restrict(&p, 0o600);
                    image_path = Some(p.to_string_lossy().into_owned());
                    if let Some(t) = &item.thumb {
                        let tp = self.dir.join("images").join(format!("{hash}_t.png"));
                        fs::write(&tp, t)?;
                        restrict(&tp, 0o600);
                        thumb_path = Some(tp.to_string_lossy().into_owned());
                    }
                }
                conn.execute(
                    "INSERT INTO items (kind, text, image_path, thumb_path, source_app, pinned, created_at, hash)
                     VALUES (?1, ?2, ?3, ?4, ?5, 0, MAX(?6, COALESCE((SELECT MAX(created_at) FROM items), 0) + 1), ?7)",
                    params![item.kind.as_str(), item.text, image_path, thumb_path, item.source_app, now, hash],
                )?;
                conn.last_insert_rowid()
            }
        };
        self.prune(limit)?;
        Ok(id)
    }

    /// Keep at most `limit` unpinned items (newest win). Pinned items never count nor get removed.
    pub fn prune(&self, limit: usize) -> Result<()> {
        let victims: Vec<i64> = {
            let conn = self.conn.lock().unwrap();
            let mut st = conn.prepare("SELECT id FROM items WHERE pinned = 0 ORDER BY created_at DESC LIMIT -1 OFFSET ?1")?;
            st.query_map([limit as i64], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
        };
        for id in victims {
            self.delete(id)?;
        }
        Ok(())
    }

    /// Pinned first, then newest. `query` is a case-insensitive substring match; `kind` filters by type.
    pub fn list(&self, query: Option<&str>, kind: Option<Kind>, limit: usize) -> Result<Vec<Item>> {
        let conn = self.conn.lock().unwrap();
        let mut sql = format!("SELECT {COLS} FROM items WHERE 1=1");
        let mut args: Vec<String> = vec![];
        if let Some(q) = query.map(str::trim).filter(|q| !q.is_empty()) {
            let esc = q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
            args.push(format!("%{esc}%"));
            sql.push_str(&format!(" AND text LIKE ?{} ESCAPE '\\'", args.len()));
        }
        if let Some(k) = kind {
            args.push(k.as_str().to_string());
            sql.push_str(&format!(" AND kind = ?{}", args.len()));
        }
        sql.push_str(&format!(" ORDER BY pinned DESC, created_at DESC LIMIT {limit}"));
        let mut st = conn.prepare(&sql)?;
        let rows = st.query_map(rusqlite::params_from_iter(args.iter()), row_to_item)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn get(&self, id: i64) -> Result<Option<Item>> {
        let conn = self.conn.lock().unwrap();
        Ok(conn.query_row(&format!("SELECT {COLS} FROM items WHERE id = ?1"), [id], row_to_item).optional()?)
    }

    pub fn set_pinned(&self, id: i64, pinned: bool) -> Result<()> {
        self.conn.lock().unwrap().execute("UPDATE items SET pinned = ?1 WHERE id = ?2", params![pinned as i64, id])?;
        Ok(())
    }

    /// Move an item to the top (after re-copying it).
    pub fn touch(&self, id: i64) -> Result<()> {
        self.conn.lock().unwrap().execute(
            "UPDATE items SET created_at = MAX(?1, (SELECT MAX(created_at) FROM items) + 1) WHERE id = ?2",
            params![Self::now(), id],
        )?;
        Ok(())
    }

    fn remove_files(item: &Item) {
        for p in [&item.image_path, &item.thumb_path].into_iter().flatten() {
            let _ = fs::remove_file(p);
        }
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        if let Some(it) = self.get(id)? {
            Self::remove_files(&it);
        }
        self.conn.lock().unwrap().execute("DELETE FROM items WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Delete everything except pinned items. Returns the number removed.
    pub fn clear_unpinned(&self) -> Result<usize> {
        let victims = self.list_unpinned()?;
        for it in &victims {
            Self::remove_files(it);
        }
        let n = self.conn.lock().unwrap().execute("DELETE FROM items WHERE pinned = 0", [])?;
        self.compact();
        Ok(n)
    }

    /// Delete everything including pinned (used when the user opts to wipe history).
    pub fn clear_all(&self) -> Result<()> {
        let all = self.list(None, None, i64::MAX as usize)?;
        for it in &all {
            Self::remove_files(it);
        }
        self.conn.lock().unwrap().execute("DELETE FROM items", [])?;
        self.compact();
        Ok(())
    }

    /// Rebuild the db file so cleared history is gone from disk, not just from the table.
    fn compact(&self) {
        let _ = self.conn.lock().unwrap().execute_batch("VACUUM;");
    }

    fn list_unpinned(&self) -> Result<Vec<Item>> {
        let conn = self.conn.lock().unwrap();
        let mut st = conn.prepare(&format!("SELECT {COLS} FROM items WHERE pinned = 0"))?;
        Ok(st.query_map([], row_to_item)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn count(&self) -> Result<i64> {
        Ok(self.conn.lock().unwrap().query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> NewItem {
        NewItem { kind: Kind::Text, text: Some(s.into()), image: None, thumb: None, source_app: None }
    }

    fn store() -> (tempfile::TempDir, Store) {
        let d = tempfile::tempdir().unwrap();
        let s = Store::open(d.path()).unwrap();
        (d, s)
    }

    #[test]
    fn dedupe_by_hash_bumps_to_top() {
        let (_d, s) = store();
        let a = s.insert(text("a"), 50).unwrap();
        let _b = s.insert(text("b"), 50).unwrap();
        let a2 = s.insert(text("a"), 50).unwrap();
        assert_eq!(a, a2);
        assert_eq!(s.count().unwrap(), 2);
        assert_eq!(s.list(None, None, 10).unwrap()[0].id, a);
    }

    #[test]
    fn pin_sorts_first_and_survives_eviction() {
        let (_d, s) = store();
        let p = s.insert(text("keep"), 2).unwrap();
        s.set_pinned(p, true).unwrap();
        for i in 0..5 {
            s.insert(text(&format!("x{i}")), 2).unwrap();
        }
        let l = s.list(None, None, 10).unwrap();
        assert_eq!(l.len(), 3); // 1 pinned + 2 newest
        assert_eq!(l[0].id, p);
        assert!(l.iter().any(|i| i.text.as_deref() == Some("x4")));
        assert!(!l.iter().any(|i| i.text.as_deref() == Some("x0")));
    }

    #[test]
    fn search_and_kind_filter() {
        let (_d, s) = store();
        s.insert(text("Hello World"), 50).unwrap();
        s.insert(NewItem { kind: Kind::Link, text: Some("https://a.com/100%_x".into()), image: None, thumb: None, source_app: None }, 50).unwrap();
        assert_eq!(s.list(Some("hello"), None, 10).unwrap().len(), 1);
        assert_eq!(s.list(Some("100%_"), None, 10).unwrap().len(), 1);
        assert_eq!(s.list(Some("%"), None, 10).unwrap().len(), 1); // wildcard is escaped
        assert_eq!(s.list(None, Some(Kind::Link), 10).unwrap().len(), 1);
        assert_eq!(s.list(Some("zzz"), None, 10).unwrap().len(), 0);
    }

    #[test]
    fn clear_keeps_pinned_and_removes_image_files() {
        let (d, s) = store();
        let a = s.insert(text("a"), 50).unwrap();
        s.set_pinned(a, true).unwrap();
        s.insert(text("b"), 50).unwrap();
        let img = s
            .insert(NewItem { kind: Kind::Image, text: None, image: Some(vec![1, 2, 3]), thumb: Some(vec![4]), source_app: None }, 50)
            .unwrap();
        let path = s.get(img).unwrap().unwrap().image_path.unwrap();
        assert!(Path::new(&path).exists());
        assert_eq!(s.clear_unpinned().unwrap(), 2);
        assert!(!Path::new(&path).exists());
        let l = s.list(None, None, 10).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].id, a);
        s.delete(a).unwrap();
        assert_eq!(s.count().unwrap(), 0);
        drop(d);
    }
}
