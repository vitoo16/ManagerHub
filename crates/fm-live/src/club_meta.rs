//! Verified FM2013 (`13.3.3f359652`) lazy live read-only decoders for deep Club metadata:
//! - Active Club Debts / Loans (`club + 484` `std::vector<ClubDebt*>`)
//! - Affiliated Clubs — Parent & Feeder links (`club + 420` `std::vector<Affiliation*>`)
//! - Club Chairman link (`club + 576` `Person*`) and Season Ticket Holders (`club + 556`)
//!
//! Every reader uses checked 32-bit pointer arithmetic and double-read stability checks,
//! failing closed on torn reads or out-of-range pointers. Zero `unsafe` code.

#[cfg(any(windows, test))]
use crate::players::{header_name, person_full_name, pointer, word};
use chrono::{Datelike, NaiveDate};

#[cfg(any(windows, test))]
const MAX_CLUB_DEBTS: u32 = 32;
#[cfg(any(windows, test))]
const MAX_CLUB_AFFILIATIONS: u32 = 32;

/// Native offset of the `Loans` (`std::vector<ClubDebt*>`) inside `CLUB` (`13.3.3f359652`).
#[cfg(any(windows, test))]
pub(crate) const CLUB_DEBTS_VEC_OFFSET: u32 = 484;
/// Native offset of the `Affiliations` (`std::vector<Affiliation*>`) inside `CLUB` (`13.3.3f359652`).
#[cfg(any(windows, test))]
pub(crate) const CLUB_AFFILIATIONS_VEC_OFFSET: u32 = 420;
/// Native offset of the `Chairman` `Person*` pointer inside `CLUB` (`13.3.3f359652`).
#[cfg(any(windows, test))]
pub(crate) const CLUB_CHAIRMAN_PTR_OFFSET: u32 = 576;
/// Native offset of `NumberOfSeasonTicketHolders` (`i32`) inside `CLUB` (`13.3.3f359652`).
#[cfg(any(windows, test))]
pub(crate) const CLUB_SEASON_TICKETS_OFFSET: u32 = 556;

/// Source/creditor category of a FM2013 `ClubDebt` record (`debt + 24`, `u8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DebtSource {
    Bank,
    Chairman,
    CompanyVoluntaryAgreement,
    PlayersUnion,
    StateLoan,
    SupportersTrust,
    GiftLoan,
    Other(u8),
}

impl DebtSource {
    pub const fn from_raw(raw: u8) -> Self {
        match raw {
            1 => Self::Bank,
            2 => Self::Chairman,
            3 => Self::CompanyVoluntaryAgreement,
            4 => Self::PlayersUnion,
            5 => Self::StateLoan,
            6 => Self::SupportersTrust,
            7 => Self::GiftLoan,
            other => Self::Other(other),
        }
    }

    pub const fn label(self, vi: bool) -> &'static str {
        match (self, vi) {
            (Self::Bank, false) => "Bank Loan",
            (Self::Bank, true) => "Vay ngân hàng",
            (Self::Chairman, false) => "Chairman Loan",
            (Self::Chairman, true) => "Vay chủ tịch",
            (Self::CompanyVoluntaryAgreement, false) => "CVA Debt",
            (Self::CompanyVoluntaryAgreement, true) => "Nợ tái cơ cấu (CVA)",
            (Self::PlayersUnion, false) => "Players' Union",
            (Self::PlayersUnion, true) => "Hiệp hội cầu thủ",
            (Self::StateLoan, false) => "State Loan",
            (Self::StateLoan, true) => "Vay nhà nước",
            (Self::SupportersTrust, false) => "Supporters' Trust",
            (Self::SupportersTrust, true) => "Quỹ CĐV",
            (Self::GiftLoan, false) => "Gift Loan",
            (Self::GiftLoan, true) => "Khoản tài trợ",
            (Self::Other(_), false) => "Other Debt",
            (Self::Other(_), true) => "Khoản nợ khác",
        }
    }
}

/// One active club loan/debt decoded from `club + 484` vector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubDebt {
    /// Zero-based index inside the club's native loans vector (used for CAS `ClubField::DebtAmount`).
    pub index: u8,
    /// Remaining debt/loan amount in GBP (`debt + 0`, `i32` LE).
    pub amount_gbp: i32,
    /// Optional start date (`debt + 20`, SI date).
    pub start_date: Option<NaiveDate>,
    /// Optional repayment end date (`debt + 12`, SI date).
    pub end_date: Option<NaiveDate>,
    /// Creditor category (`debt + 24`, `u8`).
    pub loaned_from: DebtSource,
}

