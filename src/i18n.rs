//! User interface text in English and Vietnamese.
//! Each line: key | English | Vietnamese. An empty English field means "the key, capitalised".

use std::collections::HashMap;
use std::sync::OnceLock;

pub const DEFAULT_LANGUAGE: &str = "vi";

pub fn preset_name(lang: &str, name: &str) -> String {
    let key = match name {
        "Images" => "preset images",
        "Audio / Music" => "preset audio",
        "Video" => "preset video",
        "Documents" => "preset documents",
        "Archive" => "preset archive",
        _ => return name.to_owned(),
    };
    tr(lang, key)
}

const TABLE: &str = r#"
a list of all duplicate files found in the scan|A list of all duplicate files found in the scan|Danh sách tất cả tệp trùng lặp tìm thấy
a list of all files found in the scan|A list of all remaining files found in the scan|Danh sách các tệp còn lại tìm thấy
about||Giới thiệu
about blurb|Finds duplicate files by content, name, size, date, image, audio and video, and helps you mark and remove the extra copies safely.|Tìm tệp trùng lặp theo nội dung, tên, kích thước, ngày, hình ảnh, âm thanh và video, rồi giúp bạn đánh dấu và xoá bản thừa một cách an toàn.
about to copy n files|About to copy {n} file(s). Are you sure?|Sắp sao chép {n} tệp. Bạn chắc chắn chứ?
about to delete n files|About to delete {n} file(s). Are you sure?|Sắp xoá {n} tệp. Bạn chắc chắn chứ?
about to link n files|About to link {n} file(s). Are you sure?|Sắp liên kết {n} tệp. Bạn chắc chắn chứ?
about to move n files|About to move {n} file(s). Are you sure?|Sắp di chuyển {n} tệp. Bạn chắc chắn chứ?
about to rename n files|About to rename {n} file(s). Are you sure?|Sắp đổi tên {n} tệp. Bạn chắc chắn chứ?
add||Thêm
add folder|Add folder|Thêm thư mục
add folders to search here|Add folders to search here|Thêm thư mục cần quét vào đây
add selected files to ignore list|Add selected files to the ignore list|Thêm tệp đã chọn vào danh sách bỏ qua
add this folder to ignore list|Add this folder to the ignore list|Thêm thư mục này vào danh sách bỏ qua
advanced search options|Advanced folder search options|Tuỳ chọn tìm kiếm nâng cao
advanced settings|Advanced settings|Cài đặt nâng cao
album||Album
all but one file in each group|All but one file in each group|Tất cả trừ một tệp trong mỗi nhóm
all but one folder in each group|All but one folder in each group|Tất cả trừ một thư mục trong mỗi nhóm
all but one in the same group and folder|All but one in the same group and folder|Tất cả trừ một tệp trong cùng nhóm và thư mục
all but one matching set|All but one matching set in each group|Tất cả trừ một bộ khớp trong mỗi nhóm
all files|All file extensions|Mọi phần mở rộng tệp
also preserve files elsewhere|Also preserve (unmark) files elsewhere|Đồng thời giữ lại (bỏ đánh dấu) tệp ở nơi khác
also preserve files in this folder|Also preserve (unmark) files in this folder|Đồng thời giữ lại (bỏ đánh dấu) tệp trong thư mục này
alternate group shading|Alternate group shading|Tô màu xen kẽ theo nhóm
alternate row shading|Alternate row shading|Tô màu xen kẽ theo dòng
always remember that data should be backed up regularly|Always remember that data should be backed up regularly. We take no liability for data lost through use or misuse of this software.|Hãy luôn sao lưu dữ liệu thường xuyên. Chúng tôi không chịu trách nhiệm cho dữ liệu bị mất do sử dụng phần mềm này.
always sort by group first|Grouped list (always sort by group first)|Danh sách theo nhóm (luôn sắp theo nhóm trước)
and||và
any date|Any date|Mọi ngày
any resolution|Any dimensions|Mọi kích thước ảnh
any size|Any file size|Mọi kích thước tệp
apply exclusions to folder names too|Apply exclusions to folder names too|Áp dụng loại trừ cho cả tên thư mục
are you sure|Are you sure?|Bạn chắc chắn chứ?
are you sure you want to cancel the scan|A scan is running. Cancel it before exiting.|Đang quét. Hãy huỷ quét trước khi thoát.
are you sure you want to exit|Are you sure you want to exit?|Bạn có chắc muốn thoát?
artist||Nghệ sĩ
audio match settings|Audio match settings|Cách so âm thanh
audio mode|Audio mode|Chế độ âm thanh
audio tags|Audio tags|Thẻ âm thanh
automatically hide single file duplicate groups|Automatically hide duplicate groups when one file remaining|Tự ẩn nhóm trùng khi chỉ còn một tệp
automatically mark subfolders on click|Automatically mark subfolders on checkbox click|Tự đánh dấu thư mục con khi bấm ô chọn
available folders|Available folders|Thư mục có sẵn
between||Trong khoảng
browse|Browse...|Duyệt...
cache cleared|Cache cleared|Đã xoá bộ nhớ đệm
calculating hashes|Calculating hashes|Đang tính mã băm
calculating image metrics|Calculating image metrics|Đang phân tích hình ảnh
camera raw image support|Include camera RAW files|Bao gồm tệp RAW của máy ảnh
cancel||Huỷ
case sensitive|Is case sensitive|Phân biệt hoa thường
check for issues|Check for issues first|Kiểm tra sự cố trước
clear cache|Clear cache|Xoá bộ nhớ đệm
clear filters|Clear filters|Xoá bộ lọc
clear list|Clear list|Xoá danh sách
close match|Close match|Khớp gần
column name|Column name|Tên cột
confirm on exit|Confirm on exit|Hỏi lại khi thoát
contains||chứa
content comparison type|Content comparison type|Kiểu so sánh nội dung
copy||Sao chép
copy data|Copy data|Sao chép dữ liệu
copy files|Copy files|Sao chép tệp
copy to clipboard|Copy folder/file name(s) to the Clipboard|Sao chép tên tệp/thư mục vào bộ nhớ tạm
count hardlinks in file|Count hard-links on file (Slow)|Đếm liên kết cứng của tệp (chậm)
create batch file using marked files|Create a batch file using marked files|Tạo tệp lệnh (batch) từ các tệp đã đánh dấu
create hard-links|Create Hard-links|Tạo liên kết cứng
create shortcuts|Create Windows shortcuts|Tạo lối tắt Windows
create subfolders|Create subfolders - reproduce the source folder tree at the destination|Tạo thư mục con - giữ nguyên cây thư mục nguồn tại đích
create subfolders based on file metadata|Create subfolders - based on file metadata|Tạo thư mục con - theo thông tin của tệp
create subfolders ignoring prefix|Create subfolders - reproduce part of the source tree ignoring prefix|Tạo thư mục con - giữ một phần cây thư mục, bỏ tiền tố
create symbolic-links|Create Symbolic-links|Tạo liên kết tượng trưng
create virtual folder|Create virtual folder|Tạo thư mục ảo
created|File created|Ngày tạo
csv|CSV|CSV
custom|Custom|Tuỳ chỉnh
deepest folder depth in each group|Deepest folder depth in each group|Thư mục sâu nhất trong mỗi nhóm
default search settings|Revert to default scan settings|Trở về cài đặt quét mặc định
default value for missing metadata|Default value for missing metadata|Giá trị mặc định khi thiếu thông tin
delete||Xoá
delete files|Delete files|Xoá tệp
delete to the recycle bin|Delete to the Recycle Bin where possible|Xoá vào Thùng rác khi có thể
depth from top|Match depth from top|Khớp độ sâu tính từ đầu
destination folder does not exist|Destination folder does not exist.|Thư mục đích không tồn tại.
details view|Details view|Xem chi tiết
dimensions||Kích thước ảnh
direct delete|Allow direct deletion from duplicate lists (DEL key)|Cho phép xoá trực tiếp từ danh sách (phím DEL)
discovering files|Discovering files|Đang tìm tệp
display only|Display only|Chỉ hiển thị
does not contain|does not contain|không chứa
dont create subfolders|Don't create subfolders - move or copy all files to the same folder|Không tạo thư mục con - đưa tất cả vào cùng một thư mục
dont follow ntfs mountpoints and junctions|Don't follow NTFS mountpoints and junctions|Không đi theo điểm gắn kết và liên kết thư mục NTFS
drive||Ổ đĩa
drives||Ổ đĩa
drop selected from list|Drop selected from list|Bỏ mục đã chọn khỏi danh sách
drop this folder tree from list|Drop this folder tree from list|Bỏ cây thư mục này khỏi danh sách
duplicate files|Duplicate files|Tệp trùng lặp
duplicate folders|Duplicate folders|Thư mục trùng lặp
duplicate folders description|The duplicate folder list is linked to the duplicate file list. Any changes here are reflected there and vice-versa.|Danh sách thư mục trùng liên kết với danh sách tệp trùng. Thay đổi ở đây sẽ phản ánh ở đó và ngược lại.
duplicate folders info|Groups compare the files directly inside each folder that passed the scan filters. Subfolder trees and filtered files are outside this comparison.|Mỗi nhóm so sánh các tệp nằm trực tiếp trong thư mục và đã qua bộ lọc quét. Phép so sánh bỏ qua cây thư mục con và các tệp đã bị lọc.
enter a new name|Enter a new name|Nhập tên mới
enter folder name|Enter folder name...|Nhập tên thư mục...
enter or paste a folder name|Enter or paste a folder or file name|Nhập hoặc dán tên thư mục/tệp
error importing file|Error importing file. Incorrect type or bad file.|Lỗi khi nhập tệp. Sai loại hoặc tệp hỏng.
exact match|Exact match|Khớp chính xác
exact match including blanks|Exact match - including blanks|Khớp chính xác - kể cả ô trống
exclude folder|Exclude folder|Loại trừ thư mục
exclude hardlinked files from duplicate list|Exclude hard-linked files from duplicate list|Loại tệp có liên kết cứng khỏi danh sách trùng
excluded||Loại trừ
exit||Thoát
expand||Mở rộng
export||Xuất
export duplicate files list to csv|Export entire duplicate files list to CSV file|Xuất toàn bộ danh sách tệp trùng ra tệp CSV
export duplicate folders list to csv file|Export entire duplicate folders list to CSV file|Xuất toàn bộ danh sách thư mục trùng ra tệp CSV
export marked files to csv|Export marked files to CSV file|Xuất các tệp đã đánh dấu ra tệp CSV
export unique files list to csv|Export entire remaining files list to a CSV file|Xuất toàn bộ danh sách tệp còn lại ra tệp CSV
external master|External only + Master|Chỉ bên ngoài + Gốc
external only|External only|Chỉ bên ngoài
file dates|File dates|Ngày của tệp
file name|File Name|Tên tệp
file removal|File removal, copying, exporting and more|Xoá, sao chép, xuất tệp và hơn nữa
file sizes|File sizes|Kích thước tệp
file type|File type|Loại tệp
files|files|tệp
files changed since scan info|Remember that the files listed here may have changed since they were scanned. If in doubt, please re-scan.|Lưu ý: các tệp ở đây có thể đã thay đổi kể từ lúc quét. Nếu không chắc, hãy quét lại.
files have duplicates|{n} file(s) have duplicates|{n} tệp có bản trùng
files marked|{n} file(s) marked|Đã đánh dấu {n} tệp
files or folders were skipped|Files or folders were skipped (check log)|Có tệp hoặc thư mục bị bỏ qua (xem nhật ký)
filter in duplicate files tab|Show filtered in Duplicate files tab|Lọc trong tab Tệp trùng lặp
filter this|Filter this|Lọc theo mục này
filtered|{n} filtered|{n} đã lọc
filters||Bộ lọc
filters show whole group|Show all files in filtered groups|Hiện mọi tệp trong nhóm được lọc
find||Tìm
find duplicate folders|Find duplicate folders|Tìm thư mục trùng lặp
find duplicates|Find duplicates|Tìm trùng lặp
find flipped|Find flipped|Tìm ảnh lật
find in list|Find in list|Tìm trong danh sách
find next|Find Next|Tìm tiếp
find rotated|Find rotated|Tìm ảnh xoay
find uniques|Show remaining|Hiện tệp còn lại
folder||Thư mục
folder group|Folder group|Nhóm thư mục
folder name|Folder name|Tên thư mục
folders|folders|thư mục
folders marked for removal|{n} duplicate folder(s) marked.|Đã đánh dấu {n} thư mục trùng.
folders missing|Before scanning you need to specify the folder(s) in which to search for duplicate files.|Trước khi quét, bạn cần chọn thư mục để tìm tệp trùng lặp.
folders to search|Folders to search|Thư mục cần quét
free space|Free space|Còn trống
general||Chung
good match|Good match|Khớp khá
group||Nhóm
group by time taken|Group by time taken|Gom theo thời điểm chụp
group drives|View grouped by drive|Xem theo từng ổ đĩa
group has all marked|Group has all marked|Nhóm đã đánh dấu hết
group has mark|Group has mark|Nhóm có đánh dấu
group has no marks|Group has no marks|Nhóm chưa đánh dấu
group has some marks|Group has some but not all marked|Nhóm đánh dấu một phần
hard-links|Hard-links|Liên kết cứng
hash||Mã băm
hash tool|Hash tool|Công cụ mã băm
hash video|Hash - whole file (exact)|Mã băm - toàn bộ tệp (chính xác)
help||Trợ giúp
highest image resolution|Largest image dimensions|Ảnh có kích thước lớn nhất
highest or nonblank|highest/non-blank|cao nhất/không trống
home||Trang chủ
ignore||Bỏ qua
ignore content|Ignore content (match by tags or attributes)|Bỏ qua nội dung (khớp theo thẻ hoặc thuộc tính)
ignore content desc|Ignore the content of the files, use other criteria below such as name or size.|Bỏ qua nội dung tệp, dùng tiêu chí khác bên dưới như tên hoặc kích thước.
ignore copy suffix|Ignore "Copy" part of filename|Bỏ qua phần "Copy" trong tên tệp
ignore duplicate groups within the same folder|Ignore duplicate groups within the same folder|Bỏ qua nhóm trùng nằm trong cùng thư mục
ignore list|Ignore list|Danh sách bỏ qua
ignore zero size files|Ignore zero size files|Bỏ qua tệp rỗng (0 byte)
image mode|Image mode|Chế độ hình ảnh
import||Nhập
import complete|Import/load complete.|Đã nhập/tải xong.
include selected folder|Include folder|Bao gồm thư mục
included||Bao gồm
including subfolders|Including subfolders|Kể cả thư mục con
incorrect csv file type/version|Incorrect CSV file type/version|Sai loại/phiên bản tệp CSV
internal only|Internal only|Chỉ bên trong
invert marked files|Invert marked files|Đảo đánh dấu
largest files in each group|Largest file sizes in each group|Tệp lớn nhất trong mỗi nhóm
leave existing marks unchanged|Leave existing marks unchanged|Giữ nguyên các đánh dấu hiện có
length||Thời lượng
link files|Link files|Liên kết tệp
linking-info|This will delete marked files and replace them with a link or shortcut to the first unmarked file in each group.|Thao tác này xoá các tệp đã đánh dấu và thay bằng liên kết/lối tắt tới tệp chưa đánh dấu đầu tiên trong nhóm.
load and save|Load & save scan|Mở & lưu bản quét
load and save scan info|Load and save the current criteria, scan location, and optionally the scan results with marking state.|Mở và lưu tiêu chí, vị trí quét, và tuỳ chọn cả kết quả quét cùng trạng thái đánh dấu.
load profile|Load scan|Mở bản quét
log events to file|Log events to file|Ghi nhật ký ra tệp
longest duration|Longest duration|Thời lượng dài nhất
longest file names in each group|Longest file names in each group|Tên tệp dài nhất trong mỗi nhóm
longest folder names in each group|Longest folder path in each group|Đường dẫn thư mục dài nhất trong mỗi nhóm
loose match|Loose match|Khớp lỏng
lowest image resolution|Smallest image dimensions|Ảnh có kích thước nhỏ nhất
lowest or blank|lowest/blank|thấp nhất/trống
mark||Đánh dấu
mark all files found in this folder|Mark all files found in this folder|Đánh dấu mọi tệp trong thư mục này
mark all files found in this folder tree|Mark all files found in this folder tree|Đánh dấu mọi tệp trong cây thư mục này
mark all files found on this drive|Mark all files found on this drive|Đánh dấu mọi tệp trên ổ này
mark all files of this type|Mark all files of this type|Đánh dấu mọi tệp cùng loại
mark all files that duplicate this folder elsewhere|Mark all files outside this folder that have a duplicate inside this folder|Đánh dấu tệp bên ngoài thư mục này có bản trùng bên trong nó
mark all selected|Mark all selected|Đánh dấu các mục đã chọn
mark by group|Mark by group|Đánh dấu theo nhóm
mark by location|Mark by location|Đánh dấu theo vị trí
mark by text pattern|Mark by text pattern|Đánh dấu theo mẫu chữ
mark the files in this folder that have duplicates elsewhere|Mark the files in this folder that have duplicates elsewhere|Đánh dấu tệp trong thư mục này có bản trùng ở nơi khác
marked||Đã đánh dấu
master||Gốc (Master)
match by length|Match length|Khớp thời lượng
match date only|Match date only|Chỉ khớp ngày
match exact audio data|Match exact audio data|Khớp chính xác dữ liệu
match from search root|Match from search root|Khớp tính từ thư mục quét
match full folder name|Match full folder name|Khớp toàn bộ tên thư mục
match histogram|Match histogram (colour)|Khớp biểu đồ màu
match whole column|Match whole column|Khớp toàn bộ cột
maximum file size|Maximum file size|Kích thước tối đa
media size|Media dimensions|Kích thước ảnh/video
minimum file size|Minimum file size|Kích thước tối thiểu
modified|File modified|Ngày sửa
more duplicate options|More duplicate options|Tuỳ chọn trùng lặp khác
move files|Move files|Di chuyển tệp
move or copy files|Move or copy files|Di chuyển hoặc sao chép
move or copy to a folder|Move or copy to a folder|Di chuyển hoặc sao chép tới thư mục
n existing clashes|{n} file name(s) will clash with existing file name(s)|{n} tên tệp sẽ trùng với tệp đã có
n files copied|{n} file(s) were copied.|Đã sao chép {n} tệp.
n files could not be processed|{n} file(s) could not be processed. (Check log).|{n} tệp không xử lý được. (Xem nhật ký).
n files have been deleted|{n} file(s) have been deleted.|Đã xoá {n} tệp.
n files linked|{n} file(s) have been linked.|Đã liên kết {n} tệp.
n files moved|{n} file(s) were moved.|Đã di chuyển {n} tệp.
n files not processed protected|{n} file(s) were not processed as they are protected.|{n} tệp không được xử lý vì đang được bảo vệ.
n files renamed|{n} file(s) were renamed.|Đã đổi tên {n} tệp.
n files scanned in x folders|{n} file(s) scanned in {f} folder(s)|Đã quét {n} tệp trong {f} thư mục
n folders have been removed|{n} folder(s) have been removed.|Đã xoá {n} thư mục.
n found|{n} found.|Tìm thấy {n}.
n groups of duplicates|{n} group(s) of duplicates|{n} nhóm trùng lặp
n new clashes|{n} file name(s) will clash with other files in the set|{n} tên tệp sẽ trùng nhau trong chính nhóm sao chép
n selected|{n} selected|Đã chọn {n}
n starting folders|{n} starting folders within the following drives:|{n} thư mục bắt đầu trên các ổ:
nested folder note|Subfolders already covered by a folder above take their settings from it unless listed separately.|Thư mục con nằm trong thư mục ở trên sẽ theo cài đặt của thư mục đó trừ khi được liệt kê riêng.
new search|New scan|Quét mới
new search info|This will close any open scan, clear the scan location, and optionally revert to the default scan settings.|Thao tác này đóng bản quét hiện tại, xoá vị trí quét và có thể trở về cài đặt mặc định.
newest date created|Newest dates created|Ngày tạo mới nhất
newest date modified|Newest dates modified|Ngày sửa mới nhất
no||Không
no duplicate files found with the current search criteria|No duplicate files found with the current scan criteria.|Không tìm thấy tệp trùng với tiêu chí hiện tại.
no files marked|No files marked.|Chưa đánh dấu tệp nào.
no filters|No filters|Không lọc
no folders marked for removal|No duplicate folders marked.|Chưa đánh dấu thư mục trùng nào.
none||Không
not a master folder|Not a master folder|Bỏ thư mục gốc
not marked|Not marked|Chưa đánh dấu
nothing found|Nothing found|Không có gì
nothing scanned yet|Nothing scanned yet|Chưa quét gì
notification sounds|Notification sounds|Âm thanh thông báo
ntfs file systems only|NTFS (Windows) drives only. Links cannot span volumes. Use with caution.|Chỉ ổ NTFS (Windows). Không liên kết giữa các ổ. Dùng cẩn thận.
ok|OK|Đồng ý
oldest date created|Oldest dates created|Ngày tạo cũ nhất
oldest date modified|Oldest dates modified|Ngày sửa cũ nhất
only one file in each group|Only one file in each group|Chỉ một tệp trong mỗi nhóm
only one folder in each group|Only one folder in each group|Chỉ một thư mục trong mỗi nhóm
open||Mở
other filters|Other|Khác
overwrite existing files|Overwrite existing files|Ghi đè tệp đã có
pause||Tạm dừng
paused||Đã tạm dừng
performing duplicate checks|Performing duplicate checks|Đang so khớp trùng lặp
permitted length difference in secs|Permitted difference|Chênh lệch cho phép
photo similarity|Image similarity|Mức giống ảnh
preferring to mark|Preferring to mark, where possible (in order of preference):|Ưu tiên đánh dấu, khi có thể (theo thứ tự ưu tiên):
prefix||Tiền tố
prefix to ignore|Prefix to ignore|Tiền tố bỏ qua
presets||Mẫu có sẵn
presets info|File type presets used by the search filters.|Các mẫu loại tệp dùng trong bộ lọc tìm kiếm.
prevent sleeping while scanning|Prevent Windows from sleeping during scan|Không cho Windows ngủ khi đang quét
preview||Xem trước
processed n files|Processed {n} files|Đã xử lý {n} tệp
profile saved|Scan saved.|Đã lưu bản quét.
protect folder|Protect folder tree|Bảo vệ cây thư mục
protect important system folders|Protect important system folders|Bảo vệ thư mục hệ thống quan trọng
protected||Được bảo vệ
reading metadata|Reading metadata|Đang đọc thông tin tệp
refresh filters|Refresh filters|Làm mới bộ lọc
refresh folders|Refresh folders|Làm mới thư mục
refresh list|Refresh list|Làm mới danh sách
regular mode|Regular mode|Chế độ thường
relative link|Relative link|Liên kết tương đối
remove all folders from search list|Remove all folders from search list?|Xoá mọi thư mục khỏi danh sách quét?
remove empty folders|Remove empty folders|Xoá thư mục rỗng
remove folder|Remove folder|Xoá thư mục
remove this folder from list|Remove this folder from list|Bỏ thư mục này khỏi danh sách
rename files|Rename files|Đổi tên tệp
reset||Đặt lại
reset all settings and data|Reset all settings and data|Đặt lại mọi cài đặt và dữ liệu
rows exported to file|{n} rows were exported to file.|Đã xuất {n} dòng ra tệp.
same aspect ratio|Same aspect ratio|Cùng tỉ lệ khung hình
same content|Same content|Cùng nội dung
same content desc|Match files by their exact content.|Khớp tệp theo nội dung giống hệt nhau.
same created date|Same file created date/time|Cùng ngày/giờ tạo
same drive|Same drive|Cùng ổ đĩa
same file extension|Same file extension|Cùng phần mở rộng
same file name|Same file name|Cùng tên tệp
same folder name|Same folder name|Cùng tên thư mục
same modified date|Same file modified date/time|Cùng ngày/giờ sửa
same resolution|Same dimensions|Cùng kích thước ảnh
same size|Same file size|Cùng kích thước tệp
save profile|Save scan|Lưu bản quét
save scan data|Save scan results|Lưu cả kết quả quét
scan cancelled|Scan cancelled|Đã huỷ quét
scan complete|Scan complete|Quét xong
scan details|Scan details|Chi tiết bản quét
scan in zips|Scan inside archive/zip files (treat as folders)|Quét bên trong tệp nén (coi như thư mục)
scan location|Scan location|Vị trí quét
scan subfolders|Scan subfolders|Quét thư mục con
scanned||Đã quét
scanning||Đang quét
scanning again will lose any selections made|Scanning again will lose any selections made. Do you want to continue?|Quét lại sẽ mất các đánh dấu hiện có. Tiếp tục?
scanning tab help|Start scan uses the criteria and folders shown above. Pause frees the computer for a while; Cancel stops the scan. The time taken and progress appear on the right, and the results summary when it finishes.|Bắt đầu quét dùng tiêu chí và thư mục hiển thị ở trên. Tạm dừng giải phóng máy một lúc; Huỷ để dừng quét. Thời gian và tiến độ hiện bên phải, cùng tóm tắt kết quả khi xong.
search criteria|Scan criteria|Tiêu chí quét
search filters|Search filters|Bộ lọc tìm kiếm
searching folders|Searching folders|Đang duyệt thư mục
select files|Select file(s)|Chọn tệp
select folder|Select folder...|Chọn thư mục...
english language|English|Tiếng Anh
select language|Select language|Chọn ngôn ngữ
selection assistant|Selection Assistant|Trợ lý chọn
set as master folder|Set as master folder|Đặt làm thư mục gốc
settings||Cài đặt
shallowest folder depth in each group|Shallowest folder depth in each group|Thư mục nông nhất trong mỗi nhóm
shortcuts info|Replaces marked files with a Windows shortcut (.lnk) to the kept copy.|Thay tệp đã đánh dấu bằng lối tắt Windows (.lnk) tới bản được giữ.
shortest duration|Shortest duration|Thời lượng ngắn nhất
shortest file names in each group|Shortest file names in each group|Tên tệp ngắn nhất trong mỗi nhóm
shortest folder names in each group|Shortest folder path names in each group|Đường dẫn thư mục ngắn nhất trong mỗi nhóm
should i backup|Should I backup my files first?|Có nên sao lưu tệp trước không?
show folder in windows explorer|Show folder in Windows Explorer|Mở thư mục trong Explorer
show hidden|Show hidden|Hiện mục ẩn
show preview column|Show preview column|Hiện cột xem trước
show results of last scan on start|Show results of last scan on start|Hiện kết quả lần quét trước khi mở
show results tab when finished|Go to the results tab when finished|Chuyển tới tab kết quả khi xong
show toolbar|Show toolbar|Hiện thanh công cụ
similar||Tương tự
similar audio|Similar - same length within tolerance|Tương tự - thời lượng gần bằng nhau
similar content|Similar content|Nội dung tương tự
similar content desc|Match by similar raw file content. May be slow with lots of files.|Khớp theo nội dung thô gần giống. Có thể chậm khi nhiều tệp.
similar file names|Similar file names|Tên tệp gần giống
similar text|Similar text|Chữ gần giống
similar video length|Similar - same length within tolerance|Tương tự - thời lượng gần bằng nhau
size||Kích thước
skip hidden folders|Skip hidden folders|Bỏ qua thư mục ẩn
skip problem files|Skip problem files|Bỏ qua tệp gặp lỗi
skip system folders|Skip system folders|Bỏ qua thư mục hệ thống
smallest files in each group|Smallest file sizes in each group|Tệp nhỏ nhất trong mỗi nhóm
start scan|Start scan|Bắt đầu quét
starts with|starts with|bắt đầu bằng
status||Trạng thái
suffix||Hậu tố
suppress all confirmation prompts|Suppress all confirmation prompts|Tắt mọi hộp thoại xác nhận
symlinks-info|NTFS (Windows) drives only. Can link between volumes. Requires administrator rights.|Chỉ ổ NTFS (Windows). Có thể liên kết giữa các ổ. Cần quyền quản trị.
template||Mẫu
text||Chữ
text matching|Text matching options|Tuỳ chọn khớp chữ
theme||Giao diện
theme classic|Classic blue|Xanh cổ điển
theme dark|Cosmic Dark|Vũ trụ tối
theme default|Aurora Light|Bình minh sáng
theme cosmic dark|Cosmic Dark|Vũ trụ tối
theme aurora light|Aurora Light|Cực quang sáng
error|Error|Lỗi
file|File|Tệp
ready to scan|Ready to scan|Sẵn sàng quét
ready hint|Select folders and criteria, then launch a scan.|Chọn thư mục và tiêu chí, rồi bắt đầu quét.
section prepare|Prepare & Scan|Chuẩn bị & Quét
section results|Results|Kết quả
section system|System|Hệ thống
toggle theme|Switch Light / Dark theme|Đổi giao diện Sáng / Tối
collapse sidebar|Collapse / Expand sidebar|Thu gọn / Mở rộng thanh bên
reduced motion|Reduced motion (accessibility)|Giảm chuyển động (tiết kiệm pin)
cosmic effects|Cosmic atmosphere background|Hiệu ứng nền vũ trụ
appearance|Appearance & Motion|Giao diện & Chuyển động
stage discover|Discover|Duyệt tệp
stage quick|Quick Hash|Hash nhanh
stage verify|Verify SHA-256|Xác minh
stage analyze|Analyze & Match|Phân tích & So
stage folders|Dup Folders|Thư mục
quick presets|Quick Launch Wizards|Mẫu quét nhanh
quick presets hint|Pick a scan mode below to apply its preset and choose folders.|Chọn nhanh một chế độ bên dưới để tự động thiết lập tiêu chí và chuyển sang chọn thư mục.
preset cat all|All|Tất cả
preset cat files|Files & Fast|Tệp & Nhanh
preset cat folders|Folders|Thư mục
preset cat docs|Documents|Tài liệu
preset cat images|Images|Hình ảnh
preset cat video|Video|Video
preset active|Selected|Đang chọn
customize criteria|Customize criteria|Tuỳ chỉnh tiêu chí
apply preset|Apply|Áp dụng
wiz exact spec|MD5 • File content|MD5 • Nội dung tệp
wiz exact diff spec|MD5 • Diff folders|MD5 • Khác thư mục
wiz quick spec|Name + Size + Date|Tên + Cỡ + Ngày
wiz missing spec|Compare remaining|Đối chiếu tệp thiếu
wiz master spec|Master folder|Theo thư mục gốc
wiz office spec|Office (*.doc* *.xls*...)|Office (*.doc* *.xls*...)
wiz pdf spec|*.pdf • Similar|*.pdf • Gần giống
wiz simple image spec|Similar • Rotate/Flip|Gần giống • Xoay/Lật
wiz exact image spec|Exact pixels & size|Điểm ảnh & kích thước
wiz image time spec|EXIF • Within 2s|EXIF • Chênh ≤ 2s
wiz image pairs spec|RAW + JPG • Same name|RAW + JPG • Cùng tên
wiz video frames spec|Video • Within 5s|Video • Chênh ≤ 5s
wiz video audio spec|Video • Same length|Video • Khớp thời lượng
working background|Working in background...|Đang xử lý ở nền...
processed items|{n} item(s) processed|Đã xử lý {n} mục
open criteria|Scan criteria|Tiêu chí quét
detailed guide html|Detailed Guide (HTML)|Hướng dẫn chi tiết (HTML)
author label|Author: Vong Tình Tán Nhân|Tác giả: Vong Tình Tán Nhân
partner label|VPP Đặng Ngoan (http://vppdangngoan.shop)|VPP Đặng Ngoan (http://vppdangngoan.shop)
nav shortcut hint|Space: mark • Ctrl+F: find • Ctrl+A: select all|Space: đánh dấu • Ctrl+F: tìm • Ctrl+A: chọn hết
this folder is already in the list|This folder is already in the list.|Thư mục này đã có trong danh sách.
this folder is missing or invalid|This folder is missing or invalid|Thư mục không tồn tại hoặc không hợp lệ
thumbnail view|Thumbnail view|Xem ảnh thu nhỏ
title||Tiêu đề
tolerance||Dung sai
tools||Công cụ
tools info|Standalone tools for managing your files.|Các công cụ riêng để quản lý tệp.
total time taken|Total time taken:|Tổng thời gian:
undo last select operation|Undo last marking operation|Hoàn tác lần đánh dấu trước
unique files|Remaining files|Tệp còn lại
unmark||Bỏ đánh dấu
unmark all|Unmark all|Bỏ đánh dấu tất cả
unmark all files found on this drive|Unmark all files found on this drive|Bỏ đánh dấu mọi tệp trên ổ này
unmark all files in this folder|Unmark all files in this folder|Bỏ đánh dấu mọi tệp trong thư mục này
unmark all files in this folder tree|Unmark all files in this folder tree|Bỏ đánh dấu mọi tệp trong cây thư mục này
unmark all files of this type|Unmark all files of this type|Bỏ đánh dấu mọi tệp cùng loại
unmark all selected|Unmark all selected|Bỏ đánh dấu các mục đã chọn
unprotect folder|Unprotect folder tree|Bỏ bảo vệ cây thư mục
use as filter|Use as filter|Dùng làm bộ lọc
use file hash caching|Use caching for calculated hashes|Lưu đệm mã băm đã tính
use ignorelist|Skip files/folders in Ignore list|Bỏ qua tệp/thư mục trong danh sách bỏ qua
use internal viewers on double click|Use internal viewers on double click (where available)|Dùng trình xem bên trong khi nhấp đúp
use regular expressions|Use Regular Expressions|Dùng biểu thức chính quy
very close match|Very close match|Khớp rất gần
via windows shell|Via Windows Shell|Qua Windows Shell
video match settings|Video match settings|Cách so video
video mode|Video mode|Chế độ video
video tags|Video tags|Thẻ video
view||Xem
view log file|View log file|Xem tệp nhật ký
view recycle bin|View Recycle Bin|Xem Thùng rác
virtual folder info|Create scannable offline listings of drives or folders. Useful for comparing against backups that won't change. Virtual folders are NOT a backup.|Tạo danh sách ngoại tuyến của ổ hoặc thư mục để quét sau. Hữu ích khi so với bản sao lưu không đổi. Thư mục ảo KHÔNG phải bản sao lưu.
virtual folders|Virtual folders|Thư mục ảo
warning all marked|Warning - {n} group(s) have ALL copies of duplicate files marked.|Cảnh báo - {n} nhóm đã đánh dấu TẤT CẢ các bản sao.
warning delete remaining|Warning - you may be removing the only copy of a file if you delete any of the files in this tab.|Cảnh báo - xoá tệp ở tab này có thể xoá mất bản duy nhất.
what to find|What to find|Tìm gì
where to look|Where to look|Tìm ở đâu
within filtered files|Within filtered files|Trong các tệp đã lọc
wiz exact|Find exact duplicate files|Tìm tệp trùng giống hệt
wiz exact desc|This will scan for all exact duplicates by binary file content in the folders you choose.|Quét mọi tệp trùng giống hệt theo nội dung trong các thư mục bạn chọn.
wiz exact diff|Find exact duplicate files that are in different folders|Tìm tệp trùng giống hệt ở các thư mục khác nhau
wiz exact diff desc|Exact duplicates by content, ignoring groups where every copy is in the same folder.|Tệp trùng theo nội dung, bỏ qua nhóm mà mọi bản đều cùng thư mục.
wiz exact image|Match exact images|Tìm ảnh giống hệt
wiz exact image desc|Images with exactly the same pixels and dimensions.|Ảnh có điểm ảnh và kích thước giống hệt.
wiz image pairs|Fast find image file pairs (RAW/JPG)|Tìm nhanh cặp ảnh RAW/JPG
wiz image pairs desc|Groups RAW and JPG files with the same name in the same folder.|Gom tệp RAW và JPG cùng tên trong cùng thư mục.
wiz image time|Compare photos by time taken only|So ảnh chỉ theo thời điểm chụp
wiz image time desc|Groups photos taken within 2 seconds of each other.|Gom các ảnh chụp cách nhau không quá 2 giây.
wiz master|Search and match files from a folder|Tìm tệp khớp với một thư mục
wiz master desc|Set one folder as Master on the Scan location tab; only files matching it are listed.|Đặt một thư mục làm Gốc ở tab Vị trí quét; chỉ liệt kê tệp khớp với nó.
wiz missing|Compare drives or folders to find missing or changed files|So ổ/thư mục để tìm tệp bị thiếu hoặc đã đổi
wiz missing desc|Turn on "Show remaining" for a folder to list its files that have no copy elsewhere.|Bật "Hiện tệp còn lại" cho một thư mục để liệt kê tệp không có bản ở nơi khác.
wiz office|Find duplicate Microsoft Office documents|Tìm tài liệu Office trùng lặp
wiz office desc|Exact duplicates among Word, Excel, PowerPoint and Access files.|Tệp trùng giống hệt trong các tệp Word, Excel, PowerPoint và Access.
wiz pdf|Find similar PDF documents|Tìm tài liệu PDF gần giống
wiz pdf desc|PDF files with similar content.|Các tệp PDF có nội dung gần giống.
wiz quick|Quick match duplicates (attributes only)|Khớp nhanh (chỉ theo thuộc tính)
wiz quick desc|Matches by name, extension, size and modified date without reading file content.|Khớp theo tên, phần mở rộng, kích thước và ngày sửa, không đọc nội dung.
wiz simple image|Quick similar image search|Tìm nhanh ảnh gần giống
wiz simple image desc|This will scan for similar images, including rotated and flipped copies.|Quét ảnh gần giống, kể cả bản xoay và lật.
wiz video audio|Find duplicate videos by comparing length|Tìm video trùng theo thời lượng
wiz video audio desc|Videos whose length matches.|Các video có thời lượng khớp nhau.
wiz video frames|Find duplicate videos by length (5 s tolerance)|Tìm video trùng theo thời lượng (sai lệch 5 giây)
wiz video frames desc|Videos whose length differs by no more than 5 seconds.|Các video có thời lượng chênh không quá 5 giây.
wizard||Trình hướng dẫn
xxHash|xxHash|xxHash
yes||Có
zip file temporary space threshold|Archive temporary space limit (MB)|Giới hạn dung lượng tạm cho tệp nén (MB)
zip not opened note|Archive contents are listed as regular files in this version.|Phiên bản này coi tệp nén như tệp thường.
zoom||Thu phóng
file changed since scan|File is changed, unavailable, or unverified. Scan again: {path}|Tệp đã thay đổi, không truy cập được hoặc chưa được xác minh. Hãy quét lại: {path}
link recovery path|Could not restore the original. Backup: {path}. Details: {error}|Không thể khôi phục bản gốc. Bản dự phòng: {path}. Chi tiết: {error}
media comparison scope|Exact matching compares file bytes. Similar matching uses duration and available tags.|So chính xác dựa trên byte của tệp. So tương đồng dựa trên thời lượng và thẻ đọc được.
photo exif scope|Capture-time grouping requires EXIF DateTimeOriginal. Photos without it are excluded from this comparison.|Gom theo thời điểm chụp cần trường EXIF DateTimeOriginal. Ảnh thiếu trường này sẽ bị loại khỏi phép so sánh này.
file with extension|{ext} file|Tệp {ext}
match exact video data|Match exact video data|Khớp chính xác dữ liệu video
Byte-to-byte||So sánh từng byte
Bytes||Byte
local disk|Local Disk|Ổ đĩa cục bộ
drive virtual|Virtual Drive|Ổ đĩa ảo
drive network|Network Drive|Ổ đĩa mạng
drive removable|Removable Drive|Ổ đĩa di động
drive optical|Optical / ISO|Ổ đĩa quang / ISO
drive offline|Offline|Ngoại tuyến
virtual folder badge|Virtual Folder|Thư mục ảo
unc path hint|Enter path or UNC (\\server\share)...|Nhập đường dẫn hoặc ổ mạng (\\server\share)...
no extension|No extension|Không có phần mở rộng
data folder|Data folder|Thư mục dữ liệu
preset images|Images|Hình ảnh
preset audio|Audio / Music|Âm thanh / Nhạc
preset video|Video|Video
preset documents|Documents|Tài liệu
preset archive|Archive|Tệp nén
scan started log|Scan started: {mode}|Bắt đầu quét: {mode}
scan summary log|Scan complete: {files} files, {groups} groups|Quét hoàn tất: {files} tệp, {groups} nhóm
scan cancelled log|Scan cancelled|Đã hủy quét
scan no access|Skipped (no access): {path}|Đã bỏ qua do không có quyền truy cập: {path}
scan unreadable file|Could not read: {path}|Không đọc được tệp: {path}
scan unreadable image|Not a readable image: {path}|Không đọc được ảnh: {path}
verifying file content|Verifying file content|Đang xác minh nội dung tệp
empty folder removed|Removed empty folder: {path}|Đã xóa thư mục rỗng: {path}
virtual file skipped|Virtual file, skipped: {path}|Đã bỏ qua tệp ảo: {path}
target exists|Destination already exists: {path}|Đích đã tồn tại: {path}
no unchanged keeper|Cannot delete {path}. No unchanged unmarked copy could be verified and kept available.|Không thể xóa {path}. Không xác minh được bản giữ lại còn nguyên vẹn và sẵn sàng trong lúc xóa.
no link target|No unchanged, byte-identical unmarked file to link to|Không có tệp chưa đánh dấu, còn nguyên và giống từng byte để làm đích liên kết
operation completed|{operation}: {path}|{operation}: {path}
operation failed|{operation} failed: {path} ({error})|Không thể thực hiện thao tác «{operation}» với {path} ({error})
invalid regex|Invalid regular expression. Check the pattern and try again.|Biểu thức chính quy không hợp lệ. Hãy kiểm tra mẫu và thử lại.
stage deleting|Deleting files|Đang xoá tệp
stage moving|Moving files|Đang di chuyển tệp
stage copying|Copying files|Đang sao chép tệp
stage renaming|Renaming files|Đang đổi tên tệp
stage linking|Linking files|Đang liên kết tệp
removing empty folders|Cleaning empty folders|Đang dọn thư mục rỗng
cancelling|Cancelling...|Đang huỷ...
operation cancelled|Cancelled|Đã huỷ
operation in progress cancel before exit|A file operation is in progress. Cancel it before exiting.|Đang xử lý tệp. Hãy huỷ thao tác trước khi thoát.
progress items|Progress|Tiến độ
removal speed|Speed|Tốc độ
elapsed and eta|Elapsed / ETA|Đã chạy / Dự kiến
eta|ETA|Còn lại
succeeded failed protected|Outcome|Kết quả
succeeded|Succeeded|Thành công
failed|Failed|Lỗi
recent errors|Recent errors|Lỗi gần đây
files_per_sec_unit|files/s|tệp/s
scan speed|Scan speed|Tốc độ quét
peak speed|Peak speed|Tốc độ đỉnh
data scanned|Data scanned|Dữ liệu đã quét
data processed|Data read / hashed|Dữ liệu đã đọc / băm
average speed|Average speed|Tốc độ trung bình
speed graph|Speed telemetry|Biểu đồ tốc độ
batch rename|Batch rename|Đổi tên hàng loạt
use regex|Regular expression|Biểu thức chính quy
find text|Find|Tìm
replace with|Replace with|Thay bằng
remove accents|Remove Vietnamese accents|Bỏ dấu tiếng Việt
letter case|Letter case|Hoa/thường
keep|Keep|Giữ nguyên
lowercase|lowercase|chữ thường
uppercase|UPPERCASE|CHỮ HOA
title case|Title Case|Viết Hoa Mỗi Từ
numbering|Numbering|Đánh số
start number|Start at|Bắt đầu từ
step|Step|Bước
digits|Digits|Số chữ số
number first|Number at the start|Đặt số ở đầu
extension|Extension|Phần mở rộng
new extension|Replace with...|Thay mới...
file pattern|File pattern|Mẫu tệp
old name|Current name|Tên cũ
new name|New name|Tên mới
apply rename|Rename files|Đổi tên
undo rename|Undo last rename|Hoàn tác lần đổi gần nhất
status invalid|Invalid name|Tên không hợp lệ
status duplicate|Same new name|Trùng tên mới
status exists|Name already taken|Tên đã tồn tại
status missing|File not found|Không tìm thấy tệp
bad regex|Invalid regular expression|Biểu thức chính quy không hợp lệ
rename result|{n} renamed, {f} failed|Đã đổi {n} tệp, lỗi {f}
file count|{n} files|{n} tệp
folder listing|List folder to TXT|Liệt kê thư mục ra TXT
include items|List|Liệt kê
files and folders|Files and folders|Tệp và thư mục
files only|Files only|Chỉ tệp
folders only|Folders only|Chỉ thư mục
max depth|Depth|Độ sâu
unlimited|Unlimited|Không giới hạn
skip hidden items|Skip hidden items|Bỏ qua mục ẩn
output style|Layout|Kiểu trình bày
style tree|Tree|Dạng cây
style name|Name only|Chỉ tên
style relative|Relative path|Đường dẫn tương đối
style full path|Full path|Đường dẫn đầy đủ
with size|Include size|Kèm kích thước
with date|Include modified date|Kèm ngày sửa
create list|Create list|Tạo danh sách
copy all|Copy all|Sao chép tất cả
save txt|Save TXT...|Lưu TXT...
listing summary|{files} files, {folders} folders, {errors} unreadable|{files} tệp, {folders} thư mục, {errors} mục không đọc được
preview truncated|Showing the first {n} lines; copy and save include everything|Chỉ hiện {n} dòng đầu; sao chép và lưu vẫn lấy đủ
listing failed|The folder could not be read|Không đọc được thư mục
save failed|Could not save|Không lưu được
file saved|Saved|Đã lưu
protected skipped|{n} files in system folders were skipped|Đã bỏ qua {n} tệp trong thư mục hệ thống
unreadable skipped|{n} items could not be read|{n} mục không đọc được
disk usage|Disk usage|Phân tích dung lượng
analyze|Analyze|Phân tích
usage summary|{size} in {files} files and {folders} folders|Tổng {size} · {files} tệp · {folders} thư mục
view folders|Subfolders|Thư mục con
view largest|Largest files|Tệp lớn nhất
view types|By type|Theo loại
up one level|Up one level|Lên một cấp
open in explorer|Open|Mở
copy path|Copy path|Chép đường dẫn
to recycle bin|Recycle|Vào Thùng rác
confirm recycle|Move this item ({size}) to the Recycle Bin?|Đưa mục này ({size}) vào Thùng rác?
moving to recycle bin|Moving to the Recycle Bin...|Đang đưa vào Thùng rác...
moved to recycle bin|Moved to the Recycle Bin|Đã đưa vào Thùng rác
recycle failed|Could not move to the Recycle Bin|Không đưa vào Thùng rác được
trash blocked root|A drive root cannot be deleted|Không xoá được gốc ổ đĩa
trash blocked drive|This drive has no Recycle Bin, so nothing is deleted here|Ổ này không có Thùng rác nên không xoá ở đây
trash blocked system|Protected system or profile location|Vị trí hệ thống hoặc hồ sơ được bảo vệ
no extension|(no extension)|(không có đuôi)
scan effect|Scan effect|Hiệu ứng quét
effect hud|Radar HUD|Radar HUD
effect globe|Particle globe|Cầu hạt
effect nova|Supernova (strongest)|Siêu tân tinh (mạnh nhất)
effect matrix|Matrix rain|Ma trận
effect synthwave|Synthwave|Synthwave hoàng hôn
effect neural|Neural network|Mạng nơ-ron
effect minimal|Minimal|Tối giản
junk user temp|Temporary files (older than a day)|Tệp tạm của người dùng (cũ hơn 1 ngày)
junk crash reports|Crash dumps and error reports|Tệp kết xuất và báo cáo lỗi
junk thumbnails|Thumbnail and icon cache|Bộ nhớ đệm ảnh thu nhỏ, biểu tượng
junk graphics cache|Graphics shader cache|Bộ nhớ đệm đồ hoạ (DirectX, NVIDIA, AMD)
junk internet cache|Windows Internet cache|Bộ nhớ đệm Internet của Windows
junk recycle bin|Recycle Bin|Thùng rác
junk windows temp|Windows temporary files|Tệp tạm của Windows
junk windows logs|Windows servicing logs|Nhật ký bảo trì của Windows
junk memory dumps|System memory dumps|Tệp kết xuất bộ nhớ hệ thống
junk windows update|Downloaded Windows updates|Tệp Windows Update đã tải
junk delivery optimization|Delivery Optimization cache|Bộ nhớ đệm Delivery Optimization
junk ai models|AI model cache (Hugging Face, PyTorch)|Mô hình AI đã tải về đệm (Hugging Face, PyTorch)
junk prefetch|Prefetch|Prefetch
junk component store|Old Windows components (DISM)|Thành phần Windows cũ (DISM)
junk windows old|Previous Windows (Windows.old)|Bản Windows trước (Windows.old)
junk restore points|Old restore points (keeps the newest)|Điểm khôi phục cũ (giữ bản mới nhất)
junk hibernation|Hibernation file (turns hibernation off)|Tệp ngủ đông (tắt ngủ đông)
note keeps chats|Sign-in, chats and settings stay|Giữ đăng nhập, cuộc trò chuyện, cấu hình
note keeps settings|Settings, extensions and history stay|Giữ cài đặt, tiện ích, lịch sử
note downloads again|Downloaded again when needed|Phải tải lại khi cần
note old chat media|Old pictures in chats may be gone if the server dropped them|Ảnh cũ trong chat có thể mất nếu máy chủ không còn lưu
note rebuilt slowly|Rebuilt next time, which takes a while|Lần sau phải dựng lại, hơi lâu
note offline music|Offline music must be downloaded again|Nhạc nghe offline phải tải lại
note first launch slow|Games load slower the first time|Game nạp lâu ở lần đầu
note no restore|Cannot be restored afterwards|Hết khôi phục được
note less debugging|Loses data used to diagnose faults|Mất dữ liệu dò lỗi
note models again|Models must be downloaded again (large)|Phải tải lại mô hình (dung lượng lớn)
note slower start|Programs start slower for a while|Ứng dụng khởi động chậm hơn một thời gian
note takes long|Takes several minutes|Chạy lâu vài phút
note no rollback|You can no longer go back to the previous Windows|Không quay lại được bản Windows trước
note fewer restore points|Fewer points to recover the PC from|Ít mốc để khôi phục máy
note no hibernation|No hibernation or fast startup|Mất ngủ đông và khởi động nhanh
junk cleaner|Junk cleaner|Dọn rác Windows
junk scan|Scan for junk|Quét rác
junk scan first|Press Scan to see how much each item holds. Nothing is deleted by scanning.|Bấm Quét rác để xem dung lượng từng mục. Quét không xoá gì cả.
junk clean n|Clean {size}…|Dọn {size}…
junk clean now|Clean now|Dọn ngay
junk confirm|Clean {size} from these items?|Dọn {size} ở các mục sau?
junk permanent|Deleted for good: this cannot be undone.|Xoá vĩnh viễn, không hoàn tác được.
junk understand|I understand:|Tôi hiểu:
junk basic|Basic|Cơ bản
junk deep|Deep|Sâu
junk advanced|Advanced|Nâng cao
junk none|Untick all|Bỏ chọn hết
junk basic info|Safe to delete; rebuilt automatically.|Xoá an toàn, tự tạo lại khi cần.
junk deep info|Frees more; some data is downloaded or built again.|Lấy lại nhiều hơn, một số dữ liệu phải tải hoặc tạo lại.
junk advanced info|You lose the ability to recover something. Tick one by one.|Mất khả năng khôi phục một thứ gì đó. Tích từng mục.
junk as admin|Restart as administrator|Chạy lại với quyền quản trị
junk as admin tip|Needed for the items with a lock|Cần cho các mục có ổ khoá
junk needs admin|Needs administrator rights|Cần quyền quản trị
junk app open|running — close it to clean everything|đang mở — đóng để dọn hết
junk view|View files|Xem tệp
junk back|Back|Quay lại
junk largest shown|Showing the {n} largest files.|Hiện {n} tệp lớn nhất.
junk scanning|Scanning for junk|Đang quét rác
junk cleaning|Cleaning|Đang dọn rác
junk found|Junk found|Rác tìm thấy
junk freed|Space freed|Đã giải phóng
junk stopped|Scan stopped.|Đã dừng quét.
junk cleaned|Freed {size} ({files} files). {skipped} files in use were left alone.|Đã giải phóng {size} ({files} tệp). Bỏ qua {skipped} tệp đang được dùng.
junk cleaned stopped|Stopped. Freed {size} ({files} files), {skipped} left alone.|Đã dừng. Giải phóng {size} ({files} tệp), bỏ qua {skipped} tệp.
features|Features|Chức năng
feature duplicates|Finds copies by content, name, size or date; compares similar pictures, audio and video.|Tìm tệp trùng theo nội dung, tên, kích thước, ngày; so ảnh tương tự, âm thanh và video.
feature folders|Finds folders whose contents are the same.|Tìm các thư mục có nội dung giống nhau.
feature select title|Selection and cleanup|Chọn và xử lý tệp
feature select|Marks extra copies by rules, then deletes, moves, links or exports them, checking the kept copy first.|Đánh dấu bản thừa theo quy tắc, rồi xoá, di chuyển, liên kết hoặc xuất danh sách; luôn kiểm tra bản giữ lại trước.
feature empty|Finds and removes folders with nothing in them.|Tìm và xoá thư mục không chứa gì.
feature hash|Computes MD5, SHA and other checksums and highlights matching files.|Tính MD5, SHA và các mã băm khác, tô màu tệp trùng mã.
feature drives|Shows used and free space of every drive.|Xem dung lượng đã dùng và còn trống của các ổ đĩa.
feature rename|Renames many files by rules, with a preview and undo.|Đổi tên nhiều tệp theo quy tắc, có xem trước và hoàn tác.
feature listing|Writes the files and folders inside a folder to a text file.|Liệt kê tệp và thư mục ra tệp TXT theo nhiều kiểu.
feature usage|Shows which folders and files take the most space.|Xem thư mục, tệp nào chiếm nhiều chỗ nhất.
feature junk|Cleans caches and temporary files of Windows, browsers, AI apps and popular programs.|Dọn bộ nhớ đệm, tệp tạm của Windows, trình duyệt, ứng dụng AI và phần mềm phổ biến.
feature look title|Appearance|Giao diện
feature look|Vietnamese and English, three themes and seven full-window scan effects.|Tiếng Việt và English, ba giao diện, bảy hiệu ứng quét phủ toàn cửa sổ.
junk clean speed|Cleaning speed|Tốc độ dọn
junk done|Cleaning finished|Đã dọn xong
junk close|Close|Đóng
"#;

fn table() -> &'static HashMap<&'static str, (&'static str, &'static str)> {
    static T: OnceLock<HashMap<&'static str, (&'static str, &'static str)>> = OnceLock::new();
    T.get_or_init(|| {
        let mut m = HashMap::new();
        for line in TABLE.lines() {
            let mut parts = line.splitn(3, '|');
            let (Some(k), Some(en), Some(vi)) = (parts.next(), parts.next(), parts.next()) else { continue };
            m.insert(k, (en, vi));
        }
        m
    })
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

pub fn tr(lang: &str, key: &str) -> String {
    match table().get(key) {
        Some((en, vi)) => {
            let s = if lang == "vi" && !vi.is_empty() { *vi } else if en.is_empty() { return capitalise(key) } else { *en };
            s.replace("\\n", "\n")
        }
        None => capitalise(key),
    }
}

/// Translate the saved mode label, including results created with older language settings.
pub fn scan_mode_summary(lang: &str, summary: &str) -> String {
    use crate::model::{HashType, ImageSim, ScanMode};

    fn matches_label(key: &str, label: &str) -> bool {
        tr("en", key) == label || tr("vi", key) == label
    }

    let Some((mode, detail)) = summary.split_once(": ") else {
        return summary.to_owned();
    };
    let Some(mode_key) = [ScanMode::Regular, ScanMode::Image, ScanMode::Audio, ScanMode::Video]
        .into_iter().map(ScanMode::key).find(|key| matches_label(key, mode))
    else {
        return summary.to_owned();
    };
    let mode_label = tr(lang, mode_key);
    let detail_keys = ["same content", "similar content", "ignore content", "similar",
        "match exact audio data", "match exact video data"];
    let find_detail = |label| detail_keys.into_iter().chain([
        ImageSim::Exact, ImageSim::VeryClose, ImageSim::Close, ImageSim::Good,
        ImageSim::Loose, ImageSim::Custom, ImageSim::Ignore,
    ].into_iter().map(ImageSim::key)).find(|key| matches_label(key, label));
    if let Some(key) = find_detail(detail) {
        return format!("{mode_label}: {}", tr(lang, key));
    }
    let (label, suffix) = detail.split_once(" (").unwrap_or((detail, ""));
    let detail_label = find_detail(label).map_or_else(|| label.to_owned(), |key| tr(lang, key));
    if suffix.is_empty() {
        return format!("{mode_label}: {detail_label}");
    }
    let suffix = suffix.strip_suffix(')').unwrap_or(suffix);
    let suffix = HashType::ALL.into_iter().map(HashType::name)
        .find(|key| matches_label(key, suffix))
        .map_or_else(|| suffix.to_owned(), |key| tr(lang, key));
    format!("{mode_label}: {detail_label} ({suffix})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_rename_keys_are_translated() {
        for k in [
            "batch rename", "use regex", "find text", "replace with", "remove accents", "letter case", "keep",
            "lowercase", "uppercase", "title case", "numbering", "start number", "step", "digits", "number first",
            "extension", "new extension", "file pattern", "old name", "new name", "apply rename", "undo rename",
            "status invalid", "status duplicate", "status exists", "status missing", "bad regex", "rename result",
            "file count", "protected skipped", "unreadable skipped",
        ] {
            assert_ne!(tr("vi", k), tr("en", k), "{k}");
        }
    }

    #[test]
    fn folder_listing_keys_are_translated() {
        for k in [
            "folder listing", "include items", "files and folders", "files only", "folders only", "max depth", "unlimited",
            "skip hidden items", "output style", "style tree", "style name", "style relative", "style full path",
            "with size", "with date", "create list", "copy all", "save txt", "listing summary", "preview truncated",
            "listing failed", "save failed", "file saved",
        ] {
            assert_ne!(tr("vi", k), tr("en", k), "{k}");
        }
    }

    #[test]
    fn disk_usage_keys_are_translated() {
        for k in ["disk usage", "analyze", "usage summary", "view folders", "view largest", "view types", "up one level", "open in explorer", "copy path", "to recycle bin", "confirm recycle", "moving to recycle bin", "moved to recycle bin", "recycle failed", "trash blocked root", "trash blocked drive", "trash blocked system", "no extension"] {
            assert_ne!(tr("vi", k), tr("en", k), "{k}");
        }
    }
}
