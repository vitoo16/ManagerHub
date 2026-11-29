import { i18n } from './index';

const vi = {
  'Set piece planning': 'Kế hoạch tình huống cố định',
  'Set piece routine': 'Loại tình huống cố định',
  'Specialist roles for the current XI, based on fully observed visible attributes. These are suggested assignments, not native instructions or match outcome predictions. Opponent matchups need match data.': 'Phân công chuyên biệt cho đội hình hiện tại từ chỉ số hiển thị đầy đủ. Đây là gợi ý, không phải chỉ dẫn trong game hay dự đoán kết quả. Cần dữ liệu trận đấu để đánh giá đối thủ.',
  'Attacking corner': 'Tấn công phạt góc', 'Attacking free kick': 'Tấn công đá phạt', 'Attacking throw-in': 'Tấn công ném biên',
  'Defending corner': 'Phòng ngự phạt góc', 'Defending free kick': 'Phòng ngự đá phạt', 'Defending throw-in': 'Phòng ngự ném biên',
  'Corner taker': 'Đá phạt góc', 'Free-kick taker': 'Đá phạt', 'Throw-in taker': 'Ném biên',
  'Aerial target': 'Mục tiêu bóng bổng', 'Counterattack cover': 'Bọc lót chống phản công',
  'Aerial marker': 'Kèm người bóng bổng', 'Defensive screen': 'Che chắn phòng ngự', 'Counterattack outlet': 'Điểm thoát phản công',
  'Short receiver': 'Nhận bóng ngắn', 'A complete starting eleven is required.': 'Cần đủ đội hình 11 cầu thủ.',
  'Specialists assigned': 'Đã phân công chuyên biệt', 'Incomplete specialist assignments': 'Chưa đủ dữ liệu để phân công',
  'Choose specialist': 'Chọn cầu thủ chuyên biệt', 'Eligible specialists': 'Cầu thủ đủ dữ liệu',
  'Reset assignments': 'Đặt lại phân công', 'Automatic': 'Tự động'
};
let registered = false;
export function registerSetPieceI18n(): void {
  if (registered) return;
  registered = true;
  i18n.addResourceBundle('vi', 'translation', vi, true, false);
  i18n.addResourceBundle('en', 'translation', Object.fromEntries(Object.keys(vi).map(key => [key, key])), true, false);
}
