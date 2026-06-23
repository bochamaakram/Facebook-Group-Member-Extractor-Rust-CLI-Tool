/// Browser automation logic for scraping Facebook group members.
use std::collections::HashSet;
use std::time::Duration;

use anyhow::{Context, Result};
use indicatif::{ProgressBar, ProgressStyle};
use thirtyfour::prelude::*;
use tokio::time::sleep;

use crate::models::GroupMember;

/// How long to wait for elements to appear (seconds).
const ELEMENT_TIMEOUT: Duration = Duration::from_secs(10);
/// Pause between scrolls to let content load.
const SCROLL_PAUSE: Duration = Duration::from_millis(2500);
/// Maximum consecutive scrolls with no new members before we stop.
const MAX_STALE_SCROLLS: usize = 5;

/// Log into Facebook with the given credentials.
pub async fn login(driver: &WebDriver, email: &str, password: &str) -> Result<()> {
    println!("🌐 Navigating to Facebook login...");
    driver.goto("https://www.facebook.com/").await?;
    sleep(Duration::from_secs(3)).await;

    // Accept cookies dialog if it appears (common in EU)
    if let Ok(cookie_btn) = driver
        .query(By::XPath(
            "//button[@data-cookiebanner='accept_button' or @data-testid='cookie-policy-manage-dialog-accept-button' or contains(@title,'Allow')]",
        ))
        .wait(Duration::from_secs(5), Duration::from_millis(500))
        .first()
        .await
    {
        println!("🍪 Accepting cookies dialog...");
        let _ = cookie_btn.click().await;
        sleep(Duration::from_secs(1)).await;
    }

    // Fill in the email field
    let email_field = driver
        .query(By::Id("email"))
        .wait(ELEMENT_TIMEOUT, Duration::from_millis(500))
        .first()
        .await
        .context("Could not find email input field")?;
    email_field.send_keys(email).await?;

    // Fill in the password field
    let password_field = driver
        .query(By::Id("pass"))
        .wait(ELEMENT_TIMEOUT, Duration::from_millis(500))
        .first()
        .await
        .context("Could not find password input field")?;
    password_field.send_keys(password).await?;

    // Click login button
    let login_btn = driver
        .query(By::Name("login"))
        .wait(ELEMENT_TIMEOUT, Duration::from_millis(500))
        .first()
        .await
        .context("Could not find login button")?;
    login_btn.click().await?;

    // Wait for login to complete — look for the main nav or feed
    println!("⏳ Waiting for login to complete...");
    sleep(Duration::from_secs(5)).await;

    // Check if we're on a checkpoint/2FA page
    let current_url = driver.current_url().await?;
    let url_str = current_url.as_str();
    if url_str.contains("checkpoint") || url_str.contains("two_step_verification") {
        println!();
        println!("🔐 ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
        println!("🔐  Two-Factor Authentication or checkpoint detected!");
        println!("🔐  Please complete the verification in the browser window.");
        println!("🔐  Press ENTER here once you've finished...");
        println!("🔐 ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
        println!();

        // Wait for user to press Enter
        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        sleep(Duration::from_secs(2)).await;
    }

    // Verify login was successful by checking the URL
    let current_url = driver.current_url().await?;
    let url_str = current_url.as_str();
    if url_str.contains("login") || url_str.contains("checkpoint") {
        anyhow::bail!(
            "Login appears to have failed. Current URL: {}",
            url_str
        );
    }

    println!("✅ Successfully logged in!");
    Ok(())
}

/// Navigate to the members page of a Facebook group.
pub async fn navigate_to_members(driver: &WebDriver, group_url: &str) -> Result<()> {
    // Normalize the group URL to point to the members page
    let members_url = build_members_url(group_url);
    println!("🔗 Navigating to members page: {}", members_url);

    driver.goto(&members_url).await?;
    sleep(Duration::from_secs(4)).await;

    // Verify we're on the right page
    let current_url = driver.current_url().await?;
    let url_str = current_url.as_str();
    if !url_str.contains("facebook.com") {
        anyhow::bail!("Navigation failed. Current URL: {}", url_str);
    }

    println!("✅ On the group members page.");
    Ok(())
}

/// Scroll through the members page and extract all member data.
pub async fn scroll_and_extract(driver: &WebDriver) -> Result<Vec<GroupMember>> {
    println!("📜 Scrolling through member list...");
    let mut members: Vec<GroupMember> = Vec::new();
    let mut seen_urls: HashSet<String> = HashSet::new();
    let mut stale_count = 0;

    let spinner = ProgressBar::new_spinner();
    spinner.set_style(
        ProgressStyle::with_template("{spinner:.cyan} {msg}")
            .unwrap()
            .tick_strings(&["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"]),
    );
    spinner.enable_steady_tick(Duration::from_millis(100));

    loop {
        // Extract member links from the current page state.
        // Facebook renders group members as links within specific containers.
        // We look for anchor tags that link to user profiles within the members section.
        let new_count = extract_visible_members(driver, &mut members, &mut seen_urls).await?;

        spinner.set_message(format!(
            "Found {} members so far... (new this scroll: {})",
            members.len(),
            new_count
        ));

        if new_count == 0 {
            stale_count += 1;
            if stale_count >= MAX_STALE_SCROLLS {
                spinner.finish_with_message(format!(
                    "Done! Extracted {} total members.",
                    members.len()
                ));
                break;
            }
        } else {
            stale_count = 0;
        }

        // Scroll down to trigger lazy loading
        driver
            .execute(
                "window.scrollTo(0, document.body.scrollHeight);",
                vec![],
            )
            .await?;
        sleep(SCROLL_PAUSE).await;
    }

    Ok(members)
}

/// Extract member data from currently visible elements on the page.
/// Returns the number of *new* members found this pass.
async fn extract_visible_members(
    driver: &WebDriver,
    members: &mut Vec<GroupMember>,
    seen_urls: &mut HashSet<String>,
) -> Result<usize> {
    let mut new_count = 0;

    // Strategy: Facebook group member pages list members as links.
    // Each member entry typically has an <a> tag with the user's profile URL
    // and their name as the text content. We use multiple selectors to handle
    // different Facebook UI versions.

    // Try to find member link elements using common patterns.
    // Facebook uses various structures, so we try several selectors.
    let selectors = [
        // Common pattern: links inside the members list with user profile hrefs
        "a[href*='/user/']",
        "a[href*='facebook.com/profile.php']",
        "a[href*='facebook.com/people/']",
    ];

    for selector in &selectors {
        if let Ok(elements) = driver.find_all(By::Css(*selector)).await {
            for element in elements {
                if let (Ok(Some(href)), Ok(name)) =
                    (element.attr("href").await, element.text().await)
                {
                    let name = name.trim().to_string();
                    let href = clean_profile_url(&href);

                    // Skip empty names, non-profile links, and duplicates
                    if name.is_empty() || name.len() < 2 {
                        continue;
                    }
                    if seen_urls.contains(&href) {
                        continue;
                    }

                    seen_urls.insert(href.clone());
                    members.push(GroupMember::new(name, href));
                    new_count += 1;
                }
            }
        }
    }

    // Also try a broader approach: look for links that seem to be profile links
    // by checking for the pattern of group member entries
    if let Ok(elements) = driver
        .find_all(By::XPath(
            "//div[contains(@role,'listitem')]//a[contains(@href,'facebook.com') and string-length(text()) > 1]",
        ))
        .await
    {
        for element in elements {
            if let (Ok(Some(href)), Ok(name)) =
                (element.attr("href").await, element.text().await)
            {
                let name = name.trim().to_string();
                let href = clean_profile_url(&href);

                if name.is_empty() || name.len() < 2 {
                    continue;
                }
                if seen_urls.contains(&href) {
                    continue;
                }

                seen_urls.insert(href.clone());
                members.push(GroupMember::new(name, href));
                new_count += 1;
            }
        }
    }

    // Fallback: try the generic approach of finding all profile-like links
    // within the main content area
    if let Ok(elements) = driver
        .find_all(By::XPath(
            "//a[starts-with(@href, 'https://www.facebook.com/') and not(contains(@href,'/groups/')) and not(contains(@href,'/pages/')) and not(contains(@href,'/watch/')) and string-length(text()) > 2]",
        ))
        .await
    {
        for element in elements {
            if let (Ok(Some(href)), Ok(name)) =
                (element.attr("href").await, element.text().await)
            {
                let name = name.trim().to_string();
                let href = clean_profile_url(&href);

                // Additional filtering: skip obvious non-member links
                if name.is_empty()
                    || name.len() < 2
                    || name.contains("Facebook")
                    || name.contains("Group")
                    || name.contains("See more")
                    || name.contains("View")
                    || name.to_lowercase() == "members"
                {
                    continue;
                }
                if href.contains("/groups/")
                    || href.contains("/pages/")
                    || href.contains("/events/")
                    || href.contains("/watch")
                    || href.contains("/marketplace")
                    || href.contains("/gaming")
                    || href.contains("/help")
                    || href.contains("/settings")
                {
                    continue;
                }
                if seen_urls.contains(&href) {
                    continue;
                }

                seen_urls.insert(href.clone());
                members.push(GroupMember::new(name, href));
                new_count += 1;
            }
        }
    }

    Ok(new_count)
}

/// Build the members URL from a group URL.
fn build_members_url(group_url: &str) -> String {
    let url = group_url.trim_end_matches('/');
    if url.ends_with("/members") {
        url.to_string()
    } else {
        format!("{}/members", url)
    }
}

/// Clean up a profile URL by removing tracking parameters.
fn clean_profile_url(url: &str) -> String {
    // Remove everything after '?' (query params / tracking)
    if let Some(idx) = url.find('?') {
        url[..idx].to_string()
    } else {
        url.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_members_url() {
        assert_eq!(
            build_members_url("https://www.facebook.com/groups/123456"),
            "https://www.facebook.com/groups/123456/members"
        );
        assert_eq!(
            build_members_url("https://www.facebook.com/groups/123456/"),
            "https://www.facebook.com/groups/123456/members"
        );
        assert_eq!(
            build_members_url("https://www.facebook.com/groups/123456/members"),
            "https://www.facebook.com/groups/123456/members"
        );
    }

    #[test]
    fn test_clean_profile_url() {
        assert_eq!(
            clean_profile_url("https://www.facebook.com/john.doe?fref=gs"),
            "https://www.facebook.com/john.doe"
        );
        assert_eq!(
            clean_profile_url("https://www.facebook.com/john.doe"),
            "https://www.facebook.com/john.doe"
        );
    }
}
