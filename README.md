<div align="center">

<img src="docs/anh/cover.webp" alt="BlitzFlow: giữ một phím, nói, thả ra là có chữ. Tiếng nói thành chữ ngay trên máy bạn, không cần mạng." width="100%">

<br><br>

[![Ủng hộ qua GitHub Sponsors](https://img.shields.io/badge/GitHub%20Sponsors-ea4aaa?style=for-the-badge&logo=githubsponsors&logoColor=white)](https://github.com/sponsors/RealDangTan)
[![Mời mình ly cà phê](https://img.shields.io/badge/Buy%20me%20a%20coffee-ffdd00?style=for-the-badge&logo=buymeacoffee&logoColor=black)](https://buymeacoffee.com/ledangtan53)
[![Chuyển khoản VietQR](https://img.shields.io/badge/VietQR-Techcombank-e4002b?style=for-the-badge&labelColor=06302a)](#ủng-hộ-dự-án)

[![Bản mới nhất](https://img.shields.io/github/v/release/RealDangTan/Blitz-Flow?include_prereleases&style=for-the-badge&label=b%E1%BA%A3n%20m%E1%BB%9Bi&labelColor=06302a&color=ffe23d)](https://github.com/RealDangTan/Blitz-Flow/releases)
[![Tiếng nói ở lại trên máy](https://img.shields.io/badge/ti%E1%BA%BFng%20n%C3%B3i-%E1%BB%9F%20l%E1%BA%A1i%20tr%C3%AAn%20m%C3%A1y-9ad9c2?style=for-the-badge&labelColor=06302a)](#riêng-tư)
[![Viết bằng Rust](https://img.shields.io/badge/vi%E1%BA%BFt%20b%E1%BA%B1ng-Rust-ff7a5b?style=for-the-badge&labelColor=06302a)](#bên-trong)

**[Ủng hộ](#ủng-hộ-dự-án)** · **[Tải về](#tải-về)** · **[Nói lộn xộn cũng được](#nói-lộn-xộn-cũng-được)** · **[Nút nổi](#một-nút-nhỏ-ở-cạnh-màn-hình)** · **[Cuộc họp](#ghi-cuộc-họp)** · **[AI](#ai-chỉ-khi-bạn-muốn)** · **[Điện thoại](#trên-điện-thoại)** · **[Phím tắt](#phím-tắt)** · **[Riêng tư](#riêng-tư)** · **[Bên trong](#bên-trong)**

</div>

BlitzFlow giúp bạn nói thay vì gõ. Đặt con trỏ vào ô bất kỳ, giữ `Caps Lock`, nói, rồi thả ra: chữ nằm ngay ở đó, đã bỏ "ờ", "ừm" và sửa theo lời bạn vừa đính chính. Máy bạn tự nhận dạng tiếng nói, nên mất mạng vẫn dùng được và bản ghi âm không đi đâu cả.

**[Tải miễn phí cho Windows, Android, macOS và Linux](#tải-về)**

<img src="docs/anh/demo.webp" alt="Giữ Caps Lock và nói: Ờ, chiều mai mình họp lúc 2 giờ à không 3 giờ nhé. Thả phím, trong khung chat hiện ra: Chiều mai mình họp lúc 3 giờ nhé." width="100%">

## Ủng hộ dự án

<table>
<tr>
<td valign="middle">

BlitzFlow miễn phí. Bạn ủng hộ hay không thì mọi tính năng vẫn như nhau. Nếu app giúp bạn đỡ mỏi tay, bạn có thể mời mình ly cà phê:

- **[GitHub Sponsors](https://github.com/sponsors/RealDangTan)**
- **[Buy Me a Coffee](https://buymeacoffee.com/ledangtan53)**
- **Chuyển khoản trong Việt Nam:** Techcombank, số tài khoản `8383838354`, hoặc quét mã VietQR bằng app ngân hàng. Số tiền do bạn tự nhập.

Ở ngoài Việt Nam, bạn dùng một trong hai đường link phía trên nhé.

</td>
<td width="200" align="center" valign="middle">
<img src="docs/anh/vietqr.png" alt="Mã VietQR chuyển khoản tới Techcombank, số tài khoản 8383838354" width="180">
<br>
<sub>VietQR, chỉ dùng ở Việt Nam</sub>
</td>
</tr>
</table>

## Tải về

**[Mở trang tải bản mới nhất](https://github.com/RealDangTan/Blitz-Flow/releases)**, rồi chọn file cho máy của bạn:

| Máy của bạn | Chọn file | Lần mở đầu tiên |
|---|---|---|
| **Windows** 10, 11 | `BlitzFlow_…_x64-setup.exe` | Windows báo app lạ: bấm **More info**, rồi **Run anyway** |
| **Android** 8 trở lên | `BlitzFlow-android-arm64.apk` | Cho cài từ nguồn này, mở app, bật **Micro** và **Trợ năng** |
| **macOS** 12 trở lên | `BlitzFlow_…_universal.dmg` | Vào System Settings, Privacy & Security, bấm **Open Anyway**, rồi cho quyền Microphone và Accessibility |
| **Linux** (X11) | `.deb` hoặc `.AppImage` | Cần `xdotool`. Wayland chặn phím toàn hệ thống nên thiếu một phần |

BlitzFlow đang là bản thử. Bộ cài kèm sẵn tiếng Anh, còn tiếng Việt tải thêm một lần khoảng 37 MB ngay ở màn hình đầu tiên.

<details>
<summary><b>In English</b></summary>
<br>

BlitzFlow is a free push-to-talk dictation app for Windows, Android, macOS and Linux. Hold a key, speak, let go, and the cleaned-up text lands where your cursor is. Speech recognition runs entirely on your device with [TinyASR](https://github.com/dkaraush/tinyasr), in 74 languages. The interface is in Vietnamese for now. Get it from [Releases](https://github.com/RealDangTan/Blitz-Flow/releases). To support the project from outside Vietnam, please use [GitHub Sponsors](https://github.com/sponsors/RealDangTan) or [Buy Me a Coffee](https://buymeacoffee.com/ledangtan53).

</details>

## Nói lộn xộn cũng được

Không ai nói tròn câu ngay từ đầu. BlitzFlow dọn lại giúp bạn, ngay trên máy và không cần AI:

| Bạn nói | Chữ được dán |
|---|---|
| Ờ, chiều mai mình họp lúc 2 giờ à không 3 giờ nhé, ừm nhớ mang file báo cáo. | Chiều mai mình họp lúc 3 giờ nhé, nhớ mang file báo cáo. |
| Gửi cho anh Nam à nhầm anh Minh nhé. | Gửi cho anh Minh nhé. |
| Cần mua thứ nhất sữa, thứ hai trứng, thứ ba bánh mì. | Cần mua<br>1. Sữa<br>2. Trứng<br>3. Bánh mì. |
| Chào anh xuống dòng em gửi file. | Chào anh<br>Em gửi file. |

Chỗ nào không chắc, app giữ nguyên lời bạn. Hỏi "Bạn có đi à không?" thì câu đó vẫn còn nguyên.

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/anh/raw.webp" alt="Màn Lời gốc: từng từ đúng như đã nói, từ nói to thì chữ đậm và rộng hơn">
<h4>Lời gốc vẫn còn đó</h4>
Xem lại từng từ bạn đã nói và nghe lại bản ghi âm. Từ nào nói to thì chữ đậm hơn.
</td>
<td width="50%" valign="top">
<img src="docs/anh/detail.webp" alt="Màn Đã gọn: câu sau khi dọn, có thể sửa lại">
<h4>Sửa một lần, nhớ luôn</h4>
Sửa một từ nghe nhầm, app hỏi có muốn nhớ không. Lần sau từ đó được viết đúng.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img src="docs/anh/words.webp" alt="Từ điển: đíp loi thành deploy, ghít hắp thành GitHub, phích ma thành Figma">
<h4>Từ điển của riêng bạn</h4>
Nói "ghít hắp", ra "GitHub". Thêm tên riêng để app nghe đúng hơn.
</td>
<td width="50%" valign="top">
<img src="docs/anh/snippets.webp" alt="Đoạn tắt: địa chỉ nhà, chữ ký mail, lịch rảnh">
<h4>Đoạn tắt</h4>
Nói "địa chỉ nhà", app dán cả địa chỉ. Hợp với chữ ký mail và những câu hay lặp lại.
</td>
</tr>
</table>

## Một nút nhỏ ở cạnh màn hình

<img src="docs/anh/dock.webp" alt="Sáu trạng thái của nút nổi: nép ở cạnh, đang nghe, rảnh tay, đang viết, đã dán, và bảng giữ chữ khi bạn đổi app" width="100%">

Nút nép ở một trong bốn cạnh màn hình và chỉ trượt ra khi chuột tới gần. Kéo nút để đổi cạnh. Khi nào thấy màu vàng là lúc đó micro đang mở.

**Đổi app cũng không mất chữ.** Nếu bạn chuyển đi giữa chừng hoặc không có ô nào để dán, chữ nằm chờ trong một bảng nhỏ kèm nút Sao chép.

## Ghi cuộc họp

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/anh/talk.webp" alt="Lời thoại cuộc họp, chia thành bên kia và bạn, có mốc thời gian">
<h4>Ai nói gì, lúc nào</h4>
Bấm một nút khi bắt đầu họp. App ghi tiếng bạn và tiếng bên kia thành hai phần riêng, rồi viết ra thành lời thoại ngay trên máy.
</td>
<td width="50%" valign="top">
<img src="docs/anh/meeting.webp" alt="Tóm tắt cuộc họp: ra bản thử ngày 15/1, kèm hai việc cần làm">
<h4>Tóm tắt và việc cần làm</h4>
Nếu bật AI, bạn có thêm phần tóm tắt, danh sách việc kèm tên người làm, và ô để hỏi lại về cuộc họp.
</td>
</tr>
</table>

Máy nào không cho ghi tiếng bên kia thì app báo ngay lúc bắt đầu. Android chỉ cho ghi qua micro, nên hãy đặt điện thoại gần người nói.

App còn có **Ghi chú** để nói nhanh một ý rồi lưu lại.

## AI, chỉ khi bạn muốn

Nhận dạng, dọn câu, từ điển, đoạn tắt và lời thoại cuộc họp đều chạy không cần AI. **AI mặc định tắt.** Khi cần câu chữ trau chuốt hơn, bạn dán khóa [OpenRouter](https://openrouter.ai) của mình vào và tự chọn model.

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/anh/tones.webp" alt="Chọn giọng cho từng app: Slack thân mật, Gmail lịch sự">
<h4>Mỗi app một giọng</h4>
Thân mật ở Slack, lịch sự ở Gmail, còn chỗ khác thì bình thường.
</td>
<td width="50%" valign="top">
<img src="docs/anh/templates.webp" alt="Các mẫu viết lại gắn với phím Alt 1 tới Alt 4">
<h4>Mẫu viết lại</h4>
Trên Windows, bôi đen chữ ở app bất kỳ rồi bấm <code>Alt 1</code> để trau chuốt, <code>Alt 2</code> để biến thành prompt, hoặc mẫu bạn tự viết.
</td>
</tr>
</table>

- **Không phải chờ.** Quá 4 giây mà AI chưa trả lời, app dán luôn bản đã dọn trên máy.
- **Biết rõ tốn bao nhiêu.** Màn Chi phí AI cho xem tiền hôm nay, tháng này và theo từng model.
- **Ra lệnh bằng lời.** Bôi đen một đoạn, giữ `Ctrl Win Alt` và nói bạn muốn sửa thế nào.

## 74 thứ tiếng

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/anh/langs.webp" alt="Danh sách ngôn ngữ: đang dùng tiếng Anh và tiếng Việt, các tiếng khác có nút Tải">
<h4>Cần tiếng nào, tải tiếng đó</h4>
Mỗi gói 30 đến 40 MB, tải một lần rồi dùng không cần mạng. Bật vài thứ tiếng cùng lúc thì app tự nhận ra bạn đang nói tiếng nào.
</td>
<td width="50%" valign="top">
<img src="docs/anh/stats.webp" alt="Thống kê: 15.720 từ đã nói, lịch 30 ngày, tốc độ nói và các app hay dùng">
<h4>Bạn đã đỡ gõ bao nhiêu</h4>
Số từ, tốc độ nói, chuỗi ngày dùng liên tục và app bạn hay nói nhất trong 30 ngày qua.
</td>
</tr>
</table>

## Trên điện thoại

<img src="docs/anh/phones.webp" alt="BlitzFlow trên Android: lịch sử hôm nay, màn đang nghe, và thống kê" width="100%">

Trên Android, chạm vào ô gõ chữ ở app bất kỳ là nút BlitzFlow hiện ra cạnh bàn phím. Chạm để nói, chạm lại để viết. Bạn vẫn dùng bàn phím quen thuộc của mình.

<details>
<summary><b>Android báo mục Trợ năng bị hạn chế?</b></summary>
<br>

Mở Cài đặt, Ứng dụng, BlitzFlow, bấm dấu ba chấm ở góc trên, chọn **Cho phép cài đặt bị hạn chế**, rồi bật lại Trợ năng.

</details>

## Phím tắt

| Phím trên Windows | Việc |
|---|---|
| Giữ `Caps Lock` | Nói, thả ra để dán |
| Bấm `Caps Lock` hai lần | Nói mà không cần giữ, bấm lần nữa để dán |
| Bấm `Caps Lock` một lần | Bật tắt chữ hoa như thường |
| `Space` khi đang giữ, hoặc `Ctrl Win Space` | Rảnh tay |
| `Esc` | Hủy |
| `Alt Shift Z` | Dán lại câu cuối |
| Giữ `Ctrl Win Alt` | Ra lệnh cho AI về đoạn đang bôi đen |
| `Alt 1` tới `Alt 9` | Chạy mẫu viết lại trên đoạn đang bôi đen |

Trên macOS bạn dùng `Option + Space`, trên Linux dùng `F9`, cũng giữ hoặc bấm hai lần. Trên Windows, bốn phím chính đổi được trong Cài đặt.

## Riêng tư

| Dữ liệu của bạn | Bình thường | Khi bạn bật AI |
|---|---|---|
| Tiếng nói, bản ghi âm | Ở trên máy, tự xóa sau 7 ngày (đổi được) | Vẫn ở trên máy |
| Chữ đã nhận dạng | Ở trên máy | Gửi tới OpenRouter để viết lại |
| Khóa OpenRouter | Chưa có | Mã hóa theo tài khoản Windows. Ở hệ khác, nằm trong thư mục riêng của app |

App lên mạng khi tải gói ngôn ngữ, khi xem có bản mới không, và khi bạn dùng AI. Không có tài khoản và không gửi thông tin nào về bạn.

## Tự cập nhật

Hai lần mỗi ngày, app đọc trang Release của repo này. File tải về phải khớp mã SHA-256 mà GitHub công bố thì mới được cài.

- **Windows:** tải ngầm, tự cài khi cửa sổ đã đóng và bạn nghỉ tay 3 phút. Tắt ở Cài đặt, Tự cập nhật.
- **Android:** báo có bản mới, bạn bấm Cập nhật.
- **macOS, Linux:** báo có bản mới và mở trang tải.

## Bên trong

Khoảng 5.000 dòng Rust, cộng với giao diện viết bằng HTML, CSS và JavaScript thuần. App dùng [Tauri 2](https://tauri.app) và nhận dạng tiếng nói bằng [TinyASR](https://github.com/dkaraush/tinyasr) của Telegram.

```mermaid
flowchart LR
  subgraph may["Máy của bạn"]
    mic["Micro"] --> asr["<b>TinyASR</b><br/>tiếng nói thành chữ"]
    asr --> don["<b>Dọn câu</b><br/>từ đệm, tự sửa lời, danh sách"]
    don --> tu["<b>Từ điển, đoạn tắt</b>"]
    tu --> dan["<b>Dán</b> vào chỗ con trỏ"]
  end
  tu -. "chỉ khi bạn bật" .-> ai["AI qua OpenRouter<br/>chờ tối đa 4 giây"]
  ai -.-> dan
```

| Thư mục | Bên trong |
|---|---|
| [`crates/core`](crates/core) | Nhận dạng, làm gọn, phím, vị trí nút, AI, lưu trữ. Không phụ thuộc hệ điều hành |
| [`app`](app) | App Tauri: micro, dán, cửa sổ. Android ở `app/gen/android` |
| [`ui`](ui) | Giao diện HTML, CSS, JS thuần |
| [`vendor/tinyasr`](vendor/tinyasr) | Mã nguồn TinyASR (Apache-2.0) |

[![Build](https://img.shields.io/github/actions/workflow/status/RealDangTan/Blitz-Flow/build.yml?branch=main&style=flat-square&label=build&labelColor=06302a)](https://github.com/RealDangTan/Blitz-Flow/actions/workflows/build.yml)

Mỗi lần push code, GitHub Actions build cả bốn hệ, rồi mở app thật trên Windows và trên máy ảo Android để thử.

<details>
<summary><b>Tự build</b></summary>
<br>

```sh
sh models/get.sh                                          # tải model, khoảng 45 MB
cargo install tauri-cli --locked
cargo tauri build --config app/tauri.desktop.json         # Windows, macOS, Linux
cd app && cargo tauri android build --apk --target aarch64
```

Test: `cargo test --release -p blitz-core` và `node tests/ui/run.cjs`.

</details>

<details>
<summary><b>Ra bản mới</b></summary>
<br>

Đổi `version` trong `app/Cargo.toml`, rồi vào Actions, build, Run workflow và điền `release` là `v` cộng số bản đó.

Android chỉ cài đè được khi hai bản ký cùng một khóa: thêm `ANDROID_KEYSTORE_BASE64` và `ANDROID_KEYSTORE_PASSWORD` vào Settings, Secrets and variables, Actions.

</details>

## Ghi công

Nhận dạng tiếng nói: [TinyASR](https://github.com/dkaraush/tinyasr) của Telegram, giấy phép [Apache-2.0](vendor/tinyasr/LICENSE). Khung app: [Tauri](https://tauri.app). Font Archivo và Reddit Sans theo giấy phép SIL OFL 1.1.

<sub>Tên người, câu nói và con số trong hình là dữ liệu mẫu.</sub>
