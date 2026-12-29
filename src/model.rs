use crate::color::PRESETS;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GridMode {
    Grid2x2,
    Grid3x2,
    Grid2x3,
    Grid3x3,
    List1xN,
}

impl Default for GridMode {
    fn default() -> Self {
        GridMode::Grid2x2
    }
}

impl GridMode {
    pub const ALL: [GridMode; 5] = [
        GridMode::Grid2x2,
        GridMode::Grid3x2,
        GridMode::Grid2x3,
        GridMode::Grid3x3,
        GridMode::List1xN,
    ];

    /// `(columns, target_visible_rows)`
    pub const fn dims(self) -> (usize, usize) {
        match self {
            GridMode::Grid2x2 => (2, 2),
            GridMode::Grid3x2 => (3, 2),
            GridMode::Grid2x3 => (2, 3),
            GridMode::Grid3x3 => (3, 3),
            GridMode::List1xN => (1, 3),
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            GridMode::Grid2x2 => "2x2",
            GridMode::Grid3x2 => "3x2",
            GridMode::Grid2x3 => "2x3",
            GridMode::Grid3x3 => "3x3",
            GridMode::List1xN => "1xN",
        }
    }

    pub const fn menu_label(self) -> &'static str {
        match self {
            GridMode::Grid2x2 => "2x2 (2 cột × 2 hàng)",
            GridMode::Grid3x2 => "3x2 (3 cột × 2 hàng — Màn ngang)",
            GridMode::Grid2x3 => "2x3 (2 cột × 3 hàng — Màn dọc)",
            GridMode::Grid3x3 => "3x3 (3 cột × 3 hàng)",
            GridMode::List1xN => "1xN (Danh sách dọc)",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PopoutBounds {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Default for PopoutBounds {
    fn default() -> Self {
        Self { x: 160, y: 120, w: 320, h: 280 }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    /// Globally unique ID across PC, Laptop, and Android (`<device>-<ms>-<seq>`).
    pub id: String,
    pub title: String,
    pub body: String,
    pub color_rgb: u32,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub popped_out: bool,
    #[serde(default)]
    pub popout: PopoutBounds,
    /// Milliseconds since Unix epoch for accurate cross-device Last-Write-Wins merge.
    #[serde(default)]
    pub updated_at_ms: u64,
    /// Soft-delete tombstone so deletions sync reliably across offline devices.
    #[serde(default)]
    pub deleted: bool,
    /// If `true`, this note participates in LAN/Tailscale multi-device sync.
    /// If `false`, this note stays strictly private to the current device.
    #[serde(default = "default_true")]
    pub sync_enabled: bool,
}

const fn default_true() -> bool {
    true
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NoteFilterScope {
    All,
    SyncedOnly,
    LocalOnly,
}

impl NoteFilterScope {
    pub const fn next(self) -> Self {
        match self {
            NoteFilterScope::All => NoteFilterScope::SyncedOnly,
            NoteFilterScope::SyncedOnly => NoteFilterScope::LocalOnly,
            NoteFilterScope::LocalOnly => NoteFilterScope::All,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            NoteFilterScope::All => "Tất cả",
            NoteFilterScope::SyncedOnly => "⇄ Sync",
            NoteFilterScope::LocalOnly => "Riêng",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardWindowBounds {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Default for BoardWindowBounds {
    fn default() -> Self {
        Self { x: 120, y: 80, w: 980, h: 680 }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyncRole {
    Off,
    Server,
    Client,
}

impl Default for SyncRole {
    fn default() -> Self {
        SyncRole::Off
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncConfig {
    #[serde(default)]
    pub role: SyncRole,
    #[serde(default = "default_device_id")]
    pub device_id: String,
    #[serde(default = "default_listen_port")]
    pub listen_port: u16,
    /// Ordered endpoints to try (e.g. LAN first, then Tailscale fallback).
    #[serde(default)]
    pub server_urls: Vec<String>,
    #[serde(default)]
    pub token: String,
    #[serde(default = "default_poll_secs")]
    pub poll_interval_secs: u64,
}

fn default_device_id() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "win-pc".to_string())
        .to_lowercase()
}

const fn default_listen_port() -> u16 {
    18420
}

const fn default_poll_secs() -> u64 {
    10
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            role: SyncRole::Off,
            device_id: default_device_id(),
            listen_port: default_listen_port(),
            server_urls: Vec::new(),
            token: String::new(),
            poll_interval_secs: default_poll_secs(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoardData {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub grid_mode: GridMode,
    #[serde(default)]
    pub board_pinned: bool,
    #[serde(default)]
    pub board_bounds: BoardWindowBounds,
    #[serde(default = "default_seq")]
    pub next_seq: u64,
    #[serde(default)]
    pub sync: SyncConfig,
    #[serde(default)]
    pub notes: Vec<Note>,
}

const fn default_version() -> u32 {
    2
}
const fn default_seq() -> u64 {
    1
}

pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl BoardData {
    pub fn default_with_samples() -> Self {
        let now = now_unix_ms();
        let dev = default_device_id();
        Self {
            version: 2,
            grid_mode: GridMode::Grid2x2,
            board_pinned: false,
            board_bounds: BoardWindowBounds::default(),
            next_seq: 5,
            sync: SyncConfig::default(),
            notes: vec![
                Note {
                    id: format!("{}-seed-1", dev),
                    title: "Hướng dẫn nhanh StickyBoard-Lite".to_string(),
                    body: "• Đổi lưới 2x2 / 3x2 / 2x3 / 3x3 / 1xN trên thanh công cụ\r\n• [P]: Ghim note lên đầu & nổi trên cùng (Always on Top)\r\n• [-]/[+]: Thu gọn chỉ còn tiêu đề (hoặc click đúp tiêu đề)\r\n• [C]: Đổi 10 màu hoặc chọn màu RGB tự do\r\n• [^]: Tách nổi thành cửa sổ dính riêng trên Desktop\r\n• Phím tắt: Win + Alt + N (ẩn/hiện bảng), Ctrl+N (note mới)".to_string(),
                    color_rgb: PRESETS[0].rgb,
                    pinned: true,
                    collapsed: false,
                    popped_out: false,
                    popout: PopoutBounds { x: 140, y: 120, w: 340, h: 280 },
                    updated_at_ms: now,
                    deleted: false,
                    sync_enabled: true,
                },
                Note {
                    id: format!("{}-seed-2", dev),
                    title: "Việc cần làm hôm nay".to_string(),
                    body: "[ ] Kiểm tra tiến độ bản vẽ / công việc\r\n[ ] Ghi chú đầu việc quan trọng\r\n[ ] Đồng bộ tự động PC-350DN ↔ LAPTOP-MSI ↔ OnePlus 13R".to_string(),
                    color_rgb: PRESETS[1].rgb,
                    pinned: false,
                    collapsed: false,
                    popped_out: false,
                    popout: PopoutBounds { x: 500, y: 120, w: 320, h: 260 },
                    updated_at_ms: now.saturating_sub(100),
                    deleted: false,
                    sync_enabled: true,
                },
                Note {
                    id: format!("{}-seed-3", dev),
                    title: "Ghi chú nhanh (Màu xanh trời)".to_string(),
                    body: "Bấm [C] để chọn màu Pastel, nền tối hoặc màu RGB bất kỳ.\r\nMàu chữ tự động chuyển Đen/Trắng để luôn rõ nét.".to_string(),
                    color_rgb: PRESETS[2].rgb,
                    pinned: false,
                    collapsed: false,
                    popped_out: false,
                    popout: PopoutBounds { x: 180, y: 420, w: 320, h: 240 },
                    updated_at_ms: now.saturating_sub(200),
                    deleted: false,
                    sync_enabled: true,
                },
                Note {
                    id: format!("{}-seed-4", dev),
                    title: "Dark Note — Thông số & Mạng".to_string(),
                    body: "PC-350DN: LAN 10.20.30.6 | Tailscale 100.72.95.4\r\nSync Port: 18420 (LAN ưu tiên -> Tailscale tự động)".to_string(),
                    color_rgb: PRESETS[8].rgb,
                    pinned: false,
                    collapsed: false,
                    popped_out: false,
                    popout: PopoutBounds { x: 540, y: 420, w: 320, h: 240 },
                    updated_at_ms: now.saturating_sub(300),
                    deleted: false,
                    sync_enabled: true,
                },
            ],
        }
    }

    pub fn add_note(&mut self, color_idx: usize, sync_enabled: bool) -> String {
        let seq = self.next_seq;
        self.next_seq += 1;
        let now = now_unix_ms();
        let dev = if self.sync.device_id.is_empty() {
            default_device_id()
        } else {
            self.sync.device_id.clone()
        };
        let id = format!("{}-{}-{}", dev, now, seq);
        let color_rgb = PRESETS[color_idx % PRESETS.len()].rgb;
        let offset = ((seq % 8) as i32) * 28;
        self.notes.insert(
            0,
            Note {
                id: id.clone(),
                title: if sync_enabled {
                    format!("Ghi chú #{}", seq)
                } else {
                    format!("Note riêng #{}", seq)
                },
                body: String::new(),
                color_rgb,
                pinned: false,
                collapsed: false,
                popped_out: false,
                popout: PopoutBounds {
                    x: 140 + offset,
                    y: 100 + offset,
                    w: 320,
                    h: 260,
                },
                updated_at_ms: now,
                deleted: false,
                sync_enabled,
            },
        );
        self.sort_notes();
        id
    }

    pub fn find_note(&self, id: &str) -> Option<&Note> {
        self.notes.iter().find(|n| n.id == id && !n.deleted)
    }

    pub fn find_note_mut(&mut self, id: &str) -> Option<&mut Note> {
        self.notes.iter_mut().find(|n| n.id == id)
    }

    /// Soft-delete with tombstone so the deletion propagates cleanly across PC/Laptop/13R.
    pub fn soft_delete_note(&mut self, id: &str) -> bool {
        if let Some(n) = self.notes.iter_mut().find(|n| n.id == id && !n.deleted) {
            n.deleted = true;
            n.popped_out = false;
            n.updated_at_ms = now_unix_ms().max(n.updated_at_ms + 1);
            true
        } else {
            false
        }
    }

    pub fn active_notes(&self) -> Vec<&Note> {
        self.notes.iter().filter(|n| !n.deleted).collect()
    }

    /// Keep pinned notes at top, then newest updated first (stable deterministic ordering).
    pub fn sort_notes(&mut self) {
        self.notes.sort_by(|a, b| {
            a.deleted
                .cmp(&b.deleted)
                .then_with(|| b.pinned.cmp(&a.pinned))
                .then_with(|| b.updated_at_ms.cmp(&a.updated_at_ms))
                .then_with(|| b.id.cmp(&a.id))
        });
    }

    /// Return ONLY notes marked `sync_enabled == true` (including tombstones of synced notes)
    /// so private local-only notes NEVER leave this device!
    pub fn syncable_notes(&self) -> Vec<Note> {
        self.notes.iter().filter(|n| n.sync_enabled).cloned().collect()
    }

    /// Filter active (non-deleted) notes for display on the Board by search query & scope.
    pub fn filtered_note_ids_with_scope(&self, query: &str, scope: NoteFilterScope) -> Vec<String> {
        let q = query.trim().to_lowercase();
        self.notes
            .iter()
            .filter(|n| !n.deleted)
            .filter(|n| match scope {
                NoteFilterScope::All => true,
                NoteFilterScope::SyncedOnly => n.sync_enabled,
                NoteFilterScope::LocalOnly => !n.sync_enabled,
            })
            .filter(|n| {
                q.is_empty()
                    || n.title.to_lowercase().contains(&q)
                    || n.body.to_lowercase().contains(&q)
            })
            .map(|n| n.id.clone())
            .collect()
    }

    pub fn filtered_note_ids(&self, query: &str) -> Vec<String> {
        self.filtered_note_ids_with_scope(query, NoteFilterScope::All)
    }

    pub fn set_all_collapsed(&mut self, collapsed: bool) {
        let now = now_unix_ms();
        for n in &mut self.notes {
            if !n.deleted && n.collapsed != collapsed {
                n.collapsed = collapsed;
                n.updated_at_ms = now.max(n.updated_at_ms + 1);
            }
        }
    }

    pub fn all_collapsed(&self) -> bool {
        let mut any = false;
        for n in &self.notes {
            if !n.deleted {
                any = true;
                if !n.collapsed {
                    return false;
                }
            }
        }
        any
    }

    /// Per-note Last-Write-Wins (LWW) merge with tombstone support.
    /// Preserves local-only `popped_out` & `popout` window geometry on the current device
    /// while syncing note content, color, pin, collapse, and deletion across devices!
    /// Returns `true` if local note state changed.
    pub fn merge_remote_notes(&mut self, remote: &[Note]) -> bool {
        let mut map: HashMap<String, Note> = HashMap::with_capacity(self.notes.len() + remote.len());
        for n in &self.notes {
            map.insert(n.id.clone(), n.clone());
        }

        let mut changed = false;
        for r in remote {
            if !r.sync_enabled {
                continue;
            }
            match map.get_mut(&r.id) {
                None => {
                    let mut incoming = r.clone();
                    // Never force-popout windows on another device just because it was popped out remotely
                    incoming.popped_out = false;
                    incoming.sync_enabled = true;
                    map.insert(r.id.clone(), incoming);
                    changed = true;
                }
                Some(local) => {
                    // If the user explicitly switched this note to Local-only on this machine,
                    // do not overwrite it from remote sync!
                    if !local.sync_enabled {
                        continue;
                    }
                    let remote_wins = r.updated_at_ms > local.updated_at_ms
                        || (r.updated_at_ms == local.updated_at_ms && r.deleted && !local.deleted);
                    if remote_wins {
                        let keep_popped = if r.deleted { false } else { local.popped_out };
                        let keep_bounds = local.popout.clone();
                        let updated = Note {
                            id: r.id.clone(),
                            title: r.title.clone(),
                            body: r.body.clone(),
                            color_rgb: r.color_rgb,
                            pinned: r.pinned,
                            collapsed: r.collapsed,
                            popped_out: keep_popped,
                            popout: keep_bounds,
                            updated_at_ms: r.updated_at_ms,
                            deleted: r.deleted,
                            sync_enabled: true,
                        };
                        if *local != updated {
                            *local = updated;
                            changed = true;
                        }
                    }
                }
            }
        }

        if changed {
            self.notes = map.into_values().collect();
            self.sort_notes();
        }
        changed
    }

    pub fn load_or_default(path: &Path) -> Self {
        if let Ok(text) = fs::read_to_string(path) {
            if let Ok(mut data) = serde_json::from_str::<BoardData>(&text) {
                if data.sync.device_id.is_empty() {
                    data.sync.device_id = default_device_id();
                }
                data.sort_notes();
                return data;
            }
        }
        Self::default_with_samples()
    }

    /// Atomic save: write temp file -> backup existing `.bak` -> rename into place.
    pub fn save_atomic(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let tmp = path.with_extension("json.tmp");
        let bak = path.with_extension("json.bak");
        fs::write(&tmp, json.as_bytes())?;
        if path.exists() {
            let _ = fs::copy(path, &bak);
        }
        if fs::rename(&tmp, path).is_err() {
            fs::copy(&tmp, path)?;
            let _ = fs::remove_file(&tmp);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardLayout {
    pub note_id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub collapsed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridLayoutResult {
    pub cards: Vec<CardLayout>,
    pub content_height: i32,
}

/// Compute flexible card positions for `2x2`, `3x2`, `2x3`, `3x3`, `1xN`.
/// - Collapsed cards shrink strictly to `header_h` (title-bar only).
/// - If every card in a row is collapsed, the entire row packs tightly to `header_h`!
pub fn compute_grid_layout(
    notes: &[(&Note, bool)],
    mode: GridMode,
    viewport_w: i32,
    viewport_h: i32,
    pad: i32,
    gap: i32,
    header_h: i32,
) -> GridLayoutResult {
    let (cols, target_rows) = mode.dims();
    let cols = cols.max(1);
    let target_rows = target_rows.max(1);

    let usable_w = (viewport_w - pad * 2 - gap * (cols as i32 - 1)).max(160);
    let col_w = (usable_w / cols as i32).max(140);

    let usable_h = (viewport_h - pad * 2 - gap * (target_rows as i32 - 1)).max(140);
    let min_expanded_h = (header_h + 110).max(140);
    let expanded_row_h = (usable_h / target_rows as i32).max(min_expanded_h);

    let mut cards = Vec::with_capacity(notes.len());
    let mut y = pad;

    let mut row_start = 0usize;
    while row_start < notes.len() {
        let row_end = (row_start + cols).min(notes.len());
        let row_slice = &notes[row_start..row_end];
        let all_row_collapsed = row_slice.iter().all(|(n, col_ov)| *col_ov || n.collapsed);
        let row_h = if all_row_collapsed { header_h } else { expanded_row_h };

        for (c_idx, (note, col_ov)) in row_slice.iter().enumerate() {
            let is_collapsed = *col_ov || note.collapsed;
            let x = pad + (c_idx as i32) * (col_w + gap);
            let w = if c_idx + 1 == cols {
                (viewport_w - pad - x).max(col_w)
            } else {
                col_w
            };
            let h = if is_collapsed { header_h } else { row_h };
            cards.push(CardLayout {
                note_id: note.id.clone(),
                x,
                y,
                w,
                h,
                collapsed: is_collapsed,
            });
        }

        y += row_h + gap;
        row_start = row_end;
    }

    let content_height = if notes.is_empty() {
        pad * 2
    } else {
        (y - gap + pad).max(pad * 2)
    };

    GridLayoutResult { cards, content_height }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_2x2_3x2_and_2x3_layouts() {
        let data = BoardData::default_with_samples();
        let pairs: Vec<(&Note, bool)> = data.active_notes().into_iter().map(|n| (n, false)).collect();

        let g22 = compute_grid_layout(&pairs, GridMode::Grid2x2, 920, 620, 12, 10, 34);
        assert_eq!(g22.cards.len(), 4);
        assert_eq!(g22.cards[0].y, g22.cards[1].y);
        assert!(g22.cards[2].y > g22.cards[0].y);

        let g32 = compute_grid_layout(&pairs, GridMode::Grid3x2, 960, 620, 12, 10, 34);
        assert_eq!(g32.cards[0].y, g32.cards[1].y);
        assert_eq!(g32.cards[1].y, g32.cards[2].y);
        assert!(g32.cards[3].y > g32.cards[0].y);

        let g23 = compute_grid_layout(&pairs, GridMode::Grid2x3, 600, 900, 12, 10, 34);
        assert_eq!(g23.cards[0].y, g23.cards[1].y);
        assert!(g23.cards[0].h < 300);
    }

    #[test]
    fn collapsed_row_packs_to_title_height() {
        let mut data = BoardData::default_with_samples();
        data.notes[0].collapsed = true;
        data.notes[1].collapsed = true;
        let pairs: Vec<(&Note, bool)> = data.active_notes().into_iter().map(|n| (n, false)).collect();
        let g = compute_grid_layout(&pairs, GridMode::Grid2x2, 920, 620, 12, 10, 34);
        assert_eq!(g.cards[0].h, 34);
        assert_eq!(g.cards[1].h, 34);
        assert_eq!(g.cards[2].y, 12 + 34 + 10);
    }

    #[test]
    fn per_note_lww_merge_offline_edits_and_deletes() {
        let mut pc = BoardData::default_with_samples();
        pc.notes.clear();
        pc.notes.push(Note {
            id: "n-1".into(), title: "Old PC".into(), body: "v1".into(),
            color_rgb: 0xFFF4B8, pinned: false, collapsed: false, popped_out: true,
            popout: PopoutBounds { x: 50, y: 60, w: 300, h: 200 },
            updated_at_ms: 1000, deleted: false, sync_enabled: true,
        });
        pc.notes.push(Note {
            id: "n-pc-only".into(), title: "PC Note".into(), body: "hello".into(),
            color_rgb: 0xD2F5D8, pinned: true, collapsed: false, popped_out: false,
            popout: PopoutBounds::default(),
            updated_at_ms: 1500, deleted: false, sync_enabled: true,
        });
        pc.notes.push(Note {
            id: "n-pc-private".into(), title: "Private PC Note".into(), body: "stay local".into(),
            color_rgb: 0xFFE2C6, pinned: false, collapsed: false, popped_out: false,
            popout: PopoutBounds::default(),
            updated_at_ms: 1600, deleted: false, sync_enabled: false,
        });

        let remote_13r = vec![
            Note {
                id: "n-1".into(), title: "New from 13R".into(), body: "v2".into(),
                color_rgb: 0xCDE8FF, pinned: true, collapsed: true, popped_out: false,
                popout: PopoutBounds::default(),
                updated_at_ms: 2000, deleted: false, sync_enabled: true,
            },
            Note {
                id: "n-13r-only".into(), title: "Phone Note".into(), body: "mobile".into(),
                color_rgb: 0xFFD6E5, pinned: false, collapsed: false, popped_out: true,
                popout: PopoutBounds::default(),
                updated_at_ms: 2100, deleted: false, sync_enabled: true,
            },
        ];

        assert!(pc.merge_remote_notes(&remote_13r));
        assert_eq!(pc.active_notes().len(), 4);
        // Private PC note must NEVER appear in syncable_notes()!
        assert_eq!(pc.syncable_notes().iter().filter(|n| n.id == "n-pc-private").count(), 0);
        assert_eq!(pc.filtered_note_ids_with_scope("", NoteFilterScope::LocalOnly), vec!["n-pc-private"]);
        assert_eq!(pc.filtered_note_ids_with_scope("", NoteFilterScope::SyncedOnly).len(), 3);
        let n1 = pc.find_note("n-1").unwrap();
        assert_eq!(n1.title, "New from 13R");
        assert!(n1.collapsed);
        // Preserves local popout geometry & state on PC!
        assert!(n1.popped_out);
        assert_eq!(n1.popout.x, 50);
        // Remote popout does not force-popout locally
        assert!(!pc.find_note("n-13r-only").unwrap().popped_out);

        // Tombstone delete propagation
        let remote_del = vec![Note {
            id: "n-pc-only".into(), title: String::new(), body: String::new(),
            color_rgb: 0, pinned: false, collapsed: false, popped_out: false,
            popout: PopoutBounds::default(),
            updated_at_ms: 3000, deleted: true, sync_enabled: true,
        }];
        assert!(pc.merge_remote_notes(&remote_del));
        assert!(pc.find_note("n-pc-only").is_none());
        assert_eq!(pc.active_notes().len(), 3);
    }

    #[test]
    fn atomic_save_and_reload_roundtrip() {
        let dir = std::env::temp_dir().join("stickyboard_lite_v2_test");
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("notes.json");
        let mut data = BoardData::default_with_samples();
        data.grid_mode = GridMode::Grid2x3;
        data.board_pinned = true;
        data.notes[1].collapsed = true;
        data.save_atomic(&file).unwrap();
        let loaded = BoardData::load_or_default(&file);
        assert_eq!(loaded.grid_mode, GridMode::Grid2x3);
        assert!(loaded.board_pinned);
        assert_eq!(loaded.notes.len(), 4);
        let _ = fs::remove_dir_all(&dir);
    }
}
