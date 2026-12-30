//! Copy only. The FM2013 domain catalogue determines eligibility and weights.
pub(super) fn role(id: &str) -> (&'static str, &'static str, &'static str) {
    match id {
        "advanced-forward" => (
            "Tiền đạo cao nhất",
            "Leads the line, attacks space behind defenders and finishes chances.",
            "Dẫn đầu hàng công, khai thác khoảng trống sau hàng thủ và kết thúc cơ hội.",
        ),
        "target-forward" => (
            "Tiền đạo mục tiêu",
            "Provides an outlet for direct passes, competes in the air and shields the ball.",
            "Làm điểm đến cho bóng dài, tranh chấp trên không và che bóng cho đồng đội.",
        ),
        "winger" => (
            "Tiền vệ bám biên",
            "Stretches the defence, takes on the full-back and supplies the box.",
            "Giữ chiều rộng, đối đầu hậu vệ biên và đưa bóng vào vùng nguy hiểm.",
        ),
        "advanced-playmaker" => (
            "Nhạc trưởng tấn công",
            "Finds pockets between the lines and creates chances with decisive passes.",
            "Tìm khoảng trống giữa các tuyến và mở khóa hàng thủ bằng đường chuyền quyết định.",
        ),
        "deep-playmaker" => (
            "Nhạc trưởng lùi sâu",
            "Receives from defence, controls tempo and switches the point of attack.",
            "Nhận bóng từ hàng thủ, điều tiết nhịp và chọn hướng triển khai.",
        ),
        "box-to-box" => (
            "Tiền vệ con thoi",
            "Supports both penalty areas and sustains repeated transitions.",
            "Hỗ trợ cả hai vòng cấm, cần sức bền để theo kịp các pha chuyển trạng thái.",
        ),
        "ball-winner" => (
            "Tiền vệ thu hồi bóng",
            "Pressures the ball carrier and wins possession back.",
            "Gây áp lực lên người giữ bóng và giành lại quyền kiểm soát.",
        ),
        "centre-back" => (
            "Trung vệ",
            "Protects the centre, maintains spacing with the other defenders and denies shots.",
            "Bảo vệ trung lộ, kiểm soát khoảng cách với đồng đội và ngăn tiền đạo tiếp cận khung thành.",
        ),
        "wing-back" => (
            "Hậu vệ biên dâng cao",
            "Covers the flank, provides attacking width and recovers to protect wide areas.",
            "Đảm nhiệm cả hành lang, tạo chiều rộng khi có bóng và lùi về bảo vệ cánh.",
        ),
        "goalkeeper" => (
            "Thủ môn",
            "Stops shots, claims crosses and organises the back line.",
            "Bảo vệ khung thành, xử lý bóng bổng và tổ chức hàng phòng ngự.",
        ),
        "sweeper-keeper" => (
            "Thủ môn quét",
            "Guards space behind the defence and contributes to distribution.",
            "Bảo vệ khoảng trống sau hàng thủ và tham gia triển khai bóng.",
        ),
        "sweeper" => (
            "Hậu vệ quét",
            "Reads play behind the centre-backs and clears balls that break the line.",
            "Đọc tình huống từ sau các trung vệ để xử lý bóng lọt qua tuyến phòng ngự.",
        ),
        "libero" => (
            "Hậu vệ tự do",
            "Starts behind the back line and steps forward to offer an extra passing option.",
            "Xuất phát từ tuyến cuối và bước lên tạo thêm lựa chọn chuyền bóng khi đội kiểm soát bóng.",
        ),
        "limited-defender" => (
            "Trung vệ phá bóng",
            "Prioritises clearances and avoids risky play near goal.",
            "Ưu tiên giải nguy và tránh xử lý mạo hiểm gần khung thành.",
        ),
        "ball-playing-defender" => (
            "Trung vệ phát động",
            "Defends central areas and looks for line-breaking passes from deep.",
            "Vừa bảo vệ trung lộ vừa tìm đường chuyền xuyên tuyến từ phần sân nhà.",
        ),
        "full-back" => (
            "Hậu vệ cánh",
            "Contains the opposing winger and supports wide build-up.",
            "Kiểm soát cầu thủ chạy cánh đối phương và hỗ trợ triển khai dọc biên.",
        ),
        "defensive-midfielder" => (
            "Tiền vệ phòng ngự",
            "Screens the centre-backs, cuts central passing lanes and recycles possession.",
            "Che chắn trước trung vệ, ngăn đường chuyền vào trung lộ và luân chuyển bóng.",
        ),
        "anchor-man" => (
            "Tiền vệ mỏ neo",
            "Holds the space in front of defence, intercepts and keeps possession with simple passes.",
            "Giữ khu vực trước hàng thủ, đánh chặn và chuyền đơn giản để giữ cấu trúc.",
        ),
        "central-midfielder" => (
            "Tiền vệ trung tâm",
            "Links the lines and balances possession, attacking support and defensive cover.",
            "Kết nối các tuyến và cân bằng giữa giữ bóng, hỗ trợ tấn công và phòng ngự.",
        ),
        "wide-midfielder" => (
            "Tiền vệ cánh",
            "Combines with the full-back, supports midfield and delivers from wide areas.",
            "Phối hợp với hậu vệ cánh, hỗ trợ trung tuyến và phân phối bóng từ biên.",
        ),
        "defensive-winger" => (
            "Tiền vệ cánh phòng ngự",
            "Presses the opposing full-back and uses possession regained out wide.",
            "Áp sát hậu vệ biên đối phương và tận dụng bóng thu hồi ở hành lang cánh.",
        ),
        "inside-forward" => (
            "Tiền đạo cắt vào trong",
            "Attacks inside channels from wider positions to combine or shoot.",
            "Từ hành lang ngoài hướng vào trung lộ để phối hợp hoặc dứt điểm.",
        ),
        "attacking-midfielder" => (
            "Tiền vệ tấn công",
            "Receives beyond the opposing midfield and supports the forwards.",
            "Nhận bóng sau tuyến tiền vệ đối thủ và hỗ trợ trực tiếp cho tiền đạo.",
        ),
        "trequartista" => (
            "Hộ công tự do",
            "Roams to create chances with fewer defensive responsibilities.",
            "Tự do tìm khoảng trống, sáng tạo cơ hội và giảm trách nhiệm phòng ngự.",
        ),
        "deep-lying-forward" => (
            "Tiền đạo lùi",
            "Drops to receive, holds off pressure and connects midfield to attack.",
            "Lùi nhận bóng, giữ bóng dưới áp lực và kết nối tuyến giữa với hàng công.",
        ),
        "poacher" => (
            "Tiền đạo săn bàn",
            "Focuses on positioning in the box, anticipating loose balls and finishing quickly.",
            "Tập trung vào vị trí trong vòng cấm, đọc tình huống và chớp cơ hội.",
        ),
        "complete-forward" => (
            "Tiền đạo toàn diện",
            "Combines hold-up play, creativity, physical contests and finishing as needed.",
            "Kết hợp làm tường, sáng tạo, tranh chấp và dứt điểm theo tình huống.",
        ),
        "defensive-forward" => (
            "Tiền đạo phòng ngự",
            "Disrupts the opposition build-up by pressing from the front.",
            "Gây áp lực từ tuyến đầu để cản đối thủ triển khai bóng thuận lợi.",
        ),
        // FM2026 Dual-Phase Tactical Roles (In Possession / Out of Possession)
        "fm26-goalkeeper" => (
            "Thủ môn (FM26)",
            "Protects the goal line, claims crosses and anchors the defensive structure.",
            "Bảo vệ khung thành, làm chủ bóng bổng và giữ kỷ luật cho hàng thủ.",
        ),
        "fm26-sweeper-keeper" => (
            "Thủ môn quét (FM26)",
            "Sweeps behind a high line out of possession and initiates build-up in possession.",
            "Bọc lót sau hàng thủ dâng cao khi không bóng và khởi phát triển khai khi có bóng.",
        ),
        "fm26-ball-playing-gk" => (
            "Thủ môn phát động (FM26)",
            "Acts as an extra ball-playing distributor under pressure to break the first press.",
            "Đóng vai cầu thủ chuyền bóng bổ sung dưới áp lực để vượt tuyến pressing đầu tiên.",
        ),
        "fm26-centre-back" => (
            "Trung vệ (FM26)",
            "Controls central penalty-box space, wins duels and holds the back-line spacing.",
            "Kiểm soát khu vực trung lộ vòng cấm, thắng tranh chấp và giữ cự ly hàng thủ.",
        ),
        "fm26-ball-playing-cb" => (
            "Trung vệ phát động (FM26)",
            "Steps into midfield lanes in possession to thread progressive passes between lines.",
            "Dâng lên phát động khi có bóng bằng các đường chuyền xuyên tuyến chuẩn xác.",
        ),
        "fm26-wide-cb" => (
            "Trung vệ dạt biên (FM26)",
            "Defends wide channels out of possession and underlaps or carries forward in possession.",
            "Bọc lót hành lang biên khi không bóng và dâng cao kéo bóng dọc cánh khi có bóng.",
        ),
        "fm26-full-back" => (
            "Hậu vệ biên (FM26)",
            "Locks down the flank defensively while offering balanced passing support going forward.",
            "Khóa chặt hành lang cánh khi phòng ngự và hỗ trợ luân chuyển bóng cân bằng.",
        ),
        "fm26-wing-back" => (
            "Hậu vệ biên dâng cao (FM26)",
            "Provides high attacking width in possession and recovers rapidly to defend the flank.",
            "Tạo chiều rộng tối đa khi có bóng và lùi về phòng ngự tốc độ cao khi mất bóng.",
        ),
        "fm26-inverted-wb" => (
            "Hậu vệ biên bó trong (FM26)",
            "Tucks into central midfield in possession to create numerical superiority and rest defence.",
            "Bó vào trung tuyến khi có bóng để áp đảo quân số và chống phản công.",
        ),
        "fm26-inside-fb" => (
            "Hậu vệ biên lùi thành trung vệ (FM26)",
            "Forms a back three in possession to secure central build-up while defending wide.",
            "Thu hẹp tạo hàng thủ 3 người khi có bóng và phòng ngự biên khi mất bóng.",
        ),
        "fm26-holding-mid" => (
            "Tiền vệ trụ (FM26)",
            "Anchors central midfield, screens the defence and recycles possession calmly.",
            "Giữ trục giữa sân, che chắn trước bộ đôi trung vệ và luân chuyển bóng an toàn.",
        ),
        "fm26-deep-playmaker" => (
            "Nhạc trưởng lùi sâu (FM26)",
            "Dictates rhythm from deep with long switches and line-breaking passes.",
            "Điều tiết nhịp độ từ sâu bằng các đường chuyển cánh và chọc khe xuyên tuyến.",
        ),
        "fm26-half-back" => (
            "Tiền vệ trung vệ lùi sâu (FM26)",
            "Drops between centre-backs in possession so full-backs can push high.",
            "Lùi xen giữa hai trung vệ khi có bóng để hai biên dâng cao tối đa.",
        ),
        "fm26-central-mid" => (
            "Tiền vệ trung tâm (FM26)",
            "Balances progression, combination play and compact midfield pressing across both phases.",
            "Cân bằng luân chuyển bóng, phối hợp nhóm và giữ khối đội hình ở cả hai pha.",
        ),
        "fm26-box-to-box" => (
            "Tiền vệ con thoi (FM26)",
            "Links penalty box to penalty box with relentless running in and out of possession.",
            "Kết nối giữa hai vòng cấm với nền tảng thể lực dồi dào ở cả hai pha bóng.",
        ),
        "fm26-ball-winner" => (
            "Tiền vệ thu hồi bóng (FM26)",
            "Hunts down ball carriers aggressively out of possession and releases quickly once won.",
            "Áp sát quyết liệt để đoạt bóng khi không bóng và phân phối nhanh sau khi cướp bóng.",
        ),
        "fm26-channel-mid" => (
            "Tiền vệ xâm nhập nách (FM26)",
            "Surges into half-spaces and wide channels in possession to overload defenders.",
            "Băng cắt vào hành lang trong khi có bóng để tạo quá tải và dứt điểm tuyến hai.",
        ),
        "fm26-playmaker" => (
            "Nhạc trưởng (FM26)",
            "Operates in pockets between the lines to unlock compact defences with vision and flair.",
            "Di chuyển giữa các tuyến để mở khóa hàng thủ lùi sâu bằng tầm nhìn và kỹ thuật.",
        ),
        "fm26-wide-mid" => (
            "Tiền vệ biên (FM26)",
            "Maintains wide structure defensively and supports combination play and crosses.",
            "Giữ cự ly biên kỷ luật khi phòng ngự và hỗ trợ phối hợp, tạt bóng khi có bóng.",
        ),
        "fm26-winger" => (
            "Cầu thủ chạy cánh (FM26)",
            "Hugs the touchline to beat full-backs 1v1 and supply dangerous balls into the box.",
            "Bám biên đột phá 1v1 vượt qua hậu vệ cánh và đưa bóng vào vòng cấm.",
        ),
        "fm26-inside-forward" => (
            "Tiền đạo cánh bó trong (FM26)",
            "Attacks diagonally from wide zones into goalscoring spaces inside the penalty area.",
            "Cắt chéo từ biên vào trung lộ để trực tiếp dứt điểm ghi bàn.",
        ),
        "fm26-inverted-winger" => (
            "Tiền vệ cánh nghịch chân (FM26)",
            "Cuts inside onto the stronger foot to combine, create chances and shoot from half-spaces.",
            "Bó vào trong bằng chân thuận để phối hợp, kiến tạo và dứt điểm từ hành lang trong.",
        ),
        "fm26-attacking-mid" => (
            "Tiền vệ công (FM26)",
            "Connects midfield to strikers, threading final passes and arriving at the edge of the box.",
            "Kết nối tuyến giữa với tiền đạo, tung đường chuyền quyết định và áp sát vòng cấm.",
        ),
        "fm26-shadow-striker" => (
            "Tiền đạo ảo (FM26)",
            "Times aggressive runs past the striker into the box while leading the counter-press.",
            "Băng cắt vượt qua tiền đạo cắm để dứt điểm và dẫn đầu tuyến pressing tầm cao.",
        ),
        "fm26-centre-forward" => (
            "Trung phong (FM26)",
            "Leads the line, pins centre-backs and converts chances inside the penalty area.",
            "Dẫn dắt hàng công, ghìm chân trung vệ đối phương và dứt điểm trong vòng cấm.",
        ),
        "fm26-channel-forward" => (
            "Tiền đạo chạy chỗ hành lang (FM26)",
            "Stretches defences with high-speed diagonal runs into the channels behind full-backs.",
            "Kéo giãn hàng thủ bằng các pha bứt tốc chéo ra sau lưng hậu vệ biên.",
        ),
        "fm26-deep-lying-forward" => (
            "Tiền đạo lùi sâu (FM26)",
            "Drops between lines to link play, draw defenders out and feed runners beyond.",
            "Lùi sâu kết nối lối chơi, kéo giãn trung vệ và chọc khe cho đồng đội băng lên.",
        ),
        "fm26-target-forward" => (
            "Tiền đạo mục tiêu (FM26)",
            "Dominates aerial duels, shields direct balls and brings midfield runners into play.",
            "Thống trị bóng bổng, tì đè làm tường và tạo điểm tựa cho tuyến hai dâng lên.",
        ),
        "fm26-poacher" => (
            "Tiền đạo săn bàn (FM26)",
            "Lives on the shoulder of the last defender to finish clinically on first touch.",
            "Di chuyển sát hàng thủ cuối cùng để đọc tình huống và dứt điểm một chạm sắc bén.",
        ),
        _ => ("—", "Description unavailable.", "Chưa có mô tả."),
    }
}