/// Relationship category of a FM2013 `Affiliation` record (`aff + 44`, `u8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AffiliationKind {
    NormalAffiliated,
    SubTeam,
    FeederTeam,
    ClubB,
    ClubC,
    Club2,
    Club3,
    ClubII,
    GoodRelations,
    LikelyFriendly,
    Other(u8),
}

impl AffiliationKind {
    pub const fn from_raw(raw: u8) -> Self {
        match raw {
            1 => Self::NormalAffiliated,
            2 => Self::SubTeam,
            3 => Self::FeederTeam,
            4 => Self::ClubB,
            5 => Self::ClubC,
            6 => Self::Club2,
            7 => Self::Club3,
            8 => Self::ClubII,
            9 => Self::GoodRelations,
            10 => Self::LikelyFriendly,
            other => Self::Other(other),
        }
    }

    pub const fn label(self, vi: bool) -> &'static str {
        match (self, vi) {
            (Self::NormalAffiliated, false) => "Affiliated Club",
            (Self::NormalAffiliated, true) => "CLB liên kết",
            (Self::SubTeam, false) => "Sub-Team",
            (Self::SubTeam, true) => "Đội phụ",
            (Self::FeederTeam, false) => "Feeder Club",
            (Self::FeederTeam, true) => "CLB sân sau",
            (Self::ClubB, false) => "B Team",
            (Self::ClubB, true) => "Đội B",
            (Self::ClubC, false) => "C Team",
            (Self::ClubC, true) => "Đội C",
            (Self::Club2, false) => "Team 2",
            (Self::Club2, true) => "Đội 2",
            (Self::Club3, false) => "Team 3",
            (Self::Club3, true) => "Đội 3",
            (Self::ClubII, false) => "Team II",
            (Self::ClubII, true) => "Đội II",
            (Self::GoodRelations, false) => "Good Relations",
            (Self::GoodRelations, true) => "Quan hệ tốt",
            (Self::LikelyFriendly, false) => "Friendly Partner",
            (Self::LikelyFriendly, true) => "Đối tác giao hữu",
            (Self::Other(_), false) => "Link",
            (Self::Other(_), true) => "Liên kết",
        }
    }
}

/// One parent/feeder club affiliation decoded from `club + 420` vector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubAffiliation {
    pub parent_club_uid: Option<u32>,
    pub parent_club_name: Option<String>,
    pub feeder_club_uid: Option<u32>,
    pub feeder_club_name: Option<String>,
    pub annual_payment_gbp: i32,
    pub start_date: Option<NaiveDate>,
    pub affiliation_type: AffiliationKind,
}

/// Lazily decoded deep metadata bundle for one FM2013 Club.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClubMeta {
    pub debts: Vec<ClubDebt>,
    pub affiliations: Vec<ClubAffiliation>,
    pub chairman_uid: Option<u32>,
    pub chairman_name: Option<String>,
    pub season_ticket_holders: Option<i32>,
}

#[cfg(any(windows, test))]
fn decode_optional_date(bytes: [u8; 4]) -> Option<NaiveDate> {
    crate::decode_date(bytes).ok().filter(|d| d.year() > 1901)
}

#[cfg(any(windows, test))]
fn read_club_ref(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    club_ptr: u32,
) -> Option<(u32, String)> {
    let club_ptr = pointer(club_ptr)?;
    let uid = word(read, club_ptr.checked_add(20)?)?;
    if uid == 0 || uid > i32::MAX as u32 {
        return None;
    }
    let name_hdr = word(read, club_ptr.checked_add(36)?)
        .and_then(pointer)
        .or_else(|| word(read, club_ptr.checked_add(32)?).and_then(pointer))?;
    let name = header_name(read, name_hdr, 128)?;
    (word(read, club_ptr.checked_add(20)?) == Some(uid)).then_some((uid, name))
}

