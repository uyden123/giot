<div align="center">

# Giọt

<img src="docs/images/hero.png" alt="Giọt, giọt nước chibi cầm ly nước, với nhiều biểu cảm" width="720">

**Giọt nước chibi sống trên màn hình Windows, nhắc bạn uống nước trong giờ làm.**

[![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?logo=windows&logoColor=white)](https://github.com/uyden123/giot/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-stable-DEA584?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Release](https://img.shields.io/github/v/release/uyden123/giot)](https://github.com/uyden123/giot/releases/latest)

[Tải về](https://github.com/uyden123/giot/releases/latest) · [Hướng dẫn cài đặt](#tải-về-và-cài-đặt) · [Câu hỏi thường gặp](#câu-hỏi-thường-gặp)

</div>

## Mục lục

- [Giới thiệu](#giới-thiệu)
- [Hình ảnh](#hình-ảnh)
- [Tải về và cài đặt](#tải-về-và-cài-đặt)
- [Sử dụng](#sử-dụng)
- [Mối quan hệ, câu chuyện và những người bạn](#mối-quan-hệ-câu-chuyện-và-những-người-bạn)
- [Cấu hình](#cấu-hình)
- [Giọt sang nhà hàng xóm (LAN)](#giọt-sang-nhà-hàng-xóm-lan)
- [Quyền riêng tư](#quyền-riêng-tư)
- [Hiệu năng](#hiệu-năng)
- [Chế độ demo](#chế-độ-demo)
- [Skin PNG tùy chỉnh](#skin-png-tùy-chỉnh)
- [Gỡ cài đặt](#gỡ-cài-đặt)
- [Câu hỏi thường gặp](#câu-hỏi-thường-gặp)
- [Build từ mã nguồn](#build-từ-mã-nguồn)
- [Đóng góp](#đóng-góp)

## Giới thiệu

Giọt là một app nhỏ chạy nền ở khay đồng hồ. Đến giờ uống nước, Giọt ló ra màn hình, hỏi bạn đã uống chưa, rồi trở về chỗ cũ. Càng uống đều, Giọt càng thân với bạn.

- Nhẹ: một file `giot.exe`, không cần cài đặt.
- Ngoại tuyến: không bao giờ kết nối Internet. Dữ liệu nằm trên máy bạn.
- Không có cửa sổ chính hay màn hình cài đặt. Mọi thứ làm qua icon ở khay và một file cấu hình `config.toml` có chú thích tiếng Việt.
- Biết điều: tự im lặng khi bạn đang trình chiếu, chơi game, khóa máy, ngoài giờ làm hoặc nghỉ trưa.
- Nhắc theo giờ làm của bạn: ngày làm việc, ca, giờ nghỉ trưa, chu kỳ nhắc và mục tiêu số ly đều chỉnh được.
- Có tính cách: nhiều cách xuất hiện, cảm xúc, một khu vườn nhỏ, một câu chuyện nhiều chương và vài nhân vật phụ.

## Hình ảnh

Các hình dưới đây do chính app vẽ ra.

Một số biểu cảm của Giọt:

<img src="docs/images/expressions.png" alt="Các biểu cảm của Giọt" width="720">

Giọt và những người bạn: Trà Sữa, Cục Đá, Mây Mẹ và Giọt của đồng nghiệp ghé thăm:

<img src="docs/images/cast.png" alt="Các nhân vật phụ" width="720">

Khu vườn: mỗi ly nước là một lần tưới.

<img src="docs/images/garden.png" alt="Các loại cây trong vườn qua từng giai đoạn" width="720">

Bong bóng thoại và các nút trả lời:

<img src="docs/images/bubbles.png" alt="Bong bóng thoại" width="720">

Icon ở khay đồng hồ: ly đầy dần theo số ly hôm nay, có chữ "z" khi ngoài giờ làm.

<img src="docs/images/tray.png" alt="Icon khay ở các kích thước" width="720">

## Tải về và cài đặt

Yêu cầu: Windows 10 hoặc 11, bản 64 bit (x64). Không cần quyền quản trị.

1. Mở trang [Releases](https://github.com/uyden123/giot/releases/latest) và tải `giot-0.1.0-windows-x64.zip`. Nên tải thêm `SHA256SUMS.txt` nếu muốn kiểm tra file.
2. (Tùy chọn) Kiểm tra file tải về có nguyên vẹn không. Mở PowerShell trong thư mục chứa file đã tải rồi chạy:

   ```powershell
   Get-FileHash .\giot-0.1.0-windows-x64.zip -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ```

   Chuỗi `Hash` ở lệnh đầu phải trùng với dòng của file zip ở lệnh sau (không phân biệt chữ hoa, chữ thường).
3. Giải nén vào một thư mục cố định, ví dụ `%LOCALAPPDATA%\Programs\Giot`. Trong zip có `giot.exe` và `HUONG-DAN.txt` (hướng dẫn ngắn).
4. Chạy `giot.exe`. Vì app chưa được ký số (code signing), Windows và trình duyệt có thể cảnh báo, xem phần dưới.
5. Icon chiếc ly hiện ở khay đồng hồ, Giọt ló ra chào và hỏi cách xưng hô.
6. Muốn Giọt chạy cùng Windows: chuột phải icon, chọn "Khởi động cùng Windows".

### Cảnh báo khi tải và khi chạy

App không có chữ ký số nên các cảnh báo sau là bình thường. Chỉ tiếp tục nếu bạn tải từ trang Releases của repo này và checksum khớp.

- Trình duyệt (Edge, Chrome) có thể cảnh báo file ít người tải: chọn giữ lại file (Giữ / Keep).
- Khi chạy lần đầu, SmartScreen hiện "Windows đã bảo vệ PC của bạn" (Windows protected your PC): chọn "Thông tin khác" (More info), rồi "Vẫn chạy" (Run anyway).
- Cách khác để bỏ cảnh báo: chọn file zip, bấm Alt+Enter (hoặc chuột phải, chọn "Thuộc tính" / Properties), ở tab "Chung" (General) tích "Bỏ chặn" (Unblock), bấm OK, rồi mới giải nén.

Nếu máy công ty chặn app (AppLocker, WDAC hoặc phần mềm diệt virus báo chặn file chưa ký): hãy hỏi bộ phận IT, đừng tìm cách vượt qua.

### Lần chạy đầu tiên

App tạo thư mục `%APPDATA%\giot\` chứa `config.toml` (cấu hình, có chú thích tiếng Việt) và `memory.toml` (trí nhớ của Giọt). File `giot.log` chỉ xuất hiện khi app gặp lỗi.

## Sử dụng

### Icon ở khay đồng hồ

- Hình chiếc ly: nước dâng lên theo số ly hôm nay. Chữ "z" nhỏ hiện khi ngoài giờ làm.
- Rê chuột lên icon để xem trạng thái, ví dụ "Giọt đang vui — Hôm nay: 3/8 ly" kèm giờ nhắc kế tiếp hoặc "đang tạm dừng".
- Bấm chuột trái: Giọt ló ra chào. Mở `giot.exe` lần nữa cũng làm Giọt ló ra.
- Bấm chuột phải: mở menu.

| Mục menu | Tác dụng |
|---|---|
| Uống rồi! (+1) | Nếu Giọt đang hỏi thì trả lời "đã uống". Nếu không thì ghi thêm một ly. |
| Vườn của Giọt | Xem khu vườn. Chỉ hiện khi vườn được bật. |
| Kể chuyện lại | Nghe lại các chương đã kể. Xám đi khi chưa có chương nào. |
| Cả phòng hôm nay | Danh sách hàng xóm, chỉ hiện khi LAN đang hoạt động. |
| Tạm dừng 1 giờ | Im lặng một giờ. |
| Tạm dừng hết hôm nay | Im lặng đến ca làm kế tiếp. |
| Khởi động cùng Windows | Bật hoặc tắt chạy cùng Windows. |
| Mở file cấu hình | Mở `config.toml` bằng trình soạn thảo mặc định, nếu không có thì dùng Notepad. |
| Tải lại cấu hình | Đọc lại `config.toml` sau khi sửa. |
| Thoát | Lưu trí nhớ và thoát. |

Khi có sự cố (không lưu được dữ liệu, file cấu hình lỗi, LAN không mở được...) Giọt báo bằng bong bóng thông báo im lặng ở khay.

### Một lần nhắc nước

Bong bóng thoại hiện cạnh Giọt với hai nút:

- "Uống rồi!": ghi một ly, Giọt vui và bắt đầu chu kỳ nhắc mới tính từ lúc đó.
- "Lát nữa": hoãn, Giọt quay lại sau `nag_retry_minutes` phút (mặc định 10).

Ở cấp quan hệ từ 2 trở lên, đôi khi có thêm nút "Trà sữa tính hông?" để trêu Giọt.

Nếu bạn không phản hồi sau khoảng 20 giây, Giọt lặng lẽ rút lui và hỏi lại sau `nag_retry_minutes` phút, tối đa `max_nags` lần (mặc định 2), rồi im đến chu kỳ sau. Cả hai giá trị đều chỉnh được.

Giọt tự bỏ qua lượt nhắc khi:

- Bạn đang chạy toàn màn hình, trình chiếu, chơi game hoặc Windows đang ở chế độ không làm phiền (tắt được bằng `respect_fullscreen = false`).
- Máy đang khóa, hoặc bạn không chạm máy quá `idle_reset_minutes` phút (mặc định 5).
- Đang nghỉ trưa, ngoài giờ làm, cuối tuần, ngày trong `skip_dates`, hoặc đang tạm dừng.

Giọt không đọc lịch họp của bạn. Chỉ khi bật `app_reactions`, Giọt nhận ra app đang active thuộc nhóm họp. Ngoài nhắc nước, Giọt còn rủ bạn đứng dậy vận động nếu ngồi liên tục quá `sitting_alert_minutes` phút (mặc định 90, đặt 0 để tắt).

### Chơi với Giọt

| Thao tác | Kết quả |
|---|---|
| Bấm vào chiếc ly | Uống nước: trả lời lượt nhắc, hoặc ghi một ly ngoài lượt nhắc. |
| Bấm vào đầu hoặc thân | Giọt phản ứng. Bấm thân liên tục có thể làm Giọt dỗi ở cấp 2 trở lên. |
| Rê chuột qua lại trên đầu | Vuốt ve. Vuốt quá lâu Giọt sẽ phàn nàn. |
| Kéo rồi thả | Cầm Giọt lên. Thả mạnh tay thì Giọt bị tung. Lắc mạnh khi đang kéo cũng có phản ứng. |
| Con trỏ chạm vào bàn tay đang giơ | "Đập tay" khi Giọt đưa tay ra (từ cấp 2). Chạm thật nhanh thì được ôm. |
| Chuột phải vào Giọt | Chọn "Lát nữa" khi câu hỏi có nút đó. Ngoài ra không làm gì. |

## Mối quan hệ, câu chuyện và những người bạn

- Giọt có 4 cấp quan hệ. Điểm thân thiết chỉ tăng, không bao giờ giảm: uống nước, đạt mục tiêu ngày, vuốt ve, thắng trò trốn tìm và các cột mốc kỷ niệm đều góp điểm.
- Cấp càng cao, Giọt càng có nhiều cách xuất hiện, nhiều hoạt động, nhiều cây trong vườn và nhiều trò: dỗi, trêu, đập tay, đố vui, trốn tìm, chơi trên cửa sổ.
- Giọt có tâm trạng (vui, thong thả, buồn, dỗi, buồn ngủ, khát nước) và nhớ bạn: tên gọi, số ly, chuỗi ngày, các lần gặp. Bạn uống thiếu thì Giọt buồn, và chậu cây trong vườn héo đi.
- Có một câu chuyện 9 chương, mở dần theo số ly bạn đã uống và cấp quan hệ. Chương nào đã kể có thể nghe lại qua menu "Kể chuyện lại". Không tiết lộ thêm ở đây.
- Nhân vật phụ: Trà Sữa, Cục Đá (chỉ xuất hiện vào mùa hè), Mây Mẹ, và Con Trỏ chính là con trỏ chuột của bạn. Giọt của đồng nghiệp cũng có thể ghé thăm nếu bật [LAN](#giọt-sang-nhà-hàng-xóm-lan).
- Vườn của Giọt: mỗi ly nước tưới cây một lần. Cây lớn dần qua 7 giai đoạn, từ hạt đến quả. Hôm trước uống chưa được nửa mục tiêu thì cây ủ rũ, uống lại là tươi.
- Giọt đổi phụ kiện theo dịp: nón ông già Noel (20 đến 26 tháng 12), khăn đỏ quanh Tết, kính râm mùa hè, vương miện khi đạt mục tiêu trước 15:00.

## Cấu hình

Chuột phải icon, chọn "Mở file cấu hình", sửa xong chọn "Tải lại cấu hình". File nằm ở `%APPDATA%\giot\config.toml`.

- File viết sai: Giọt báo số dòng lỗi bằng bong bóng ở khay, tạm dùng giá trị mặc định trong phiên đó và không ghi đè file của bạn.
- Giá trị ngoài khoảng cho phép được kéo về khoảng gần nhất.
- Xóa `config.toml` thì lần chạy sau Giọt tạo lại bản mặc định.

### `[schedule]` lịch nhắc

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `work_days` | `["Mon", "Tue", "Wed", "Thu", "Fri"]` | Các ngày làm việc (Thứ Hai đến Thứ Sáu). Giá trị: `Mon` `Tue` `Wed` `Thu` `Fri` `Sat` `Sun`. |
| `start`, `end` | `08:00`, `17:30` | Giờ vào ca và tan ca (`HH:MM`). Nếu `end` không sau `start`, cả hai về mặc định. |
| `lunch_start`, `lunch_end` | `12:00`, `13:00` | Khoảng nghỉ trưa, Giọt không nhắc. |
| `interval_minutes` | 45 | Chu kỳ nhắc, 5 đến 240 phút. |
| `jitter_minutes` | 5 | Độ lệch ngẫu nhiên của chu kỳ, tối đa một nửa chu kỳ. |
| `daily_goal_cups` | 8 | Mục tiêu số ly mỗi ngày, 1 đến 30. |
| `skip_dates` | `[]` | Các ngày nghỉ thêm, dạng `YYYY-MM-DD`. Ngày sai định dạng bị coi là lỗi file. |

### `[behavior]` hành vi

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `ignore_timeout_seconds` | 20 | Sau bao lâu không phản hồi thì coi là bỏ qua, 5 đến 300 giây. |
| `nag_retry_minutes` | 10 | Sau bao lâu thì hỏi lại, 1 đến 120 phút. |
| `max_nags` | 2 | Số lần hỏi lại tối đa, 0 đến 5. |
| `idle_reset_minutes` | 5 | Không chạm máy quá số phút này thì coi là vắng mặt, 1 đến 120. |
| `sitting_alert_minutes` | 90 | Rủ đứng dậy vận động sau số phút ngồi liên tục. 0 là tắt, còn lại 15 đến 480. |
| `respect_fullscreen` | `true` | Im lặng khi toàn màn hình, trình chiếu, game. |
| `ambient_moments` | `true` | Cho phép những khoảnh khắc ngẫu nhiên giữa các lượt nhắc. |
| `app_reactions` | `false` | Giọt nói theo loại app bạn đang dùng. Xem [Quyền riêng tư](#quyền-riêng-tư). |
| `sound` | `false` | Âm thanh. |

### `[character]` nhân vật

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `skin` | `"giot"` | Tên thư mục skin, xem [Skin PNG tùy chỉnh](#skin-png-tùy-chỉnh). |
| `scale` | `1.0` | Cỡ nhân vật, 0.5 đến 3.0. |
| `entrances` | `"all"` | `"all"` hoặc danh sách id được phép dùng: `peek_side`, `shy`, `rise_taskbar`, `wave_corner`, `sit_taskbar`, `doze`, `hang_rope`, `parachute`, `window_edge`, `window_ride`. Danh sách rỗng là tất cả. Id không có thật bị báo lỗi. |
| `user_title` | `""` | Cách Giọt xưng hô với bạn, tối đa 20 ký tự. Để trống thì Giọt hỏi ở chương đầu. |
| `side_characters` | `true` | Cho phép nhân vật phụ xuất hiện. |

### `[garden]` khu vườn

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `enabled` | `true` | Bật hoặc tắt khu vườn. |
| `corner` | `"near_clock"` | Vị trí chậu cây: `"near_clock"` (gần đồng hồ) hoặc `"far_from_clock"` (xa đồng hồ). |

### `[lan]` mạng nội bộ

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `enabled` | `false` | Bật LAN. Xem [phần LAN](#giọt-sang-nhà-hàng-xóm-lan). |
| `nickname` | `""` | Biệt danh hiển thị cho hàng xóm, tối đa 20 ký tự. Bắt buộc khi bật LAN. |
| `room` | `"default"` | Mã phòng, tối đa 32 ký tự. Chỉ những máy cùng mã mới thấy nhau. |
| `port` | `47231` | Cổng UDP. Giá trị dưới 1024 được đổi về mặc định. |

### `[lines]` câu thoại riêng

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `custom` | `[]` | Danh sách câu nhắc của riêng bạn. Dùng `{ten}` để chèn cách xưng hô. |

## Giọt sang nhà hàng xóm (LAN)

Tính năng này mặc định TẮT. Khi bật, Giọt của những người cùng mạng nội bộ và cùng mã phòng có thể ghé thăm nhau, và menu có thêm "Cả phòng hôm nay" liệt kê số ly của mọi người.

Cách bật: trong `config.toml` đặt `[lan] enabled = true`, điền `nickname`, rồi chọn "Tải lại cấu hình".

**Dữ liệu gửi đi.** Chỉ trong ca làm của ngày làm việc (kể cả nghỉ trưa), mỗi 60 giây một gói UDP broadcast trong mạng nội bộ, gồm: mã phòng, biệt danh, cấp quan hệ, số ly hôm nay, mục tiêu, cảm xúc hiện tại, phụ kiện đang đội, loại cây và giai đoạn cây. Ngoài ca làm và vào ngày không làm việc, app đóng socket, không gửi và không nhận.

**Không bao giờ gửi:** tên máy, tên tài khoản Windows, hay bất kỳ dữ liệu nào ngoài danh sách trên. Hàng xóm vẫn thấy địa chỉ IP nguồn của gói UDP, vì mạng luôn kèm địa chỉ đó.

**Không lưu:** gói nhận từ hàng xóm chỉ nằm trong RAM, không ghi xuống đĩa và không vào log. Tắt LAN là danh sách hàng xóm biến mất ngay.

**Bảo vệ khi nhận:** app chỉ nhận gói đúng định dạng, đúng mã phòng, đến từ địa chỉ mạng riêng (10.x.x.x, 172.16 đến 172.31.x.x, 192.168.x.x), giới hạn tối đa 50 hàng xóm và mỗi nguồn không quá một gói mỗi 20 giây. Gói sai bị bỏ lặng lẽ.

**Tường lửa:** lần bật đầu tiên Windows Firewall có thể hỏi có cho Giọt dùng mạng không. Chỉ cho phép ở mạng riêng (Private), không chọn mạng công cộng (Public).

**Không nên bật khi:**

- Bạn đang dùng Wi-Fi công cộng (quán cà phê, sân bay, khách sạn) hoặc mạng có người lạ.
- Chính sách IT của công ty không cho phần mềm tự broadcast trong mạng. Hãy hỏi IT trước.

**Lưu ý biệt danh:** hai máy trùng biệt danh sẽ không thấy nhau. Mỗi người nên chọn biệt danh riêng.

Nếu mở LAN thất bại, Giọt báo một bong bóng và thử lại sau 5 phút.

## Quyền riêng tư

Giọt không kết nối Internet và không có tài khoản. Mặc định Giọt không gửi dữ liệu đi đâu; chỉ khi bạn bật [LAN](#giọt-sang-nhà-hàng-xóm-lan) mới có gói UDP phát trong mạng nội bộ. Mã nguồn không có code TCP hay HTTP. Dữ liệu nằm trong `%APPDATA%\giot\`, ngoài ra chỉ có một mục khởi động trong registry của tài khoản bạn khi bạn bật "Khởi động cùng Windows".

**Giọt đọc những gì.**

- Mỗi khung hình khi Giọt đang hiện trên màn hình: vị trí con trỏ, trạng thái nút chuột, và vị trí, kích thước, trạng thái của cửa sổ đang active.
- Khi cần để đứng trên nóc cửa sổ hoặc ló ra từ mép cửa sổ (từ cấp 3 trở lên, tối đa 64 cửa sổ): danh sách cửa sổ đang mở, chỉ gồm vị trí, kích thước, thứ tự xếp chồng và trạng thái (hiện, thu nhỏ, phóng to).
- Mỗi 30 giây: thời gian bạn không chạm máy, máy có đang khóa không, và Windows có đang ở chế độ toàn màn hình, trình chiếu hay không làm phiền không.
- Cách bố trí màn hình, độ phóng đại (DPI) và vị trí thanh tác vụ, để đặt Giọt đúng chỗ.
- Chỉ khi `app_reactions` bật (mặc định tắt): tên file chạy của app đang active mỗi khi một lượt nhắc mở ra, ví dụ `code.exe`. Giọt xếp nó vào một nhóm (IDE, bảng tính, họp...) để chọn câu thoại, rồi bỏ tên đi. Không lưu, không ghi log.

**Giọt không bao giờ đọc hay làm:**

- Tiêu đề hoặc nội dung cửa sổ, những gì bạn gõ.
- Hook bàn phím hay chuột toàn cục.
- Kết nối Internet.

**Giọt lưu gì.** `memory.toml` giữ tên gọi, ngày gặp đầu tiên, điểm thân thiết, số ly và lịch sử 30 ngày, trạng thái vườn, tiến độ câu chuyện và các thứ tương tự để Giọt nhớ bạn. Không lưu hàng xóm LAN. `giot.log` chỉ ghi lỗi và sự cố, không ghi tiêu đề cửa sổ, gói LAN, số ly hay cảm xúc.

## Hiệu năng

| Chỉ số | Mục tiêu | Đo được |
|---|---|---|
| CPU khi Giọt đang ẩn | gần 0% | 0% |
| RAM (working set) khi Giọt đang ẩn | dưới 15 MB | 0,9 MB (bộ nhớ riêng 2,8 MB) |
| RAM (working set) khi Giọt đang hiện | không đặt mục tiêu | khoảng 18,5 MB |
| Dung lượng `giot.exe` bản release | dưới 3 MB | 1,9 MB |

Cách đo (bản 0.1.0, Windows 11): chạy `giot.exe --demo-mood happy` và đọc số liệu của tiến trình mỗi giây trong 100 giây bằng `Get-Process` (WorkingSet64, PrivateMemorySize64, TotalProcessorTime). "Đang hiện" là lúc Giọt ở trên màn hình. "Đang ẩn" là 60 giây cuối, sau khi Giọt rút đi và app đã trả lại bộ nhớ. Dung lượng là kích thước file `giot.exe` trong bản phát hành.

## Chế độ demo

Các cờ dòng lệnh để xem trước, chạy từ PowerShell hoặc Command Prompt trong thư mục chứa `giot.exe`:

```powershell
.\giot.exe --demo
```

| Cờ | Tác dụng |
|---|---|
| `--demo` | Lần lượt cả 10 kiểu xuất hiện. Mỗi lượt chờ bạn trả lời (hoặc tự rút sau khoảng 20 giây), 5 giây sau đến lượt kế tiếp. |
| `--demo <tên>` | Chỉ một kiểu xuất hiện. |
| `--demo-story` | Mọi chương truyện. |
| `--demo-level <1-4>` | Xem ở một cấp quan hệ. |
| `--demo-mood <tên>` | Một tâm trạng (`happy`, `neutral`, `sad`, `sulky`, `sleepy`, `dry`) hoặc một biểu cảm. |
| `--demo-garden` | Một vòng đời cây chạy nhanh. |
| `--demo-cast <tên>` | Một nhân vật phụ: `tra_sua`, `cuc_da`, `may_me`, `con_tro`. |
| `--demo-hide` | Trò trốn tìm. |
| `--demo-lan` | Ba hàng xóm giả lập, không dùng mạng. |

Chế độ demo không ghi vào trí nhớ hay cấu hình, không tạo file cấu hình, không đổi cài đặt khởi động cùng Windows, không mở mạng, và chạy được song song với bản đang dùng. Ngoại lệ duy nhất: lỗi dùng sai tham số hoặc sự cố có thể ghi một dòng vào `giot.log`.

## Skin PNG tùy chỉnh

Bạn có thể thay hình Giọt bằng bộ ảnh PNG của riêng mình.

1. Tạo thư mục `%APPDATA%\giot\skins\<tên>\` (thư mục `skins` app không tự tạo).
2. Trong `config.toml` đặt `[character] skin = "<tên>"`, rồi chọn "Tải lại cấu hình".

Nội dung thư mục:

- `skin.toml` gồm `fps`, `anchor = [x, y]` và tùy chọn `logical_height` (16 đến 1000).
- Các file `<trạng thái>_<n>.png` với trạng thái là `peek`, `idle`, `talk`, `happy`, `pout`, `leave`. Số `n` đếm từ 0 liên tục. Bắt buộc có `idle_0.png`.

Giới hạn: mỗi khung tối đa 1024 px mỗi cạnh, tối đa 64 khung mỗi trạng thái, tổng dung lượng giải nén tối đa 64 MiB, `fps` tối đa 60.

Skin lỗi thì Giọt ghi lỗi vào `giot.log` và dùng hình có sẵn. Skin chỉ thay cho Giọt, không thay các nhân vật phụ.

## Gỡ cài đặt

1. Chuột phải icon, bỏ chọn "Khởi động cùng Windows". Làm bước này trước, nếu không Windows sẽ tìm một file không còn tồn tại mỗi lần đăng nhập.
2. Chuột phải icon, chọn "Thoát".
3. Xóa `giot.exe` (hoặc cả thư mục đã giải nén).
4. Nếu không muốn giữ trí nhớ của Giọt, xóa thư mục `%APPDATA%\giot\`.

## Câu hỏi thường gặp

**SmartScreen hiện "Windows đã bảo vệ PC của bạn", có sao không?**
Không sao: SmartScreen cảnh báo mọi app chưa ký số. Chọn "Thông tin khác" (More info) rồi "Vẫn chạy" (Run anyway). Nên kiểm tra checksum trước, xem [Tải về và cài đặt](#tải-về-và-cài-đặt).

**Máy công ty chặn không cho chạy thì làm sao?**
Hỏi bộ phận IT. Đừng cố vượt qua chính sách chặn (AppLocker, WDAC, phần mềm diệt virus) của công ty.

**Tôi không thấy icon ở khay đồng hồ?**
Windows hay giấu icon mới. Bấm mũi tên ^ cạnh đồng hồ để mở các biểu tượng ẩn, tìm icon chiếc ly, rồi kéo nó ra thanh tác vụ để ghim.

**Giọt không xuất hiện?**
Kiểm tra lần lượt: có đang ngoài giờ làm, cuối tuần hoặc nghỉ trưa không (xem `[schedule]`); có đang tạm dừng không (rê chuột lên icon, tooltip sẽ ghi "đang tạm dừng"); có app đang toàn màn hình, trình chiếu hoặc chơi game không; máy có đang khóa hoặc bạn đã rời máy lâu không. Muốn gọi Giọt ngay thì bấm chuột trái vào icon.

**Dùng nhiều màn hình thì Giọt ở đâu?**
Giọt xuất hiện ở màn hình đang có con trỏ chuột lúc bắt đầu, và hỗ trợ DPI khác nhau giữa các màn hình.

**Dữ liệu của tôi nằm đâu?**
Trong `%APPDATA%\giot\`: `config.toml`, `memory.toml`, `skins\` nếu bạn tạo, và `giot.log` nếu có lỗi. Không có gì được gửi đi.

**`memory.toml` bị hỏng?**
App đổi tên file hỏng thành `memory.toml.bad`, báo bằng bong bóng và bắt đầu trí nhớ mới.

**Giọt có làm chậm máy không?**
Khi ẩn Giọt chỉ thức dậy mỗi 30 giây để kiểm tra lịch. Số đo cụ thể ở phần [Hiệu năng](#hiệu-năng).

## Build từ mã nguồn

Cần Rust stable với toolchain `x86_64-pc-windows-msvc` và Visual Studio Build Tools (để có linker MSVC).

```powershell
cargo build --release
```

File chạy nằm ở `target\release\giot.exe`. Manifest per-monitor DPI v2 được nhúng vào exe lúc link (`build.rs`), không cần file đi kèm.

Kiểm tra trước khi gửi thay đổi:

```powershell
cargo clippy --release -- -D warnings
cargo test
```

Các bài test cần một phiên làm việc có màn hình (desktop tương tác). Để xuất ảnh minh họa từ code vẽ của app:

```powershell
$env:GIOT_SHEET_DIR = "<thư mục>"
cargo test --test render_sheet -- --ignored
```

Cấu trúc dự án và các ràng buộc thiết kế nằm trong [docs/arch/architecture.md](docs/arch/architecture.md). Lịch sử thay đổi: [CHANGELOG.md](CHANGELOG.md). Mục lục tài liệu: [docs/index.md](docs/index.md).

## Đóng góp

Issue và pull request đều được chào đón. Trước khi gửi, chạy `cargo clippy --release -- -D warnings` và `cargo test`, và đọc [docs/arch/architecture.md](docs/arch/architecture.md) để biết các ràng buộc thiết kế (không hook toàn cục, không Internet).
