# Hướng dẫn sử dụng StickyBoard-Lite (Windows & Android)

**StickyBoard-Lite** là ứng dụng ghi chú Sticky Notes siêu nhẹ gồm bản **Windows (Rust Win32 thuần, ~2.3 MB RAM)** và bản **Android APK (~29 KiB)**, đồng bộ 2 chiều tự động qua **LAN nội bộ** và **Tailscale**.

---

## 1. Các nút điều khiển trên Windows (`StickyBoard-Lite.exe`)

### Thanh công cụ trên cùng
- **`+ Mới` (`Ctrl + N`)**: Tạo nhanh một ghi chú mới (tự xoay vòng màu pastel).
- **`2x2` | `3x2` | `2x3` | `3x3` | `1xN`**: Đổi chế độ lưới chỉ với 1 click:
  - `2x2`: 2 cột × 2 hàng (mặc định).
  - `3x2`: 3 cột × 2 hàng (tối ưu cho màn hình Ngang rộng).
  - `2x3`: 2 cột × 3 hàng (tối ưu cho màn hình Dọc xoay 90°).
  - `3x3`: 3 cột × 3 hàng (quan sát nhiều ghi chú cùng lúc).
  - `1xN`: Danh sách 1 cột rộng.
- **Ô tìm kiếm (`Ctrl + F`)**: Gõ để lọc tức thì theo tiêu đề hoặc nội dung (`Esc` để xóa bộ lọc).
- **`Tất cả` / `⇄ Sync` / `Riêng`**: Lọc xem toàn bộ ghi chú, chỉ các ghi chú đang đồng bộ, hoặc chỉ các ghi chú riêng của máy hiện tại.
- **`Pin` / `★ Pin`**: Ghim toàn bộ bảng StickyBoard luôn nổi trên mọi cửa sổ khác (**Always on Top**).
- **`Thu gọn` / `Mở hết`**: Thu gọn toàn bộ ghi chú trên bảng về dạng **Tiêu đề + 1–2 dòng xem trước** (hoặc mở bung toàn bộ).
- **`Srv :18420` / `LAN ✓` / `Tailscale ✓`**: Nhấn vào đây để mở danh sách **Chọn từng Note để đồng bộ (`✓` = Đồng bộ, bỏ chọn = Riêng máy này)**, bật/tắt đồng bộ hàng loạt, hoặc bấm đồng bộ ngay.
- **`?`**: Mở hộp thoại hướng dẫn nhanh & địa chỉ lưu dữ liệu.

### Các nút nhỏ trên từng thẻ ghi chú
| Nút | Tác dụng |
|---|---|
| **`P` / `★`** | **Ghim note:** Ghim lên đầu bảng; nếu đang tách nổi (Pop-out) thì ghim luôn nổi trên cùng (**Always on Top**). |
| **`⇄` / `L`** | **Chọn Đồng bộ / Riêng máy này:** Nút xanh **`⇄`** = đồng bộ sang các máy khác (PC/Laptop/Android); nút **`L`** = giữ riêng chỉ trên máy này (không gửi qua mạng). |
| **`–` / `+`** | **Thu gọn / Mở rộng:** Thu gọn thẻ còn **Tiêu đề + 1–2 dòng nội dung xem trước** (~78px). Có thể **click đúp thanh tiêu đề** để bật/tắt nhanh. |
| **`C`** | **Đổi màu:** Chọn 1 trong 10 màu có sẵn (sáng & nền tối) hoặc chọn **Màu tùy chỉnh (RGB)...** bất kỳ (chữ tự chuyển Đen/Trắng cho dễ đọc). |
| **`↗`** | **Tách nổi (Pop-out):** Mở ghi chú thành cửa sổ dính độc lập trên Desktop (kéo thả thoải mái, tự nhớ vị trí, có riêng nút Pin / Thu gọn 1–2 dòng / Đổi màu / Đưa về bảng `v`). |
| **`×`** | **Xóa ghi chú** (đồng bộ xóa sang các máy khác). |

### Phím tắt Windows
- **`Win + Alt + N`**: Ẩn / hiện nhanh bảng StickyBoard từ bất kỳ ứng dụng nào.
- **`Ctrl + N`**: Tạo note mới.
- **`Ctrl + F`**: Nhảy vào ô tìm kiếm.
- **`Ctrl + S`**: Lưu & đồng bộ ngay.
- **`Ctrl + A`**: Chọn toàn bộ chữ trong ô đang nhập.
- **Bấm nút `X` góc trên cửa sổ**: Ẩn gọn xuống **System Tray** (chạy nền ~2–3 MB RAM). Nhấp chuột phải biểu tượng 4 ô màu ở khay hệ thống để bật **Khởi động cùng Windows**, mở thư mục `notes.json`, hoặc **Thoát hẳn**.

---

## 2. Hướng dẫn trên Điện thoại Android (OnePlus 13R)

- **Đổi lưới nhanh:** Chạm **`1xN`**, **`2x2`** hoặc **`2x3`** ngay trên thanh trên cùng.
- **Thu gọn / Mở rộng:**
  - Chạm nút **`–` / `+`** trên góc thẻ để thu gọn thẻ còn **Tiêu đề + 1–2 dòng xem trước (`...`)**.
  - Chạm **`Thu gọn` / `Mở hết`** ở thanh trên để thu gọn toàn bộ danh sách.
- **Ghim (`P` / `★`), Đổi màu (`C`), Xóa (`×`):** Đồng bộ y hệt Windows (bao gồm 10 màu sẵn + thanh kéo **RGB tùy chỉnh**).
- **Chỉnh sửa:** Chạm vào tiêu đề hoặc nội dung thẻ để mở khung sửa đầy đủ, bấm **Lưu & Sync**.
- **Đồng bộ LAN & Tailscale:**
  - Khi ở nhà cùng Wi-Fi → tự ưu tiên đồng bộ qua **LAN (`10.20.30.6:18420`)** (`LAN ✓`).
  - Khi ra ngoài dùng 4G/5G (bật **Tailscale** trên 13R) → tự chuyển qua **Tailscale (`100.72.95.4:18420`)** (`Tailscale ✓`).
  - Khi mất mạng → vẫn tạo/sửa ghi chú bình thường offline; có mạng lại tự gộp từng ghi chú (**Per-Note LWW Merge**), không bị ghi đè mất ghi chú tạo ở máy khác.
  - Chạm nút **`⚙`** để xem/sửa địa chỉ Server, Token hoặc bấm **Test kết nối**.