#[cfg(any(windows, test))]
pub(crate) fn decode_club_debts(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    club_ptr: u32,
) -> Vec<ClubDebt> {
    let Some(slot) = club_ptr.checked_add(CLUB_DEBTS_VEC_OFFSET) else {
        return Vec::new();
    };
    let Some(begin) = word(read, slot).and_then(pointer) else {
        return Vec::new();
    };
    let Some(end) = slot
        .checked_add(4)
        .and_then(|s| word(read, s))
        .and_then(pointer)
    else {
        return Vec::new();
    };
    let Some(bytes) = end.checked_sub(begin) else {
        return Vec::new();
    };
    if bytes == 0 || !bytes.is_multiple_of(4) || bytes / 4 > MAX_CLUB_DEBTS {
        return Vec::new();
    }
    let count = bytes / 4;
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        let Some(entry_slot) = begin.checked_add(i * 4) else {
            continue;
        };
        let Some(debt_ptr) = word(read, entry_slot).and_then(pointer) else {
            continue;
        };
        let mut b1 = [0u8; 28];
        let mut b2 = [0u8; 28];
        if !read(debt_ptr, &mut b1) || !read(debt_ptr, &mut b2) || b1 != b2 {
            continue;
        }
        let amount_gbp = i32::from_le_bytes([b1[0], b1[1], b1[2], b1[3]]);
        if !(0..=2_000_000_000).contains(&amount_gbp) {
            continue;
        }
        let end_date = decode_optional_date([b1[12], b1[13], b1[14], b1[15]]);
        let start_date = decode_optional_date([b1[20], b1[21], b1[22], b1[23]]);
        let loaned_from = DebtSource::from_raw(b1[24]);
        out.push(ClubDebt {
            index: i as u8,
            amount_gbp,
            start_date,
            end_date,
            loaned_from,
        });
    }
    if word(read, slot) != Some(begin)
        || slot.checked_add(4).and_then(|s| word(read, s)) != Some(end)
    {
        return Vec::new();
    }
    out
}

#[cfg(any(windows, test))]
pub(crate) fn resolve_club_debt_amount_at(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    club_ptr: u32,
    idx: u8,
) -> Option<u32> {
    let slot = club_ptr.checked_add(CLUB_DEBTS_VEC_OFFSET)?;
    let begin = word(read, slot).and_then(pointer)?;
    let end = word(read, slot.checked_add(4)?).and_then(pointer)?;
    let bytes = end.checked_sub(begin)?;
    if bytes == 0 || !bytes.is_multiple_of(4) || bytes / 4 > MAX_CLUB_DEBTS {
        return None;
    }
    let count = bytes / 4;
    if u32::from(idx) >= count {
        return None;
    }
    let entry_slot = begin.checked_add(u32::from(idx) * 4)?;
    let debt_ptr = word(read, entry_slot).and_then(pointer)?;
    let mut b1 = [0u8; 28];
    let mut b2 = [0u8; 28];
    if !read(debt_ptr, &mut b1) || !read(debt_ptr, &mut b2) || b1 != b2 {
        return None;
    }
    let amount = i32::from_le_bytes([b1[0], b1[1], b1[2], b1[3]]);
    if !(0..=2_000_000_000).contains(&amount) {
        return None;
    }
    // Re-verify vector bounds & pointer slot stability
    if word(read, slot) != Some(begin)
        || word(read, slot.checked_add(4)?) != Some(end)
        || word(read, entry_slot) != Some(debt_ptr)
    {
        return None;
    }
    Some(debt_ptr)
}

#[cfg(any(windows, test))]
pub(crate) fn decode_club_affiliations(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    club_ptr: u32,
) -> Vec<ClubAffiliation> {
    let Some(slot) = club_ptr.checked_add(CLUB_AFFILIATIONS_VEC_OFFSET) else {
        return Vec::new();
    };
    let Some(begin) = word(read, slot).and_then(pointer) else {
        return Vec::new();
    };
    let Some(end) = slot
        .checked_add(4)
        .and_then(|s| word(read, s))
        .and_then(pointer)
    else {
        return Vec::new();
    };
    let Some(bytes) = end.checked_sub(begin) else {
        return Vec::new();
    };
    if bytes == 0 || !bytes.is_multiple_of(4) || bytes / 4 > MAX_CLUB_AFFILIATIONS {
        return Vec::new();
    }
    let count = bytes / 4;
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        let Some(entry_slot) = begin.checked_add(i * 4) else {
            continue;
        };
        let Some(aff_ptr) = word(read, entry_slot).and_then(pointer) else {
            continue;
        };
        let mut b1 = [0u8; 48];
        let mut b2 = [0u8; 48];
        if !read(aff_ptr, &mut b1) || !read(aff_ptr, &mut b2) || b1 != b2 {
            continue;
        }
        let parent_ptr = u32::from_le_bytes([b1[4], b1[5], b1[6], b1[7]]);
        let feeder_ptr = u32::from_le_bytes([b1[8], b1[9], b1[10], b1[11]]);
        let parent = read_club_ref(read, parent_ptr);
        let feeder = read_club_ref(read, feeder_ptr);
        if parent.is_none() && feeder.is_none() {
            continue;
        }
        let annual_payment_gbp =
            i32::from_le_bytes([b1[12], b1[13], b1[14], b1[15]]).clamp(0, 500_000_000);
        let start_date = decode_optional_date([b1[24], b1[25], b1[26], b1[27]]);
        let affiliation_type = AffiliationKind::from_raw(b1[44]);
        out.push(ClubAffiliation {
            parent_club_uid: parent.as_ref().map(|(u, _)| *u),
            parent_club_name: parent.map(|(_, n)| n),
            feeder_club_uid: feeder.as_ref().map(|(u, _)| *u),
            feeder_club_name: feeder.map(|(_, n)| n),
            annual_payment_gbp,
            start_date,
            affiliation_type,
        });
    }
    if word(read, slot) != Some(begin)
        || slot.checked_add(4).and_then(|s| word(read, s)) != Some(end)
    {
        return Vec::new();
    }
    out
}

