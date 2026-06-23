mod excel;
mod models;
mod scraper;

use anyhow::{Context, Result};
use clap::Parser;
use thirtyfour::prelude::*;

/// Extract Facebook group members and save them to an Excel (.xlsx) file.
#[derive(Parser, Debug)]
#[command(name = "fb-group-scraper")]
#[command(about = "Extracts members from a Facebook group and saves them to an Excel file")]
#[command(version)]
struct Args {
    /// The Facebook group URL (e.g., https://www.facebook.com/groups/123456)
    #[arg(short, long)]
    group_url: String,

    /// Output file path for the Excel file (e.g., members.xlsx)
    #[arg(short, long, default_value = "members.xlsx")]
    output: String,

    /// ChromeDriver port (default: 9515)
    #[arg(short, long, default_value_t = 9515)]
    port: u16,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    println!();
    println!("╔══════════════════════════════════════════════════════════╗");
    println!("║       🔍 Facebook Group Member Extractor                ║");
    println!("╚══════════════════════════════════════════════════════════╝");
    println!();

    // ── Collect credentials ────────────────────────────────────────
    print!("📧 Facebook email/phone: ");
    use std::io::Write;
    std::io::stdout().flush()?;
    let mut email = String::new();
    std::io::stdin().read_line(&mut email)?;
    let email = email.trim().to_string();

    let password = rpassword::prompt_password("🔑 Facebook password: ")
        .context("Failed to read password")?;

    if email.is_empty() || password.is_empty() {
        anyhow::bail!("Email and password cannot be empty.");
    }

    // ── Connect to ChromeDriver ────────────────────────────────────
    println!();
    println!("🚀 Connecting to ChromeDriver on port {}...", args.port);

    let mut caps = DesiredCapabilities::chrome();
    // Run in visible mode so the user can handle CAPTCHAs / 2FA
    // Disable automation flags to reduce detection
    caps.add_arg("--disable-blink-features=AutomationControlled")?;
    caps.add_arg("--start-maximized")?;
    caps.add_arg("--disable-infobars")?;
    // Set a realistic user agent
    caps.add_arg("--user-agent=Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")?;

    let driver_url = format!("http://localhost:{}", args.port);
    let driver = WebDriver::new(&driver_url, caps)
        .await
        .context(format!(
            "Failed to connect to ChromeDriver on port {}. \
             Make sure ChromeDriver is running: chromedriver --port={}",
            args.port, args.port
        ))?;

    // Remove the webdriver flag via JavaScript to reduce detection
    driver
        .execute(
            "Object.defineProperty(navigator, 'webdriver', {get: () => undefined})",
            vec![],
        )
        .await
        .ok();

    // ── Run the scraping pipeline ──────────────────────────────────
    let result = run_scraper(&driver, &email, &password, &args.group_url, &args.output).await;

    // Always try to close the browser, even on error
    if let Err(e) = driver.quit().await {
        eprintln!("⚠️  Warning: could not close browser: {}", e);
    }

    result
}

async fn run_scraper(
    driver: &WebDriver,
    email: &str,
    password: &str,
    group_url: &str,
    output: &str,
) -> Result<()> {
    // Step 1: Login
    scraper::login(driver, email, password).await?;

    // Step 2: Navigate to the group members page
    scraper::navigate_to_members(driver, group_url).await?;

    // Step 3: Scroll and extract members
    let members = scraper::scroll_and_extract(driver).await?;

    if members.is_empty() {
        println!();
        println!("⚠️  No members found. This could mean:");
        println!("   • The group URL is incorrect");
        println!("   • You don't have access to this group");
        println!("   • Facebook's page structure has changed");
        println!("   • The group has restricted member visibility");
        return Ok(());
    }

    // Step 4: Write to Excel
    println!();
    println!("📊 Writing {} members to {}...", members.len(), output);
    excel::write_members_to_xlsx(&members, output)?;

    println!();
    println!("╔══════════════════════════════════════════════════════════╗");
    println!(
        "║  ✅ Done! Extracted {} members to {:<22}║",
        members.len(),
        output
    );
    println!("╚══════════════════════════════════════════════════════════╝");
    println!();

    Ok(())
}
