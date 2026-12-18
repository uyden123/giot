<div align="center">

# Giọt

<img src="docs/images/hero.png" alt="Giọt, giọt nước chibi cầm ly nước, với nhiều biểu cảm" width="720">

**Giọt nước chibi sống trên màn hình Windows, nhắc bạn uống nước trong giờ làm.**

[![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?logo=windows&logoColor=white)](https://github.com/uyden123/giot/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-stable-DEA584?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Release](https://img.shields.io/github/v/release/uyden123/giot)](https://github.com/uyden123/giot/releases/latest)

[Tải về](https://github.com/uyden123/giot/releases/latest) · [Hướng dẫn cài đặt](#tải-về-và-cài-đặt) · [Có gì mới ở 0.4.2](#có-gì-mới-ở-042) · [Câu hỏi thường gặp](#câu-hỏi-thường-gặp)

</div>

## Mục lục

- [Giới thiệu](#giới-thiệu)
- [Có gì mới ở 0.4.2](#có-gì-mới-ở-042)
- [Có gì mới ở 0.4.1](#có-gì-mới-ở-041)
- [Có gì mới ở 0.4.0](#có-gì-mới-ở-040)
- [Có gì mới ở 0.3.3](#có-gì-mới-ở-033)
- [Có gì mới ở 0.3.2](#có-gì-mới-ở-032)
- [Có gì mới ở 0.3.1](#có-gì-mới-ở-031)
- [Có gì mới ở 0.3.0](#có-gì-mới-ở-030)
- [Có gì mới ở 0.2.0](#có-gì-mới-ở-020)
- [Hình ảnh](#hình-ảnh)
- [Tải về và cài đặt](#tải-về-và-cài-đặt)
- [Sử dụng](#sử-dụng)
- [Sổ tay của Giọt](#sổ-tay-của-giọt)
- [Trò chơi, sự kiện và bí mật](#trò-chơi-sự-kiện-và-bí-mật)
- [Khu vườn](#khu-vườn)
- [Giọt sương và cửa hàng](#giọt-sương-và-cửa-hàng)
- [Nhà, thú cưng và tập trung](#nhà-thú-cưng-và-tập-trung)
- [Mối quan hệ, câu chuyện và những người bạn](#mối-quan-hệ-câu-chuyện-và-những-người-bạn)
- [Chuyện hay, nhật ký và phản ứng theo máy](#chuyện-hay-nhật-ký-và-phản-ứng-theo-máy)
- [Cấu hình](#cấu-hình)
- [Giọt sang nhà hàng xóm (LAN)](#giọt-sang-nhà-hàng-xóm-lan)
- [Cập nhật tự động](#cập-nhật-tự-động)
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
- Ngoại tuyến theo mặc định: chỉ có một chỗ duy nhất app dùng Internet là việc kiểm tra bản mới tới github.com, và bạn phải tự bấm (hoặc tự bật). Dữ liệu nằm trên máy bạn. Xem [Quyền riêng tư](#quyền-riêng-tư).
- Không có cửa sổ chính. Mọi thứ làm qua icon ở khay, "Sổ tay của Giọt" (bảng nhỏ ở góc phải dưới màn hình) và một file cấu hình `config.toml` có chú thích tiếng Việt.
- Biết điều: tự im lặng khi bạn đang trình chiếu, chơi game, khóa máy, ngoài giờ làm hoặc nghỉ trưa.
- Nhắc theo giờ làm của bạn: ngày làm việc, ca, giờ nghỉ trưa, chu kỳ nhắc và mục tiêu số ly đều chỉnh được.
- Có tính cách: nhiều cách xuất hiện, cảm xúc, một khu vườn, một ngôi nhà nhỏ, trò chơi, một câu chuyện nhiều mùa và nhiều nhân vật phụ.

## Có gì mới ở 0.4.2

Thêm những chỗ Giọt diễn ra thay vì chỉ nói, và nút Lưu trong cài đặt không bị cuộn mất.

| Nhóm | Nội dung |
|---|---|
| Cây chung | Rủ đồng nghiệp trồng chung: Giọt phóng lời mời đi bằng máy bay giấy. Có người vào cây thì vỗ tay, rời cây thì vẫy tay tạm biệt. Việc không làm được (đồng nghiệp offline, cây đủ người) thì Giọt ngó quanh tìm. |
| Sổ tay | Nhiệm vụ mới trong ngày: Giọt ngồi đọc sổ tay một chút. Bắt đầu Pomodoro thì cúi đầu bên cuốn sách, tắt chế độ thú cưng thì vẫy tay. "Giọt tự sắp xếp" ở tab Nhà: Giọt ôm thùng hàng tới nhà. |
| Máy tính | Câu nào về máy cũng có tư thế: pin yếu hay máy chạy lâu thì thở hổn hển, pin đầy thì reo mừng, vào làm sớm thì vẫy chào, nhiều màn hình thì ngó quanh. |
| Cài đặt | Ở tab Cài đặt, nút Lưu và dòng ghi chú phía trên đứng yên ở đầu tab khi cuộn, sửa xong lưu luôn không cần cuộn ngược lên. |

## Có gì mới ở 0.4.1

Giọt diễn ra những gì xảy ra thay vì chỉ nói một câu.

| Nhóm | Nội dung |
|---|---|
| Bị trêu | Gối bay tới bộp vào đầu làm Giọt chóng mặt, bóng nước nổ ướt sũng, lông vũ cù đến cười khúc khích, máy bay giấy lượn tới chạm đầu. Xong mới đến câu thoại và nút [Trêu lại!]. |
| Đi trêu, sang chơi | Giọt lấy đà ném gối, bóng nước, lông vũ hay máy bay ra khỏi màn hình. Sang chỗ đồng nghiệp thì vẫy tay rồi chạy vụt ra mép màn hình, về thì thở hổn hển. |
| Cây chung | Lên giai đoạn mới thì Giọt reo mừng, thu hoạch thì giơ quả hái được ra khoe. |
| Sổ tay | Mặc phụ kiện hay đổi skin: đám mây lấp lánh che Giọt rồi Giọt xoay ra trong bộ mới. Bón phân: Giọt đi tới chậu đổ bao phân. Mở gói sticker: sticker bay tung ra. Mua đồ có túi mua sắm, lưu bộ đồ thì chụp selfie, chậu mới sáng lên, đồ trang trí đến trong thùng hàng. |
| Khác | Xong nhiệm vụ, cây lên khổng lồ, thành tựu mới hay tìm ra trứng: Giọt reo mừng ngay tại chỗ nếu đang trên màn hình. |

## Có gì mới ở 0.4.0

Bản nâng cấp hình ảnh: mọi thứ Giọt vẽ lên màn hình giờ có chung một nguồn sáng, có bóng đổ và có chiều sâu. Ảnh ở phần [Hình ảnh](#hình-ảnh) là của bản này.

| Nhóm | Nội dung |
|---|---|
| Giọt | Trông như nước thật: lõi sáng, phần bụng đậm hơn, ánh nước lăn tăn, viền sáng ở phía có đèn. Tay chân tròn có khối, ly thủy tinh có mặt nước nghiêng theo khi sóng sánh, mắt sâu hơn với hai đốm sáng. |
| Ánh sáng | Mọi thứ cùng một nguồn sáng từ góc trên bên trái và có bóng mềm dưới chân. Màu cảnh đổi theo giờ: buổi sáng mát, chiều vàng ấm, tối xanh dịu; Tết ấm hơn, mùa đông mát hơn. Bong bóng thoại và sổ tay giữ nguyên màu để dễ đọc. |
| Khu vườn | Cây khổng lồ mỗi loài một dáng riêng (tán tròn, ô dù, giàn nho, tầng bonsai, giàn dưa hấu...) và không có hai cây cùng loài nào giống hệt nhau. |
| Nhân vật phụ | Trà Sữa có ly bóng và trân châu óng ánh, Cục Đá trông như băng thật, Mây Mẹ là đám mây bồng có bóng ở đáy. |
| Bong bóng, chữ | Bong bóng thoại bật ra từ đuôi và có bóng mềm, nút nổi lên khi rê chuột. Chữ đậm và dễ đọc hơn. |
| Hiệu ứng | Tim, lấp lánh, sao và xu phát sáng; hạt nảy ra khi xuất hiện; tiếp đất bắn tung giọt nước; mỗi ly nước bắn ra vài giọt. |
| Sổ tay | Hiện đúng món đồ: skin và phụ kiện mặc thử trên một Giọt nhỏ (Giọt vẫy tay khi bạn rê chuột vào), chậu, hạt giống, lọ phân bón, đồ trang trí; món chưa có là bóng xám. Đổi tab có hiệu ứng trượt, giọt sương đếm lên, tab Hàng xóm có tranh khi chưa có ai. |

## Có gì mới ở 0.3.3

| Nhóm | Nội dung |
|---|---|
| Hàng xóm | Trêu, sang chơi, rủ trồng cây hiện bên kia sau vài giây thay vì vài phút. Thứ bạn tự bấm thì Giọt làm ngay. Cả hai bên nên lên 0.3.3. [Chi tiết](#chơi-với-đồng-nghiệp) |
| Cây chung | Trêu của người trồng cây chung không còn bị nuốt. "Rời cây chung" bấm hai lần và rời hẳn. Vào cây đã nhiều mùa không nhận thưởng các mùa cũ. Bấm "Trồng chung!" hai lần không làm mất lượt tưới. |
| Sửa lỗi | Trong cảnh Mèo Mướp, mèo đuổi Giọt (không phải ngược lại). Bấm icon khay khi sổ tay đang mở thì sổ tay đóng hẳn. |

## Có gì mới ở 0.3.2

| Nhóm | Nội dung |
|---|---|
| Sửa lỗi | Trêu, sang chơi và rủ trồng cây chung không hiện bên đồng nghiệp khi họ đang mở sổ tay (hoặc bật chế độ thú cưng, Pomodoro). Cả hai bên cần lên 0.3.2. |
| Hàng xóm | Mục "Gần đây" trong tab Hàng xóm ghi lại những gì đã gửi và nhận kèm giờ. [Chi tiết](#chơi-với-đồng-nghiệp) |

## Có gì mới ở 0.3.1

| Nhóm | Nội dung |
|---|---|
| Khu vườn | Cây ra quả sau khoảng 65 ly (chừng tám ngày làm việc) thay vì 190. Thu hoạch được 20 giọt sương, quả vàng 40. Phân bón chỉnh lại cho vừa. [Chi tiết](#khu-vườn) |
| Cây chung | Đủ 100 lần tưới thì cả nhóm cùng hái, mỗi người được quả và giọt sương, rồi gieo cây mới. [Chi tiết](#chơi-với-đồng-nghiệp) |
| Hàng xóm | Nhiệm vụ trêu đồng nghiệp và cho Giọt sang chơi, 3 thành tựu mới. Bị nhiều người trêu thì Giọt gộp lại hiện một lần, không chen sát giờ nhắc. Đang sang chơi mà tới giờ nhắc thì Giọt chạy về. |
| Sửa lỗi | Tắt LAN thì không còn bị giao nhiệm vụ cần đồng nghiệp mới làm được. |

Danh sách đầy đủ: [CHANGELOG.md](CHANGELOG.md).

## Có gì mới ở 0.3.0

| Nhóm | Nội dung |
|---|---|
| Hàng xóm | Trêu đồng nghiệp (ném gối, té nước, cù lét, máy bay giấy) và bị trêu lại, cho Giọt sang màn hình đồng nghiệp chơi, cùng nhau nuôi một cây chung. Tab mới "Hàng xóm" trong sổ tay. [Chi tiết](#chơi-với-đồng-nghiệp) |
| Khu vườn | Cây vẽ lại thật hơn: lá có gân và sáng tối, tán nhiều lớp lá, quả tròn bóng, đĩa hướng dương xoắn ốc. [Chi tiết](#khu-vườn) |
| Khay đồng hồ | Bấm chuột trái vào icon là mở sổ tay; "Gọi Giọt ra" nằm trong menu. Chuột phải vào tab giọt nước để cất nó đi. [Chi tiết](#icon-ở-khay-đồng-hồ) |
| Sửa lỗi | Tên nhiệm vụ trong sổ tay hiện `{n}` thay vì con số. |

Danh sách đầy đủ: [CHANGELOG.md](CHANGELOG.md).

## Có gì mới ở 0.2.0

| Nhóm | Nội dung |
|---|---|
| Sổ tay | Bảng "Sổ tay của Giọt" với 9 tab, mở bằng cái tab giọt nước ở góc phải dưới. [Chi tiết](#sổ-tay-của-giọt) |
| Chơi | 10 trò chơi nhỏ, 24 sự kiện ngẫu nhiên, 24 kiểu xuất hiện, thêm nhiều cử chỉ chuột, 29 bí mật và 26 thành tựu (0.3.1 thêm 3 thành tựu đồng nghiệp). [Chi tiết](#trò-chơi-sự-kiện-và-bí-mật) |
| Khu vườn | 21 loại cây (có 3 loại bí mật), cây lớn thành khổng lồ, 8 loại phân bón, 30 kiểu chậu. [Chi tiết](#khu-vườn) |
| Phần thưởng | Giọt sương, cửa hàng, skin, phụ kiện, đồ trang trí, sổ sticker 80 hình, nhiệm vụ mỗi ngày và mỗi tuần. [Chi tiết](#giọt-sương-và-cửa-hàng) |
| Đời sống | Ngôi nhà nhỏ, 15 màn biểu diễn, chế độ thú cưng, Pomodoro. [Chi tiết](#nhà-thú-cưng-và-tập-trung) |
| Câu chuyện | 4 nhân vật phụ mới, mùa 2 và mùa 3. [Chi tiết](#mối-quan-hệ-câu-chuyện-và-những-người-bạn) |
| Nội dung | "Bạn có biết?" khoảng 3000 chuyện hay, nhật ký tuần, Giọt nhận xét về máy. [Chi tiết](#chuyện-hay-nhật-ký-và-phản-ứng-theo-máy) |
| LAN | "Kiểm tra LAN", khóa `peers`, kiểm tra tường lửa chỉ đọc. [Chi tiết](#giọt-sang-nhà-hàng-xóm-lan) |
| Cập nhật | Kiểm tra và cập nhật bản mới ngay trong app, kiểm tra SHA-256. [Chi tiết](#cập-nhật-tự-động) |
| Cấu hình | Thêm các mục `[progress]`, `[facts]`, `[house]`, `[pomodoro]`, `[pet]`, `[machine]`, `[ui]`, `[update]` và nhiều khóa mới. [Chi tiết](#cấu-hình) |
| Mượt hơn | Thân Giọt dẻo, chuyển động mượt, số khung hình chỉnh được (`fps`), âm thanh mới khi bật `sound`. |

Danh sách đầy đủ: [CHANGELOG.md](CHANGELOG.md).

## Hình ảnh

Các hình dưới đây do chính app vẽ ra.

Một số biểu cảm của Giọt:

<img src="docs/images/expressions.png" alt="Các biểu cảm của Giọt" width="720">

Giọt và những người bạn: Trà Sữa, Cục Đá, Mây Mẹ và Giọt của đồng nghiệp ghé thăm:

<img src="docs/images/cast.png" alt="Các nhân vật phụ" width="720">

Bốn nhân vật phụ mới: Ông Mặt Trời, Mèo Mướp, Bình Giữ Nhiệt và Bé Hạt Mưa:

<img src="docs/images/cast2.png" alt="Bốn nhân vật phụ mới ở 0.2.0" width="720">

Khu vườn: mỗi ly nước là một lần tưới.

<img src="docs/images/garden.png" alt="Các loại cây trong vườn qua từng giai đoạn" width="720">

Cây lớn thành khổng lồ nếu bạn chưa thu hoạch, mỗi loài một dáng (từ trái sang phải: cây nhỏ đến các giai đoạn khổng lồ, ví dụ táo, nho và bonsai thông):

<img src="docs/images/giant.png" alt="Cây khổng lồ qua các giai đoạn" width="560">

"Sổ tay của Giọt": các tab Trang trí, Vườn và Cửa hàng:

<img src="docs/images/panel.png" alt="Sổ tay của Giọt với các tab Trang trí, Vườn và Cửa hàng" width="720">

40 phụ kiện để Giọt đội, đeo và cầm:

<img src="docs/images/accessories.png" alt="Các phụ kiện của Giọt" width="720">

Ngôi nhà nhỏ của Giọt, ban ngày và ban đêm:

<img src="docs/images/house.png" alt="Ngôi nhà của Giọt ban ngày và ban đêm" width="720">

Bong bóng thoại và các nút trả lời:

<img src="docs/images/bubbles.png" alt="Bong bóng thoại" width="720">

Icon ở khay đồng hồ: ly đầy dần theo số ly hôm nay, có chữ "z" khi ngoài giờ làm.

<img src="docs/images/tray.png" alt="Icon khay ở các kích thước" width="720">

## Tải về và cài đặt

Yêu cầu: Windows 10 hoặc 11, bản 64 bit (x64). Không cần quyền quản trị.

1. Mở trang [Releases](https://github.com/uyden123/giot/releases/latest) và tải `giot-0.4.2-windows-x64.zip` (hoặc chỉ file `giot.exe` nếu bạn không cần `HUONG-DAN.txt`). Nên tải thêm `SHA256SUMS.txt` nếu muốn kiểm tra file.
2. (Tùy chọn) Kiểm tra file tải về có nguyên vẹn không. Mở PowerShell trong thư mục chứa file đã tải rồi chạy:

   ```powershell
   Get-FileHash .\giot-0.4.2-windows-x64.zip -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ```

   Chuỗi `Hash` ở lệnh đầu phải trùng với dòng của file tương ứng ở lệnh sau (không phân biệt chữ hoa, chữ thường). Với `giot.exe` đứng riêng, đổi tên file trong lệnh đầu.
3. Giải nén vào một thư mục cố định, ví dụ `%LOCALAPPDATA%\Programs\Giot`. Trong zip có `giot.exe` và `HUONG-DAN.txt` (hướng dẫn ngắn). Nên để `giot.exe` ở thư mục bạn có quyền ghi, để chức năng [cập nhật tự động](#cập-nhật-tự-động) thay được file.
4. Chạy `giot.exe`. Vì app chưa được ký số (code signing), Windows và trình duyệt có thể cảnh báo, xem phần dưới.
5. Icon chiếc ly hiện ở khay đồng hồ, Giọt ló ra chào và hỏi cách xưng hô.
6. Muốn Giọt chạy cùng Windows: chuột phải icon, chọn "Khởi động cùng Windows".

Nâng cấp từ bản cũ: đang có 0.2.0 trở lên thì bấm "Kiểm tra cập nhật" (tab "Giới thiệu" trong sổ tay hoặc menu khay); từ 0.1.0 thì thay `giot.exe` cũ bằng bản mới. `config.toml` và `memory.toml` cũ dùng tiếp được, khóa mới thiếu thì lấy mặc định.

### Cảnh báo khi tải và khi chạy

App không có chữ ký số nên các cảnh báo sau là bình thường. Chỉ tiếp tục nếu bạn tải từ trang Releases của repo này và checksum khớp.

- Trình duyệt (Edge, Chrome) có thể cảnh báo file ít người tải: chọn giữ lại file (Giữ / Keep).
- Khi chạy lần đầu, SmartScreen hiện "Windows đã bảo vệ PC của bạn" (Windows protected your PC): chọn "Thông tin khác" (More info), rồi "Vẫn chạy" (Run anyway).
- Cách khác để bỏ cảnh báo: chọn file zip, bấm Alt+Enter (hoặc chuột phải, chọn "Thuộc tính" / Properties), ở tab "Chung" (General) tích "Bỏ chặn" (Unblock), bấm OK, rồi mới giải nén.

Nếu máy công ty chặn app (AppLocker, WDAC hoặc phần mềm diệt virus báo chặn file chưa ký): hãy hỏi bộ phận IT, đừng tìm cách vượt qua.

### Lần chạy đầu tiên

App tạo thư mục `%APPDATA%\giot\` chứa `config.toml` (cấu hình, có chú thích tiếng Việt) và `memory.toml` (trí nhớ của Giọt). File `giot.log` chỉ xuất hiện khi app gặp lỗi hoặc có sự kiện LAN cần ghi lại.

## Sử dụng

### Icon ở khay đồng hồ

- Hình chiếc ly: nước dâng lên theo số ly hôm nay. Chữ "z" nhỏ hiện khi ngoài giờ làm.
- Rê chuột lên icon để xem trạng thái, ví dụ "Giọt đang vui — Hôm nay: 3/8 ly" kèm giờ nhắc kế tiếp hoặc "đang tạm dừng".
- Bấm chuột trái: mở "Sổ tay của Giọt", bấm lần nữa để đóng. Muốn gọi Giọt ló ra chào thì chọn "Gọi Giọt ra" trong menu, hoặc mở `giot.exe` lần nữa.
- Bấm chuột phải: mở menu.

Menu được gom thành các nhóm con. Nhóm nào chưa có gì để hiện (ví dụ tắt trò chơi, tắt khu vườn, chưa bật LAN) thì không xuất hiện.

| Mục menu | Tác dụng |
|---|---|
| Uống rồi! (+1) | Nếu Giọt đang hỏi thì trả lời "đã uống". Nếu không thì ghi thêm một ly. |
| Mở sổ tay (N giọt sương) | Mở [Sổ tay của Giọt](#sổ-tay-của-giọt), kèm số giọt sương đang có. |
| Vườn của Giọt | Xem khu vườn. Chỉ hiện khi vườn được bật. |
| Nhiệm vụ hôm nay ▸ | Ba nhiệm vụ trong ngày kèm tiến độ, "Xem thẻ nhiệm vụ" và "Sổ sticker". |
| Giọt ▸ | "Tủ đồ", "Nhà của Giọt", "Biểu diễn đi!" (cả "Giọt chọn" và từng màn đã mở khóa) và "Chế độ thú cưng". |
| Tập trung ▸ | "Bắt đầu tập trung" hoặc "Dừng tập trung", "Vòng tiếp theo", số vòng hôm nay và tổng cộng. |
| Chơi với Giọt ▸ | Các trò chơi đã mở khóa, kèm điểm cao nhất. Chỉ hiện khi `minigames` bật. |
| Kể chuyện hay ▸ | "Bạn có biết?" và "Kể chuyện lại" (nghe lại các chương đã kể, xám đi khi chưa có chương nào). |
| Bộ sưu tập ▸ | "Bí mật đã tìm" và "Thành tựu" kèm tiến độ, rồi danh sách thành tựu. |
| Cả phòng hôm nay ▸ | Danh sách hàng xóm và "Kiểm tra LAN". Chỉ hiện khi LAN đang hoạt động. |
| Tạm dừng 1 giờ | Im lặng một giờ. |
| Tạm dừng hết hôm nay | Im lặng đến ca làm kế tiếp. |
| Khởi động cùng Windows | Bật hoặc tắt chạy cùng Windows. |
| Mở file cấu hình | Mở `config.toml` bằng trình soạn thảo mặc định, nếu không có thì dùng Notepad. |
| Tải lại cấu hình | Đọc lại `config.toml` sau khi sửa. |
| Kiểm tra cập nhật | Xem [Cập nhật tự động](#cập-nhật-tự-động). Khi có bản mới, dòng này đổi tên thành tên bản đó. |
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

Giọt không đọc lịch họp của bạn. Chỉ khi bật `app_reactions`, Giọt nhận ra app đang active thuộc nhóm họp. Ngoài nhắc nước, Giọt còn rủ bạn đứng dậy vận động nếu ngồi liên tục quá `sitting_alert_minutes` phút (mặc định 90, đặt 0 để tắt). Đang chơi trò chơi thì lượt nhắc đến hạn chờ trò kết thúc; đang tập trung thì chờ hết vòng.

### Chơi với Giọt

Giọt chỉ phản ứng với chuột, không đọc bàn phím. Một số thao tác cần cấp quan hệ nhất định.

| Thao tác | Kết quả |
|---|---|
| Bấm vào chiếc ly | Uống nước: trả lời lượt nhắc, hoặc ghi một ly ngoài lượt nhắc. |
| Bấm vào đầu hoặc thân | Giọt phản ứng. Bấm thân liên tục có thể làm Giọt dỗi ở cấp 2 trở lên. |
| Rê chuột qua lại trên đầu | Vuốt ve. Vuốt quá lâu Giọt sẽ phàn nàn. |
| Kéo rồi thả | Cầm Giọt lên. Thả mạnh tay thì Giọt bị tung. Lắc mạnh khi đang kéo cũng có phản ứng. |
| Con trỏ chạm vào bàn tay đang giơ | "Đập tay" khi Giọt đưa tay ra (từ cấp 2). Chạm thật nhanh thì được ôm. |
| Bấm đúp | Giọt xoay vòng hoặc lộn ngược. |
| Lăn con lăn chuột trên Giọt | Giọt phồng lên như bóng bay, và có thể bị "pằng". |
| Bấm ba lần | Phản ứng riêng (từ cấp 1). |
| Giữ chuột trái đứng yên trên thân | Giọt bị ôm chặt (từ cấp 1). |
| Quét nhanh qua Giọt khi không bấm | Giọt phản ứng theo hướng quét (từ cấp 2). |
| Để con trỏ nằm yên trên ly | Giọt mời bạn nhấp một ngụm (từ cấp 1). |
| Vuốt chậm qua thân | Giọt được "mát-xa" (từ cấp 2). |
| Bấm phải hai lần, hoặc giữ chuột phải | Phản ứng riêng (từ cấp 2). |
| Để con trỏ yên trên đầu | Giọt tựa đầu (từ cấp 2). |
| Đưa con trỏ vòng quanh Giọt | Giọt chóng mặt. |
| Để con trỏ nán lại gần | Giọt đỏ mặt. |
| Khi đang kéo: đưa con trỏ vòng tròn, hoặc lắc dọc | Giọt xoay tít hoặc nảy "boing" (từ cấp 3). |
| Bấm lúc Giọt đang bay | Giọt nảy tiếp. |
| Chuột phải vào Giọt | Chọn "Lát nữa" khi câu hỏi có nút đó. Ngoài ra không làm gì. |

Trà Sữa, Cục Đá và Mây Mẹ cũng trả lời khi bạn bấm vào.

## Sổ tay của Giọt

Bảng nhỏ kiểu sổ tay học trò ở góc phải dưới màn hình. Mở bằng chuột trái vào icon ở khay, cái tab giọt nước nhỏ sát mép phải màn hình hoặc "Mở sổ tay" ở menu khay. Không thích cái tab thì bấm chuột phải vào nó để cất đi, bật lại ở menu khay ▸ Giọt ▸ "Tab giọt nước ở mép màn hình" hoặc `[ui] handle`. Đóng bằng nút đóng, phím Esc hoặc bấm ra ngoài. Sổ tay chỉ nhận bàn phím khi bạn mở nó, và trả lại tiêu điểm cho cửa sổ trước khi đóng.

| Tab | Dùng để |
|---|---|
| Túi đồ | Xem và dùng những gì bạn có: hạt giống, phân bón, gói sticker. |
| Trang trí | Đổi skin, đeo phụ kiện theo từng vị trí, lưu tối đa 6 bộ đồ. |
| Vườn | Chọn chậu, hạt giống và phân bón, xem album cây đã thu hoạch và cây khổng lồ cao nhất. |
| Nhà | Sắp đặt đồ trang trí trong nhà, hoặc để "Giọt tự sắp xếp". |
| Cửa hàng | Hàng bán hôm nay, đồ luôn có, đồ chỉ có cách nhận thưởng (kèm cách nhận) và số giọt sương. |
| Nhiệm vụ | Ba nhiệm vụ hôm nay, nhiệm vụ cả tuần và sổ sticker. |
| Thành tựu | Thành tựu và bí mật đã tìm, kèm gợi ý cho cái chưa có. |
| Cài đặt | Sửa các khóa số, bật tắt và giờ giấc của `config.toml`. Khi lưu, các dòng chú thích trong file được giữ nguyên. Khóa dạng danh sách chỉ xem, kèm nút "Mở file cấu hình". |
| Giới thiệu | Phiên bản, kiểm tra và cài bản cập nhật, liên kết. |
| Hàng xóm | Cây chung và những đồng nghiệp đang online: trêu, sang chơi, rủ trồng cây chung. Cần bật LAN. [Chi tiết](#chơi-với-đồng-nghiệp) |

## Trò chơi, sự kiện và bí mật

**Trò chơi nhỏ.** Mở từ menu khay "Chơi với Giọt", không bao giờ tự bắt đầu. Mỗi trò chơi trong một khung nhỏ, Giọt đứng bên cạnh cổ vũ, kéo dài khoảng 20 đến 60 giây. Thoát giữa chừng bằng nút "Thôi" hoặc chuột phải, và không bị tính thắng hay lập kỷ lục. Điểm cao nhất được lưu. Từ cấp 2, Giọt có thể rủ bạn chơi một lần mỗi ngày (tắt bằng `minigame_invites = false`, tắt hẳn bằng `minigames = false`).

| Trò | Ý chính |
|---|---|
| Hứng nước | Dùng ly hứng giọt nước rơi. |
| Bắn bong bóng | Bắn bong bóng, tránh bong bóng nâu của Trà Sữa. |
| Đập Trà Sữa | Đập Trà Sữa thò lên từ năm cái lỗ. |
| Tâng Giọt | Tâng giọt nước rơi cho khỏi chạm đất. |
| Trí nhớ giọt nước | Nhớ và bấm lại dãy màu. |
| Oẳn tù tì | Thắng hai trên ba ván. |
| Đoán ly | Đoán ly có giọt nước sau khi xáo trộn. |
| Phản xạ | Bấm thật nhanh khi chữ hiện ra. |
| Câu cá | Giật cần đúng lúc phao chìm. |
| Đố vui liên hoàn | Năm câu hỏi về nước (từ cấp 2). |

**Sự kiện ngẫu nhiên.** 24 khoảnh khắc ngắn Giọt tự diễn khi ló ra chơi từ cấp 1: bướm, bong bóng xà phòng, máy bay giấy, tung hứng, nhảy múa, ván trượt, câu cá bên thanh tác vụ, mưa và ô, hắt hơi, đọc sách, thiền, bóng bay, đi trên dây, chụp ảnh tự sướng, thả diều, người tuyết, lì xì tuần Tết và nhiều cảnh khác. Một số chỉ có theo mùa. Số lần mỗi ngày chỉnh bằng `ambient_per_day` (mặc định 3, cần `ambient_moments = true`).

**Kiểu xuất hiện.** 24 kiểu xuất hiện, nhiều kiểu mở khóa theo cấp quan hệ. Giọt không dùng cùng một kiểu hai lần liên tiếp.

**Biểu diễn.** 15 màn biểu diễn (đi bộ trăng, ảo thuật, tung hứng, beatbox, múa ba lê, disco...). Gọi từ "Giọt ▸ Biểu diễn đi!", hoặc thỉnh thoảng Giọt tự biểu diễn (tắt bằng `performances = false`). Màn mở khóa dần theo cấp và tiến độ.

**Bí mật và thành tựu.** Có 29 bí mật ẩn (cử chỉ chuột, ngày lễ, mốc giờ, mốc số ly, khoảnh khắc hiếm) và 29 thành tựu. Không có danh sách trước: hãy tự tìm. Xem tiến độ ("Bí mật đã tìm: n/29", "Thành tựu: m/29") ở menu khay "Bộ sưu tập" và tab "Thành tựu" trong sổ tay. Thành tựu chưa đạt hiện gợi ý. Một số thành tựu tặng phụ kiện.

## Khu vườn

Mỗi ly nước tưới cây một lần. Cây lớn qua 7 giai đoạn, từ hạt đến quả (khoảng 65 ly, chừng tám ngày làm việc nếu uống đủ 8 ly), rồi thu hoạch và gieo cây mới. Hôm trước uống chưa được nửa mục tiêu thì cây ủ rũ, uống lại là tươi. Không có gì làm hại cây.

- 21 loại cây, mỗi loại có hình riêng ở mọi giai đoạn. Một số mở khóa theo cấp quan hệ, một số chỉ có theo mùa (như đào ngày Tết). Có 3 loại bí mật, không có trong danh sách ngẫu nhiên: tự tìm cách mở.
- Mỗi cây là duy nhất: số lá, dáng nghiêng, sắc xanh và vị trí quả khác nhau. Thỉnh thoảng cây ra quả vàng, hoặc hoa bảy màu.
- Cây khổng lồ: cây chạm giai đoạn quả mà bạn vẫn tưới đều và chưa thu hoạch sẽ tiếp tục lớn thêm tối đa 6 giai đoạn khổng lồ, mỗi 30 ly một giai đoạn (nhanh hơn với phân bón khổng lồ). Cây chi tiết hơn chứ không chỉ to hơn, và không bao giờ cao quá 80% chiều cao vùng làm việc của màn hình. Thu hoạch cây khổng lồ cho nhiều quả hơn.
- 8 loại phân bón: tăng tốc lớn, đẩy cây lên giai đoạn khổng lồ, hoặc tăng cơ hội quả vàng và hoa bảy màu trong một số ly.
- 30 kiểu chậu, đổi trong tab "Vườn". Chọn hạt cho lần gieo kế tiếp cũng ở đó.
- Chơi với cây: sờ hoặc vuốt lá cho lá rung, búng sâu rệp đi, đón ong, bọ rùa và ốc sên ghé thăm (cứ để yên là chúng ở lại), nhổ cỏ dại bằng cách kéo ra khỏi đất. Cây hướng dương quay đầu theo con trỏ.
- Cỡ chậu chỉnh bằng `[garden] scale` (mặc định 1.6). Bật hoặc tắt cả khu vườn bằng `[garden] enabled`.

## Giọt sương và cửa hàng

Giọt sương là tiền trong app. Kiếm từ: mỗi ly (1), đạt mục tiêu ngày (6), nhiệm vụ (4 mỗi cái, thêm 6 khi xong cả ba, 20 cho nhiệm vụ tuần), chơi và thắng trò chơi, thu hoạch (8, quả vàng 20), mỗi giai đoạn cây khổng lồ (12), tìm bí mật (10), thành tựu (15), mỗi vòng Pomodoro (3), chương truyện (15) và vài nguồn nhỏ khác. Quá 60 giọt sương một ngày thì phần còn lại trả một nửa. Một người dùng đều đặn kiếm khoảng 30 mỗi ngày (ước tính theo bảng thưởng, không phải số đo).

| Thứ | Số lượng | Lấy ở đâu |
|---|---|---|
| Skin Giọt | 21 (1 bản gốc và 20 kiểu màu, chất liệu) | Cửa hàng, thưởng |
| Phụ kiện | 40, ở bốn vị trí: đầu, mặt, cổ, tay | Cửa hàng, thưởng, thành tựu, câu chuyện |
| Chậu cây | 30 | Cửa hàng, thưởng |
| Hạt giống | một loại cho mỗi cây thường | Cửa hàng |
| Phân bón | 8 | Cửa hàng |
| Đồ trang trí nhà | hơn 50 | Cửa hàng, thưởng |
| Sticker | 80 hình trong 10 bộ, bán theo gói | Gói sticker, nhiệm vụ, tự động khi đủ điều kiện |

- Cửa hàng ("Cửa hàng Giọt", tab "Cửa hàng"): một phần hàng luôn có, một phần xoay vòng mỗi ngày (6 món, mỗi món mua một lần trong ngày), một phần chỉ có cách nhận thưởng và được ghi rõ cách nhận.
- Skin đổi màu và họa tiết thân Giọt, mọi tư thế và phụ kiện vẫn dùng được. Skin PNG trong `config.toml` được ưu tiên hơn skin mua.
- Phụ kiện theo mùa vẫn tự đổi (nón ông già Noel 20 đến 26 tháng 12, khăn đỏ quanh Tết, kính râm mùa hè, vương miện khi đạt mục tiêu trước 15:00). Chọn thủ công thì Giọt giữ đồ bạn chọn cho đến khi bạn bấm "Tự chọn theo mùa".
- Nhiệm vụ: mỗi sáng Giọt giao 3 nhiệm vụ từ kho hơn 60 nhiệm vụ, thêm một nhiệm vụ tuần. Xong cả ba thì được tính một "ngày trọn vẹn". Xem ở menu "Nhiệm vụ hôm nay" hoặc tab "Nhiệm vụ". Tắt bằng `[progress] quests = false`.
- Sổ sticker: 80 sticker vẽ bằng code, chia 10 bộ. Sticker mới dán khi đủ điều kiện hoặc rút từ nhiệm vụ. Hoàn thành một bộ có thể mở khóa đồ khác.

## Nhà, thú cưng và tập trung

**Ngôi nhà nhỏ.** Đứng cạnh chậu cây, chỉ hiện cùng chậu cây (tắt bằng `[house] enabled = false`). Hơn 50 món đồ trang trí mở khóa từ thành tựu, thu hoạch, sticker, nhiệm vụ, cửa hàng và câu chuyện: đồ sàn, cây và đèn trên kệ, tranh treo tường, vật dụng ngoài sân. Giọt tự sắp xếp, hoặc bạn tự đặt tối đa 10 món trong tab "Nhà". Thỉnh thoảng Giọt vẫy tay ở cửa sổ hoặc ngủ trưa trong nhà (tắt bằng `[house] occupant = false`). Sau 18:00 và trước 06:00 cửa sổ sáng đèn.

**Chế độ thú cưng.** Một Giọt mini đi dạo, ngồi, ngủ gật và vẫy tay trên thanh tác vụ cả ngày. Bấm vào thì Giọt nhảy lên và đôi khi nói vài câu. Mặc định TẮT. Bật bằng "Giọt ▸ Chế độ thú cưng" hoặc `[pet] enabled = true`. Đây là tính năng duy nhất khiến app phải chạy hoạt ảnh liên tục khi không có gì khác trên màn hình. Chi phí CPU là ước tính, chưa đo: khoảng vài phần trăm của một nhân CPU ở 15 khung hình mỗi giây (mặc định). Giảm `[pet] fps` (5 đến 30) để nhẹ hơn. Giọt mini tự ẩn khi có app toàn màn hình hoặc đang trình chiếu.

**Pomodoro.** "Tập trung ▸ Bắt đầu tập trung": Giọt ngồi đọc sách yên lặng bên mép vùng làm việc, không nói và không phát tiếng. Hết vòng là giờ nghỉ, Giọt nhắc uống nước và duỗi người. Mặc định 25 phút tập trung, nghỉ 5 phút, nghỉ dài 15 phút sau 4 vòng (đổi trong `[pomodoro]`). Lượt nhắc nước đến hạn sẽ chờ tới giờ nghỉ. Phiên tập trung không giữ qua lần khởi động lại, và tự dừng khi máy khóa, có app toàn màn hình hoặc hết ca.

## Mối quan hệ, câu chuyện và những người bạn

- Giọt có 4 cấp quan hệ. Điểm thân thiết chỉ tăng, không bao giờ giảm: uống nước, đạt mục tiêu ngày, vuốt ve, chơi trò chơi, thắng trò trốn tìm và các cột mốc kỷ niệm đều góp điểm.
- Cấp càng cao, Giọt càng có nhiều cách xuất hiện, nhiều hoạt động, nhiều cây trong vườn và nhiều trò: dỗi, trêu, đập tay, đố vui, trốn tìm, chơi trên cửa sổ.
- Giọt có tâm trạng (vui, thong thả, buồn, dỗi, buồn ngủ, khát nước) và nhớ bạn: tên gọi, số ly, chuỗi ngày, các lần gặp. Bạn uống thiếu thì Giọt buồn, và chậu cây trong vườn héo đi.
- Câu chuyện có 3 mùa, 25 chương. Mùa 1 là 9 chương "Hành trình về biển", mở dần theo số ly và cấp quan hệ. Mùa 2 và mùa 3 mở tiếp theo, một số chương cần thêm điều kiện (chuỗi ngày, sticker, một loại cây đã thu hoạch, một nhân vật đã gặp, một thành tựu). Chương nào đã kể có thể nghe lại qua "Kể chuyện hay ▸ Kể chuyện lại". Không tiết lộ thêm ở đây.
- Nhân vật phụ cũ: Trà Sữa, Cục Đá (chỉ xuất hiện vào mùa hè), Mây Mẹ, và Con Trỏ chính là con trỏ chuột của bạn.
- Nhân vật phụ mới (mỗi lần một người, có mùa và cấp quan hệ riêng): Ông Mặt Trời (tháng 6 đến 8, từ cấp 2), Mèo Mướp (từ cấp 2), Bình Giữ Nhiệt (tháng 11 đến 2, từ cấp 3) và Bé Hạt Mưa (tháng 5 đến 10, từ cấp 1). Tắt tất cả nhân vật phụ bằng `side_characters = false`.
- Giọt của đồng nghiệp cũng có thể ghé thăm nếu bật [LAN](#giọt-sang-nhà-hàng-xóm-lan).

## Chuyện hay, nhật ký và phản ứng theo máy

**Bạn có biết?** Giọt kể một chuyện hay trên thẻ giấy, kèm chủ đề, với nút "Hay quá!" và "Kể nữa". Có khoảng 3000 chuyện thuộc 23 chủ đề, đã kiểm chứng nguồn, không lặp lại cho đến khi kể hết. Chủ đề bạn bấm "Hay quá!" nhiều sẽ gặp thường hơn. Giọt tự kể 3 chuyện mỗi ngày làm việc (`[facts] per_day`), hoặc bạn gọi từ "Kể chuyện hay ▸ Bạn có biết?". Bỏ chủ đề không thích bằng `muted_topics` (id chủ đề ở cột đầu của file `assets/facts.tsv` trong mã nguồn).

**Nhật ký tuần.** Chiều thứ Sáu (từ 15:00, hoặc lần ló ra đầu tiên sau giờ đó), mỗi tuần một lần, nếu tuần đó có đủ vài ngày làm việc được ghi nhận, Giọt đưa một tờ nhật ký viết tay: số ly từng ngày, ngày uống nhiều nhất, chuỗi ngày đạt mục tiêu và vài điều vui trong tuần. Tắt bằng `[progress] diary = false`.

**Giọt nhận xét về máy.** Pin yếu hoặc cực yếu (chỉ khi không cắm sạc), cắm sạc, rút sạc, pin đầy, làm việc quá giờ tan ca, bật máy rất sớm, máy chạy lâu không khởi động lại, nhiều màn hình. Mỗi loại tối đa một lần mỗi ngày, cách nhau một khoảng, và chỉ khi Giọt được phép xuất hiện. Giọt không đọc gì cá nhân. Chỉnh hoặc tắt bằng `[machine]`.

## Cấu hình

Chuột phải icon, chọn "Mở file cấu hình", sửa xong chọn "Tải lại cấu hình". File nằm ở `%APPDATA%\giot\config.toml`. Các khóa số và bật tắt cũng sửa được trong tab "Cài đặt" của sổ tay.

- File viết sai: Giọt báo số dòng lỗi bằng bong bóng ở khay, tạm dùng giá trị mặc định trong phiên đó và không ghi đè file của bạn.
- Giá trị ngoài khoảng cho phép được kéo về khoảng gần nhất.
- Xóa `config.toml` thì lần chạy sau Giọt tạo lại bản mặc định. File của bản 0.1.0 dùng tiếp được: khóa thiếu lấy mặc định.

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
| `fps` | 60 | Số khung hình mỗi giây khi Giọt hiện ra, 30 đến 100. Cao hơn thì mượt hơn nhưng tốn CPU hơn. |
| `ambient_per_day` | 3 | Số lần Giọt ló ra chơi mỗi ngày làm việc, 0 đến 8. Cần `ambient_moments = true`. |
| `minigames` | `true` | Cho phép chơi trò chơi nhỏ từ menu "Chơi với Giọt". |
| `minigame_invites` | `true` | Cho phép Giọt tự rủ chơi. Cần `minigames = true`. |
| `performances` | `true` | Giọt thỉnh thoảng biểu diễn, và có menu "Biểu diễn đi!". |

### `[character]` nhân vật

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `skin` | `"giot"` | `"giot"` là Giọt vẽ bằng code, hoặc tên một thư mục skin PNG, xem [Skin PNG tùy chỉnh](#skin-png-tùy-chỉnh). |
| `scale` | `1.0` | Cỡ nhân vật, 0.5 đến 3.0. |
| `entrances` | `"all"` | `"all"` hoặc danh sách id được phép dùng. Danh sách rỗng là tất cả. Id không có thật bị báo lỗi. Id hiện có: `peek_side`, `shy`, `rise_taskbar`, `wave_corner`, `sit_taskbar`, `doze`, `hang_rope`, `parachute`, `window_edge`, `window_ride`, `bounce_in`, `teleport`, `balloon_descent`, `edge_slide`, `vine_swing`, `cloud_beam`, `roll_in`, `drip_down`, `bubble_float`, `paper_boat`, `tumble_in`, `snail_ride`, `cannon_pop`, `kite_glide`. |
| `user_title` | `""` | Cách Giọt xưng hô với bạn, tối đa 20 ký tự. Để trống thì Giọt hỏi ở chương đầu. |
| `side_characters` | `true` | Cho phép nhân vật phụ xuất hiện. |

### `[garden]` khu vườn

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `enabled` | `true` | Bật hoặc tắt khu vườn. |
| `corner` | `"near_clock"` | Vị trí chậu cây: `"near_clock"` (gần đồng hồ) hoặc `"far_from_clock"` (xa đồng hồ). |
| `scale` | `1.6` | Độ lớn của chậu cây, 0.8 đến 2.5, nhân thêm lên cỡ Giọt. |

### `[lan]` mạng nội bộ

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `enabled` | `false` | Bật LAN. Xem [phần LAN](#giọt-sang-nhà-hàng-xóm-lan). |
| `nickname` | `""` | Biệt danh hiển thị cho hàng xóm, tối đa 20 ký tự. Bắt buộc khi bật LAN. |
| `room` | `"default"` | Mã phòng, tối đa 32 ký tự. Chỉ những máy cùng mã mới thấy nhau. |
| `port` | `47231` | Cổng UDP. Giá trị dưới 1024 được đổi về mặc định. |
| `peers` | `[]` | Danh sách IP máy đồng nghiệp, ví dụ `["10.20.3.77", "10.20.3.81"]`, dùng khi mạng chặn broadcast hoặc chia VLAN. Giọt chỉ đọc, không bao giờ ghi vào đây. |

### `[progress]` nhiệm vụ và nhật ký

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `quests` | `true` | Mỗi sáng giao 3 nhiệm vụ nhỏ, xong thì dán sticker và nhận giọt sương. |
| `diary` | `true` | Chiều thứ Sáu đưa tờ nhật ký tuần. |

### `[facts]` chuyện hay

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `enabled` | `true` | Bật "Bạn có biết?". |
| `per_day` | 3 | Số chuyện Giọt tự kể mỗi ngày làm việc, 0 đến 12. |
| `muted_topics` | `[]` | Chủ đề không muốn nghe, ví dụ `["the_thao", "ky_la"]`. |

### `[house]` ngôi nhà

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `enabled` | `true` | Hiện ngôi nhà cạnh chậu cây (chỉ hiện cùng chậu cây). |
| `occupant` | `true` | Thỉnh thoảng Giọt vẫy tay ở cửa sổ hoặc ngủ trưa trong nhà. |

### `[pomodoro]` tập trung

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `focus_minutes` | 25 | Một vòng tập trung, 5 đến 90 phút. |
| `short_break_minutes` | 5 | Nghỉ ngắn, 1 đến 30 phút. |
| `long_break_minutes` | 15 | Nghỉ dài, 5 đến 60 phút. |
| `rounds_before_long` | 4 | Số vòng trước một lần nghỉ dài, 2 đến 8. |
| `auto_next` | `false` | Tự bắt đầu vòng tập trung kế tiếp sau giờ nghỉ. |

### `[pet]` chế độ thú cưng

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `enabled` | `false` | Bật Giọt mini đi dạo trên thanh tác vụ. Tốn CPU hơn, xem [Nhà, thú cưng và tập trung](#nhà-thú-cưng-và-tập-trung). |
| `fps` | 15 | Khung hình mỗi giây của Giọt mini, 5 đến 30. Cũng là tốc độ của Giọt khi bạn dùng Pomodoro. |
| `size` | 0.5 | Cỡ so với Giọt thường, 0.3 đến 1.0. |

### `[machine]` nhận xét về máy

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `reactions` | `true` | Giọt nhận xét về pin, thời gian chạy máy, số màn hình, giờ làm. |
| `battery_low_percent` | 20 | Pin dưới mức này (%) thì Giọt nhắc, 5 đến 50. |
| `long_uptime_hours` | 72 | Máy chạy liên tục quá số giờ này thì Giọt nhắc, 12 đến 720. |
| `many_monitors` | 3 | Từ số màn hình này trở lên Giọt bình luận, 2 đến 8. |

### `[ui]` giao diện

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `handle` | `true` | Cái tab giọt nước nhỏ ở mép phải để mở sổ tay. Chuột phải vào tab cũng tắt được. Tắt thì vẫn mở sổ tay bằng chuột trái vào icon khay. |

### `[update]` cập nhật

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `auto_check` | `false` | Tự kiểm tra bản mới, tối đa mỗi tuần một lần, trong giờ làm. Xem [Cập nhật tự động](#cập-nhật-tự-động). |

### `[lines]` câu thoại riêng

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `custom` | `[]` | Danh sách câu nhắc của riêng bạn. Dùng `{ten}` để chèn cách xưng hô. |

## Giọt sang nhà hàng xóm (LAN)

Tính năng này mặc định TẮT. Khi bật, Giọt của những người cùng mạng nội bộ và cùng mã phòng có thể ghé thăm nhau, và menu "Cả phòng hôm nay" liệt kê số ly của mọi người.

Cách bật: trong `config.toml` đặt `[lan] enabled = true`, điền `nickname`, rồi chọn "Tải lại cấu hình".

**Dữ liệu gửi đi.** Chỉ trong ca làm của ngày làm việc (kể cả nghỉ trưa), mỗi 60 giây một gói UDP trong mạng nội bộ, gồm: mã phòng, biệt danh, cấp quan hệ, số ly hôm nay, mục tiêu, cảm xúc hiện tại, phụ kiện đang đội, loại cây và giai đoạn cây. Gói được phát broadcast qua từng card mạng đang hoạt động, và gửi thẳng tới từng IP bạn liệt kê trong `peers`. Phụ kiện mới của 0.2.0 không được gửi đi, để máy dùng bản cũ không gặp tên lạ. Ngoài ca làm và vào ngày không làm việc, app đóng socket, không gửi và không nhận.

**Không bao giờ gửi:** tên máy, tên tài khoản Windows, hay bất kỳ dữ liệu nào ngoài danh sách trên. Hàng xóm vẫn thấy địa chỉ IP nguồn của gói UDP, vì mạng luôn kèm địa chỉ đó.

**Không lưu:** gói nhận từ hàng xóm chỉ nằm trong RAM, không ghi xuống đĩa và không vào log. Tắt LAN là danh sách hàng xóm biến mất ngay. Ngoại lệ duy nhất là cây chung bạn đã đồng ý trồng: biệt danh các thành viên và số lần tưới của từng người được lưu trong `memory.json` cho tới khi bạn bấm "Rời cây chung". Sau khi rời chỉ còn lại biệt danh người trồng cây đó, để Giọt không tự vào lại.

**Bảo vệ khi nhận:** app chỉ nhận gói đúng định dạng, đúng mã phòng, đến từ một địa chỉ thuộc mạng nội bộ (10.x.x.x, 172.16 đến 172.31.x.x, 192.168.x.x, 100.64.0.0/10, 169.254.x.x, hoặc cùng mạng con với một card mạng của chính máy bạn), giới hạn tối đa 50 hàng xóm và mỗi nguồn không quá một gói mỗi 20 giây. Gói sai bị bỏ lặng lẽ. Địa chỉ trong `peers` vẫn phải qua mọi bước kiểm tra này.

**Không nên bật khi:**

- Bạn đang dùng Wi-Fi công cộng (quán cà phê, sân bay, khách sạn) hoặc mạng có người lạ.
- Chính sách IT của công ty không cho phần mềm tự broadcast trong mạng. Hãy hỏi IT trước.

**Lưu ý biệt danh:** hai máy trùng biệt danh sẽ không thấy nhau. Mỗi người nên chọn biệt danh riêng.

### Chơi với đồng nghiệp

Từ 0.3.0, khi LAN đang bật và trong giờ làm, tab "Hàng xóm" trong sổ tay (và menu khay ▸ "Cả phòng hôm nay" ▸ tên một người) cho bạn:

- **Trêu:** ném gối, té nước, cù lét hoặc phi máy bay giấy. Giọt bên máy kia hiện ra phản ứng, người đó có thể bấm "Trêu lại!". Mỗi người một lần trêu mỗi hai phút. Thỉnh thoảng (tối đa mỗi ngày một lần) Giọt tự lén đi trêu ai đó rồi kể bạn nghe; tắt cùng với `ambient_moments`.
- **Sang chơi:** Giọt của bạn vẫy tay đi sang màn hình đồng nghiệp (mang màu và phụ kiện của bạn), chừng mười phút sau về kể chuyện.
- **Cây chung:** rủ một đồng nghiệp, người đó bấm "Trồng chung!" là cả hai cùng nuôi một cây (tối đa 6 người). Mỗi ly nước của bất kỳ ai là một lần tưới. Đủ 100 lần tưới thì cây chín: mọi người cùng hái, mỗi người được một quả vào giỏ và giọt sương, rồi cả nhóm gieo cây mới. Xem cây, mùa, giai đoạn và phần tưới của từng người ở tab "Hàng xóm". Đổi nickname vẫn tưới tiếp được, phần tưới dưới tên cũ vẫn giữ. Vào một cây đã có mùa hái trước thì chỉ được phần từ mùa đang trồng. "Rời cây chung" cần bấm hai lần cho chắc.
- **Nhiệm vụ và thành tựu:** khi bật LAN, Giọt có thể giao việc trêu đồng nghiệp hay cho Giọt sang chơi (thưởng sticker bộ Bạn bè), và có thêm 3 thành tựu cho người hay trêu, hay sang chơi và người hái cây chung. Tắt LAN thì không bao giờ nhận những việc cần đồng nghiệp.

Hàng xóm nhận được sau vài giây (máy bên kia còn bản 0.3.2 trở về trước thì tới nửa phút). Mục "Gần đây" trong tab Hàng xóm ghi lại những gì đã gửi và nhận kèm giờ, kể cả khi Giọt chưa kịp hiện ra. Gói trêu chọc chỉ chấp nhận từ người đang online cùng phòng, mỗi người tối đa tám gói mỗi mười phút (gói cập nhật cây chung không tính). Bị nhiều người trêu cùng lúc thì Giọt gộp lại hiện một lần, và chỉ đợi nếu còn dưới một phút là tới giờ nhắc uống nước. Thứ bạn tự bấm thì Giọt làm ngay, đang bận thì làm ngay khi xong việc đang dở. Đang sang chơi mà tới giờ nhắc thì Giọt chạy về nhắc bạn trước. Đồng nghiệp còn dùng 0.2.0 vẫn thấy bạn như cũ, chỉ không nhận được trêu và cây chung.

### Kiểm tra LAN

Khi LAN đang bật, mở menu khay, chọn "Cả phòng hôm nay ▸ Kiểm tra LAN". Hộp thoại cho biết socket đang mở hay đóng (và lý do), kết quả kiểm tra tường lửa, từng card mạng đã gửi và nghe được bao nhiêu gói, số gói nhận, nhận được và bị loại theo từng lý do, số hàng xóm, lỗi gần nhất và đường dẫn `giot.exe`. Hộp thoại cũng nêu nguyên nhân có khả năng nhất. Bấm Ctrl+C trong hộp thoại để chép toàn bộ nội dung, tiện gửi cho IT.

Việc kiểm tra tường lửa chỉ đọc: Giọt không bao giờ tự tạo hay sửa luật tường lửa, và không cần quyền quản trị. Nếu sau 10 phút trong ca làm mà không thấy ai, Giọt báo một bong bóng mỗi ngày chỉ về "Kiểm tra LAN".

### Mạng "Public" và tường lửa

Nhiều laptop công ty xếp mạng văn phòng vào loại Public. Ở loại này Windows chặn gói đến theo mặc định, nên bạn gửi được nhưng không nhận được gì. Cách xử lý:

1. Lần bật đầu tiên Windows Firewall có thể hỏi có cho Giọt dùng mạng không. Chỉ cho phép ở mạng riêng (Private), không chọn mạng công cộng (Public).
2. Nếu mạng đang là Public và bạn tin mạng đó: đổi sang Private trong Cài đặt > Mạng (Settings > Network). Với mạng công ty có chính sách riêng, hãy hỏi IT.
3. Hoặc, thay vì đổi loại mạng, mở PowerShell bằng quyền quản trị và chạy lệnh sau (thay đường dẫn và cổng nếu khác). Lệnh chỉ cho `giot.exe` nhận UDP từ cùng mạng con, ở mạng Domain và Private. "Kiểm tra LAN" in sẵn lệnh này với đúng đường dẫn của bạn.

   ```powershell
   New-NetFirewallRule -DisplayName "Giot LAN" -Direction Inbound -Program "C:\Giot\giot.exe" -Protocol UDP -LocalPort 47231 -RemoteAddress LocalSubnet -Profile Domain,Private -Action Allow
   ```
4. Chọn lại "Kiểm tra LAN" để xác nhận.

### Vì sao không thấy đồng nghiệp?

| Nguyên nhân | Cách kiểm tra hoặc xử lý |
|---|---|
| Hai bên chưa cùng bật LAN, hoặc một bên thiếu `nickname` | Cả hai đặt `[lan] enabled = true` và có biệt danh. |
| Ngoài ca làm, hoặc ngày không làm việc | App đóng socket ngoài ca làm. Cả hai máy cần đang trong ca của mình. |
| Khác mã phòng hoặc khác cổng | `room` và `port` phải giống nhau trên mọi máy. |
| Trùng biệt danh | Mỗi người một biệt danh riêng. |
| Khác mạng con hoặc chia VLAN, mạng chặn broadcast | Nhập IP của nhau vào `peers` ở mỗi máy. |
| Mạng đang là Public, hoặc tường lửa chưa cho `giot.exe` nhận UDP | Làm theo mục trên. Chính sách nhóm (Group Policy) của công ty có thể ghi đè luật cục bộ: hỏi IT. |
| VPN hoặc nhiều card mạng | Giọt đọc lại danh sách card mạng mỗi lượt kiểm tra, nên đổi Wi-Fi, dock hay VPN được tự cập nhật. Dùng "Kiểm tra LAN" để xem card nào gửi và nghe được. |

Nếu mở LAN thất bại, Giọt báo một bong bóng và thử lại sau 5 phút. File `giot.log` chỉ ghi các sự kiện (mở socket, lỗi bind, kết quả tường lửa, lỗi gửi đầu tiên, thông báo im lặng lâu và dòng đóng kèm số đếm), không ghi từng gói và không ghi địa chỉ hay biệt danh của máy khác.

## Cập nhật tự động

Việc kiểm tra bản mới là chỗ duy nhất app kết nối Internet, và chỉ tới github.com. Mặc định bạn tự bấm "Kiểm tra cập nhật" (menu khay hoặc tab "Giới thiệu" trong sổ tay). Muốn app tự kiểm tra, đặt `[update] auto_check = true`: tối đa mỗi tuần một lần, trong giờ làm.

Cách hoạt động:

1. App tải `SHA256SUMS.txt` của bản phát hành mới nhất trên github.com và so phiên bản trong tên file với phiên bản đang chạy. Gói gửi đi chỉ là một yêu cầu HTTPS bình thường, không kèm mã nhận dạng, phiên bản hay số liệu nào của bạn.
2. Nếu có bản mới, Giọt báo một lần mỗi lần chạy, và dòng menu "Kiểm tra cập nhật" đổi thành tên bản mới. Tab "Giới thiệu" trong sổ tay hiện trạng thái: đang kiểm tra, có bản mới, đang tải, sẵn sàng cài, hoặc lỗi.
3. App tải `giot.exe` của bản đó, kiểm tra SHA-256 với giá trị trong `SHA256SUMS.txt`, rồi lưu thành `giot.new.exe` cạnh file đang chạy.
4. Chỉ khi bạn xác nhận trong sổ tay, app mới đổi tên `giot.exe` đang chạy thành `giot.old.exe`, đưa `giot.new.exe` vào chỗ cũ, khởi động bản mới rồi thoát. Lần chạy kế tiếp xóa `giot.old.exe`.

An toàn: file tải về sai checksum thì bị bỏ. Mọi bước lỗi (mạng, checksum, không ghi được file) đều giữ nguyên `giot.exe` hiện tại, thao tác đổi tên dở dang được hoàn lại và Giọt nói rõ lý do. Chỉ chấp nhận chuyển hướng tới github.com và máy chủ tệp của GitHub qua HTTPS. App không bao giờ tự cài mà không hỏi bạn.

## Quyền riêng tư

Giọt không có tài khoản và mặc định không kết nối Internet. Chỗ duy nhất app dùng Internet là [kiểm tra cập nhật](#cập-nhật-tự-động): chỉ tới github.com, tự bấm là mặc định, tự kiểm tra hằng tuần là tùy chọn bạn phải bật (`[update] auto_check`), và không gửi gì ngoài chính yêu cầu tải file. Ngoài ra, chỉ khi bạn bật [LAN](#giọt-sang-nhà-hàng-xóm-lan) mới có gói UDP phát trong mạng nội bộ. Dữ liệu nằm trong `%APPDATA%\giot\`, ngoài ra chỉ có một mục khởi động trong registry của tài khoản bạn khi bạn bật "Khởi động cùng Windows".

**Giọt đọc những gì.**

- Mỗi khung hình khi Giọt đang hiện trên màn hình: vị trí con trỏ, trạng thái nút chuột, và vị trí, kích thước, trạng thái của cửa sổ đang active.
- Khi cần để đứng trên nóc cửa sổ hoặc ló ra từ mép cửa sổ (từ cấp 3 trở lên, tối đa 64 cửa sổ): danh sách cửa sổ đang mở, chỉ gồm vị trí, kích thước, thứ tự xếp chồng và trạng thái (hiện, thu nhỏ, phóng to).
- Mỗi 30 giây: thời gian bạn không chạm máy, máy có đang khóa không, và Windows có đang ở chế độ toàn màn hình, trình chiếu hay không làm phiền không.
- Cách bố trí màn hình, độ phóng đại (DPI) và vị trí thanh tác vụ, để đặt Giọt đúng chỗ.
- Tình trạng máy (khi `[machine] reactions` bật): phần trăm pin và có cắm sạc không, thời gian máy đã chạy, số màn hình. Không đọc gì cá nhân.
- Danh sách card mạng đang hoạt động (chỉ khi bật LAN) và trạng thái tường lửa (đọc, không ghi).
- Chỉ khi `app_reactions` bật (mặc định tắt): tên file chạy của app đang active mỗi khi một lượt nhắc mở ra, ví dụ `code.exe`. Giọt xếp nó vào một nhóm (IDE, bảng tính, họp...) để chọn câu thoại, rồi bỏ tên đi. Không lưu, không ghi log.

**Giọt không bao giờ đọc hay làm:**

- Tiêu đề hoặc nội dung cửa sổ, những gì bạn gõ.
- Hook bàn phím hay chuột toàn cục.
- Kết nối Internet nào khác ngoài việc kiểm tra cập nhật tới github.com ở trên.

**Giọt lưu gì.** `memory.toml` giữ tên gọi, ngày gặp đầu tiên, điểm thân thiết, số ly và lịch sử 30 ngày, trạng thái vườn, giọt sương, đồ đã có, sticker, tiến độ nhiệm vụ và câu chuyện, điểm cao trò chơi, bí mật và thành tựu đã đạt, và các thứ tương tự để Giọt nhớ bạn. Không lưu hàng xóm LAN. `giot.log` chỉ ghi lỗi và sự cố, không ghi tiêu đề cửa sổ, gói LAN, số ly hay cảm xúc.

## Hiệu năng

| Chỉ số | Mục tiêu | Đo được |
|---|---|---|
| CPU khi Giọt đang ẩn | gần 0% | 0% |
| RAM (working set) khi Giọt đang ẩn | dưới 15 MB | 0,9 MB (bộ nhớ riêng 4,9 MB) |
| RAM (working set) khi Giọt đang hiện | không đặt mục tiêu | khoảng 21 MB |
| CPU khi Giọt đang hiện | không đặt mục tiêu | trung bình 2,3%, cao nhất 4,5% tổng CPU (máy 12 luồng) |
| Dung lượng `giot.exe` bản release | không đặt mục tiêu | 3,8 MB |

Cách đo (bản 0.2.0, Windows 11): chạy `giot.exe --demo-mood happy` và đọc số liệu của tiến trình mỗi giây trong 100 giây bằng `Get-Process` (WorkingSet64, PrivateMemorySize64, TotalProcessorTime). "Đang hiện" là lúc Giọt ở trên màn hình. "Đang ẩn" là 60 giây cuối, sau khi Giọt rút đi và app đã trả lại bộ nhớ. Dung lượng là kích thước file `giot.exe` trong bản phát hành.

Các số trên không gồm chế độ thú cưng. Chế độ thú cưng (mặc định tắt) giữ hoạt ảnh chạy liên tục nên tốn thêm CPU: ước tính vài phần trăm của một nhân ở 15 khung hình mỗi giây, chưa đo. `fps` trong `[behavior]` càng cao thì lúc Giọt hiện ra càng mượt và càng tốn CPU.

Bảng trên đo trên bản 0.2.0 và chưa đo lại. Từ 0.4.0, mỗi khung hình vẽ Giọt và bong bóng thoại tốn khoảng 1,5 đến 1,7 lần so với 0.3.3, còn cây khổng lồ thì nhẹ hơn (đo từng hình vẽ bằng `cargo test --release --test draw_cost -- --ignored --nocapture`).

## Chế độ demo

Các cờ dòng lệnh để xem trước, chạy từ PowerShell hoặc Command Prompt trong thư mục chứa `giot.exe`:

```powershell
.\giot.exe --demo
```

| Cờ | Tác dụng |
|---|---|
| `--demo` | Lần lượt cả 24 kiểu xuất hiện. Mỗi lượt chờ bạn trả lời (hoặc tự rút sau khoảng 20 giây), 5 giây sau đến lượt kế tiếp. |
| `--demo <tên>` | Chỉ một kiểu xuất hiện, ví dụ `--demo hang_rope`. Danh sách id ở bảng `entrances` trong [Cấu hình](#cấu-hình). |
| `--demo-story` | Mọi chương truyện. |
| `--demo-level <1-4>` | Xem ở một cấp quan hệ. |
| `--demo-mood <tên>` | Một tâm trạng (`happy`, `neutral`, `sad`, `sulky`, `sleepy`, `dry`) hoặc một biểu cảm. |
| `--demo-garden` | Một vòng đời cây chạy nhanh. |
| `--demo-cast <tên>` | Một nhân vật phụ: `tra_sua`, `cuc_da`, `may_me`, `con_tro`. |
| `--demo-hide` | Trò trốn tìm. |
| `--demo-lan` | Ba hàng xóm giả lập, không dùng mạng. |
| `--demo-game <id>` | Một trò chơi nhỏ, không ghi điểm. Id: `catch_drops`, `bubble_pop`, `whack_tra_sua`, `keepy_uppy`, `memory_drops`, `rock_paper_scissors`, `cup_shuffle`, `reflex`, `fishing`, `quiz_run`. |
| `--demo-event <id>` | Một sự kiện ngẫu nhiên, không ghi nhận. Id ví dụ: `butterfly_chase`, `soap_bubbles`, `paper_plane`, `juggle`, `skateboard`, `fishing`, `selfie`, `kite`, `snowman`, `li_xi`. |
| `--demo-egg <id>` | Một cảnh bí mật, không ghi nhận. Chỉ dành cho người đã biết id (có ở `docs/arch/architecture.md`), vì dùng sẽ lộ bí mật. |

Chế độ demo không ghi vào trí nhớ hay cấu hình, không tạo file cấu hình, không đổi cài đặt khởi động cùng Windows, không mở mạng, và chạy được song song với bản đang dùng. Ngoại lệ duy nhất: lỗi dùng sai tham số hoặc sự cố có thể ghi một dòng vào `giot.log`. Gõ sai cờ thì app vẫn chạy `--demo` chứ không chạy thường, để không ghi gì.

## Skin PNG tùy chỉnh

Bạn có thể thay hình Giọt bằng bộ ảnh PNG của riêng mình. Ngoài ra còn 20 skin màu mua bằng giọt sương trong [cửa hàng](#giọt-sương-và-cửa-hàng), không cần file nào.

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
3. Xóa `giot.exe` (hoặc cả thư mục đã giải nén). Nếu từng cập nhật trong app và còn sót `giot.old.exe` hoặc `giot.new.exe` cạnh file đó, xóa luôn.
4. Nếu không muốn giữ trí nhớ của Giọt, xóa thư mục `%APPDATA%\giot\`.

## Câu hỏi thường gặp

**SmartScreen hiện "Windows đã bảo vệ PC của bạn", có sao không?**
Không sao: SmartScreen cảnh báo mọi app chưa ký số. Chọn "Thông tin khác" (More info) rồi "Vẫn chạy" (Run anyway). Nên kiểm tra checksum trước, xem [Tải về và cài đặt](#tải-về-và-cài-đặt).

**Máy công ty chặn không cho chạy thì làm sao?**
Hỏi bộ phận IT. Đừng cố vượt qua chính sách chặn (AppLocker, WDAC, phần mềm diệt virus) của công ty.

**Tôi không thấy icon ở khay đồng hồ?**
Windows hay giấu icon mới. Bấm mũi tên ^ cạnh đồng hồ để mở các biểu tượng ẩn, tìm icon chiếc ly, rồi kéo nó ra thanh tác vụ để ghim.

**Giọt không xuất hiện?**
Kiểm tra lần lượt: có đang ngoài giờ làm, cuối tuần hoặc nghỉ trưa không (xem `[schedule]`); có đang tạm dừng không (rê chuột lên icon, tooltip sẽ ghi "đang tạm dừng"); có app đang toàn màn hình, trình chiếu hoặc chơi game không; máy có đang khóa hoặc bạn đã rời máy lâu không. Muốn gọi Giọt ngay thì chọn "Gọi Giọt ra" trong menu khay.

**Cái tab giọt nước ở góc phải dưới là gì, tắt được không?**
Đó là nút mở "Sổ tay của Giọt". Bấm chuột phải vào nó (hoặc đặt `[ui] handle = false`) để ẩn. Sổ tay vẫn mở được bằng chuột trái vào icon khay.

**Làm sao tìm thấy các bí mật và thành tựu?**
Không có danh sách trước. Menu khay "Bộ sưu tập" và tab "Thành tựu" cho biết tiến độ và gợi ý. Giọt chỉ phản ứng với chuột và lịch, không đọc bàn phím.

**Giọt có tự cập nhật không?**
Không tự cài. Mặc định bạn bấm "Kiểm tra cập nhật" mới có kiểm tra, và chỉ khi bạn xác nhận mới tải và thay file. Xem [Cập nhật tự động](#cập-nhật-tự-động).

**Không thấy đồng nghiệp trong "Cả phòng hôm nay"?**
Chọn "Kiểm tra LAN" trong chính menu đó và xem [Vì sao không thấy đồng nghiệp?](#vì-sao-không-thấy-đồng-nghiệp).

**Dùng nhiều màn hình thì Giọt ở đâu?**
Giọt xuất hiện ở màn hình đang có con trỏ chuột lúc bắt đầu, và hỗ trợ DPI khác nhau giữa các màn hình.

**Dữ liệu của tôi nằm đâu?**
Trong `%APPDATA%\giot\`: `config.toml`, `memory.toml`, `skins\` nếu bạn tạo, và `giot.log` nếu có lỗi. Không có gì được gửi đi, trừ khi bạn bật LAN (UDP trong mạng nội bộ) hoặc kiểm tra cập nhật (chỉ tải file từ github.com).

**`memory.toml` bị hỏng?**
App đổi tên file hỏng thành `memory.toml.bad`, báo bằng bong bóng và bắt đầu trí nhớ mới.

**Giọt có làm chậm máy không?**
Khi ẩn Giọt chỉ thức dậy mỗi 30 giây để kiểm tra lịch. Chế độ thú cưng là ngoại lệ vì chạy hoạt ảnh liên tục (mặc định tắt). Số đo cụ thể ở phần [Hiệu năng](#hiệu-năng).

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

Issue và pull request đều được chào đón. Trước khi gửi, chạy `cargo clippy --release -- -D warnings` và `cargo test`, và đọc [docs/arch/architecture.md](docs/arch/architecture.md) để biết các ràng buộc thiết kế (không hook toàn cục, chỉ một chỗ dùng Internet là kiểm tra cập nhật tới github.com).