#[cfg(any(windows, test))]
pub(crate) fn decode_club_meta(
    read: &mut impl FnMut(u32, &mut [u8]) -> bool,
    club_ptr: u32,
) -> ClubMeta {
    let Some(club_ptr) = pointer(club_ptr) else {
        return ClubMeta::default();
    };
    let debts = decode_club_debts(read, club_ptr);
    let affiliations = decode_club_affiliations(read, club_ptr);
    let chairman = club_ptr
        .checked_add(CLUB_CHAIRMAN_PTR_OFFSET)
        .and_then(|slot| word(read, slot))
        .and_then(pointer)
        .and_then(|person_ptr| {
            let uid = word(read, person_ptr.checked_add(20)?)?;
            if uid == 0 || uid > i32::MAX as u32 {
                return None;
            }
            let name = person_full_name(read, person_ptr)?;
            Some((uid, name))
        });
    let season_ticket_holders = club_ptr
        .checked_add(CLUB_SEASON_TICKETS_OFFSET)
        .and_then(|addr| {
            let mut b1 = [0u8; 4];
            let mut b2 = [0u8; 4];
            (read(addr, &mut b1) && read(addr, &mut b2) && b1 == b2)
                .then(|| i32::from_le_bytes(b1))
                .filter(|&v| (0..=250_000).contains(&v))
        });
    ClubMeta {
        debts,
        affiliations,
        chairman_uid: chairman.as_ref().map(|(u, _)| *u),
        chairman_name: chairman.map(|(_, n)| n),
        season_ticket_holders,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn write_u32(mem: &mut BTreeMap<u32, u8>, addr: u32, v: u32) {
        for (i, b) in v.to_le_bytes().into_iter().enumerate() {
            mem.insert(addr + i as u32, b);
        }
    }

    #[test]
    fn decodes_club_debts_and_resolves_amount_address_safely() {
        let mut mem = BTreeMap::new();
        let club = 0x0010_0000u32;
        let vec_buf = 0x0020_0000u32;
        let debt0 = 0x0030_0000u32;

        write_u32(&mut mem, club + CLUB_DEBTS_VEC_OFFSET, vec_buf);
        write_u32(&mut mem, club + CLUB_DEBTS_VEC_OFFSET + 4, vec_buf + 4);
        write_u32(&mut mem, vec_buf, debt0);

        // Debt 0: £12,500,000 Bank Loan (source=1)
        write_u32(&mut mem, debt0, 12_500_000u32);
        mem.insert(debt0 + 24, 1);

        let mut reader = |addr: u32, buf: &mut [u8]| -> bool {
            for (i, slot) in buf.iter_mut().enumerate() {
                *slot = mem.get(&(addr + i as u32)).copied().unwrap_or(0);
            }
            true
        };

        let debts = decode_club_debts(&mut reader, club);
        assert_eq!(debts.len(), 1);
        assert_eq!(debts[0].amount_gbp, 12_500_000);
        assert_eq!(debts[0].loaned_from, DebtSource::Bank);
        assert_eq!(
            resolve_club_debt_amount_at(&mut reader, club, 0),
            Some(debt0)
        );
        assert_eq!(resolve_club_debt_amount_at(&mut reader, club, 1), None);
    }
}
