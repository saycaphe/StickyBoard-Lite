# StickyBoard-Lite

Ultra-lightweight native **Windows (Rust Win32)** + **Android (APK)** sticky notes board with **flexible grids (`2x2`, `3x2`, `2x3`, `3x3`, `1xN`)**, **Always-on-Top Pinning**, **Title + 1–2 line Roll-up Collapse**, **10 Curated Colors + Custom RGB Picker**, **Floating Desktop Pop-out Notes**, and **Automatic LAN + Tailscale Bidirectional Sync**.

Bộ Sticky Notes đa nền tảng siêu nhẹ (**Windows `~344 KiB` / `~2.3 MB` RAM** + **Android APK `~29 KiB`**), chia lưới linh hoạt `2x2 / 3x2 / 2x3 / 3x3 / 1xN`, ghim nổi **Always on Top**, **thu gọn giữ lại tiêu đề + 1–2 dòng xem trước**, chọn màu tự do RGB và **đồng bộ 2 chiều LAN + Tailscale** giữa `PC-350DN ↔ LAPTOP-MSI ↔ OnePlus 13R`.

> 📖 **Hướng dẫn sử dụng Tiếng Việt:** [HUONG-DAN-SU-DUNG.md](HUONG-DAN-SU-DUNG.md)

---

## Features / Tính năng nổi bật

| Feature | Windows (`StickyBoard-Lite.exe`) | Android (`StickyBoard-Lite.apk`) |
|---|---|---|
| Binary size / RAM | **~344 KiB** / **~2.3 MB Private RAM** | **~29 KiB APK** (Zero third-party bloat) |
| Flexible Grid View | `2x2`, `3x2` (Landscape), `2x3` (Portrait), `3x3`, `1xN` | `1xN`, `2x2`, `2x3` |
| Pin Note (`★` / `P`) | Pins to top of grid + **Always on Top** (`HWND_TOPMOST`) | Pins to top of grid |
| Collapse / Roll-up (`–` / `+`) | Shrinks card & floating Pop-out to **Title + 1–2 preview lines** (also double-click header); **Thu gọn / Mở hết** button | Shrinks card to **Title + 2 preview lines (`...`)**; **Thu gọn / Mở hết** button |
| Flexible Colors (`C`) | 10 curated Light & Dark presets + native Windows **Custom RGB Picker** (auto Black/White text contrast) | 10 curated presets + **Custom RGB Sliders** with live contrast preview |
| Desktop Pop-out (`↗`) | Independent floating sticky window per note (Always-on-Top + Roll-up + persists position) | Full-screen editor dialog |
| System Tray & Hotkey | Close `X` hides to tray; **`Win + Alt + N`** toggles board anytime | Instant launch & pull-to-sync on resume |
| Sync Architecture | Built-in HTTP/1.1 **Sync Server** (`--init-server`) & **Client** (`--init-client`) + **Per-Note Sync vs Private (Local-only)** selector & filter (`Tất cả / ⇄ Sync / Riêng`) | Auto **LAN → Tailscale** failover client + **Per-Note `⇄ Sync` / `Riêng`** toggle & Multi-Checkbox Sync Selector |
| Offline & Conflict Safety | **Per-Note Last-Write-Wins (LWW)** merge + soft-delete tombstones + atomic `.json` + `.bak` | Identical Per-Note LWW merge + offline `notes.json` |

---

## Free Download / Tải về miễn phí

👉 Download pre-built **Windows (`StickyBoard-Lite.exe`)** and **Android (`StickyBoard-Lite.apk`)** for free from [**GitHub Releases (Latest)**](https://github.com/saycaphe/StickyBoard-Lite/releases/latest) (100% open-source MIT, built transparently via GitHub Actions).

---

## Sync Architecture (LAN + Tailscale)

```text
[PC-350DN — Master Sync Server :18420]
    ▲                           ▲
    │ LAN (10.20.30.6:18420)    │ LAN (Wi-Fi) or Tailscale (100.72.95.4:18420)
    │ -> Tailscale failover     │
    ▼                           ▼
[LAPTOP-MSI — Win32 Client]  [OnePlus 13R — Android APK]
```

- **Protocol:** `GET /health` + `POST /api/v1/sync` (JSON, authenticated by `X-Sync-Token`).
- **Offline-first:** All 3 devices work 100% offline; when reconnecting over LAN or Tailscale, notes merge per-note by millisecond timestamp (`updated_at_ms`) + `deleted` tombstones without overwriting edits made on another device.

## Build & Run

### Windows (Rust)
```powershell
cargo test
cargo build --release --bin StickyBoard-Lite

# Start as Master Sync Server (e.g., on PC-350DN)
.\target\release\StickyBoard-Lite.exe --init-server --port 18420 --token "<your-secret-token>"

# Start as Sync Client (e.g., on LAPTOP-MSI)
.\target\release\StickyBoard-Lite.exe --init-client --urls "http://10.20.30.6:18420,http://100.72.95.4:18420" --token "<your-secret-token>"
```

### Android APK (OnePlus 13R / Android 8+)
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\android\build-apk.ps1
adb install -r .\android\StickyBoard-Lite.apk
```

## License
[MIT](LICENSE)
