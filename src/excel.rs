/// Excel export functionality for group member data.
use anyhow::Result;
use rust_xlsxwriter::*;

use crate::models::GroupMember;

/// Write a list of GroupMembers to an .xlsx file at the given path.
pub fn write_members_to_xlsx(members: &[GroupMember], output_path: &str) -> Result<()> {
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();
    worksheet.set_name("Group Members")?;

    // ── Header format ──────────────────────────────────────────────
    let header_format = Format::new()
        .set_bold()
        .set_font_size(12)
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x1877F2)) // Facebook blue
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::Center);

    // ── Data cell format ───────────────────────────────────────────
    let data_format = Format::new()
        .set_font_size(11)
        .set_border(FormatBorder::Thin);

    let url_format = Format::new()
        .set_font_size(11)
        .set_font_color(Color::RGB(0x1877F2))
        .set_border(FormatBorder::Thin);

    // ── Write headers ──────────────────────────────────────────────
    worksheet.write_string_with_format(0, 0, "#", &header_format)?;
    worksheet.write_string_with_format(0, 1, "Full Name", &header_format)?;
    worksheet.write_string_with_format(0, 2, "Profile URL", &header_format)?;

    // ── Write member data ──────────────────────────────────────────
    for (i, member) in members.iter().enumerate() {
        let row = (i + 1) as u32;
        worksheet.write_number_with_format(row, 0, (i + 1) as f64, &data_format)?;
        worksheet.write_string_with_format(row, 1, &member.name, &data_format)?;
        worksheet.write_url_with_format(row, 2, member.profile_url.as_str(), &url_format)?;
    }

    // ── Set column widths ──────────────────────────────────────────
    worksheet.set_column_width(0, 6)?;   // #
    worksheet.set_column_width(1, 30)?;  // Full Name
    worksheet.set_column_width(2, 50)?;  // Profile URL

    // ── Freeze the header row ──────────────────────────────────────
    worksheet.set_freeze_panes(1, 0)?;

    workbook.save(output_path)?;
    Ok(())
}