pub(super) fn duty(id: &str, vi: bool) -> &'static str {
    match (id, vi) {
        ("attack", true) => "Tấn công",
        ("attack", false) => "Attack",
        ("support", true) => "Hỗ trợ",
        ("support", false) => "Support",
        ("defend", true) => "Phòng ngự",
        ("defend", false) => "Defend",
        ("stopper", true) => "Dập",
        ("stopper", false) => "Stopper",
        ("cover", true) => "Bọc lót",
        ("cover", false) => "Cover",
        ("in_possession", true) => "Khi có bóng (IP)",
        ("in_possession", false) => "In Possession",
        ("out_of_possession", true) => "Khi không bóng (OOP)",
        ("out_of_possession", false) => "Out of Possession",
        _ => "—",
    }
}

pub(super) fn supplement(role: &str, duty: &str) -> (&'static str, &'static str) {
    match (role, duty) {
        ("deep-lying-forward", "support") => (
            "Lays the ball off for runners, relying on first touch and passing.",
            "Làm tường và nhả bóng cho người băng lên. Ưu tiên đỡ bước một và chuyền bóng.",
        ),
        ("deep-lying-forward", "attack") => (
            "After linking play, becomes a scoring option. Finishing and composure matter more.",
            "Sau khi kết nối, trở thành phương án ghi bàn. Dứt điểm và bình tĩnh quan trọng hơn.",
        ),
        ("target-forward", "support") => (
            "Holds the ball up and brings runners into play.",
            "Giữ bóng và làm tường để đồng đội có thời gian tiếp ứng.",
        ),
        ("target-forward", "attack") => (
            "Looks to finish crosses and direct attacks personally.",
            "Ưu tiên trực tiếp kết thúc các pha tạt bóng và bóng dài.",
        ),
        ("sweeper-keeper", "defend") => (
            "Leaves the area cautiously and prioritises protecting goal.",
            "Thận trọng khi rời vòng cấm, ưu tiên bảo vệ khung thành.",
        ),
        ("sweeper-keeper", "support") => (
            "Intercepts behind the defence and releases the ball early when possible.",
            "Chủ động cắt bóng sau hàng thủ và phân phối nhanh khi có cơ hội.",
        ),
        ("sweeper-keeper", "attack") => (
            "Takes a higher starting position and more risks in distribution.",
            "Đứng cao hơn để hỗ trợ luân chuyển và chấp nhận rủi ro khi chơi chân.",
        ),
        ("defensive-forward", "attack") => (
            "After regaining the ball, looks to threaten goal directly.",
            "Sau khi đoạt bóng, ưu tiên gây sức ép trực tiếp lên khung thành.",
        ),
        ("winger", "support") => (
            "Combines out wide and delivers earlier crosses.",
            "Tạo cơ hội bằng phối hợp biên và tạt bóng sớm.",
        ),
        ("winger", "attack") => (
            "Takes on defenders and looks to reach the byline.",
            "Ưu tiên vượt người và tiến sâu sát đường biên ngang.",
        ),
        (_, "attack") => (
            "Takes more attacking risks and looks to finish moves.",
            "Ưu tiên tạo đột biến, xâm nhập và kết thúc pha bóng.",
        ),
        (_, "support") => (
            "Offers passing options, links play and creates space for teammates.",
            "Ưu tiên phối hợp, tạo điểm nhận bóng và mở khoảng trống cho đồng đội.",
        ),
        (_, "defend") => (
            "Holds position, protects space and limits exposure on turnovers.",
            "Giữ vị trí, bảo vệ khoảng trống và hạn chế rủi ro khi mất bóng.",
        ),
        (_, "stopper") => (
            "Steps out to challenge early and needs a teammate to cover behind.",
            "Chủ động rời hàng ngang để áp sát sớm. Cần người bọc lót phía sau.",
        ),
        (_, "cover") => (
            "Sits deeper to intercept through balls and cover a partner who steps out.",
            "Đứng thấp hơn đồng đội để đón bóng chọc khe và sửa sai phía sau.",
        ),
        (_, "in_possession") => (
            "Evaluates on-ball progression, chance creation and movement while your team controls possession.",
            "Đánh giá khả năng triển khai, tạo cơ hội và di chuyển không bóng khi đội bạn kiểm soát bóng.",
        ),
        (_, "out_of_possession") => (
            "Evaluates pressing intensity, recovery discipline and defensive duel winning without the ball.",
            "Đánh giá khả năng pressing, giữ cự ly phòng ngự và thu hồi bóng khi đối thủ cầm bóng.",
        ),
        _ => ("—", "—"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_concrete_duty_has_bilingual_copy() {
        for edition in ["FM2013", "FM2026"] {
            for choice in managerhub_domain::roles::role_choices_for(edition) {
                let (title, en, vi) = super::role(choice.id);
                assert_ne!(title, "—", "missing VI title for {edition} {}", choice.id);
                assert_ne!(en, vi, "missing bilingual desc for {edition} {}", choice.id);
                for duty in choice.duties.iter().filter(|d| d.as_str() != "automatic") {
                    let (en, vi) = super::supplement(choice.id, duty);
                    assert_ne!(en, vi);
                    assert_ne!(super::duty(duty, true), super::duty(duty, false));
                }
            }
        }
    }
}
