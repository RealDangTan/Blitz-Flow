# BlitzFlow

Nói thay gõ, trên Windows, Android, macOS và Linux. Giữ một phím, nói, thả ra là chữ nằm ở chỗ con trỏ.

Viết bằng Rust. Nhận dạng tiếng nói bằng [TinyASR](https://github.com/dkaraush/tinyasr) của Telegram, chạy ngay trên máy, không cần mạng. App kèm sẵn tiếng Anh; tiếng Việt và 65 thứ tiếng khác tải thêm trong Cài đặt, Ngôn ngữ (mỗi gói 30 đến 40 MB, lấy từ trang TinyASR trên Hugging Face).

**[Tải bản mới nhất](https://github.com/RealDangTan/Blitz-Flow/releases)**

## Có gì

- Nói và dán vào app bất kỳ. Đổi app giữa chừng hoặc không có ô để dán thì hiện bảng nhỏ kèm nút Sao chép, không mất chữ.
- Nút nhỏ nép ở một trong bốn cạnh màn hình, chỉ trượt ra khi chuột tới gần. Kéo để đổi cạnh.
- Bỏ từ đệm, hiểu khi bạn tự sửa lời ("2 giờ à không 3 giờ"), tự xuống dòng khi liệt kê.
- Từ điển, đoạn tắt, lịch sử có tìm kiếm, ghi chú, ghi cuộc họp, thống kê.
- AI viết lại qua OpenRouter, **mặc định tắt**. Khi bật, chờ tối đa 4 giây rồi dán bản làm trên máy. Màn Chi phí AI cho biết đã tốn bao nhiêu.

## Phím (Windows)

| Phím | Việc |
|---|---|
| Giữ `Caps Lock` | Nói, thả để dán |
| Bấm `Caps Lock` hai lần | Nói không cần giữ, bấm lần nữa để dán |
| Bấm `Caps Lock` một lần | Bật tắt chữ hoa như thường |
| `Space` khi đang giữ, hoặc `Ctrl Win Space` | Rảnh tay |
| `Esc` | Hủy |
| `Alt Shift Z` | Dán lại câu cuối |
| Giữ `Ctrl Win Alt` | Ra lệnh cho AI về đoạn đang bôi đen |
| `Alt 1` tới `Alt 9` | Chạy mẫu viết lại trên đoạn đang bôi đen |

macOS dùng `Option + Space`, Linux dùng `F9`, cũng giữ hoặc bấm hai lần.

## Riêng tư

Tiếng nói không rời khỏi máy. Bản ghi âm tự xóa sau 7 ngày. Chỉ khi bạn bật AI, phần chữ mới được gửi tới OpenRouter. Khóa OpenRouter được mã hóa theo tài khoản Windows; ở hệ khác nó nằm trong thư mục riêng của app.

## Tự build

```sh
sh models/get.sh                                          # tải model, khoảng 45 MB
cargo install tauri-cli --locked
cargo tauri build --config app/tauri.desktop.json         # Windows, macOS, Linux
cd app && cargo tauri android build --apk --target aarch64
```

Test: `cargo test --release -p blitz-core` và `node tests/ui/run.cjs`. Mỗi lần push, GitHub Actions build cả bốn hệ, chạy app thật trên Windows và máy ảo Android. Để ra bản mới: Actions, build, Run workflow, điền tag.

| Thư mục | Bên trong |
|---|---|
| `crates/core` | Nhận dạng, làm gọn, phím, vị trí nút, AI, lưu trữ. Không phụ thuộc hệ điều hành |
| `app` | App Tauri: micro, dán, cửa sổ. Android ở `app/gen/android` |
| `ui` | Giao diện HTML, CSS, JS thuần |
| `vendor/tinyasr` | Mã nguồn TinyASR (Apache-2.0) |

Font Archivo và Reddit Sans theo giấy phép SIL OFL 1.1.

## Tự cập nhật

Hai lần mỗi ngày app đọc trang Release của repo này, không gửi thông tin nào về bạn. File tải về phải khớp mã SHA-256 mà GitHub công bố thì mới được cài.

- **Windows:** tải ngầm, tự cài khi cửa sổ đã đóng và bạn nghỉ tay 3 phút. Tắt ở Cài đặt, Tự cập nhật.
- **Android:** báo có bản mới, bạn bấm Cập nhật. Chỉ cài đè được khi hai bản ký cùng một khóa: thêm `ANDROID_KEYSTORE_BASE64` và `ANDROID_KEYSTORE_PASSWORD` vào Settings, Secrets and variables, Actions.
- **macOS, Linux:** báo có bản mới và mở trang tải.

Ra bản mới: đổi `version` trong `app/Cargo.toml`, rồi chạy workflow `build` với `release` là `v` cộng số bản đó.
